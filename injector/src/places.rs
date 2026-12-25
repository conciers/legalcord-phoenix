//! Puts the plugins into Discord Phoenix, takes them out and starts it.
//!
//! Sunbird's launcher does the injecting. It starts Discord with the runtime it is told to load,
//! here Legalcord's build of Sunbird's, which has the settings tabs and runs the plugins. Discord's
//! own files and the usual Sunbird are never changed.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

/// A packed plugin, built by `build.ps1`.
pub struct Plugin {
    pub name: &'static str,
    /// One of Sunbird's own, which Sunbird keeps up to date itself.
    pub sunbird: bool,
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/plugins.rs"));

/// Every build of the plugins holds this, so uninstalling never deletes someone else's.
const MARK: &[u8] = b"\"author\":\"phoenix-commands\"";
/// An earlier version put everything in these two.
const OLD: [&str; 2] = ["feature-pack.wasm", "command-pack.wasm"];
pub const SUNBIRD: &str = "https://github.com/sunbird-tools/sunbird/releases/latest";

#[derive(Clone)]
pub struct Places {
    pub discord: PathBuf,
    /// Whether the user named the folder. Sunbird starts its saved Discord otherwise.
    pub named: bool,
    launcher: PathBuf,
    /// Where Legalcord's runtime goes.
    home: PathBuf,
    /// Tests leave the shortcuts alone.
    shortcuts: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Held {
    Missing,
    Current,
    Outdated,
    /// Something else has the plugin's file name.
    Foreign,
    /// Another version of one of Sunbird's own, which is as good.
    Theirs,
}

/// How many plugins are in place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub current: usize,
    pub outdated: usize,
    /// Whether Legalcord's runtime is in place, and is this one.
    pub runtime: bool,
}

impl Count {
    /// Whether there is nothing left to install or update.
    pub fn whole(self) -> bool {
        self.runtime && self.current == PLUGINS.len()
    }

    pub fn some(self) -> bool {
        self.runtime || self.current + self.outdated > 0
    }
}

impl Places {
    /// `discord` is the folder the user named, if any.
    pub fn new(discord: Option<PathBuf>) -> Result<Self, String> {
        let local = env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or("This runs on Windows only")?;
        Ok(Self { named: discord.is_some(), discord: discord.unwrap_or_else(|| local.join("DiscordPhoenix")), launcher: launcher(&local), home: local.join("Legalcord"), shortcuts: true })
    }

    /// The same, for a folder the user named.
    pub fn with(&self, discord: PathBuf) -> Self {
        Self { discord, named: true, ..self.clone() }
    }

    pub fn exe(&self) -> PathBuf {
        self.discord.join("app").join("Discord.exe")
    }

    pub fn found(&self) -> bool {
        self.exe().is_file()
    }

    pub fn has_sunbird(&self) -> bool {
        self.launcher.is_file() && self.sunbird().is_dir()
    }

    fn sunbird(&self) -> PathBuf {
        self.discord.join("sunbird")
    }

    fn path(&self, file: &str) -> PathBuf {
        self.sunbird().join("plugins").join(file)
    }

    fn state(&self, plugin: &Plugin) -> io::Result<Held> {
        match fs::read(self.path(&format!("{}.wasm", plugin.name))) {
            Ok(bytes) if bytes == plugin.bytes => Ok(Held::Current),
            Ok(_) if plugin.sunbird => Ok(Held::Theirs),
            Ok(bytes) if holds(&bytes, MARK) => Ok(Held::Outdated),
            Ok(_) => Ok(Held::Foreign),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Held::Missing),
            Err(err) => Err(err),
        }
    }

    pub fn count(&self) -> Count {
        let mut count = Count { runtime: self.runtime_in_place(), ..Count::default() };
        for plugin in PLUGINS {
            match self.state(plugin) {
                Ok(Held::Current | Held::Theirs) => count.current += 1,
                Ok(Held::Outdated) => count.outdated += 1,
                _ => {}
            }
        }
        count
    }

    /// Windows refuses to open a running program for writing.
    pub fn running(&self) -> bool {
        self.found() && fs::OpenOptions::new().write(true).open(self.exe()).is_err_and(|err| err.raw_os_error() == Some(32))
    }

