//! What Legalcord adds to Sunbird's switches: small things only a native
//! program can do, which its ports of Illegalcord's plugins take by name
//! through `tweaks.take`, like `legalcord:stream-proof`. Sunbird itself says
//! `not-found-in-this-build` to them.
//!
//! Nearly everything here touches this process's own windows, sound and media
//! keys, and Discord's own local connection for activities. The rest starts mpv
//! or a browser on a short list of pages, or tells XSOverlay something.
//! The keyboard hook only learns that a key went down in Discord, never which.

use std::sync::{
   Mutex,
   MutexGuard,
   PoisonError,
   atomic::{
      AtomicU64,
      Ordering,
   },
};

use phoenix_runtime::{
   Holding,
   UiRefusal,
};

mod activity;
mod apps;
mod lock;
mod overlay;
mod sound;
mod wave;
pub mod windows;

/// What a plugin keeps on until it lets go.
#[derive(Clone, PartialEq, Debug)]
enum Hold {
   /// Screenshots, recordings and shared screens don't show Discord.
   StreamProof,
   /// The window's title.
   Title(String),
   /// Gives memory back after this many seconds in the background.
   Trim(u64),
   /// A click for each key, this loud in percent.
   Keys(u8),
   Snow(u32),
   Buddy(overlay::Animal),
   Activity(activity::Shown),
   /// Confetti for each key, more of it up to 3.
   Party(u8),
   /// A sound every so many clicks.
   Clicks(u32),
   /// The ringtone Discord plays once in a thousand calls.
   Ringtone,
   Microphone(wave::Way),
   Lock(lock::Lock),
   /// The windows' icon, from this file.
   Icon(String),
}

/// What a plugin asks for once.
#[derive(Clone, PartialEq, Debug)]
enum Once {
   Media(windows::Media),
   Play(sound::Sound, u8),
   Open(String),
   /// A video of Discord's in mpv.
   Mpv(String, bool),
   /// A sound file of this computer.
   File(String, wave::Way),
   /// Ends those sounds.
   Quiet,
   LockNow,
   /// A search page in a browser's private window.
   Private(apps::Private),
   /// A notification in XSOverlay.
   Overlay(String),
   /// Which graphics card Windows starts Discord on.
   Card(apps::Card),
   /// Deletes Discord's old log files.
   CleanLogs,
}

#[derive(Debug, PartialEq)]
enum Ask {
   Hold(Hold),
   Once(Once),
}

static HOLDS: Mutex<Vec<(u64, Hold)>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(1);

fn holds() -> MutexGuard<'static, Vec<(u64, Hold)>> {
   HOLDS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Parses what follows `legalcord:`.
fn parse(name: &str) -> Option<Ask> {
   let (what, rest) = name.split_once(':').unwrap_or((name, ""));
   Some(match what {
      "stream-proof" => Ask::Hold(Hold::StreamProof),
      "title" => {
         let title: String = rest.chars().filter(|c| !c.is_control()).take(120).collect();
         Ask::Hold(Hold::Title((!title.trim().is_empty()).then_some(title)?))
      },
      "trim-memory" => Ask::Hold(Hold::Trim(rest.parse::<u64>().ok()?.clamp(5, 3600))),
      "key-sounds" => Ask::Hold(Hold::Keys(percent(rest)?)),
      "snow" => Ask::Hold(Hold::Snow(rest.parse::<u32>().ok()?.clamp(5, 200))),
      "buddy" => Ask::Hold(Hold::Buddy(overlay::Animal::named(rest)?)),
      "media" => Ask::Once(Once::Media(windows::Media::named(rest)?)),
      "play" => {
         let (volume, sound) = rest.split_once(':')?;
         Ask::Once(Once::Play(sound::Sound::named(sound)?, percent(volume)?))
      },
      "open" => Ask::Once(Once::Open(opens(rest).then(|| rest.to_owned())?)),
      "activity" => Ask::Hold(Hold::Activity(activity::Shown::parse(rest)?)),
      "mpv" => Ask::Once(Once::Mpv(apps::media(rest)?, false)),
      "pip" => Ask::Once(Once::Mpv(apps::media(rest)?, true)),
      "party" => Ask::Hold(Hold::Party(rest.parse::<u8>().ok()?.clamp(1, 3))),
      "clicks" => Ask::Hold(Hold::Clicks(rest.parse::<u32>().ok()?.clamp(1, 10_000))),
      "ringtone" => Ask::Hold(Hold::Ringtone),
      "microphone" => Ask::Hold(Hold::Microphone(way(rest)?.0)),
      "sound-file" => {
         let (way, path) = way(rest)?;
         Ask::Once(Once::File(own(path, ".wav")?, way))
      },
      "quiet" => Ask::Once(Once::Quiet),
      "lock" => Ask::Hold(Hold::Lock(lock::Lock::parse(rest)?)),
      "lock-now" => Ask::Once(Once::LockNow),
      "private" => Ask::Once(Once::Private(apps::Private::named(rest)?)),
      "icon" => Ask::Hold(Hold::Icon(icon(rest)?)),
      "gpu" => Ask::Once(Once::Card(apps::Card::named(rest)?)),
      "clean-logs" => Ask::Once(Once::CleanLogs),
      "xsoverlay" => Ask::Once(Once::Overlay(apps::notice(rest)?)),
      _ => return None,
   })
}

