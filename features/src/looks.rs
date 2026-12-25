//! Themes, fonts, folder pictures and the row of pinned channels.

use std::any::Any;

use command_core::{css, proto, reading};

use crate::{
    catalog::F,
    net,
    pages::{self, Act, Item},
    state::{self, ids, on, text, with, word},
    sunbird::plugin::{
        appearance::{self, Look, LookError},
        host,
        json::Value,
        ui::{self, Align, Button, ButtonStyle, Component, Node, Space, Stack},
    },
};

const LIBRARY: &str = "https://themes.equicord.org/api/themes";
/// Tags of the pinned channels' buttons.
pub const TABS: u32 = 50_000;

fn said(result: Result<Look, LookError>) -> Option<Look> {
    match result {
        Ok(look) => Some(look),
        Err(LookError::NotOnThisPlatform) => {
            ui::toast("Themes and fonts can't be changed here");
            None
        }
        Err(LookError::Failed(why)) => {
            ui::toast(&format!("That look wasn't applied: {why}"));
            None
        }
    }
}

/// Applies every look that is on, dropping the ones before.
pub fn apply() {
    let old = with(|state| (std::mem::take(&mut state.looks), state.library_look.take()));
    drop(old);
    let mut looks = Vec::new();
    #[cfg(plugin = "ClientTheme")]
    {
        match reading::hex(&text(F::ClientTheme, "color")) {
            Some(color) => looks.extend(said(appearance::theme_css(&css::from_color(color)))),
            None => ui::toast("Client Theme's color should look like #313338"),
        }
    }
    #[cfg(plugin = "FontLoader")]
    {
        let (main, mono) = (text(F::FontLoader, "main"), text(F::FontLoader, "mono"));
        if !main.trim().is_empty() || !mono.trim().is_empty() {
            looks.extend(said(appearance::set_fonts(main.trim(), mono.trim())));
        }
    }
    let library = if is!(ThemeLibrary) { state::kept("library_css").and_then(|css| css.text()).and_then(|css| said(appearance::theme_css(&css))) } else { None };
    with(|state| {
        state.looks = looks;
        state.library_look = library;
    });
}

/// QuickThemeSwitcher: the theme after the current one in the themes folder.
pub fn next_theme() {
    match appearance::themes() {
        Ok(themes) if !themes.is_empty() => {
            let turn = with(|state| {
                let turn = state.turn.entry(F::QuickThemeSwitcher).or_default();
                *turn += 1;
                (*turn - 1) % themes.len()
            });
            let theme = &themes[turn];
            if let Some(look) = said(appearance::apply_theme(&theme.file)) {
                let old = with(|state| state.library_look.replace(look));
                drop(old);
                ui::toast(&theme.name);
            }
        }
        Ok(_) => ui::toast("Your themes folder is empty"),
        Err(_) => ui::toast("Themes can't be changed here"),
    }
}

/// ThemeLibrary's page.
pub async fn library() {
    ui::toast("Loading the theme library");
    let list = match net::web_json(LIBRARY).await {
        Ok(list) => list,
        Err(why) => return ui::toast(&format!("The theme library can't be loaded: {why}")),
    };
    let chosen = text(F::ThemeLibrary, "chosen");
    let mut items = vec![Item::Row(
        "Only a theme's colors apply. Discord Phoenix isn't a web page, so its layout and pictures can't.".to_owned(),
        vec![("Remove Theme", Act::NoTheme)],
    )];
    for theme in list.items() {
        if word(&theme, "type").as_deref() != Some("theme") {
            continue;
        }
        let (Some(id), Some(name)) = (theme.get("id").and_then(|id| id.text().or_else(|| Some(id.to_text()))), word(&theme, "name")) else { continue };
        let by = theme.get("author").map(|author| author.items().into_iter().next().unwrap_or(author)).and_then(|author| word(&author, "discord_name")).map(|by| format!(" by {by}")).unwrap_or_default();
        let now = if id == chosen { " (applied)" } else { "" };
        items.push(Item::Row(format!("{name}{by}{now}"), vec![("Apply", Act::Theme(id))]));
    }
    pages::open("Theme Library", items);
}

/// `content` and what it imports, imports first, as CSS puts them.
async fn sheets(content: String) -> Vec<String> {
    let mut all = vec![content.clone()];
    let mut waiting: Vec<(String, u32)> = css::imports(&content).iter().filter_map(|link| css::resolved(link, "")).map(|link| (link, 1)).collect();
    let mut seen = Vec::new();
    while let Some((link, depth)) = waiting.pop() {
        if seen.len() >= 12 || seen.contains(&link) || link.contains("fonts.googleapis.com") {
            continue;
        }
        seen.push(link.clone());
        let Ok(sheet) = net::download(&link).await else { continue };
        let sheet = String::from_utf8_lossy(&sheet).into_owned();
        if depth < 3 {
            waiting.extend(css::imports(&sheet).iter().filter_map(|inner| css::resolved(inner, &link)).map(|inner| (inner, depth + 1)));
        }
        all.insert(0, sheet);
    }
    all
}