    fn check(&self) -> Result<(), String> {
        if !self.found() {
            return Err(format!("Discord Phoenix isn't in {}", self.discord.display()));
        }
        if !self.has_sunbird() {
            return Err("Sunbird isn't set up yet. Get it, start Discord with it once, then come back".to_owned());
        }
        Ok(())
    }

    /// Puts in every plugin that is missing or another version. With `again`, writes them all.
    pub fn install(&self, again: bool) -> Result<String, String> {
        self.check()?;
        let folder = self.path("");
        fs::create_dir_all(&folder).map_err(|err| format!("Couldn't make the plugins folder: {err}"))?;
        let (mut new, mut updated, mut kept, mut foreign) = (0, 0, 0, Vec::new());
        for plugin in PLUGINS {
            let fail = |err: io::Error| format!("Couldn't write {}: {err}. The plugins before it are in", plugin.name);
            match self.state(plugin).map_err(fail)? {
                Held::Theirs => {
                    kept += 1;
                    continue;
                }
                Held::Current if !again => {
                    kept += 1;
                    continue;
                }
                Held::Foreign => {
                    foreign.push(plugin.name);
                    continue;
                }
                Held::Missing => new += 1,
                Held::Current | Held::Outdated => updated += 1,
            }
            // Written beside it and renamed, so Sunbird never reads half a file.
            let target = self.path(&format!("{}.wasm", plugin.name));
            let fresh = target.with_extension("new");
            fs::write(&fresh, plugin.bytes).and_then(|()| fs::rename(&fresh, &target)).map_err(|err| {
                let _ = fs::remove_file(&fresh);
                fail(err)
            })?;
        }
        let runtime = again || !self.runtime_in_place();
        if runtime {
            self.put_runtime()?;
        }
        let old = self.clear_old()?;
        let mut said = match (new, updated) {
            (0, 0) if runtime => format!("Updated Legalcord. All {kept} plugins are up to date"),
            (0, 0) => format!("Legalcord and all {kept} plugins are already up to date"),
            (new, 0) => format!("Installed Legalcord and {}", many(new)),
            (0, updated) if again => format!("Repaired {}", many(updated)),
            (0, updated) => format!("Updated {}", many(updated)),
            (new, updated) => format!("Installed {} and updated {updated}", many(new)),
        };
        if self.shortcuts && self.make_shortcuts("Legalcord").is_err() {
            said.push_str(". The shortcuts or the start with Windows couldn't be set, so start Discord from here");
        }
        if old > 0 {
            said.push_str(". The old all-in-one pack is gone");
        }
        if !foreign.is_empty() {
            said.push_str(&format!(". Left {} alone, since another plugin has that name", foreign.join(", ")));
        }
        Ok(said)
    }

    fn clear_old(&self) -> Result<usize, String> {
        let mut gone = 0;
        for file in OLD {
            let path = self.path(file);
            if fs::read(&path).is_ok_and(|bytes| holds(&bytes, MARK)) {
                fs::remove_file(&path).map_err(|err| format!("Couldn't remove {file}: {err}"))?;
                gone += 1;
            }
        }
        Ok(gone)
    }

    fn runtime(&self) -> PathBuf {
        self.home.join("phoenix.dll")
    }

    fn runtime_in_place(&self) -> bool {
        let right_size = fs::metadata(self.runtime()).is_ok_and(|file| file.len() == RUNTIME_SIZE as u64);
        right_size && fs::read(self.runtime()).is_ok_and(|bytes| hash(&bytes) == RUNTIME_HASH)
    }

    fn put_runtime(&self) -> Result<(), String> {
        let fail = |err: io::Error| format!("Couldn't write Legalcord's phoenix.dll: {err}");
        let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(RUNTIME, RUNTIME_SIZE).ok().filter(|bytes| hash(bytes) == RUNTIME_HASH).ok_or("This installer is damaged. Download it again")?;
        fs::create_dir_all(&self.home).map_err(fail)?;
        self.sweep();
        let (target, fresh) = (self.runtime(), self.home.join("phoenix.new"));
        fs::write(&fresh, bytes).map_err(fail)?;
        if target.exists() {
            // Discord may be running with it. Windows lets such a file be renamed, not replaced.
            let aside = (0..100).map(|at| self.home.join(format!("phoenix.old{at}"))).find(|path| !path.exists()).unwrap_or_else(|| self.home.join("phoenix.old"));
            fs::rename(&target, &aside).map_err(fail)?;
        }
        fs::rename(&fresh, &target).map_err(fail)?;
        self.sweep();
        // Sunbird's license asks that whoever gets a changed build gets its source too.
        fs::write(self.home.join("source.tar.gz"), SOURCE).map_err(fail)
    }

