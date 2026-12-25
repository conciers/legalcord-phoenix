//! What Legalcord adds to the settings pages: its main page, the mod a plugin
//! comes from, and the Changelog, Cloud, Backup & Restore, Client diagnostics
//! and plugin-made tabs.

mod backup;
mod changes;
mod diagnostics;
pub(super) mod facts;
mod home;
pub(super) mod icons;
pub mod hosted;
pub(super) mod provider;
pub mod store;
pub(super) mod usage;

use std::sync::Arc;

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   RawDiv,
   Tab,
   chrome::Theme,
   fraction,
   gpui_px,
};

pub use backup::{
   keep_synced,
   restore_waiting,
};
pub(super) use backup::{
   render_backup,
   render_cloud,
};
pub(super) use changes::render_tab as render_changes;
pub(super) use diagnostics::render_tab as render_diagnostics;
pub(super) use home::render_tab as render_home;
pub(super) use home::{
   edit_quick_css,
   quick_css_row,
};

/// Runs `job` off Discord's UI thread when pressed, then redraws the page.
pub(super) fn job(job: impl Fn() + Send + Sync + 'static) -> Action {
   Action::Do(Arc::new(job))
}

/// Puts the window switches in effect and says once that a new version runs.
pub fn started() {
   #[cfg(windows)]
   crate::native::windows::wake();
   let (own, now) = (store::load(), phoenix_runtime::update::VERSION);
   if own.seen == now {
      return;
   }
   store::update(|own| now.clone_into(&mut own.seen));
   if !own.seen.is_empty() && !own.quiet_updates {
      std::thread::spawn(move || {
         let notice = crate::notices::Notice::plain(
            "Legalcord",
            "Legalcord was updated",
            Some(&format!("Version {now} is running. See the Changelog tab for what's new.")),
         );
         crate::notices::show_when_ready(notice, std::time::Duration::from_secs(120));
      });
   }
}

/// Whether plugin `name` has a star, and giving it one or taking it away.
pub(super) fn is_favorite(name: &str) -> bool {
   store::load().favorites.iter().any(|one| one == name)
}

pub(super) fn flip_favorite(name: &str) {
   store::update(|own| {
      let before = own.favorites.len();
      own.favorites.retain(|one| one != name);
      if own.favorites.len() == before {
         own.favorites.push(name.to_owned());
      }
   });
}

/// Buttons with an icon in a card, three to a row and equally wide.
pub(super) fn quick(b: &Builder, all: Vec<(&str, &str, Action)>) -> RawDiv {
   const JUSTIFY_CENTER: u8 = 4;
   let mut card = b.card(8.0, 8.0, 10.0, 0.24);
   let mut all = all.into_iter().peekable();
   while all.peek().is_some() {
      let mut row = b.h_row(8.0, false);
      for at in 0..3 {
         let mut cell = b.h_row(10.0, false);
         b.style_div(&mut cell, |s| {
            s.set(s.at.justify_content, JUSTIFY_CENTER);
            s.length(s.at.size[0], fraction(1.0 / 3.0));
            s.length(s.at.min_size[0], gpui_px(0.0));
         });
         let Some((icon, label, action)) = all.next() else {
            if at > 0 {
               row = b.push_div(row, cell);
            }
            continue;
         };
         b.style_div(&mut cell, |s| {
            s.pad_xy(10.0, 9.0);
            s.lengths(&s.at.corner_radii, gpui_px(6.0));
            s.solid_background(Theme::alpha(b.theme.text, 0.07));
         });
         push_icon(b, &mut cell, icon, 20.0, b.theme.text);
         if let Some(line) = b.text_line_weighted(label, b.theme.text, 15.0, Some(500.0)) {
            cell = b.push_div(cell, line);
         }
         row = b.push_div(row, b.clickable(cell, action));
      }
      card = b.push_div(card, row);
   }
   card
}

pub(super) fn push_icon(b: &Builder, div: &mut RawDiv, svg: &str, side: f32, color: [f32; 4]) {
   if let Some(path) = crate::icons::register(svg)
      && let Some(mut icon) = super::svg_any(path, gpui_px(side), color)
   {
      b.push_any(div, &mut icon);
   }
}

/// A blue box with something to know.
pub(super) fn info(b: &Builder, text: &str) -> RawDiv {
   let blue = [0.58, 0.9, 0.7, 1.0];
   let mut card = b.card(0.0, 12.0, 8.0, 0.0);
   b.style_div(&mut card, |s| {
      s.hsla(s.at.border_color, blue);
      s.solid_background(Theme::alpha(blue, 0.08));
   });
   let mut row = b.h_row(10.0, false);
   push_icon(b, &mut row, icons::INFO, 20.0, blue);
   if let Some(mut line) = b.text_line_weighted(text, b.theme.text, 14.0, Some(500.0)) {
      b.style_div(&mut line, |s| s.length(s.at.min_size[0], gpui_px(0.0)));
      row = b.push_div(row, line);
   }
   b.push_div(card, row)
}

