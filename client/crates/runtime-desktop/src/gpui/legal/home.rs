//! The Legalcord tab: links, quick actions and the switches people look for
//! first.

use std::path::PathBuf;

use phoenix_runtime::PluginInfo;

use super::{
   super::{
      Action,
      BtnVariant,
      Builder,
      RELEASE,
      RawDiv,
      general,
      gpui_px,
      image_any,
   },
   buttons,
   flip,
   icons,
   info,
   job,
   link,
   push_icon,
   quick,
   section,
   store,
};
use crate::{
   gpui_theme,
   looks::{
      self,
      Owner,
   },
};

const ILLEGALCORD: &str = "https://github.com/ImHisako/Illegalcord";
const INVITE: &str = "https://discord.gg/wKgT9j2xfN";
/// The picture on Illegalcord's banner.
const LOGO: &str = "https://cdn.discordapp.com/emojis/1026533090627174460.png";

/// The theme file QuickCSS is kept in.
pub(super) const QUICK_CSS: &str = "QuickCSS.css";

pub(in super::super) fn render_tab(
   b: &Builder,
   mut root: RawDiv,
   plugins: &[PluginInfo],
) -> RawDiv {
   root = b.push_div(root, support(b));
   root = section(
      b,
      root,
      "Quick Actions",
      "Common actions you might want to perform. These shortcuts give you quick access to frequently \
       used features without navigating through menus.",
   );
   root = b.push_div(
      root,
      quick(b, vec![
         (icons::LOG, "Notification Log", job(show_log)),
         (icons::BRUSH, "Edit QuickCSS", job(edit_quick_css)),
         (icons::RESTART, "Relaunch Discord", Action::RestartSunbird),
         (icons::FOLDER, "Open Settings Folder", job(open_home)),
         (icons::GITHUB, "View Source Code", link(ILLEGALCORD)),
      ]),
   );
   root = b.push_div(root, b.divider());
   root = section(
      b,
      root,
      "Client Settings",
      "Configure how Legalcord behaves and integrates with Discord. These settings affect the \
       Discord client's appearance and behavior.",
   );
   root = b.push_div(
      root,
      info(b, "Every other setting belongs to a plugin: press the cog wheel on its card in the Plugins tab."),
   );
   root = b.push_div(root, client_card(b, plugins));
   root = b.push_div(root, b.divider());
   root = section(
      b,
      root,
      "Notifications",
      "Settings for Notifications sent by Legalcord. This does NOT include Discord notifications \
       (messages, etc)",
   );
   root = b.push_div(
      root,
      b.switch_row(
         "legal-popups",
         "Show Legalcord's notifications",
         Some("While this is off, they only go to the Notification Log."),
         !store::load().quiet,
         flip(|on| store::update(|own| own.quiet = !on)),
      ),
   );
   root = b.push_div(
      root,
      buttons(b, vec![(
         "legal-log",
         "View Notification Log",
         BtnVariant::Primary,
         job(show_log),
      )]),
   );
   root = b.push_div(root, b.divider());
   root = section(b, root, "Developer", "");
   root = b.push_div(root, general::developer_card(b));
   root = section(b, root, "Startup", "");
   root = b.push_div(root, general::startup_card(b));
   root = b.push_div(root, general::appearance_card(b));
   if let Some(card) = general::chat_card(b) {
      root = b.push_div(root, card);
   }

   let mut about = b.card(6.0, 16.0, 10.0, 0.24);
   about = b.push_div(
      about,
      b.text_block(
         "About",
         &format!(
            "Legalcord {} is a changed copy of Sunbird {RELEASE}, under the EUPL-1.2. The changed \
             source is in source.tar.gz beside Legalcord's phoenix.dll.",
            phoenix_runtime::update::VERSION
         ),
      ),
   );
   b.push_div(root, about)
}

/// Illegalcord's black banner with its two buttons and its logo.
fn support(b: &Builder) -> RawDiv {
   const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
   const WHITE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
   const PINK: [f32; 4] = [0.908, 0.63, 0.62, 1.0];
   let mut banner = b.h_row(16.0, true);
   b.style_div(&mut banner, |s| {
      s.pad_xy(24.0, 18.0);
      s.lengths(&s.at.corner_radii, gpui_px(6.0));
      s.solid_background(BLACK);
   });
   let mut words = b.v_stack(12.0);
   b.style_div(&mut words, |s| s.length(s.at.min_size[0], gpui_px(0.0)));
   for (text, weight) in [
      ("Support the Project", 700.0),
      ("Please consider supporting the development of Illegalcord by sharing it!", 500.0),
   ] {
      if let Some(line) = b.text_line_weighted(text, WHITE, 15.0, Some(weight)) {
         words = b.push_div(words, line);
      }
   }
   let mut row = b.h_row(16.0, false);
   for (label, icon, color, first, url) in [
      ("Donate", icons::HEART, PINK, true, ILLEGALCORD),
      ("Invite", icons::EXTERNAL, WHITE, false, INVITE),
   ] {
      let mut cell = b.h_row(8.0, false);
      b.style_div(&mut cell, |s| {
         s.pad_xy(16.0, 9.0);
         s.lengths(&s.at.corner_radii, gpui_px(8.0));
         s.solid_background([0.0, 0.0, 1.0, 0.16]);
      });
      if first {
         push_icon(b, &mut cell, icon, 16.0, color);
      }
      if let Some(line) = b.text_line_weighted(label, WHITE, 15.0, Some(600.0)) {
         cell = b.push_div(cell, line);
      }
      if !first {
         push_icon(b, &mut cell, icon, 16.0, color);
      }
      row = b.push_div(row, b.clickable(cell, link(url)));
   }
   words = b.push_div(words, row);
   banner = b.push_div(banner, words);
   let mut side = b.raw_div();
   b.style_div(&mut side, |s| s.float(s.at.flex_shrink, 0.0));
   if let Some(mut picture) = image_any(LOGO, 64.0, 64.0, 0.0) {
      b.push_any(&mut side, &mut picture);
   }
   b.push_div(banner, side)
}