/// `path` if it is an icon on one of this computer's drives. A path to another computer would hand
/// it the Windows account's password hash.
fn icon(path: &str) -> Option<String> {
   own(path, ".ico")
}

fn own(path: &str, end: &str) -> Option<String> {
   let bytes = path.as_bytes();
   let own = bytes.len() <= 260 && bytes.first()?.is_ascii_alphabetic() && bytes.get(1..3)? == b":\\";
   (own && path.to_ascii_lowercase().ends_with(end) && !path.chars().any(char::is_control)).then(|| path.to_owned())
}

/// Reads `volume:device|rest`.
fn way(text: &str) -> Option<(wave::Way, &str)> {
   let (volume, rest) = text.split_once(':')?;
   let (device, rest) = rest.split_once('|').unwrap_or((rest, ""));
   Some((wave::Way { volume: percent(volume)?, device: device.trim().chars().take(100).collect() }, rest))
}

fn percent(text: &str) -> Option<u8> {
   text.parse::<u8>().ok().map(|percent| percent.min(100))
}

/// Whether `link` is one of the few app links a plugin may open: a page in
/// Steam, Spotify, Tidal or Epic, or Steam's own status. Nothing that starts,
/// installs or buys something.
fn opens(link: &str) -> bool {
   let plain = link.len() <= 400
      && link
         .bytes()
         .all(|byte| byte.is_ascii_alphanumeric() || b":/._-?=&%~".contains(&byte));
   plain
      && [
         "steam://openurl/https://store.steampowered.com/",
         "steam://openurl/https://steamcommunity.com/",
         "steam://friends/status/",
         "spotify:track:",
         "spotify:album:",
         "spotify:artist:",
         "spotify:playlist:",
         "spotify:episode:",
         "spotify:show:",
         "tidal://track/",
         "tidal://album/",
         "tidal://playlist/",
         "com.epicgames.launcher://store/",
      ]
      .iter()
      .any(|start| link.starts_with(start))
}

pub fn take(name: &str) -> Result<Holding, UiRefusal> {
   let ask = parse(name).ok_or(UiRefusal::NotFoundInThisBuild)?;
   let id = NEXT.fetch_add(1, Ordering::Relaxed);
   match ask {
      Ask::Hold(hold) => {
         holds().push((id, hold));
         changed();
      },
      Ask::Once(Once::Media(key)) => windows::press(key),
      Ask::Once(Once::Play(sound, volume)) => sound::play(sound, volume),
      Ask::Once(Once::Open(link)) => windows::open(&link),
      Ask::Once(Once::Mpv(link, small)) if !apps::mpv(&link, small) => return Err(UiRefusal::Failed),
      Ask::Once(Once::Mpv(..)) => {},
      Ask::Once(Once::File(path, way)) if !wave::play(&path, &way) => return Err(UiRefusal::Failed),
      Ask::Once(Once::File(..)) => {},
      Ask::Once(Once::Quiet) => wave::quiet(),
      Ask::Once(Once::LockNow) => lock::now(),
      Ask::Once(Once::Private(window)) if !windows::start(window.program, &format!("{} {}", window.switch, window.page)) => {
         return Err(UiRefusal::Failed);
      },
      Ask::Once(Once::Private(_)) => {},
      Ask::Once(Once::Overlay(notice)) => apps::overlay(&notice),
      Ask::Once(Once::Card(card)) if !apps::choose(card) => return Err(UiRefusal::Failed),
      Ask::Once(Once::Card(_)) => {},
      Ask::Once(Once::CleanLogs) if !apps::clean_logs() => return Err(UiRefusal::Failed),
      Ask::Once(Once::CleanLogs) => {},
   }
   Ok(Holding::Legal(id))
}

