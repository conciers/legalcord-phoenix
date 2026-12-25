//! The Plugins tab: one toolbar for search, install and bulk actions, then an
//! equal-height card grid.

use phoenix_runtime::PluginInfo;

use super::{
   Action,
   BtnSize,
   BtnVariant,
   Builder,
   DesktopCompat,
   PluginFilter,
   RawDiv,
   UiState,
   chain,
   chrome::Theme,
   fraction,
   gpui_px,
   legal::{
      facts::{
         Facts,
         TAGS,
      },
      icons,
      provider::Provider,
      push_icon,
   },
   matches_query,
   page::Dropdown,
};

/// Settings' gear, for a card whose plugin or theme has settings.
pub(super) const GEAR_SVG: &str =
   "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path fill-rule=\"evenodd\" \
    d=\"M19.90 9.81 L22.64 10.17 L22.64 13.83 L19.90 14.19 L19.13 16.04 L20.82 18.23 L18.23 20.82 \
    L16.04 19.13 L14.19 19.90 L13.83 22.64 L10.17 22.64 L9.81 19.90 L7.96 19.13 L5.77 20.82 L3.18 \
    18.23 L4.87 16.04 L4.10 14.19 L1.36 13.83 L1.36 10.17 L4.10 9.81 L4.87 7.96 L3.18 5.77 L5.77 \
    3.18 L7.96 4.87 L9.81 4.10 L10.17 1.36 L13.83 1.36 L14.19 4.10 L16.04 4.87 L18.23 3.18 L20.82 \
    5.77 L19.13 7.96Z M12 8.6 A3.4 3.4 0 1 0 12 15.4 A3.4 3.4 0 1 0 12 8.6Z\"/></svg>";

/// An `i` in a ring, for a card whose plugin has only details.
const INFO_SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><path \
                        fill-rule=\"evenodd\" d=\"M12 2 A10 10 0 1 0 12 22 A10 10 0 1 0 12 2Z M12 \
                        3.8 A8.2 8.2 0 1 1 12 20.2 A8.2 8.2 0 1 1 12 3.8Z M10.9 10.5 H13.1 V17 \
                        H10.9Z M12 6.4 A1.35 1.35 0 1 0 12 9.1 A1.35 1.35 0 1 0 12 6.4Z\"/></svg>";

