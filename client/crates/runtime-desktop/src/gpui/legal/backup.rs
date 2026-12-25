//! The Backup & Restore and Cloud tabs. A backup is one JSON file with the
//! plugin list, QuickCSS and what plugins saved. The cloud is a folder that
//! OneDrive, Dropbox or the like already keeps in step.

use std::{
   collections::BTreeMap,
   path::{
      Path,
      PathBuf,
   },
   time::Duration,
};

use phoenix_ui_desktop::Pick;
use serde_json::{
   Map,
   Value,
   json,
};

use super::{
   super::{
      Action,
      BtnSize,
      BtnVariant,
      Builder,
      RawDiv,
   },
   buttons,
   flip,
   home::QUICK_CSS,
   job,
   provider,
   section,
   store,
   warning,
};
use crate::looks;

const FILE: &str = "legalcord-backup.json";
const SYNCED: &str = "legalcord-settings.json";
/// What plugins saved, waiting for the next start: a running plugin would
/// write over it.
const WAITING: &str = "legalcord-restore.json";
const MAX_BYTES: u64 = 64 << 20;
const PICK: Pick = Pick {
   title:      "Import a Backup (.json)",
   label:      "Backups",
   extensions: &["json"],
};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Parts {
   plugins: bool,
   css:     bool,
   data:    bool,
}

const ALL: Parts = Parts {
   plugins: true,
   css:     true,
   data:    true,
};
const PLUGINS: Parts = Parts {
   css: false,
   data: false,
   ..ALL
};
const CSS: Parts = Parts {
   plugins: false,
   data: false,
   ..ALL
};
const DATA: Parts = Parts {
   plugins: false,
   css: false,
   ..ALL
};
/// What goes to the sync folder: nothing plugins saved, which can be private.
const SHARED: Parts = Parts { data: false, ..ALL };