/// Switches backed by a theme file, by Windows or by a plugin of Sunbird's, in Illegalcord's order.
fn client_card(b: &Builder, plugins: &[PluginInfo]) -> RawDiv {
   let own = store::load();
   let mut card = b.v_stack(18.0);
   card = b.push_div(card, quick_css_row(b));
   let plugin = |mut card: RawDiv, name: &str, title: &str, about: &str| {
      if let Some(plugin) = plugins.iter().find(|plugin| plugin.name == name)
         && plugin.state.supported()
      {
         card = b.push_div(
            card,
            b.switch_row(
               &format!("legal-{name}"),
               title,
               Some(about),
               plugin.state.is_on(),
               Action::TogglePlugin(name.to_owned()),
            ),
         );
      }
      card
   };
   card = plugin(card, "no-telemetry", "Block Discord Analytics", "Block Discord's tracking analytics");
   card = b.push_div(
      card,
      b.switch_row(
         "legal-awake",
         "Disable Background Optimization",
         Some("Keeps Windows from slowing Discord down while it is not focused."),
         own.awake,
         flip(|on| window(|own| own.awake = on)),
      ),
   );
   card = plugin(
      card,
      "native-titlebar",
      "Use Windows' native title bar instead of Discord's custom one",
      "Replace Discord's custom title bar with the standard Windows title bar. This may improve \
       compatibility with some window management tools.",
   );
   card = b.push_div(
      card,
      b.switch_row(
         "legal-square",
         "Disable Rounded Window Corners",
         Some("Makes the corners of the Discord window squared instead of rounded."),
         own.square,
         flip(|on| window(|own| own.square = on)),
      ),
   );
   card = plugin(
      card,
      "disable-call-idle",
      "Stay in calls while idle",
      "Keeps Discord from leaving a call you are alone in.",
   );
   plugin(
      card,
      "no-animations",
      "Reduce animations",
      "Turns off most of Discord's animations, which is easier on slow computers.",
   )
}

/// Saves a switch about the window and puts it in effect.
fn window(change: impl FnOnce(&mut store::Own)) {
   store::update(change);
   #[cfg(windows)]
   crate::native::windows::wake();
}

/// The switch that shows QuickCSS.
pub(in super::super) fn quick_css_row(b: &Builder) -> RawDiv {
   b.switch_row(
      "legal-custom-css",
      "Enable Custom CSS",
      Some("Apply your configured QuickCSS"),
      looks::active_file().as_deref() == Some(QUICK_CSS),
      flip(|on| {
         let done = if on {
            quick_css().and_then(|_| looks::apply_file(Owner::Settings, QUICK_CSS))
         } else {
            looks::clear_theme();
            Ok(())
         };
         if let Err(err) = done {
            log::warn!("legalcord: QuickCSS: {err}");
            phoenix_ui_desktop::toast(&format!("QuickCSS can't be shown: {err}"));
         }
      }),
   )
}

/// Where QuickCSS is, made first if there is none.
fn quick_css() -> Result<PathBuf, String> {
   const START: &str = "/**\n * @name QuickCSS\n * @description Your own colors, from Legalcord's \
                        settings\n */\n:root {\n}\n";
   let dir = looks::themes_dir();
   let path = dir.join(QUICK_CSS);
   if !path.exists() {
      std::fs::create_dir_all(&dir)
         .and_then(|()| std::fs::write(&path, START))
         .map_err(|err| err.to_string())?;
   }
   Ok(path)
}

pub(in super::super) fn edit_quick_css() {
   match quick_css() {
      Ok(path) => gpui_theme::edit_file(&path),
      Err(err) => phoenix_ui_desktop::toast(&format!("QuickCSS can't be opened: {err}")),
   }
}

fn open_home() {
   if let Some(state) = phoenix_runtime::state() {
      gpui_theme::open_dir(&state.home);
   }
}

/// The banners shown since Discord started, newest first.
fn show_log() {
   let text = crate::notices::log()
      .into_iter()
      .rev()
      .map(|line| format!("{line}\n"))
      .collect::<String>();
   crate::modal::open_page(crate::modal::PageModalSpec {
      title:    "Notification Log".to_owned(),
      sections: vec![crate::modal::ModalSection::Text {
         title: None,
         text:  if text.is_empty() {
            "No popups since Discord started.".to_owned()
         } else {
            text
         },
      }],
      frames:   Vec::new(),
   });
}
