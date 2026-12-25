//! Tabs a plugin draws. Opening one asks its plugin for the page
//! ([`ASK`] as a settings button), and the plugin answers with a page titled
//! [`PREFIX`] and its own name, which is then drawn in the tab in place of a
//! dialog.

use std::{
   ffi::c_void,
   sync::{
      Mutex,
      MutexGuard,
      PoisonError,
   },
   time::{
      Duration,
      Instant,
   },
};

use super::super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   RawDiv,
   Tab,
   chrome,
};
use crate::modal::{
   self,
   BodyWidth,
   PageModalSpec,
};

/// The settings key a tab presses to have its plugin open its page.
pub const ASK: &str = "legalcord-tab";
/// What the title of a page for a tab starts with.
pub const PREFIX: &str = "tab:";
/// How long a plugin has to answer before it is asked again.
const PATIENCE: Duration = Duration::from_secs(6);

struct Slot {
   plugin: String,
   id:     u64,
   spec:   PageModalSpec,
}

static SLOTS: Mutex<Vec<Slot>> = Mutex::new(Vec::new());
static ASKED: Mutex<Vec<(&'static str, Instant)>> = Mutex::new(Vec::new());

fn slots() -> MutexGuard<'static, Vec<Slot>> {
   SLOTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a tab holds a page, whose buttons answer with no dialog open.
pub fn any() -> bool {
   !slots().is_empty()
}

pub fn holds(id: u64) -> bool {
   slots().iter().any(|slot| slot.id == id)
}

pub fn ids() -> Vec<u64> {
   slots().iter().map(|slot| slot.id).collect()
}

/// Takes page `id` for the tab its `title` names. False for any other page.
pub fn open(id: u64, title: &str, spec: &PageModalSpec) -> bool {
   let Some(plugin) = title.strip_prefix(PREFIX) else {
      return false;
   };
   let old: Vec<u64> = {
      let mut slots = slots();
      let old = slots
         .iter()
         .filter(|slot| slot.plugin == plugin)
         .map(|slot| slot.id)
         .collect();
      slots.retain(|slot| slot.plugin != plugin);
      slots.push(Slot {
         plugin: plugin.to_owned(),
         id,
         spec: spec.clone(),
      });
      old
   };
   for id in old {
      free(id);
   }
   crate::settings::refresh();
   true
}

/// Draws `spec` for page `id` from now on. False when no tab holds it.
pub fn update(id: u64, spec: PageModalSpec) -> bool {
   let found = slots()
      .iter_mut()
      .find(|slot| slot.id == id)
      .map(|slot| slot.spec = spec)
      .is_some();
   if found {
      crate::settings::refresh();
   }
   found
}

pub fn close(id: u64) -> bool {
   let mut slots = slots();
   let before = slots.len();
   slots.retain(|slot| slot.id != id);
   let closed = slots.len() != before;
   drop(slots);
   if closed {
      free(id);
      crate::settings::refresh();
   }
   closed
}

/// Hands the page's text boxes and buttons back, as a closed panel does.
fn free(id: u64) {
   let outside = modal::page_outside_modal(id);
   modal::recycle_fields(None, &[id, outside]);
   modal::recycle_sliders(id);
   modal::forget_selects(&[id, outside]);
   modal::forget_panel_actions(id);
}

/// Asks `plugin` for its page unless it was just asked.
fn ask(plugin: &'static str) {
   {
      let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
      if asked
         .iter()
         .any(|(name, at)| *name == plugin && at.elapsed() < PATIENCE)
      {
         return;
      }
      asked.retain(|(name, _)| *name != plugin);
      asked.push((plugin, Instant::now()));
   }
   modal::page_work(move || phoenix_runtime::press(plugin, ASK));
}

/// Lets a tab ask again at once, as when its plugin was just turned on.
pub fn forget(plugin: &str) {
   ASKED
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .retain(|(name, _)| *name != plugin);
}

/// The tab's page, or a card to turn its plugin on.
pub(in crate::gpui) fn render_tab(
   b: &Builder,
   mut root: RawDiv,
   tab: Tab,
   window: *mut c_void,
   app: *mut c_void,
) -> RawDiv {
   let Some((plugin, about)) = super::made_by(tab) else {
      return root;
   };
   root = super::section(b, root, tab.title(), about);
   let found = phoenix_runtime::plugins()
      .into_iter()
      .find(|known| known.name == plugin);
   let card = |title: &str, text: &str, action: Option<(&str, Action)>| {
      let mut card = b.card(10.0, 16.0, 10.0, 0.24);
      card = match action {
         Some((label, action)) => {
            b.push_div(
               card,
               b.action_row(
                  "legalcord-hosted",
                  title,
                  text,
                  label,
                  BtnVariant::Primary,
                  BtnSize::Medium,
                  action,
               ),
            )
         },
         None => b.push_div(card, b.text_block(title, text)),
      };
      card
   };
   let Some(found) = found else {
      let text = format!("{plugin} isn't installed. Run Legalcord's installer to add it.");
      return b.push_div(root, card("Not installed", &text, None));
   };
   if let Some(err) = found.state.error() {
      return b.push_div(root, card(&format!("{plugin} didn't start"), err, None));
   }
   if !found.state.is_on() {
      let on = super::job(move || {
         forget(plugin);
         phoenix_runtime::set_enabled(plugin, true);
      });
      let text = format!("This tab belongs to the {plugin} plugin, which is off.");
      return b.push_div(root, card(plugin, &text, Some(("Turn On", on))));
   }
   let shown = slots()
      .iter()
      .find(|slot| slot.plugin == plugin)
      .map(|slot| (slot.id, slot.spec.clone()));
   let Some((id, spec)) = shown else {
      ask(plugin);
      let again = super::job(move || forget(plugin));
      return b.push_div(
         root,
         card("Loading", "Waiting for the plugin.", Some(("Try Again", again))),
      );
   };
   modal::begin_panel_actions(id);
   let page = modal::page_outside_modal(id);
   // SAFETY: the settings section's live window and app, as `render` got them.
   let body = unsafe {
      modal::draw_page_body(
         &spec,
         page,
         BodyWidth::Known(chrome::CONTENT_WIDTH),
         window,
         app,
      )
   };
   match body {
      Some(body) => b.push_div(root, body),
      None => b.push_div(
         root,
         card("Can't be shown", "This Discord build can't draw plugin pages.", None),
      ),
   }
}