pub async fn choose(id: &str) {
    let list = match net::web_json(LIBRARY).await {
        Ok(list) => list,
        Err(why) => return ui::toast(&format!("The theme can't be loaded: {why}")),
    };
    let same = |theme: &Value| theme.get("id").is_some_and(|known| known.text().unwrap_or_else(|| known.to_text()) == id);
    let Some(theme) = list.items().into_iter().find(same) else { return ui::toast("The library no longer has that theme") };
    let name = word(&theme, "name").unwrap_or_default();
    let content = word(&theme, "content").and_then(|content| reading::unbase64(content.trim()));
    let Some(content) = content.map(|content| String::from_utf8_lossy(&content).into_owned()) else { return ui::toast("That theme can't be read") };
    let Some(css) = css::variables(&sheets(content).await, false) else { return ui::toast(&format!("{name} sets no colors, so there is nothing to apply")) };
    let old = with(|state| state.library_look.take());
    drop(old);
    let Some(look) = said(appearance::theme_css(&css)) else { return };
    with(|state| state.library_look = Some(look));
    state::keep("library_css", &state::quoted(&css));
    state::choose_text(F::ThemeLibrary, "chosen", id);
    ui::toast(&format!("Applied the colors of {name}"));
}

pub fn unchoose() {
    let old = with(|state| state.library_look.take());
    drop(old);
    state::keep("library_css", "null");
    state::choose_text(F::ThemeLibrary, "chosen", "");
    ui::toast("Theme removed");
}

/// CustomFolderIcons.
pub async fn folders() {
    let old = with(|state| std::mem::take(&mut state.folder_icons));
    drop(old);
    if !is!(CustomFolderIcons) {
        return;
    }
    let Some(settings) = crate::live::settings().await else { return };
    let all = text(F::CustomFolderIcons, "icons");
    let folders = proto::folders(&settings);
    for (name, url) in all.lines().filter_map(|line| line.split_once('=')) {
        for (id, _) in folders.iter().filter(|(_, folder)| folder.eq_ignore_ascii_case(name.trim())) {
            match ui::set_folder_icon(*id, url.trim()) {
                Ok(icon) => with(|state| state.folder_icons.push(icon)),
                Err(_) => ui::toast(&format!("The picture for {} can't be used", name.trim())),
            }
        }
    }
}

/// ChannelTabs: the row of buttons over the chat.
pub async fn tabs() {
    let old = with(|state| std::mem::take(&mut state.tabs));
    drop(old);
    if !is!(ChannelTabs) {
        return;
    }
    let ids = ids(F::ChannelTabs, "ids");
    let mut parts: Vec<Box<dyn Any>> = Vec::new();
    let row = Component::Row(Stack { gap: Space::Xs, align: Align::Center, wrap: false });
    let Ok(root) = Node::create(0, &row) else { return };
    for (at, id) in ids.iter().take(12).enumerate() {
        let name = state::short(&state::channel(*id).await.0, 20);
        let button = Button { label: name, icon: None, style: ButtonStyle::Ghost, active: false, disabled: false };
        if let Ok(button) = Node::create(TABS + at as u32, &Component::Button(button)) {
            root.insert(&button, None);
            parts.push(Box::new(button));
        }
    }
    match ui::mount(sunbird_sdk::Slot::HeaderActions.name(), &root) {
        Ok(mounted) => parts.push(Box::new(mounted)),
        Err(why) => state::warn(&format!("tabs: {why:?}")),
    }
    parts.push(Box::new(root));
    with(|state| {
        state.tabs = parts;
        state.tab_ids = ids;
    });
}

pub async fn open_tab(at: u32) {
    let Some(channel) = with(|state| state.tab_ids.get(at as usize).copied()) else { return };
    let guild = net::column(&format!("SELECT substr(k, 1, 20) FROM channels WHERE k LIKE '%{channel:020}'"), &[]).await.unwrap_or_default();
    state::go(guild.first().and_then(|guild| guild.parse().ok()), channel, None);
}

/// Loads the scam list and anything else fetched at the start.
pub async fn started() {
    host::sleep(1000).await;
    #[cfg(plugin = "ScamLinkDetector")]
    if with(|state| state.scams.is_empty()) {
        crate::live::learn_scams().await;
    }
}
