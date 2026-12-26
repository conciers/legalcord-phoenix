//! The few other programs a plugin may start or tell something.

use std::net::{
   Ipv4Addr,
   UdpSocket,
};

use serde_json::Value;

/// Discord's own media hosts, the only ones mpv is given links of.
const MEDIA: [&str; 4] = [
   "cdn.discordapp.com",
   "media.discordapp.net",
   "images-ext-1.discordapp.net",
   "images-ext-2.discordapp.net",
];

/// `link` if it is a plain link to Discord's media.
pub fn media(link: &str) -> Option<String> {
   let (host, path) = link.strip_prefix("https://")?.split_once('/')?;
   let plain = link.len() <= 2000
      && path
         .bytes()
         .all(|byte| byte.is_ascii_alphanumeric() || b"/._-?=&%~+,:".contains(&byte));
   (plain && MEDIA.contains(&host)).then(|| link.to_owned())
}

/// Plays `link` in mpv, in a small window on top of all others if `small`, and says whether it is installed.
pub fn mpv(link: &str, small: bool) -> bool {
   std::process::Command::new("mpv")
      .args(small.then_some(["--ontop", "--no-border", "--autofit=30%", "--geometry=98%:95%"]).into_iter().flatten())
      .args([
         "--force-window=immediate",
         "--loop-file=inf",
         "--keep-open=yes",
         "--ytdl=no",
         "--access-references=no",
         "--",
         link,
      ])
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null())
      .spawn()
      .inspect_err(|err| log::warn!("legalcord: mpv: {err}"))
      .is_ok()
}

/// A browser's program, and how it is asked for a private window.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Private {
   pub program: &'static str,
   pub switch:  &'static str,
   pub page:    &'static str,
}

impl Private {
   /// Reads `browser:search engine`.
   pub fn named(text: &str) -> Option<Self> {
      let (browser, engine) = text.split_once(':')?;
      let (program, switch) = match browser {
         "edge" => ("msedge.exe", "--inprivate"),
         "firefox" => ("firefox.exe", "-private-window"),
         "chrome" => ("chrome.exe", "--incognito"),
         "brave" => ("brave.exe", "--incognito"),
         _ => return None,
      };
      let page = match engine {
         "qwant" => "https://www.qwant.com/",
         "searloc" => "https://searloc.org/",
         "araa" => "https://araa.extravi.dev/",
         "degoog" => "https://degoog.org/",
         "heexy" => "https://heexy.org/",
         _ => return None,
      };
      Some(Self { program, switch, page })
   }
}

/// A notification for XSOverlay, which must be JSON.
pub fn notice(text: &str) -> Option<String> {
   let notice = (text.len() <= 60_000).then(|| serde_json::from_str::<Value>(text).ok())??;
   notice.is_object().then(|| notice.to_string())
}

/// Hands `notice` to XSOverlay on this computer, if it runs.
pub fn overlay(notice: &str) {
   const PORT: u16 = 42069;
   let sent = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
      .and_then(|socket| socket.send_to(notice.as_bytes(), (Ipv4Addr::LOCALHOST, PORT)));
   if let Err(err) = sent {
      log::warn!("legalcord: XSOverlay: {err}");
   }
}

/// The graphics card Windows starts Discord on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Card {
   Any,
   Saving,
   Fast,
}

impl Card {
   pub fn named(name: &str) -> Option<Self> {
      Some(match name {
         "default" => Self::Any,
         "saving" => Self::Saving,
         "high" => Self::Fast,
         _ => return None,
      })
   }
}

#[link(name = "advapi32")]
unsafe extern "system" {
   fn RegSetKeyValueW(key: isize, path: *const u16, name: *const u16, kind: u32, data: *const u16, len: u32) -> i32;
   fn RegDeleteKeyValueW(key: isize, path: *const u16, name: *const u16) -> i32;
}

