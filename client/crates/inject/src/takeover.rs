//! Makes everything that starts Discord Phoenix start it with Legalcord, and
//! puts it back. That is Discord's own shortcuts, pin, startup entry and
//! `discord://` links, and the ones Sunbird took over before. Sunbird itself
//! stays, with its own shortcuts.

use std::{
   ffi::c_void,
   io,
   path::{
      Path,
      PathBuf,
   },
   ptr,
};

const HKEY_CURRENT_USER: isize = 0x8000_0001_u32.cast_signed() as isize;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const LINK_KEY: &str = r"Software\Classes\discord\shell\open\command";
/// The Run values each mod keeps.
const OURS: &str = "Legalcord";
const THEIRS: &str = "Sunbird";
const REG_SZ: u32 = 1;
const RRF_RT_REG_SZ: u32 = 2;
const NOT_FOUND: i32 = 2;

#[link(name = "advapi32")]
unsafe extern "system" {
   fn RegGetValueW(
      key: isize,
      sub_key: *const u16,
      value: *const u16,
      flags: u32,
      kind: *mut u32,
      data: *mut c_void,
      len: *mut u32,
   ) -> i32;
   fn RegSetKeyValueW(
      key: isize,
      sub_key: *const u16,
      value: *const u16,
      kind: u32,
      data: *const c_void,
      len: u32,
   ) -> i32;
   fn RegDeleteKeyValueW(key: isize, sub_key: *const u16, value: *const u16) -> i32;
}

fn wide(text: &str) -> Vec<u16> {
   text.encode_utf16().chain([0]).collect()
}

fn read(key: &str, name: &str) -> Option<String> {
   let mut data = vec![0u16; 4096];
   let mut len = 8192;
   // SAFETY: NUL-terminated strings and a buffer of the length passed.
   let status = unsafe {
      RegGetValueW(
         HKEY_CURRENT_USER,
         wide(key).as_ptr(),
         wide(name).as_ptr(),
         RRF_RT_REG_SZ,
         ptr::null_mut(),
         data.as_mut_ptr().cast(),
         &raw mut len,
      )
   };
   (status == 0).then(|| {
      let end = data.iter().position(|&unit| unit == 0).unwrap_or(data.len());
      String::from_utf16_lossy(&data[..end])
   })
}

fn write(key: &str, name: &str, text: Option<&str>) -> io::Result<()> {
   let status = if let Some(text) = text {
      let data = wide(text);
      let len = u32::try_from(data.len() * 2).map_err(io::Error::other)?;
      // SAFETY: NUL-terminated strings and `len` readable bytes.
      unsafe {
         RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(key).as_ptr(),
            wide(name).as_ptr(),
            REG_SZ,
            data.as_ptr().cast(),
            len,
         )
      }
   } else {
      // SAFETY: NUL-terminated strings.
      match unsafe {
         RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr())
      } {
         NOT_FOUND => 0,
         status => status,
      }
   };
   if status == 0 { Ok(()) } else { Err(io::Error::from_raw_os_error(status)) }
}

/// Sunbird's launcher, when it is installed.
pub fn sunbird(local: &Path) -> Option<PathBuf> {
   let launcher = local.join(r"Sunbird\sunbird.exe");
   launcher.is_file().then_some(launcher)
}

/// `command` when it starts `exe`, with what follows the path.
fn args_of<'a>(command: &'a str, exe: &Path) -> Option<&'a str> {
   let rest = command.strip_prefix('"')?;
   let path = exe.to_str()?;
   let start = rest.get(..path.len())?;
   (start.eq_ignore_ascii_case(path)).then(|| rest[path.len()..].trim_start_matches('"'))
}

/// The Run value `to` gets in place of `command`, which starts `from`. Only
/// what is meant for Discord is kept, never a DLL to load.
fn moved(command: &str, from: &Path, to: &Path) -> Option<String> {
   let args = args_of(command, from)?;
   let minimized = if args.contains("--start-minimized") { " -- --start-minimized" } else { "" };
   Some(format!("\"{}\"{minimized}", to.display()))
}

/// Points everything at `launcher`.
pub fn take(local: &Path, app: &Path, launcher: &Path) -> misstep::Result<()> {
   let sunbird = sunbird(local);
   crate::shortcuts::sync(app, launcher, false)?;
   crate::shortcuts::take(app, sunbird.as_deref(), launcher)?;
   if let Some(sunbird) = &sunbird
      && let Some(ours) = read(RUN_KEY, THEIRS).and_then(|old| moved(&old, sunbird, launcher))
   {
      write(RUN_KEY, OURS, Some(&ours))?;
      write(RUN_KEY, THEIRS, None)?;
   }
   let link = format!("\"{}\" -- --url -- \"%1\"", launcher.display());
   if let Some(old) = read(LINK_KEY, "")
      && (sunbird.is_some_and(|sunbird| args_of(&old, &sunbird).is_some())
         || crate::discord::client(app).is_some_and(|exe| args_of(&old, &exe).is_some()))
   {
      write(LINK_KEY, "", Some(&link))?;
   }
   Ok(())
}

/// Points everything that starts `launcher` back at Sunbird when it is
/// installed, else at Discord itself.
pub fn give_back(local: &Path, app: &Path, launcher: &Path) -> misstep::Result<()> {
   let sunbird = sunbird(local);
   let client = crate::discord::client(app).unwrap_or_else(|| app.join("Discord.exe"));
   let target = sunbird.as_deref().unwrap_or(&client);
   crate::shortcuts::give_back(app, launcher, target)?;
   if let Some(old) = read(RUN_KEY, OURS).and_then(|old| moved(&old, launcher, target)) {
      if sunbird.is_some() {
         write(RUN_KEY, THEIRS, Some(&old))?;
      }
      write(RUN_KEY, OURS, None)?;
   }
   if read(LINK_KEY, "").is_some_and(|old| args_of(&old, launcher).is_some()) {
      let gap = if sunbird.is_some() { " --" } else { "" };
      let link = format!("\"{}\"{gap} --url -- \"%1\"", target.display());
      write(LINK_KEY, "", Some(&link))?;
   }
   Ok(())
}

#[cfg(test)]
mod tests {
   use std::path::Path;

   #[test]
   fn moves_a_startup_entry_without_its_dll() {
      let from = Path::new(r"C:\A b\Sunbird\sunbird.exe");
      let to = Path::new(r"C:\A b\Legalcord\legalcord.exe");
      let moved = |command: &str| super::moved(command, from, to);
      let plain = Some(r#""C:\A b\Legalcord\legalcord.exe""#.to_owned());
      assert_eq!(moved(r#""c:\a b\sunbird\SUNBIRD.exe""#), plain);
      assert_eq!(moved(r#""C:\A b\Sunbird\sunbird.exe" "C:\A b\Legalcord\phoenix.dll""#), plain);
      assert_eq!(
         moved(r#""C:\A b\Sunbird\sunbird.exe" "C:\x.dll" -- --start-minimized"#).unwrap(),
         r#""C:\A b\Legalcord\legalcord.exe" -- --start-minimized"#
      );
      assert_eq!(moved(r#""C:\Other\sunbird.exe""#), None);
      assert_eq!(moved("C:\\\u{e9}"), None);
   }
}
