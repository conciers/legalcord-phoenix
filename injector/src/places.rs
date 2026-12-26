//! Puts Legalcord into Discord Phoenix, takes it out and starts Discord.
//!
//! Discord loads nothing by itself, so `legalcord.exe`, a changed copy of Sunbird's launcher, starts
//! it with Legalcord's runtime. It also points Discord's own shortcuts, taskbar pin, startup entry
//! and links at itself, so Legalcord is there however Discord is started. Discord's own files are
//! never changed, and Sunbird isn't needed.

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

#[derive(Clone)]
pub struct Places {
    /// The folder with Discord's program in it.
    pub discord: PathBuf,
    local: PathBuf,
    /// Where Legalcord's launcher and runtime go.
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
    /// `discord` is the folder the user named, if any. Discord is looked for otherwise.
    pub fn new(discord: Option<PathBuf>) -> Result<Self, String> {
        let local = env::var_os("LOCALAPPDATA").map(PathBuf::from).ok_or("This runs on Windows only")?;
        Ok(Self::at(local, discord))
    }

    fn at(local: PathBuf, discord: Option<PathBuf>) -> Self {
        let home = local.join("Legalcord");
        let discord = match discord {
            Some(folder) => app_in(&folder).unwrap_or(folder),
            None => find(&local, &home).unwrap_or_else(|| local.join("DiscordPhoenix").join("app")),
        };
        Self { discord, local, home, shortcuts: true }
    }

    /// The same, for a folder the user named.
    pub fn with(&self, discord: PathBuf) -> Self {
        Self { discord: app_in(&discord).unwrap_or(discord), ..self.clone() }
    }

    /// Looks for Discord again, as after it was installed.
    pub fn again(&self) -> Self {
        Self { discord: find(&self.local, &self.home).unwrap_or_else(|| self.discord.clone()), ..self.clone() }
    }

    pub fn exe(&self) -> PathBuf {
        client(&self.discord).unwrap_or_else(|| self.discord.join("Discord.exe"))
    }

    pub fn found(&self) -> bool {
        client(&self.discord).is_some()
    }