pub fn release(id: u64) {
   let mut all = holds();
   let before = all.len();
   all.retain(|(held, _)| *held != id);
   let changes = all.len() != before;
   drop(all);
   if changes {
      changed();
   }
}

/// The newest hold `pick` takes, as the last plugin to ask wins.
fn newest<T>(pick: impl Fn(&Hold) -> Option<T>) -> Option<T> {
   holds().iter().rev().find_map(|(_, hold)| pick(hold))
}

fn changed() {
   windows::wake();
   overlay::wake();
   activity::wake();
   wave::wake();
   lock::wake();
   crate::custom_sounds::rare_ringtone(newest(|hold| matches!(hold, Hold::Ringtone).then_some(())).is_some());
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn names() {
      assert_eq!(parse("stream-proof"), Some(Ask::Hold(Hold::StreamProof)));
      assert_eq!(parse("title:My: Chat\n"), Some(Ask::Hold(Hold::Title("My: Chat".into()))));
      assert_eq!(parse("title: "), None);
      assert_eq!(parse("trim-memory:1"), Some(Ask::Hold(Hold::Trim(5))));
      assert_eq!(parse("key-sounds:250"), Some(Ask::Hold(Hold::Keys(100))));
      assert_eq!(
         parse("play:40:speak:hi there"),
         Some(Ask::Once(Once::Play(sound::Sound::Speak("hi there".into()), 40)))
      );
      assert_eq!(parse("media:eject"), None);
      assert_eq!(parse("shell:calc"), None);
      assert!(parse("icon:C:\\a\\my.ICO").is_some());
      assert_eq!(parse("icon:\\\\evil.example\\a.ico"), None);
      assert_eq!(parse("icon:C:\\a.exe"), None);
      assert_eq!(parse("gpu:high"), Some(Ask::Once(Once::Card(apps::Card::Fast))));
      assert_eq!(parse("gpu:2"), None);
      assert_eq!(parse("mpv:C:/a.exe"), None);
      assert_eq!(parse("pip:file:///C:/a.mp4"), None);
      assert_eq!(parse("party:9"), Some(Ask::Hold(Hold::Party(3))));
      assert_eq!(parse("clicks:0"), Some(Ask::Hold(Hold::Clicks(1))));
      assert_eq!(
         parse("microphone:80:CABLE Input"),
         Some(Ask::Hold(Hold::Microphone(wave::Way { volume: 80, device: "CABLE Input".into() })))
      );
      assert!(matches!(parse("sound-file:50:|C:\\a.wav"), Some(Ask::Once(Once::File(..)))));
      assert_eq!(parse("sound-file:50:|\\\\evil.example\\a.wav"), None);
      assert_eq!(parse("sound-file:50:|C:\\a.exe"), None);
      assert!(matches!(parse("activity:5:{}"), Some(Ask::Hold(Hold::Activity(_)))));
   }

   #[test]
   fn links() {
      assert!(opens("spotify:track:4uLU6hMCjMI75M1A2tKUQC"));
      assert!(opens("steam://openurl/https://store.steampowered.com/app/10"));
      assert!(!opens("steam://run/10"));
      assert!(!opens("steam://openurl/https://evil.example/"));
      assert!(!opens("file:///C:/Windows/System32/calc.exe"));
      assert!(!opens("spotify:track:a b\" & calc"));
   }
}