    /// Removes runtimes that were moved aside, except one that is still in use.
    fn sweep(&self) {
        for file in fs::read_dir(&self.home).into_iter().flatten().flatten() {
            if file.file_name().to_string_lossy().starts_with("phoenix.old") {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    /// Whether there was a runtime to remove.
    fn remove_runtime(&self) -> Result<bool, String> {
        if !self.runtime().exists() {
            return Ok(false);
        }
        fs::remove_file(self.runtime()).map_err(|err| if self.running() { "Close Discord first, it runs with Legalcord".to_owned() } else { format!("Couldn't remove Legalcord's phoenix.dll: {err}") })?;
        self.sweep();
        let _ = fs::remove_file(self.home.join("source.tar.gz"));
        // Only goes when nothing else is in it.
        let _ = fs::remove_dir(&self.home);
        Ok(true)
    }

    /// Points the shortcut `name`, in the Start menu and on the desktop, at Discord with the runtime
    /// that is in place. The one for Legalcord goes when the other is made.
    #[cfg(windows)]
    fn make_shortcuts(&self, name: &str) -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        // Everything that varies comes in through the environment, so nothing in a path is run.
        const SCRIPT: &str = "$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
foreach ($place in 'Programs', 'DesktopDirectory') {
    $folder = [Environment]::GetFolderPath($place)
    if (-not $folder) { continue }
    if ($env:LC_NAME -ne 'Legalcord') {
        $old = Join-Path $folder 'Legalcord.lnk'
        if (-not (Test-Path -LiteralPath $old)) { continue }
        Remove-Item -LiteralPath $old
    }
    $link = $shell.CreateShortcut((Join-Path $folder ($env:LC_NAME + '.lnk')))
    $link.TargetPath = $env:LC_TARGET
    $link.Arguments = $env:LC_ARGS
    $link.IconLocation = $env:LC_ICON
    $link.Save()
}";
        let runtime = self.runtime();
        let mut args = if self.named { format!("--discord \"{}\" ", self.discord.display()) } else { String::new() };
        if runtime.is_file() {
            args.push_str(&format!("\"{}\"", runtime.display()));
        }
        let done = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("LC_NAME", name)
            .env("LC_TARGET", &self.launcher)
            .env("LC_ARGS", args.trim())
            .env("LC_ICON", format!("{},0", self.exe().display()))
            .creation_flags(NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .output()?;
        if !done.status.success() {
            return Err(io::Error::other(String::from_utf8_lossy(&done.stderr).into_owned()));
        }
        // Another Discord folder's install leaves the usual one's start as it is.
        if self.named { Ok(()) } else { self.route(args.trim(), "", r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run") }
    }

    /// Gives Sunbird's own shortcuts, pins and its entry for starting with Windows the same
    /// arguments, or those would go on starting Discord with Sunbird's runtime. Only ones that
    /// start this launcher change, and none is made. `folder` stands in for the real ones in tests.
    #[cfg(windows)]
    fn route(&self, args: &str, folder: &str, run: &str) -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        const SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
$folders = if ($env:LC_FOLDER) { $env:LC_FOLDER } else {
    [Environment]::GetFolderPath('Programs')
    [Environment]::GetFolderPath('DesktopDirectory')
    Join-Path $env:APPDATA 'Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar'
}
foreach ($folder in $folders) {
    if (-not $folder -or -not (Test-Path -LiteralPath $folder)) { continue }
    foreach ($file in Get-ChildItem -LiteralPath $folder -Filter '*.lnk') {
        $link = $shell.CreateShortcut($file.FullName)
        if ($link.TargetPath -ne $env:LC_TARGET) { continue }
        if ($link.Arguments -and $link.Arguments -ne $env:LC_OURS) { continue }
        if ($link.Arguments -eq [string]$env:LC_ARGS) { continue }
        $link.Arguments = [string]$env:LC_ARGS
        $link.Save()
    }
}
$old = (Get-ItemProperty -LiteralPath $env:LC_RUN -ErrorAction SilentlyContinue).Sunbird
$start = '"' + $env:LC_TARGET + '"'
if ($old -and $old.StartsWith($start, 'OrdinalIgnoreCase')) {
    $rest = $old.Substring($start.Length).Trim()
    if ($rest.StartsWith($env:LC_OURS, 'OrdinalIgnoreCase')) { $rest = $rest.Substring($env:LC_OURS.Length).Trim() }
    if (-not $rest -or $rest.StartsWith('-- ')) {
        $new = (@($start, $env:LC_ARGS, $rest) | Where-Object { $_ }) -join ' '
        if ($new -ne $old) { Set-ItemProperty -LiteralPath $env:LC_RUN -Name Sunbird -Value $new }
    }
}"#;
        let done = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
            .env("LC_TARGET", &self.launcher)
            .env("LC_ARGS", args)
            .env("LC_OURS", format!("\"{}\"", self.runtime().display()))
            .env("LC_FOLDER", folder)
            .env("LC_RUN", run)
            .creation_flags(NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .output()?;
        if done.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&done.stderr).into_owned())) }
    }

    #[cfg(not(windows))]
    fn make_shortcuts(&self, _name: &str) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn uninstall(&self) -> Result<String, String> {
        let runtime = self.remove_runtime()?;
        let mut gone = self.clear_old()?;
        for plugin in PLUGINS {
            let fail = |err: io::Error| format!("Couldn't remove {}: {err}", plugin.name);
            if matches!(self.state(plugin).map_err(fail)?, Held::Current | Held::Outdated) {
                fs::remove_file(self.path(&format!("{}.wasm", plugin.name))).map_err(fail)?;
                gone += 1;
            }
        }
        if self.shortcuts && runtime {
            let _ = self.make_shortcuts("Sunbird");
        }
        Ok(match (runtime, gone) {
            (false, 0) => "There was nothing to remove".to_owned(),
            (true, 0) => "Removed Legalcord. Sunbird and its own plugins stay".to_owned(),
            (true, gone) => format!("Removed Legalcord and {}. Sunbird and its own plugins stay", many(gone)),
            (false, gone) => format!("Removed {}. Sunbird and its own plugins stay", many(gone)),
        })
    }

    /// How long until Discord has run for a minute. Sunbird clears its mark then, and closing before
    /// that twice makes it start without plugins. An older mark is left from a session that crashed.
    pub fn settling(&self) -> Option<Duration> {
        let mark = self.sunbird().join("unclean-starts");
        fs::read_to_string(&mark).ok().filter(|count| count.trim() != "0")?;
        let age = fs::metadata(&mark).ok()?.modified().ok()?.elapsed().unwrap_or_default();
        Duration::from_secs(62).checked_sub(age)
    }

    /// Starts Discord with Sunbird, closing it first when it is open.
    pub fn launch(&self) -> Result<String, String> {
        self.check()?;
        if self.running() {
            if self.settling().is_some() {
                return Err("Discord started less than a minute ago. Wait a moment, then try again".to_owned());
            }
            close(&self.exe()).map_err(|err| format!("Couldn't close Discord: {err}"))?;
            let mut waited = 0;
            while self.running() {
                if waited == 50 {
                    return Err("Discord didn't close. Quit it from its icon by the clock, then try again".to_owned());
                }
                waited += 1;
                thread::sleep(Duration::from_millis(100));
            }
            thread::sleep(Duration::from_secs(2));
        }
        let mut sunbird = Command::new(&self.launcher);
        if self.named {
            sunbird.arg("--discord").arg(&self.discord);
        }
        if self.runtime().is_file() {
            sunbird.arg(self.runtime());
        }
        sunbird.spawn().map_err(|err| format!("Couldn't start Sunbird: {err}"))?;
        Ok("Starting Discord. Your plugins are in Settings, under Legalcord Settings".to_owned())
    }

    pub fn status(&self) -> String {
        let found = |yes: bool| if yes { "found" } else { "not found" };
        let count = self.count();
        format!(
            "Discord Phoenix: {}{}\nSunbird:         {}\nLegalcord:       {}\nPlugins:         {} of {} installed, {} of them another version",
            found(self.found()),
            if self.running() { ", open" } else { "" },
            found(self.has_sunbird()),
            if count.runtime { "installed" } else if self.runtime().exists() { "another version" } else { "not installed" },
            count.current + count.outdated,
            PLUGINS.len(),
            count.outdated
        )
    }
}

fn many(count: usize) -> String {
    format!("{count} plugin{}", if count == 1 { "" } else { "s" })
}

/// FNV-1a over words of eight bytes, the same as `build.rs`'s. It tells versions apart, no more.
fn hash(bytes: &[u8]) -> u64 {
    bytes.chunks(8).fold(0xcbf2_9ce4_8422_2325, |hash, part| {
        let mut word = [0; 8];
        word[..part.len()].copy_from_slice(part);
        (hash ^ u64::from_le_bytes(word)).wrapping_mul(0x0100_0000_01b3).rotate_left(23)
    })
}

fn holds(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|window| window == part)
}