    /// Where this Discord keeps its data, and the runtime its plugins and settings. The folder has
    /// Sunbird's name, since the runtime is Sunbird's and its settings carry over.
    fn sunbird(&self) -> PathBuf {
        let channel = self.discord.parent().filter(|root| root.join("Update.exe").is_file() && version(&self.discord).is_some());
        let data = channel.and_then(|root| {
            let mut moved = root.file_name()?.to_os_string();
            moved.push("-PhoenixData");
            let moved = root.with_file_name(moved);
            Some(if moved.is_dir() { moved } else { root.join("phoenix") })
        });
        data.unwrap_or_else(|| self.local.join("DiscordPhoenix")).join("sunbird")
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
        if let Err(why) = self.run_launcher("--take") {
            said.push_str(&format!(". Discord's shortcuts couldn't be set ({why}), so start Discord from here"));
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

    fn launcher(&self) -> PathBuf {
        self.home.join("legalcord.exe")
    }

    fn runtime_in_place(&self) -> bool {
        let right_size = fs::metadata(self.runtime()).is_ok_and(|file| file.len() == RUNTIME_SIZE as u64);
        right_size && fs::read(self.runtime()).is_ok_and(|bytes| hash(&bytes) == RUNTIME_HASH) && fs::read(self.launcher()).is_ok_and(|bytes| bytes == LAUNCHER)
    }

    fn put_runtime(&self) -> Result<(), String> {
        let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(RUNTIME, RUNTIME_SIZE).ok().filter(|bytes| hash(bytes) == RUNTIME_HASH).ok_or("This installer is damaged. Download it again")?;
        fs::create_dir_all(&self.home).map_err(|err| format!("Couldn't make Legalcord's folder: {err}"))?;
        self.sweep();
        self.put(&self.runtime(), &bytes)?;
        self.put(&self.launcher(), LAUNCHER)?;
        self.sweep();
        // Sunbird's license asks that whoever gets a changed build gets its source too.
        fs::write(self.home.join("source.tar.gz"), SOURCE).map_err(|err| format!("Couldn't write Legalcord's source: {err}"))
    }

    /// Writes a file that may be in use. Windows lets such a file be renamed, not replaced.
    fn put(&self, target: &Path, bytes: &[u8]) -> Result<(), String> {
        let fail = |err: io::Error| format!("Couldn't write {}: {err}", target.display());
        let fresh = target.with_extension("new");
        fs::write(&fresh, bytes).map_err(fail)?;
        if target.exists() {
            let aside = (0..100).map(|at| target.with_extension(format!("old{at}"))).find(|path| !path.exists()).unwrap_or_else(|| target.with_extension("old"));
            fs::rename(target, &aside).map_err(fail)?;
        }
        fs::rename(&fresh, target).map_err(fail)
    }

    /// Removes files that were moved aside, except one that is still in use.
    fn sweep(&self) {
        for file in fs::read_dir(&self.home).into_iter().flatten().flatten() {
            if Path::new(&file.file_name()).extension().is_some_and(|ext| ext.to_string_lossy().starts_with("old")) {
                let _ = fs::remove_file(file.path());
            }
        }
    }

    /// Whether there was a runtime to remove.
    fn remove_runtime(&self) -> Result<bool, String> {
        if !self.runtime().exists() {
            return Ok(false);
        }
        // Only a running Discord holds it, and nothing should be half removed.
        fs::remove_file(self.runtime()).map_err(|err| if self.running() { "Close Discord first, it runs with Legalcord".to_owned() } else { format!("Couldn't remove Legalcord's phoenix.dll: {err}") })?;
        if self.launcher().is_file() {
            self.run_launcher("--give-back").map_err(|why| format!("Couldn't give Discord its shortcuts back: {why}"))?;
        }
        self.sweep();
        for file in ["legalcord.exe", "source.tar.gz", "discord.txt"] {
            let _ = fs::remove_file(self.home.join(file));
        }
        // A Discord update that was waiting for a restart.
        let _ = fs::remove_dir_all(self.home.join("discord"));
        // Only goes when nothing else is in it.
        let _ = fs::remove_dir(&self.home);
        Ok(true)
    }

    /// Has the launcher take over what starts Discord, or give it back, and waits for it.
    fn run_launcher(&self, what: &str) -> Result<(), String> {
        if !self.shortcuts {
            return Ok(());
        }
        let done = Command::new(self.launcher()).arg("--discord").arg(&self.discord).arg(what).status().map_err(|err| err.to_string())?;
        if done.success() { Ok(()) } else { Err("legalcord.exe failed".to_owned()) }
    }

    /// Lets the launcher download Discord Phoenix from Discord's servers and put it in its usual
    /// folder. It asks which version in a window of its own.
    pub fn get_discord(&self) -> Result<String, String> {
        fs::create_dir_all(&self.home).map_err(|err| format!("Couldn't make Legalcord's folder: {err}"))?;
        self.put(&self.launcher(), LAUNCHER)?;
        self.sweep();
        let done = Command::new(self.launcher()).arg("--install-discord").status().map_err(|err| format!("Couldn't start legalcord.exe: {err}"))?;
        if done.success() && self.again().found() { Ok("Discord Phoenix is installed. Press Install to add Legalcord to it".to_owned()) } else { Err("Discord Phoenix wasn't installed".to_owned()) }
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
        Ok(match (runtime, gone) {
            (false, 0) => "There was nothing to remove".to_owned(),
            (true, 0) => "Removed Legalcord. Discord itself was not changed".to_owned(),
            (true, gone) => format!("Removed Legalcord and {}. Your other plugins stay", many(gone)),
            (false, gone) => format!("Removed {}. Your other plugins stay", many(gone)),
        })
    }

    /// How long until Discord has run for a minute. The runtime clears its mark then, and closing before
    /// that twice makes it start without plugins. An older mark is left from a session that crashed.
    pub fn settling(&self) -> Option<Duration> {
        let mark = self.sunbird().join("unclean-starts");
        fs::read_to_string(&mark).ok().filter(|count| count.trim() != "0")?;
        let age = fs::metadata(&mark).ok()?.modified().ok()?.elapsed().unwrap_or_default();
        Duration::from_secs(62).checked_sub(age)
    }

    /// Starts Discord with Legalcord, closing it first when it is open.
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
        if !self.runtime_in_place() && !self.launcher().is_file() {
            return Err("Legalcord isn't installed yet. Press Install first".to_owned());
        }
        Command::new(self.launcher()).arg("--discord").arg(&self.discord).spawn().map_err(|err| format!("Couldn't start Discord: {err}"))?;
        Ok("Starting Discord. Your plugins are in Settings, under Legalcord Settings".to_owned())
    }

    pub fn status(&self) -> String {
        let count = self.count();
        format!(
            "Discord Phoenix: {}{}\nLegalcord:       {}\nPlugins:         {} of {} installed, {} of them another version",
            if self.found() { self.discord.display().to_string() } else { "not found".to_owned() },
            if self.running() { ", open" } else { "" },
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

/// Phoenix's program in `app`. The old Discord has the same name, but not the media program beside it.
fn client(app: &Path) -> Option<PathBuf> {
    let phoenix = app.join("discord_media.exe").is_file() || app.join("discord-packaging.json").is_file();
    if !phoenix || app.join("Update.exe").exists() {
        return None;
    }
    ["Discord.exe", "DiscordDevelopment.exe"].iter().map(|name| app.join(name)).find(|exe| exe.is_file())
}

/// The version in the name of a folder that Discord's updater makes, `phoenix-2.0.101223`.
fn version(app: &Path) -> Option<Vec<u32>> {
    app.file_name()?.to_str()?.strip_prefix("phoenix-")?.split('.').map(|part| part.parse().ok()).collect()
}

/// The folder with Phoenix's program: `folder`, `app` in it, or its newest version's.
fn app_in(folder: &Path) -> Option<PathBuf> {
    let known = [folder.join("app"), folder.to_owned()].into_iter().find(|app| client(app).is_some());
    known.or_else(|| fs::read_dir(folder).ok()?.flatten().map(|file| file.path()).filter(|app| version(app).is_some() && client(app).is_some()).max_by_key(|app| version(app)))
}

/// The Discord Legalcord is in already, the usual one, or any other in the places programs go.
fn find(local: &Path, home: &Path) -> Option<PathBuf> {
    let saved = fs::read_to_string(home.join("discord.txt")).ok().and_then(|path| app_in(Path::new(path.trim())).filter(|_| !path.trim().is_empty()));
    let inside = |folder: PathBuf| {
        let mut folders: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path()).collect();
        folders.sort();
        folders
    };
    saved.or_else(|| app_in(&local.join("DiscordPhoenix"))).or_else(|| inside(local.to_owned()).into_iter().chain(inside(local.join("Programs"))).filter(|folder| folder.file_name().is_some_and(|name| name.to_string_lossy().to_lowercase().contains("discord"))).find_map(|folder| app_in(&folder)))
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
            phoenix(&root.join("DiscordPhoenix/app"));
            let places = Places { shortcuts: false, ..Places::at(root.clone(), None) };
            (Self(root), places)
        }
    }

    /// A Discord Phoenix in `app`, as far as the installer looks.
    fn phoenix(app: &Path) {
        fs::create_dir_all(app).unwrap();
        fs::write(app.join("Discord.exe"), "").unwrap();
        fs::write(app.join("discord_media.exe"), "").unwrap();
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
        assert_eq!(places.uninstall().unwrap(), format!("Removed Legalcord and {ALL} plugins. Your other plugins stay"));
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
    fn finds_discord_and_needs_no_sunbird() {
        let (sandbox, places) = Sandbox::new("find");
        let root = &sandbox.0;
        assert_eq!(places.discord, root.join("DiscordPhoenix/app"));
        assert!(places.install(false).is_ok() && !root.join("Sunbird").exists());
        assert!(places.launcher().is_file() && places.path("").starts_with(root.join("DiscordPhoenix")));
        fs::remove_file(places.exe()).unwrap();
        assert!(places.install(false).unwrap_err().contains("Discord Phoenix isn't in"));
        // The old Discord isn't one, and a channel's newest version is.
        fs::create_dir_all(root.join("Discord/app-1.0.9")).unwrap();
        fs::write(root.join("Discord/app-1.0.9/Discord.exe"), "").unwrap();
        fs::write(root.join("Discord/Update.exe"), "").unwrap();
        assert!(!places.again().found());
        for version in ["2.0.9", "2.0.101", "2.0.20"] {
            phoenix(&root.join("DiscordCanary").join(format!("phoenix-{version}")));
        }
        fs::write(root.join("DiscordCanary/Update.exe"), "").unwrap();
        let canary = places.again();
        assert_eq!(canary.discord, root.join("DiscordCanary/phoenix-2.0.101"));
        assert!(canary.path("").starts_with(root.join("DiscordCanary/phoenix/sunbird")));
        // A folder the user picks, from above it or from inside.
        phoenix(&root.join("Games/My Discord/app"));
        for folder in ["Games/My Discord", "Games/My Discord/app"] {
            assert_eq!(places.with(root.join(folder)).discord, root.join("Games/My Discord/app"));
        }
        fs::write(places.home.join("discord.txt"), root.join("Games/My Discord/app").display().to_string()).unwrap();
        assert_eq!(places.again().discord, root.join("Games/My Discord/app"));
    }

    #[test]
    fn starts_nothing_before_it_is_installed() {
        let (_sandbox, places) = Sandbox::new("bare");
        assert!(places.launch().unwrap_err().contains("Press Install first"));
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
        assert_eq!(left.len(), 3, "{left:?}");
    }

    #[test]
    fn carries_marked_plugins() {
        assert!(ALL > 0);
        assert!(PLUGINS.iter().all(|plugin| holds(plugin.bytes, MARK) != plugin.sunbird && plugin.bytes.starts_with(b"\0asm") && holds(plugin.bytes, b"\"enabled\":false")));
        assert!(!PLUGINS.iter().any(|plugin| plugin.name == "RelationshipNotifier"));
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
        fs::create_dir_all(places.sunbird()).unwrap();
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