/// Runs `job` with what the switch was set to, off Discord's UI thread.
pub(super) fn flip(job: impl Fn(bool) + Send + Sync + 'static) -> Action {
   Action::Flip(Arc::new(job))
}

/// Opens `url` in the browser when pressed.
pub(super) fn link(url: impl Into<String>) -> Action {
   let url = url.into();
   job(move || {
      if let Err(err) = phoenix_ui_desktop::open_url(&url) {
         log::warn!("legalcord: open {url}: {err}");
      }
   })
}

/// A heading over a group of cards, with a line about it.
pub(super) fn section(b: &Builder, mut root: RawDiv, title: &str, about: &str) -> RawDiv {
   let mut head = b.v_stack(2.0);
   if let Some(line) = b.text_line_weighted(title, b.theme.text, 16.0, Some(600.0)) {
      head = b.push_div(head, line);
   }
   if !about.is_empty()
      && let Some(line) = b.text_line(about, b.theme.muted, 13.0)
   {
      head = b.push_div(head, line);
   }
   root = b.push_div(root, head);
   root
}

/// Cards side by side, each a number over what it counts.
pub(super) fn stats(b: &Builder, cards: &[(&str, String, [f32; 4])]) -> RawDiv {
   const ALIGN_STRETCH: u8 = 6;
   let mut row = b.h_row(12.0, false);
   b.style_div(&mut row, |s| s.set(s.at.align_items, ALIGN_STRETCH));
   #[expect(clippy::cast_precision_loss, reason = "a handful of cards")]
   let share = 1.0 / cards.len().max(1) as f32;
   for (label, value, color) in cards {
      let mut card = b.card(2.0, 14.0, 10.0, 0.24);
      b.style_div(&mut card, |s| {
         s.length(s.at.size[0], fraction(share));
         s.length(s.at.min_size[0], gpui_px(0.0));
         s.solid_background(Theme::alpha(b.theme.text, 0.03));
      });
      match (
         b.text_line(label, b.theme.muted, 13.0),
         b.text_line_weighted(value, *color, 22.0, Some(600.0)),
      ) {
         (Some(label), Some(value)) => {
            card = b.push_div(card, label);
            card = b.push_div(card, value);
         },
         _ => card = b.push_div(card, b.text_block(label, value)),
      }
      row = b.push_div(row, card);
   }
   row
}

/// A row of buttons in a card, wrapped onto a new row after every fourth.
fn buttons(b: &Builder, all: Vec<(&'static str, &str, BtnVariant, Action)>) -> RawDiv {
   let mut stack = b.v_stack(8.0);
   let mut all = all.into_iter().peekable();
   while all.peek().is_some() {
      let mut row = b.h_row(8.0, false);
      for (id, label, variant, action) in all.by_ref().take(4) {
         row = b.push_button(row, id, label, variant, BtnSize::Medium, action);
      }
      stack = b.push_div(stack, row);
   }
   stack
}

/// A colored box saying what to mind.
fn warning(b: &Builder, title: &str, text: &str) -> RawDiv {
   let mut card = b.card(4.0, 14.0, 10.0, 0.0);
   let tint = b.theme.danger;
   b.style_div(&mut card, |s| {
      s.hsla(s.at.border_color, Theme::alpha(tint, 0.5));
      s.solid_background(Theme::alpha(tint, 0.10));
   });
   match (
      b.text_line_weighted(title, tint, 14.0, Some(600.0)),
      b.text_line(text, b.theme.text, 13.0),
   ) {
      (Some(title), Some(text)) => {
         card = b.push_div(card, title);
         b.push_div(card, text)
      },
      _ => b.push_div(card, b.text_block(title, text)),
   }
}

/// The plugin behind a plugin-made tab, and what the tab is for.
pub(super) const fn made_by(tab: Tab) -> Option<(&'static str, &'static str)> {
   Some(match tab {
      Tab::ProfileSets => (
         "ProfileSets",
         "Save how your profile looks and switch between looks.",
      ),
      Tab::Hardened => (
         "DiscordHardened",
         "Hide embeds you don't trust, warn about risky files, and see what was blocked.",
      ),
      Tab::Osint => (
         "OSINTToolkit",
         "Look up invites, server widgets, public profiles and domains.",
      ),
      Tab::Mutual => (
         "MutualScanner",
         "Find members of your servers who share a friend with you.",
      ),
      Tab::Presence => (
         "PresenceLab",
         "A sandbox on your computer for made-up sessions and notes. It sends nothing.",
      ),
      Tab::Trail => (
         "SendTrail",
         "What you sent since Discord started, to find again or delete.",
      ),
      _ => return None,
   })
}