fn launcher(local: &Path) -> PathBuf {
    local.join("Sunbird").join("sunbird.exe")
}

/// Ends the programs that run from `exe`, and no others of that name.
#[cfg(windows)]
fn close(exe: &Path) -> io::Result<()> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess},
        },
    };
    let exe = fs::canonicalize(exe)?;
    // SAFETY: the handles are checked and closed, and every buffer's true size is passed along.
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if all == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(all, &raw mut entry);
        let mut done = Ok(());
        while more != 0 {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
            if !process.is_null() {
                let mut path = [0u16; 1024];
                let mut len = path.len() as u32;
                let known = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &raw mut len) != 0;
                CloseHandle(process);
                if known && fs::canonicalize(OsString::from_wide(&path[..len as usize])).is_ok_and(|path| path == exe) {
                    let process = OpenProcess(PROCESS_TERMINATE, 0, entry.th32ProcessID);
                    if process.is_null() || TerminateProcess(process, 0) == 0 {
                        done = Err(io::Error::last_os_error());
                    }
                    if !process.is_null() {
                        CloseHandle(process);
                    }
                }
            }
            more = Process32NextW(all, &raw mut entry);
        }
        CloseHandle(all);
        done
    }
}

#[cfg(not(windows))]
fn close(_exe: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pretend install under the temp folder, removed when dropped.
    struct Sandbox(PathBuf);

    impl Sandbox {
        fn new(name: &str) -> (Self, Places) {
            let root = env::temp_dir().join(format!("legalcord-{name}-{}", std::process::id()));
            for folder in ["DiscordPhoenix/sunbird", "DiscordPhoenix/app", "Sunbird"] {
                fs::create_dir_all(root.join(folder)).unwrap();
            }
            fs::write(launcher(&root), "").unwrap();
            fs::write(root.join("DiscordPhoenix/app/Discord.exe"), "").unwrap();
            let places = Places { named: true, discord: root.join("DiscordPhoenix"), launcher: launcher(&root), home: root.join("Legalcord"), shortcuts: false };
            (Self(root), places)
        }
    }

    impl Drop for Sandbox {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const ALL: usize = PLUGINS.len();

    #[test]
    fn installs_updates_repairs_and_removes() {
        let (_sandbox, places) = Sandbox::new("cycle");
        assert_eq!(places.install(false).unwrap(), format!("Installed Legalcord and {ALL} plugins"));
        assert_eq!(places.count(), Count { current: ALL, outdated: 0, runtime: true });
        assert!(places.count().whole() && places.home.join("source.tar.gz").is_file());
        assert_eq!(places.install(false).unwrap(), format!("Legalcord and all {ALL} plugins are already up to date"));
        fs::write(places.runtime(), "older").unwrap();
        assert!(!places.count().whole());
        assert_eq!(places.install(false).unwrap(), format!("Updated Legalcord. All {ALL} plugins are up to date"));
        assert!(places.count().whole());
        let ours = PLUGINS.iter().find(|plugin| !plugin.sunbird).unwrap();
        fs::write(places.path(&format!("{}.wasm", ours.name)), [b"old ", MARK].concat()).unwrap();
        assert_eq!(places.count(), Count { current: ALL - 1, outdated: 1, runtime: true });
        assert_eq!(places.install(false).unwrap(), "Updated 1 plugin");
        assert_eq!(places.install(true).unwrap(), format!("Repaired {ALL} plugins"));
        assert_eq!(places.uninstall().unwrap(), format!("Removed Legalcord and {ALL} plugins. Sunbird and its own plugins stay"));
        assert_eq!(fs::read_dir(places.path("")).unwrap().count(), 0);
        assert!(!places.home.exists());
        assert_eq!(places.uninstall().unwrap(), "There was nothing to remove");
        assert!(!places.running());
    }

    #[test]
    fn takes_only_its_own_old_packs() {
        let (_sandbox, places) = Sandbox::new("old");
        fs::create_dir_all(places.path("")).unwrap();
        fs::write(places.path(OLD[0]), MARK).unwrap();
        fs::write(places.path(OLD[1]), "someone else's").unwrap();
        assert!(places.install(false).unwrap().ends_with("The old all-in-one pack is gone"));
        assert!(!places.path(OLD[0]).exists());
        assert!(places.path(OLD[1]).exists());
    }

    #[test]
    fn leaves_other_plugins_alone() {
        let (_sandbox, places) = Sandbox::new("foreign");
        fs::create_dir_all(places.path("")).unwrap();
        let ours = PLUGINS.iter().find(|plugin| !plugin.sunbird).unwrap();
        let newer = PLUGINS.iter().find(|plugin| plugin.sunbird).map(|plugin| places.path(&format!("{}.wasm", plugin.name))).unwrap();
        fs::write(&newer, "a newer one").unwrap();
        let (taken, other) = (places.path(&format!("{}.wasm", ours.name)), places.path("translate.wasm"));
        fs::write(&taken, "someone else's").unwrap();
        fs::write(&other, "Sunbird's").unwrap();
        for said in [places.install(false).unwrap(), places.install(true).unwrap()] {
            assert!(said.contains(&format!("Left {} alone,", ours.name)), "{said}");
        }
        places.uninstall().unwrap();
        assert_eq!(fs::read(taken).unwrap(), b"someone else's");
        assert_eq!(fs::read(other).unwrap(), b"Sunbird's");
        assert_eq!(fs::read(newer).unwrap(), b"a newer one");
    }

    #[test]
    fn asks_for_discord_and_sunbird_first() {
        let (_sandbox, places) = Sandbox::new("bare");
        fs::remove_file(&places.launcher).unwrap();
        assert!(places.install(false).unwrap_err().contains("Sunbird isn't set up"));
        assert!(places.launch().is_err());
        fs::remove_file(places.exe()).unwrap();
        assert!(places.install(false).unwrap_err().contains("Discord Phoenix isn't in"));
        assert_eq!(places.count(), Count::default());
    }

    /// As when Discord runs with it: a loaded file can be renamed, not deleted.
    #[cfg(windows)]
    #[test]
    fn replaces_a_runtime_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARE_READ_AND_DELETE: u32 = 5;
        let (_sandbox, places) = Sandbox::new("in-use");
        fs::create_dir_all(&places.home).unwrap();
        fs::write(places.runtime(), "older").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(SHARE_READ_AND_DELETE).open(places.runtime()).unwrap();
        places.put_runtime().unwrap();
        assert!(places.runtime_in_place());
        drop(held);
        places.put_runtime().unwrap();
        let left: Vec<_> = fs::read_dir(&places.home).unwrap().map(|file| file.unwrap().file_name()).collect();
        assert_eq!(left.len(), 2, "{left:?}");
    }

    #[test]
    fn carries_marked_plugins() {
        assert!(ALL > 0);
        assert!(PLUGINS.iter().all(|plugin| holds(plugin.bytes, MARK) != plugin.sunbird && plugin.bytes.starts_with(b"\0asm") && holds(plugin.bytes, b"\"enabled\":false")));
        assert!(!PLUGINS.iter().any(|plugin| plugin.name == "RelationshipNotifier"));
    }

    /// Runs `script` with the test's folder, launcher and registry key in its environment.
    #[cfg(windows)]
    fn shell(places: &Places, folder: &Path, run: &str, script: &str) -> String {
        let done = Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", script]).env("T_FOLDER", folder).env("T_EXE", &places.launcher).env("T_RUN", run).output().unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        String::from_utf8_lossy(&done.stdout).replace("\r\n", "\n").trim().to_owned()
    }

    #[cfg(windows)]
    #[test]
    fn routes_sunbirds_own_start_and_puts_it_back() {
        let (sandbox, places) = Sandbox::new("route");
        let folder = sandbox.0.join("links");
        fs::create_dir_all(&folder).unwrap();
        let run = format!(r"HKCU:\Software\LegalcordTest-{}", std::process::id());
        let look = "$s = New-Object -ComObject WScript.Shell; foreach ($n in 'plain','bare','other') { $n + '=' + $s.CreateShortcut(\"$env:T_FOLDER\\$n.lnk\").Arguments }; 'run=' + (Get-ItemProperty $env:T_RUN).Sunbird";
        shell(&places, &folder, &run, "$s = New-Object -ComObject WScript.Shell; foreach ($n in @('plain',$env:T_EXE,''),@('bare',$env:T_EXE,'--no-runtime'),@('other',\"$env:SystemRoot\\notepad.exe\",'')) { $l = $s.CreateShortcut(\"$env:T_FOLDER\\$($n[0]).lnk\"); $l.TargetPath = $n[1]; $l.Arguments = $n[2]; $l.Save() }; $null = New-Item $env:T_RUN -Force; Set-ItemProperty $env:T_RUN Sunbird ('\"' + $env:T_EXE + '\" -- --start-minimized')");
        let (exe, ours) = (places.launcher.display().to_string(), format!("\"{}\"", places.runtime().display()));
        let to = |args: &str| places.route(args, &folder.display().to_string(), &run).unwrap();
        let before = shell(&places, &folder, &run, look);
        assert_eq!(before, format!("plain=\nbare=--no-runtime\nother=\nrun=\"{exe}\" -- --start-minimized"));
        let routed = format!("plain={ours}\nbare=--no-runtime\nother=\nrun=\"{exe}\" {ours} -- --start-minimized");
        for _ in 0..2 {
            to(&ours);
            assert_eq!(shell(&places, &folder, &run, look), routed);
        }
        to("");
        assert_eq!(shell(&places, &folder, &run, look), before);
        // Turned off, it stays off.
        shell(&places, &folder, &run, "Remove-ItemProperty $env:T_RUN Sunbird");
        to(&ours);
        assert!(shell(&places, &folder, &run, look).ends_with("run="));
        shell(&places, &folder, &run, "Remove-Item $env:T_RUN");
    }

    #[cfg(windows)]
    #[test]
    fn closes_only_the_program_from_that_folder() {
        let (sandbox, places) = Sandbox::new("close");
        let source = Path::new(&env::var_os("SystemRoot").unwrap()).join("System32/ping.exe");
        let other = sandbox.0.join("Discord.exe");
        fs::copy(&source, places.exe()).unwrap();
        fs::copy(&source, &other).unwrap();
        let start = |exe: &Path| Command::new(exe).args(["-n", "30", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let (mut ours, mut theirs) = (start(&places.exe()), start(&other));
        assert!(places.running());
        fs::write(places.sunbird().join("unclean-starts"), "1").unwrap();
        assert!(places.launch().unwrap_err().contains("less than a minute"));
        // A mark that a crash left behind long ago holds nothing up.
        let hour_ago = std::time::SystemTime::now() - Duration::from_secs(3600);
        fs::File::options().write(true).open(places.sunbird().join("unclean-starts")).unwrap().set_modified(hour_ago).unwrap();
        assert!(places.settling().is_none());
        close(&places.exe()).unwrap();
        ours.wait().unwrap();
        assert!(theirs.try_wait().unwrap().is_none());
        theirs.kill().unwrap();
        theirs.wait().unwrap();
        assert!(!places.running());
    }
}