/// Notes `card` for this program where Windows' own graphics settings do, and says whether Windows
/// took it. It counts from the next start.
pub fn choose(card: Card) -> bool {
   const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
   const TEXT: u32 = 1;
   const NOT_FOUND: i32 = 2;
   let Ok(program) = std::env::current_exe() else {
      return false;
   };
   let wide = super::windows::wide;
   let (path, name) = (wide(r"Software\Microsoft\DirectX\UserGpuPreferences"), wide(&program.to_string_lossy()));
   let value = match card {
      // SAFETY: strings that end with a zero and live through the call.
      Card::Any => return matches!(unsafe { RegDeleteKeyValueW(CURRENT_USER, path.as_ptr(), name.as_ptr()) }, 0 | NOT_FOUND),
      Card::Saving => wide("GpuPreference=1;"),
      Card::Fast => wide("GpuPreference=2;"),
   };
   // SAFETY: as above, and `value` is as long as it says.
   unsafe { RegSetKeyValueW(CURRENT_USER, path.as_ptr(), name.as_ptr(), TEXT, value.as_ptr(), (value.len() * 2) as u32) == 0 }
}

/// Deletes Discord's log files that are older than a day, and says whether its log folder is there.
pub fn clean_logs() -> bool {
   let Some(logs) = std::env::current_exe().ok().and_then(|program| Some(program.parent()?.parent()?.join("logs"))) else {
      return false;
   };
   if !logs.is_dir() {
      return false;
   }
   let _ = std::thread::Builder::new()
      .name("legalcord-logs".into())
      .spawn(move || log::info!("legalcord: {} old log files deleted", old_logs(&logs, 1)));
   true
}

/// Deletes the log files in `folder` that nobody wrote to for a day, and in its folders `deeper`
/// levels down. Links are left alone.
fn old_logs(folder: &std::path::Path, deeper: u8) -> usize {
   const DAY: std::time::Duration = std::time::Duration::from_secs(86_400);
   let mut gone = 0;
   for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
      let Ok(kind) = file.file_type() else {
         continue;
      };
      if kind.is_dir() && deeper > 0 {
         gone += old_logs(&file.path(), deeper - 1);
      }
      let name = file.file_name().to_string_lossy().into_owned();
      let ends = name.trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('.').ends_with(".log");
      let old = file.metadata().and_then(|about| about.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age > DAY));
      if kind.is_file() && ends && old && std::fs::remove_file(file.path()).is_ok() {
         gone += 1;
      }
   }
   gone
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn only_old_logs_go() {
      let home = std::env::temp_dir().join(format!("legalcord-logs-{}", std::process::id()));
      std::fs::create_dir_all(home.join("process-1")).unwrap();
      let old = std::time::SystemTime::now() - std::time::Duration::from_secs(200_000);
      for (name, aged) in [("a.log", true), ("a.log.12", true), ("process-1/b.log", true), ("new.log", false), ("keep.json", true)] {
         let file = std::fs::File::create(home.join(name)).unwrap();
         if aged {
            file.set_modified(old).unwrap();
         }
      }
      assert_eq!(old_logs(&home, 1), 3);
      assert!(home.join("new.log").exists() && home.join("keep.json").exists());
      std::fs::remove_dir_all(&home).unwrap();
   }

   #[test]
   fn only_discords_media() {
      assert!(media("https://cdn.discordapp.com/attachments/1/2/a.mp4?ex=1&is=2").is_some());
      assert!(media("http://cdn.discordapp.com/a.mp4").is_none());
      assert!(media("https://cdn.discordapp.com.evil.example/a.mp4").is_none());
      assert!(media("https://a@cdn.discordapp.com/a.mp4").is_none());
      assert!(media("https://cdn.discordapp.com/a b\" --script=c").is_none());
   }

   #[test]
   fn private_windows() {
      assert_eq!(Private::named("edge:qwant").unwrap().switch, "--inprivate");
      assert_eq!(Private::named("edge:https://evil.example"), None);
      assert_eq!(Private::named("cmd:qwant"), None);
   }

   #[test]
   fn notices() {
      assert_eq!(notice(r#"{ "title": "Ann" }"#).as_deref(), Some(r#"{"title":"Ann"}"#));
      assert_eq!(notice("hi"), None);
   }
}
