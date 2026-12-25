//! `legalcord.json` in Sunbird's home: what the Cloud tab was set to.

use std::{
   path::PathBuf,
   sync::{
      Mutex,
      PoisonError,
   },
};

use serde::{
   Deserialize,
   Serialize,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
   /// Whether settings are written to the sync folder as they change.
   pub cloud:  bool,
   /// The sync folder, OneDrive's own when empty.
   pub folder: String,
   /// Plugins with a star.
   pub favorites: Vec<String>,
   /// Themes can't be added from a link.
   pub offline_themes: bool,
   /// Square window corners.
   pub square: bool,
   /// Windows doesn't slow Discord down in the background.
   pub awake: bool,
   /// Legalcord's own popups stay in the log.
   pub quiet: bool,
   /// No popup after an update.
   pub quiet_updates: bool,
   /// The version that ran last.
   pub seen: String,
}

static OWN: Mutex<Option<Own>> = Mutex::new(None);

fn path() -> Option<PathBuf> {
   phoenix_runtime::state().map(|state| state.home.join("legalcord.json"))
}

pub fn load() -> Own {
   OWN.lock()
      .unwrap_or_else(PoisonError::into_inner)
      .get_or_insert_with(|| {
         path()
            .and_then(|path| std::fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
      })
      .clone()
}

pub fn update(change: impl FnOnce(&mut Own)) {
   let mut own = load();
   change(&mut own);
   *OWN.lock().unwrap_or_else(PoisonError::into_inner) = Some(own.clone());
   let Some(path) = path() else {
      return;
   };
   let saved = serde_json::to_vec_pretty(&own)
      .map_err(|err| err.to_string())
      .and_then(|bytes| std::fs::write(&path, bytes).map_err(|err| err.to_string()));
   if let Err(err) = saved {
      log::warn!("legalcord: {}: {err}", path.display());
      phoenix_ui_desktop::toast(&format!("Couldn't save that: {err}"));
   }
}