/// The filters, the install buttons and the bulk controls, then the plugin
/// grid.
pub(super) fn render_tab(
   b: &Builder,
   root: RawDiv,
   plugins: &[PluginInfo],
   ui: &UiState,
   search: Option<crate::modal::PageField>,
) -> RawDiv {
   let mut manage = b.card(6.0, 16.0, 8.0, 0.24);
   for (line, color, size, weight) in [
      ("Plugin Management", b.theme.text, 15.0, 600.0),
      ("Press the cog wheel or info icon to get more info on a plugin", b.theme.text, 14.0, 400.0),
      ("Plugins with a cog wheel have settings you can modify!", b.theme.text, 14.0, 400.0),
   ] {
      if let Some(line) = b.text_line_weighted(line, color, size, Some(weight)) {
         manage = b.push_div(manage, line);
      }
   }
   let mut row = b.h_row(8.0, true);
   row = b.push_div(row, toolbar_actions(b));
   let mut bulk = b.h_row(8.0, false);
   for (id, label, variant, on) in [
      ("legal-all-on", "Enable All Plugins", BtnVariant::Secondary, true),
      ("legal-all-off", "Disable All Plugins", BtnVariant::Critical, false),
   ] {
      bulk = b.push_button(bulk, id, label, variant, BtnSize::Small, Action::SetAllPlugins(on));
   }
   row = b.push_div(row, bulk);
   let mut root = b.push_div(root, b.push_div(manage, row));

   let on = plugins.iter().filter(|plugin| plugin.state.is_on()).count();
   let sunbird = plugins
      .iter()
      .filter(|plugin| Provider::of(&plugin.name) == Provider::Sunbird)
      .count();
   let mut counts = b.h_row(16.0, false);
   counts = b.push_div(
      counts,
      count_card(b, &[("Enabled Plugins", on), ("Total Plugins", plugins.len())]),
   );
   counts = b.push_div(counts, count_card(b, &[("Total Sunbird Plugins", sunbird)]));
   root = b.push_div(root, counts);

   if plugins.iter().any(|plugin| plugin.name == HIDE_BUTTONS) {
      let mut manage = b.h_row(12.0, true);
      b.style_div(&mut manage, |s| {
         s.lengths(&s.at.border_widths, gpui_px(1.0));
         s.lengths(&s.at.corner_radii, gpui_px(8.0));
         s.lengths(&s.at.padding, gpui_px(16.0));
         s.hsla(s.at.border_color, Theme::alpha(b.theme.border, 0.24));
      });
      manage = b.push_div(
         manage,
         card_text(b, "Manage plugin UI elements", "Allows you to hide buttons you don't like", None),
      );
      push_icon(b, &mut manage, icons::CHEVRON, 20.0, b.theme.text);
      root = b.push_div(
         root,
         b.clickable(manage, Action::OpenPlugin(HIDE_BUTTONS.to_owned())),
      );
   }

   root = super::legal::section(b, root, "Filters", "");
   let kinds = [
      PluginFilter::All,
      PluginFilter::Favorites,
      PluginFilter::Enabled,
      PluginFilter::Disabled,
      PluginFilter::From(Provider::Illegalcord),
      PluginFilter::From(Provider::Equicord),
      PluginFilter::From(Provider::Vencord),
      PluginFilter::From(Provider::Sunbird),
      PluginFilter::New,
   ];
   let kind = Dropdown {
      label:   ui.filter.label(),
      open:    ui.filter_open,
      toggle:  Action::ToggleFilterMenu,
      options: kinds
         .into_iter()
         .map(|filter| (filter.label(), filter == ui.filter, Action::SetFilter(filter)))
         .collect(),
   };
   let tag = Dropdown {
      label:   ui.tag.unwrap_or(ANY_TAG),
      open:    ui.tag_open,
      toggle:  Action::ToggleTagMenu,
      options: [(ANY_TAG, ui.tag.is_none(), Action::SetTag(None))]
         .into_iter()
         .chain(TAGS.iter().map(|&tag| (tag, ui.tag == Some(tag), Action::SetTag(Some(tag)))))
         .collect(),
   };
   let (root, query) = super::page::filters(b, root, search, &[
      ("sunbird-plugin-filter", kind),
      ("legalcord-plugin-tag", tag),
   ]);

   // Those with a star first, as Illegalcord has them.
   let favorites = super::legal::store::load().favorites;
   let mut shown: Vec<&PluginInfo> = plugins
      .iter()
      .filter(|plugin| {
         ui.filter.keeps(plugin)
            && ui.tag.is_none_or(|tag| {
               Facts::of(&plugin.name).is_some_and(|facts| facts.tags().any(|one| one == tag))
            })
            && matches_query(&plugin.name, plugin.header.description.as_deref(), &query)
      })
      .collect();
   shown.sort_by_key(|plugin| !favorites.contains(&plugin.name));
   let part = Part::of(ui, &query, shown.len());
   let cards = part.cut(&shown).iter().map(|plugin| card(b, plugin)).collect();
   let empty = if plugins.is_empty() {
      "Open Plugin Catalog to install plugins."
   } else {
      "No plugins meet the search criteria."
   };
   b.push_div(root, grid(b, "Plugins", cards, empty, Some(&part)))
}

const ANY_TAG: &str = "Filter by Tags";
/// Sunbird's plugin that hides buttons beside the message box.
const HIDE_BUTTONS: &str = "hide-composer-buttons";

/// The plugins the latest version brought.
const NEW: &[&str] = &[
   "ClientIcon", "DiscordCleaner", "FileUpload", "FlattenCopyServerInfo", "GpuBinder", "NoRPC",
   "VoiceButtons", "VoiceMessageTranscriber",
];

pub(super) fn is_new(name: &str) -> bool {
   NEW.contains(&name)
}