/// A name that is a file's own, and never a path.
fn plain(name: &str) -> bool {
   !name.is_empty()
      && name.len() <= 100
      && name
         .chars()
         .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

fn make(parts: Parts) -> Result<Vec<u8>, String> {
   let mut out = Map::new();
   out.insert("legalcord".to_owned(), json!(1));
   if parts.plugins {
      let list = phoenix_runtime::plugin_list::export().map_err(|err| err.to_string())?;
      let list: Value = serde_json::from_str(&list).map_err(|err| err.to_string())?;
      out.insert("plugins".to_owned(), list);
   }
   if parts.css
      && let Ok(css) = std::fs::read_to_string(looks::themes_dir().join(QUICK_CSS))
   {
      out.insert("quickCss".to_owned(), Value::String(css));
   }
   if parts.data {
      let state = phoenix_runtime::state().ok_or("Legalcord has not started")?;
      out.insert(
         "dataStore".to_owned(),
         json!(saved(&state.home.join("storage"))),
      );
   }
   serde_json::to_vec_pretty(&out).map_err(|err| err.to_string())
}

/// What each plugin saved, by its name.
fn saved(dir: &Path) -> BTreeMap<String, String> {
   std::fs::read_dir(dir)
      .into_iter()
      .flatten()
      .flatten()
      .filter_map(|entry| {
         let path = entry.path();
         let name = path.file_stem()?.to_str()?.to_owned();
         let json = path.extension().is_some_and(|ext| ext == "json");
         (json && plain(&name)).then_some(())?;
         Some((name, std::fs::read_to_string(&path).ok()?))
      })
      .collect()
}

fn export(parts: Parts) {
   let made = make(parts).and_then(|bytes| {
      let Some(path) = phoenix_ui_desktop::save_path(FILE).map_err(|err| err.to_string())? else {
         return Ok(None);
      };
      std::fs::write(&path, bytes).map_err(|err| err.to_string())?;
      Ok(Some(path))
   });
   match made {
      Ok(Some(path)) => phoenix_ui_desktop::toast(&format!("Saved to {}", path.display())),
      Ok(None) => {},
      Err(err) => failed("Export", &err),
   }
}

fn failed(what: &str, err: &str) {
   log::warn!("legalcord: {what}: {err}");
   phoenix_ui_desktop::toast(&format!("{what} failed: {err}"));
}

fn import(parts: Parts) {
   let Some(path) = phoenix_ui_desktop::pick_path(&PICK) else {
      return;
   };
   take(&path, parts);
}

fn read(path: &Path) -> Result<Value, String> {
   let size = std::fs::metadata(path)
      .map_err(|err| err.to_string())?
      .len();
   if size > MAX_BYTES {
      return Err("the file is too large to be a backup".to_owned());
   }
   let bytes = std::fs::read(path).map_err(|err| err.to_string())?;
   serde_json::from_slice(&bytes).map_err(|err| format!("not a backup: {err}"))
}

fn take(path: &Path, parts: Parts) {
   match read(path).and_then(|file| apply(&file, parts)) {
      Ok(done) if done.is_empty() => {},
      Ok(done) => phoenix_ui_desktop::toast(&done.join(". ")),
      Err(err) => failed("Import", &err),
   }
}

/// Puts the wanted parts of `file` in place and says what it did.
fn apply(file: &Value, parts: Parts) -> Result<Vec<String>, String> {
   let ours = file.get("legalcord").and_then(Value::as_u64);
   let theirs = switches(file);
   if ours.is_none() && theirs.is_none() {
      return Err("this isn't a backup from Legalcord, Illegalcord, Equicord or Vencord".to_owned());
   }
   if ours.is_some_and(|version| version > 1) {
      return Err("this backup is from a newer Legalcord".to_owned());
   }
   let mut done = Vec::new();
   if parts.plugins {
      if let Some(list) = file.get("plugins").filter(|_| ours.is_some()) {
         let bytes = serde_json::to_vec(list).map_err(|err| err.to_string())?;
         // Asks first, naming what it changes.
         if let Some(imported) =
            phoenix_runtime::plugin_list::import(&bytes).map_err(|err| err.to_string())?
         {
            done.push(imported.to_string());
         }
      } else if let Some(switches) = theirs {
         done.push(follow(&switches));
      }
   }
   if parts.css
      && let Some(css) = file
         .get("quickCss")
         .and_then(Value::as_str)
         .filter(|css| !css.trim().is_empty())
   {
      let dir = looks::themes_dir();
      let path = dir.join(QUICK_CSS);
      std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
      if path.exists() {
         std::fs::copy(&path, dir.join("QuickCSS.before-import.css"))
            .map_err(|err| err.to_string())?;
      }
      std::fs::write(&path, css).map_err(|err| err.to_string())?;
      done.push("QuickCSS replaced".to_owned());
   }
   if parts.data
      && let Some(data) = file.get("dataStore").and_then(Value::as_object)
      && !data.is_empty()
   {
      let state = phoenix_runtime::state().ok_or("Legalcord has not started")?;
      let bytes = serde_json::to_vec(data).map_err(|err| err.to_string())?;
      std::fs::write(state.home.join(WAITING), bytes).map_err(|err| err.to_string())?;
      done.push("What plugins saved comes back when Discord restarts".to_owned());
   }
   if done.is_empty() {
      done.push("Nothing was changed".to_owned());
   }
   Ok(done)
}

/// The plugin switches in a settings file of the other mods.
fn switches(file: &Value) -> Option<BTreeMap<String, bool>> {
   let plugins = file.get("settings")?.get("plugins")?.as_object()?;
   Some(
      plugins
         .iter()
         .filter_map(|(name, set)| Some((name.clone(), set.get("enabled")?.as_bool()?)))
         .collect(),
   )
}

/// Turns on what is on in another mod's file, after asking.
fn follow(switches: &BTreeMap<String, bool>) -> String {
   let key = provider::key;
   let wanted: Vec<String> = switches
      .iter()
      .filter(|(_, on)| **on)
      .map(|(name, _)| key(name))
      .collect();
   let on: Vec<String> = phoenix_runtime::plugins()
      .into_iter()
      .filter(|plugin| {
         plugin.state.supported() && !plugin.state.is_on() && wanted.contains(&key(&plugin.name))
      })
      .map(|plugin| plugin.name)
      .collect();
   if on.is_empty() {
      return "Every plugin that is on in that file and exists here is on already".to_owned();
   }
   let text = format!("Turn on {} plugins? {}.", on.len(), on.join(", "));
   if !phoenix_ui_desktop::confirm("Import from another mod", &text) {
      return "Nothing was turned on".to_owned();
   }
   for name in &on {
      phoenix_runtime::set_enabled(name, true);
   }
   format!("Turned on {} plugins", on.len())
}

/// Puts back what plugins saved, before they start. Files it replaces are
/// kept beside them.
pub fn restore_waiting(home: &Path) {
   let waiting = home.join(WAITING);
   let Ok(bytes) = std::fs::read(&waiting) else {
      return;
   };
   let dir = home.join("storage");
   match serde_json::from_slice::<BTreeMap<String, String>>(&bytes) {
      Ok(all) => {
         let _ = std::fs::create_dir_all(&dir);
         for (name, text) in all.iter().filter(|(name, _)| plain(name)) {
            let path = dir.join(format!("{name}.json"));
            if path.exists() {
               let _ = std::fs::copy(&path, dir.join(format!("{name}.before-import")));
            }
            if let Err(err) = std::fs::write(&path, text) {
               log::warn!("legalcord: restore {name}: {err}");
            }
         }
         log::info!("legalcord: restored what {} plugins saved", all.len());
      },
      Err(err) => log::warn!("legalcord: {WAITING}: {err}"),
   }
   let _ = std::fs::remove_file(&waiting);
}

pub(in super::super) fn render_backup(b: &Builder, mut root: RawDiv) -> RawDiv {
   root = section(
      b,
      root,
      "Backup & Restore",
      "Import and export your settings as a file, to move them to another computer or keep them safe.",
   );
   root = b.push_div(
      root,
      warning(
         b,
         "Keep the file to yourself",
         "What plugins saved can be private, like bookmarks or reminders. Passwords and keys typed \
          into a plugin's settings are never in the file, so you type those again.",
      ),
   );
   let mut what = b.card(6.0, 16.0, 10.0, 0.24);
   what = b.push_div(
      what,
      b.text_block(
         "What's included in a backup",
         "Which plugins are on and their settings, your QuickCSS, and what plugins saved. Importing \
          also reads backups of Illegalcord, Equicord and Vencord: it turns on the same plugins and \
          takes their QuickCSS.",
      ),
   );
   root = b.push_div(root, what);
   for (title, about, ids, run) in [
      (
         "Import Settings",
         "Choose a backup and what to take from it.",
         ["legal-in-all", "legal-in-plugins", "legal-in-css", "legal-in-data"],
         import as fn(Parts),
      ),
      (
         "Export Settings",
         "Save your settings to a file.",
         ["legal-out-all", "legal-out-plugins", "legal-out-css", "legal-out-data"],
         export as fn(Parts),
      ),
   ] {
      root = section(b, root, title, about);
      let mut card = b.card(10.0, 16.0, 10.0, 0.24);
      let main = if title.starts_with("Import") {
         BtnVariant::Primary
      } else {
         BtnVariant::Secondary
      };
      let press = |parts: Parts| job(move || run(parts));
      let [all, plugins, css, data] = ids;
      card = b.push_div(
         card,
         buttons(b, vec![
            (all, "All Settings", main, press(ALL)),
            (plugins, "Plugins", BtnVariant::Secondary, press(PLUGINS)),
            (css, "QuickCSS", BtnVariant::Secondary, press(CSS)),
            (data, "DataStore", BtnVariant::Secondary, press(DATA)),
         ]),
      );
      root = b.push_div(root, card);
   }
   root
}

/// The folder settings are kept in step through.
fn folder() -> Option<PathBuf> {
   let chosen = store::load().folder;
   if !chosen.trim().is_empty() {
      return Some(PathBuf::from(chosen.trim()));
   }
   std::env::var_os("OneDrive")
      .filter(|dir| !dir.is_empty())
      .map(|dir| PathBuf::from(dir).join("Legalcord"))
}

fn push() -> Result<(), String> {
   let dir = folder().ok_or("choose a sync folder first")?;
   let bytes = make(SHARED)?;
   let path = dir.join(SYNCED);
   if std::fs::read(&path).is_ok_and(|have| have == bytes) {
      return Ok(());
   }
   std::fs::create_dir_all(&dir)
      .and_then(|()| std::fs::write(&path, bytes))
      .map_err(|err| err.to_string())
}

/// Writes changed settings to the sync folder every two minutes, while that
/// is on.
pub fn keep_synced() {
   std::thread::spawn(|| {
      let mut warned = false;
      loop {
         std::thread::sleep(Duration::from_mins(2));
         if !store::load().cloud {
            continue;
         }
         match push() {
            Ok(()) => warned = false,
            Err(err) if !warned => {
               log::warn!("legalcord: settings sync: {err}");
               warned = true;
            },
            Err(_) => {},
         }
      }
   });
}

fn choose_folder() {
   crate::modal::open_prompt(crate::modal::Prompt {
      title:     "The full path of a folder your cloud app syncs".to_owned(),
      on_submit: std::sync::Arc::new(|text| {
         let dir = PathBuf::from(text.trim().trim_matches('"'));
         if dir.is_absolute() && dir.is_dir() {
            store::update(|own| own.folder = dir.to_string_lossy().into_owned());
         } else {
            phoenix_ui_desktop::toast("There is no such folder");
         }
         crate::settings::refresh();
      }),
   });
}

pub(in super::super) fn render_cloud(b: &Builder, mut root: RawDiv) -> RawDiv {
   root = section(
      b,
      root,
      "Cloud Integration",
      "Keeps your settings in step between computers, through a folder OneDrive, Dropbox or another \
       cloud app already syncs. No account is needed, and nothing goes to a server of Legalcord's.",
   );
   let own = store::load();
   let mut card = b.card(12.0, 16.0, 10.0, 0.24);
   card = b.push_div(
      card,
      b.switch_row(
         "legal-cloud",
         "Enable Cloud Integration",
         Some("Writes changed settings to the folder below every two minutes."),
         own.cloud,
         flip(|on| {
            if on && folder().is_none() {
               phoenix_ui_desktop::toast("Choose a sync folder first");
               return;
            }
            store::update(|own| own.cloud = on);
            if on && let Err(err) = push() {
               failed("Sync", &err);
            }
         }),
      ),
   );
   card = b.push_div(card, b.divider());
   let place = folder().map_or_else(
      || "No folder yet. OneDrive isn't set up on this computer.".to_owned(),
      |dir| dir.display().to_string(),
   );
   card = b.push_div(
      card,
      b.action_row(
         "legal-cloud-folder",
         "Sync Folder",
         &place,
         "Change",
         BtnVariant::Secondary,
         BtnSize::Medium,
         Action::Prompt(choose_folder),
      ),
   );
   root = b.push_div(root, card);

   root = section(
      b,
      root,
      "Settings Sync",
      "Which plugins are on, their settings and QuickCSS. Passwords and what plugins saved stay here.",
   );
   let mut card = b.card(10.0, 16.0, 10.0, 0.24);
   card = b.push_div(
      card,
      buttons(b, vec![
         (
            "legal-cloud-push",
            "Sync to Cloud",
            BtnVariant::Primary,
            job(|| {
               match push() {
                  Ok(()) => phoenix_ui_desktop::toast("Settings written to the sync folder"),
                  Err(err) => failed("Sync", &err),
               }
            }),
         ),
         (
            "legal-cloud-pull",
            "Sync from Cloud",
            BtnVariant::Secondary,
            job(|| {
               match folder() {
                  Some(dir) => take(&dir.join(SYNCED), SHARED),
                  None => failed("Sync", "choose a sync folder first"),
               }
            }),
         ),
         (
            "legal-cloud-delete",
            "Delete Cloud Settings",
            BtnVariant::Critical,
            job(delete),
         ),
      ]),
   );
   b.push_div(root, card)
}

fn delete() {
   let Some(path) = folder().map(|dir| dir.join(SYNCED)).filter(|path| path.is_file()) else {
      phoenix_ui_desktop::toast("There are no settings in the sync folder");
      return;
   };
   if !phoenix_ui_desktop::confirm(
      "Delete Cloud Settings",
      &format!("Delete {}? Your settings on this computer stay.", path.display()),
   ) {
      return;
   }
   // Or the next change would write it again.
   store::update(|own| own.cloud = false);
   match std::fs::remove_file(&path) {
      Ok(()) => phoenix_ui_desktop::toast("Deleted, and syncing is off"),
      Err(err) => failed("Delete", &err.to_string()),
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn only_plain_names_become_files() {
      assert!(plain("SendTrail"));
      assert!(plain("better-folders"));
      for bad in ["", "..", "a/b", "a\\b", "c:x", "a.b"] {
         assert!(!plain(bad), "{bad}");
      }
   }

   #[test]
   fn reads_switches_of_other_mods() {
      let file = json!({"settings": {"plugins": {"NoTrack": {"enabled": true}, "Moyai": {"enabled": false}, "Odd": 3}}, "quickCss": ""});
      let found = switches(&file).unwrap();
      assert_eq!(found.len(), 2);
      assert!(found["NoTrack"] && !found["Moyai"]);
      assert!(switches(&json!({"legalcord": 1})).is_none());
      assert!(apply(&json!({"some": "file"}), ALL).is_err());
      assert!(apply(&json!({"legalcord": 2}), ALL).is_err());
   }

   #[test]
   fn puts_saved_data_back_once() {
      let home = std::env::temp_dir().join(format!("legalcord-restore-{}", std::process::id()));
      let store = home.join("storage");
      std::fs::create_dir_all(&store).unwrap();
      std::fs::write(store.join("Kept.json"), "old").unwrap();
      std::fs::write(
         home.join(WAITING),
         json!({"Kept": "new", "../Out": "bad"}).to_string(),
      )
      .unwrap();
      restore_waiting(&home);
      assert_eq!(std::fs::read_to_string(store.join("Kept.json")).unwrap(), "new");
      assert_eq!(std::fs::read_to_string(store.join("Kept.before-import")).unwrap(), "old");
      assert!(!home.join("Out.json").exists());
      assert!(!home.join(WAITING).exists());
      assert_eq!(saved(&store).len(), 1);
      std::fs::remove_dir_all(&home).unwrap();
   }
}