/// A half-width card of numbers under their names, with a line between them.
fn count_card(b: &Builder, counts: &[(&str, usize)]) -> RawDiv {
   const CENTER: u8 = 4;
   let mut card = b.h_row(0.0, false);
   b.style_div(&mut card, |s| {
      s.lengths(&s.at.border_widths, gpui_px(1.0));
      s.lengths(&s.at.corner_radii, gpui_px(8.0));
      s.pad_xy(8.0, 14.0);
      s.hsla(s.at.border_color, Theme::alpha(b.theme.border, 0.24));
      s.length(s.at.size[0], fraction(0.5));
      s.length(s.at.min_size[0], gpui_px(0.0));
   });
   #[expect(clippy::cast_precision_loss, reason = "one or two")]
   let share = 1.0 / counts.len() as f32;
   for (at, (label, count)) in counts.iter().enumerate() {
      let mut half = b.v_stack(4.0);
      b.style_div(&mut half, |s| {
         s.set(s.at.align_items, CENTER);
         s.length(s.at.size[0], fraction(share));
         if at > 0 {
            s.length(s.at.border_widths[3], gpui_px(1.0));
            s.hsla(s.at.border_color, Theme::alpha(b.theme.text, 0.8));
         }
      });
      for (text, size, weight) in [(*label, 15.0, 600.0), (count.to_string().as_str(), 22.0, 700.0)] {
         if let Some(line) = b.text_line_weighted(text, b.theme.text, size, Some(weight)) {
            half = b.push_div(half, line);
         }
      }
      card = b.push_div(card, half);
   }
   card
}

/// Shows Sunbird's plugins folder in the file manager. The opener waits for
/// its child, so it runs off Discord's UI thread.
pub(super) fn open_folder() {
   let Some(dir) = phoenix_runtime::state().map(phoenix_runtime::State::plugins_dir) else {
      return;
   };
   std::thread::spawn(move || crate::gpui_theme::open_dir(&dir));
}

/// Copies the plugin list to the clipboard, as there is no save dialog to
/// write it with.
pub(super) fn export_list() {
   let copied = phoenix_runtime::plugin_list::export()
      .map_err(|err| err.to_string())
      .and_then(|json| phoenix_ui_desktop::copy(&json).map_err(|err| err.to_string()));
   match copied {
      Ok(()) => {
         phoenix_ui_desktop::toast(&format!(
            "Copied your plugin list, paste it into {} to share it",
            phoenix_runtime::plugin_list::FILE_NAME
         ));
      },
      Err(err) => {
         log::warn!("sunbird settings: export plugin list: {err}");
         phoenix_ui_desktop::toast(&format!("Export failed: {err}"));
      },
   }
}

/// Applies a plugin list the user picks. The picker and the import's dialog
/// both wait, so it runs off Discord's UI thread.
pub(super) fn import_list() {
   let Some(path) = phoenix_ui_desktop::pick_path(&phoenix_ui_desktop::Pick::PLUGIN_LIST) else {
      return;
   };
   let imported = std::fs::read(&path)
      .map_err(|err| err.to_string())
      .and_then(|bytes| {
         phoenix_runtime::plugin_list::import(&bytes).map_err(|err| err.to_string())
      });
   match imported {
      Ok(Some(done)) => {
         log::info!("sunbird settings: {done}");
         phoenix_ui_desktop::toast(&done.to_string());
         crate::settings::refresh();
      },
      Ok(None) => {},
      Err(err) => {
         log::warn!("sunbird settings: import plugin list: {err}");
         phoenix_ui_desktop::toast(&format!("Import failed: {err}"));
      },
   }
}

/// Icon buttons beside the filter: install, the folder and plugin lists.
fn toolbar_actions(b: &Builder) -> RawDiv {
   let tools = [
      ("LinkPlus", "Install from URL", Action::OpenInstallUrl),
      ("FileUp", "Install from File", Action::InstallFromFile),
      ("Folder", "Open Plugins Folder", Action::OpenPluginsFolder),
      ("Download", "Import Plugin List", Action::ImportPlugins),
      ("Upload", "Export Plugin List", Action::ExportPlugins),
      ("Refresh", "Reload All", Action::ReloadAll),
   ];
   let mut actions = b.h_row(2.0, false);
   for (icon, label, action) in tools {
      let id = format!("sunbird-tool-{icon}");
      if let Some(mut tool) = b.tool_button(&id, icon, label, b.theme.muted, action) {
         b.push_any(&mut actions, &mut tool);
      }
   }
   actions
}

/// HSLA red for a plugin whose patch this Discord build lacks.
const BROKEN: [f32; 4] = [0.0, 0.85, 0.68, 1.0];

/// A plugin's card: its name, description and desktop support on the left,
/// the gear or info icon and its switch on the right.
fn card(b: &Builder, plugin: &PluginInfo) -> RawDiv {
   let mut desc = plugin.header.description.clone().unwrap_or_default();
   // The modal shows the whole error; a stack trace would stretch the card.
   if let Some(err) = plugin.state.error().and_then(|err| err.lines().next()) {
      if !desc.is_empty() {
         desc.push_str(" · ");
      }
      desc.push_str("Error: ");
      desc.push_str(err);
   }
   let broken = plugin.state.is_on() && !crate::holds::missing(&plugin.name).is_empty();
   let badge = if broken {
      b.chip("Broken on this Discord build", BROKEN, 0.14)
   } else {
      b.compat_badge(DesktopCompat::of(&plugin.name, &plugin.header.platform))
   };
   let mut controls = b.h_row(8.0, false);
   if is_new(&plugin.name)
      && let Some(mut tag) = b.text_line_weighted("NEW", [0.0, 0.0, 1.0, 1.0], 11.0, Some(700.0))
   {
      b.style_div(&mut tag, |s| {
         s.pad_xy(7.0, 0.0);
         s.lengths(&s.at.corner_radii, gpui_px(8.0));
         s.solid_background(b.theme.danger);
      });
      controls = b.push_div(controls, tag);
   }
   if let Some(mut icon) = source_icon(b, &plugin.name, "plugin") {
      b.push_any(&mut controls, &mut icon);
   }
   let (svg, fallback, label) = if plugin.settings.is_empty() {
      (INFO_SVG, "i", "Info")
   } else {
      (GEAR_SVG, "\u{2699}", "Settings")
   };
   if let Some(mut icon) = b.icon_button(
      &format!("sunbird-plugin-open-{}", plugin.name),
      svg,
      fallback,
      label,
      Action::OpenPlugin(plugin.name.clone()),
   ) {
      b.push_any(&mut controls, &mut icon);
   }
   // A plugin this platform cannot run has nothing to switch.
   if plugin.state.supported() {
      controls = b.push_div(
         controls,
         b.switch_row(
            &format!("sunbird-plugin-{}", plugin.name),
            "",
            None,
            plugin.state.is_on(),
            Action::TogglePlugin(plugin.name.clone()),
         ),
      );
   }
   titled(b, &plugin.name, &desc, badge, controls)
}

/// A half-width card as Illegalcord has them: the name and `controls` on one line, then what it does
/// over the whole width, then any `badge`.
fn titled(b: &Builder, name: &str, desc: &str, badge: Option<RawDiv>, controls: RawDiv) -> RawDiv {
   let (Some(mut title), Some(line)) = (
      b.text_line_weighted(name, b.theme.text, 16.0, Some(700.0)),
      b.text_line(desc, b.theme.text, 13.0),
   ) else {
      return frame(b, card_text(b, name, desc, badge), controls);
   };
   b.style_div(&mut title, |s| {
      s.length(s.at.min_size[0], gpui_px(0.0));
      s.float(s.at.flex_shrink, 1.0);
   });
   let mut controls = controls;
   b.style_div(&mut controls, |s| s.float(s.at.flex_shrink, 0.0));
   let mut card = b.v_stack(7.0);
   b.style_div(&mut card, |s| {
      s.lengths(&s.at.border_widths, gpui_px(1.0));
      s.lengths(&s.at.corner_radii, gpui_px(8.0));
      s.lengths(&s.at.padding, gpui_px(12.0));
      s.hsla(s.at.border_color, Theme::alpha(b.theme.border, 0.24));
      s.solid_background(Theme::alpha(b.theme.text, 0.03));
      s.length(s.at.size[0], fraction(0.5));
      s.length(s.at.min_size[0], gpui_px(0.0));
   });
   let head = b.push_div(b.push_div(b.h_row(8.0, true), title), controls);
   card = b.push_div(b.push_div(card, head), line);
   match badge {
      Some(badge) => b.push_div(card, badge),
      None => card,
   }
}

/// The mark of the mod plugin `name` comes from, with its name as a tooltip:
/// the mod's own picture, or its first letter where pictures can't be drawn.
/// `place` tells the same plugin's marks on two tabs apart.
pub(super) fn source_icon(b: &Builder, name: &str, place: &str) -> Option<super::RawAnyElement> {
   const SIDE: f32 = 18.0;
   let provider = Provider::of(name);
   let picture = provider
      .picture()
      .and_then(|url| super::image_any(url, SIDE, SIDE, 4.0));
   let cell = if let Some(mut picture) = picture {
      let mut cell = b.raw_div();
      b.style_div(&mut cell, |s| {
         s.length(s.at.size[0], gpui_px(SIDE));
         s.length(s.at.size[1], gpui_px(SIDE));
      });
      b.push_any(&mut cell, &mut picture).then_some(cell)?
   } else {
      b.chip(provider.name().get(..1)?, b.theme.muted, 0.16)?
   };
   crate::composer::buttons::with_tooltip(
      cell,
      &format!("legalcord-source-{place}-{name}"),
      provider.tooltip(),
   )
}

/// A card's name over its description, with `badge` under them.
pub(super) fn card_text(b: &Builder, name: &str, desc: &str, badge: Option<RawDiv>) -> RawDiv {
   let mut text = b.v_stack(6.0);
   // The styled lines need optional symbols; a build without them still names
   // the plugin and shows its description through the required text block.
   match (
      b.text_line_weighted(name, b.theme.text, 15.0, Some(600.0)),
      b.text_line(desc, b.theme.muted, 13.0),
   ) {
      (Some(title), Some(line)) => {
         text = b.push_div(text, title);
         text = b.push_div(text, line);
      },
      _ => text = b.push_div(text, b.text_block(name, desc)),
   }
   match badge {
      Some(badge) => b.push_div(text, badge),
      None => text,
   }
}

/// Which cards of a long list show. Discord draws a settings page anew at every scroll step, so a
/// page with all of them is slow. Illegalcord draws 36 at a time for the same reason.
pub(super) struct Part {
   at:    usize,
   total: usize,
   query: String,
}

impl Part {
   const SIZE: usize = 20;

   /// The page `ui` is on, or the first one once the search has changed.
   pub(super) fn of(ui: &UiState, query: &str, total: usize) -> Self {
      let at = if ui.cards.1 == query { ui.cards.0 } else { 0 };
      Self {
         at: at.min(Self::pages(total) - 1),
         total,
         query: query.to_owned(),
      }
   }

   const fn pages(total: usize) -> usize {
      if total == 0 { 1 } else { total.div_ceil(Self::SIZE) }
   }

   pub(super) fn cut<'list, T>(&self, all: &'list [T]) -> &'list [T] {
      let from = (self.at * Self::SIZE).min(all.len());
      &all[from..(from + Self::SIZE).min(all.len())]
   }

   /// Buttons to the pages before and after, when there is more than one. `place` tells those over
   /// the cards from those under them.
   fn buttons(&self, b: &Builder, place: &str) -> Option<RawDiv> {
      let pages = Self::pages(self.total);
      if pages < 2 {
         return None;
      }
      let go = |at: usize| Action::SetCards(at, self.query.clone());
      let mut row = b.h_row(8.0, false);
      let before = (self.at + pages - 1) % pages;
      row = b.push_button(row, &format!("legalcord-{place}-before"), "Previous", BtnVariant::Secondary, BtnSize::Small, go(before));
      if let Some(line) = b.text_line(&format!("Page {} of {pages}", self.at + 1), b.theme.muted, 13.0) {
         row = b.push_div(row, line);
      }
      let after = (self.at + 1) % pages;
      Some(b.push_button(row, &format!("legalcord-{place}-after"), "Next", BtnVariant::Secondary, BtnSize::Small, go(after)))
   }
}

/// `title` and its count over `cards`, two to a row and as tall as the tallest in their row, or
/// `empty` when there are none. `part` says which of a longer list the cards are.
pub(super) fn grid(
   b: &Builder,
   title: &str,
   cards: Vec<RawDiv>,
   empty: &str,
   part: Option<&Part>,
) -> RawDiv {
   const ALIGN_STRETCH: u8 = 6;
   const JUSTIFY_CENTER: u8 = 4;
   let mut body = b.v_stack(10.0);
   let mut head = b.h_row(12.0, true);
   let total = part.map_or(cards.len(), |part| part.total);
   if let Some(label) = b.text_line_weighted(
      &format!("{title} ({total})"),
      b.theme.text,
      16.0,
      Some(600.0),
   ) {
      head = b.push_div(head, label);
   }
   if let Some(buttons) = part.and_then(|part| part.buttons(b, "top")) {
      head = b.push_div(head, buttons);
   }
   body = b.push_div(body, head);
   if cards.is_empty() {
      let mut message = b.card(8.0, 16.0, 8.0, 0.18);
      message = b.push_div(message, b.text_block("Nothing here", empty));
      return b.push_div(body, message);
   }
   let mut rows = b.v_stack(16.0);
   let mut cards = cards.into_iter();
   while let Some(first) = cards.next() {
      let mut row = b.h_row(16.0, false);
      b.style_div(&mut row, |s| s.set(s.at.align_items, ALIGN_STRETCH));
      row = b.push_div(row, first);
      if let Some(second) = cards.next() {
         row = b.push_div(row, second);
      } else {
         // An empty half keeps a lone last card as wide as the others.
         let mut spacer = b.raw_div();
         b.style_div(&mut spacer, |s| {
            s.length(s.at.size[0], fraction(0.5));
            s.float(s.at.flex_shrink, 0.0);
         });
         row = b.push_div(row, spacer);
      }
      rows = b.push_div(rows, row);
   }
   body = b.push_div(body, rows);
   match part.and_then(|part| part.buttons(b, "end")) {
      Some(buttons) => {
         let mut end = b.h_row(0.0, false);
         b.style_div(&mut end, |s| s.set(s.at.justify_content, JUSTIFY_CENTER));
         b.push_div(body, b.push_div(end, buttons))
      },
      None => body,
   }
}

/// A half-width card: `body` on the left, `controls` on the right.
pub(super) fn frame(b: &Builder, body: RawDiv, controls: RawDiv) -> RawDiv {
   const ALIGN_START: u8 = 2;
   const JUSTIFY_SPACE_BETWEEN: u8 = 6;
   let mut card = chain(b.sym.div_flex, b.raw_div());
   b.style_div(&mut card, |s| {
      s.lengths(&s.at.gap, gpui_px(12.0));
      s.set(s.at.align_items, ALIGN_START);
      s.set(s.at.justify_content, JUSTIFY_SPACE_BETWEEN);
      s.lengths(&s.at.border_widths, gpui_px(1.0));
      s.lengths(&s.at.corner_radii, gpui_px(10.0));
      s.lengths(&s.at.padding, gpui_px(14.0));
      s.hsla(s.at.border_color, Theme::alpha(b.theme.border, 0.24));
      // A faint tint of the text color lifts the card off whatever the theme
      // paints behind it, where a solid surface gray clashed with dark themes.
      s.solid_background(Theme::alpha(b.theme.text, 0.03));
      s.length(s.at.size[0], fraction(0.5));
      // Flex items keep their content's width unless allowed below it, which
      // pushed the pair past the page and the text past the controls.
      s.length(s.at.min_size[0], gpui_px(0.0));
   });
   let mut body = body;
   b.style_div(&mut body, |s| {
      s.length(s.at.min_size[0], gpui_px(0.0));
      s.float(s.at.flex_shrink, 1.0);
   });
   card = b.push_div(card, body);
   let mut controls = controls;
   b.style_div(&mut controls, |s| s.float(s.at.flex_shrink, 0.0));
   b.push_div(card, controls)
}
