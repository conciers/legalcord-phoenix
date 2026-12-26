//! Pages, panels, rows and commands of the plugins that came last.

#![allow(unused)]

use command_core::{proto, reading, sekai};

use crate::{
    catalog::F,
    net,
    pages::{self, Act, Item},
    sunbird::plugin::{
        discord_write::{VoiceAction, WriteMethod, voice},
        entities::Message,
        host,
        json::Value,
        messages::composer_text,
        types::Icon,
        ui::{self, Button, ButtonStyle, Component, FloatingPanel, Image, Input, InputStyle, Node, PanelHeight, PanelWidth, Scroll, Space, Stack, Align, Text, TextStyle},
    },
    state::{self, flag, id, kept, list, number, short, shown, text, with, word},
};

type Done = Result<(), String>;

/// Tags of these plugins' panels.
pub const FIRST: u32 = 41_000;
pub const LAST: u32 = 41_999;
const SAY: u32 = 41_001;
const MUTE: u32 = 41_002;
const DEAFEN: u32 = 41_003;
const HANG_UP: u32 = 41_004;
const PREVIOUS: u32 = 41_005;
const PLAY: u32 = 41_006;
const NEXT: u32 = 41_007;
const PANEL: u32 = 41_000;

fn made(node: Result<Node, ui::UiError>) -> Result<Node, String> {
    node.map_err(|why| format!("That can't be shown here: {why:?}"))
}

fn words(value: &str, style: TextStyle) -> Component {
    Component::Text(Text { value: value.to_owned(), style, color: None })
}

fn button(tag: u32, label: &str, icon: &str) -> Result<Node, String> {
    made(Node::create(tag, &Component::Button(Button { label: label.to_owned(), icon: Some(Icon::Mana(icon.to_owned())), style: ButtonStyle::Icon, active: false, disabled: false })))
}

const fn floating(width: f32) -> FloatingPanel {
    FloatingPanel { at: None, minimized: false, drag_anywhere: false, minimizable: true, closable: true, max_height: PanelHeight::Standard, width: PanelWidth::Fixed(width), min_width: None, max_width: None }
}

/// A floating panel, and the parts that change while it is open.
#[derive(Default)]
pub struct Floating {
    pub channel: u64,
    mounted: Option<ui::Mounted>,
    nodes: Vec<Node>,
    lines: Vec<Node>,
}

pub fn dismissed(tag: u32) {
    if tag == PANEL {
        drop(with(|state| std::mem::take(&mut state.floating)));
    }
}

// SidebarChat.

#[cfg(plugin = "SidebarChat")]
fn said(message: &Value) -> String {
    let who = message.get("author").and_then(|author| shown(&author)).unwrap_or_default();
    let mut text = word(message, "content").unwrap_or_default();
    for file in list(message, "attachments") {
        text.push_str(&format!(" [{}]", word(&file, "filename").unwrap_or_default()));
    }
    format!("{who}: {}", if text.trim().is_empty() { "(no text)" } else { text.trim() })
}

/// Opens `channel` in a small window over Discord.
#[cfg(plugin = "SidebarChat")]
pub async fn beside(channel: u64) -> Done {
    let messages = net::read(&format!("/channels/{channel}/messages?limit=30")).await?;
    let (name, _) = state::channel(channel).await;
    let root = made(Node::create(PANEL, &Component::Column(Stack { gap: Space::Sm, align: Align::Stretch, wrap: false })))?;
    let scroll = made(Node::create(0, &Component::Column(Stack { gap: Space::Xs, align: Align::Stretch, wrap: false })))?;
    let mut lines = Vec::new();
    for message in messages.items().iter().rev() {
        let line = made(Node::create(0, &words(&said(message), TextStyle::Body)))?;
        scroll.insert(&line, None);
        lines.push(line);
    }
    let input = made(Node::create(SAY, &Component::Input(Input { initial: String::new(), placeholder: "Message, Enter sends".to_owned(), style: InputStyle::Plain, multiline: false })))?;
    root.insert(&scroll, None);
    root.insert(&input, None);
    let panel = FloatingPanel { max_height: PanelHeight::Fixed(420.0), ..floating(340.0) };
    let mounted = ui::open_floating_panel(&if name.is_empty() { "Chat".to_owned() } else { format!("#{name}") }, panel, &root, None).map_err(|why| format!("The window can't open: {why:?}"))?;
    let new = Floating { channel, mounted: Some(mounted), nodes: vec![scroll, input, root], lines };
    drop(with(|state| std::mem::replace(&mut state.floating, new)));
    Ok(())
}

/// A new message, for the chat that is open beside.
#[cfg(plugin = "SidebarChat")]
pub fn arrived(message: &Value) {
    let old = with(|state| {
        let open = &mut state.floating;
        if open.mounted.is_none() || id(message, "channel_id") != Some(open.channel) {
            return None;
        }
        let line = Node::create(0, &words(&said(message), TextStyle::Body)).ok()?;
        open.nodes[0].insert(&line, None);
        open.lines.push(line);
        if open.lines.len() <= 60 {
            return None;
        }
        let first = open.lines.remove(0);
        open.nodes[0].remove(&first);
        Some(first)
    });
    drop(old);
}

// IllegalcordDynamicIsland.

#[cfg(plugin = "IllegalcordDynamicIsland")]
fn status() -> String {
    let since = with(|state| state.voices.get(&state::me()).map(|voice| voice.channel));
    let call = match since {
        Some(channel) => {
            let name = with(|state| state.channels.get(&channel).map(|(name, _)| name.clone())).unwrap_or_default();
            let people = with(|state| state.voices.values().filter(|voice| voice.channel == channel).count());
            format!("🔊 {name}, {people} here")
        }
        None => "Not in a call".to_owned(),
    };
    match with(|state| state.view.get("island").cloned()) {
        Some(last) => format!("{call}\n💬 {last}"),
        None => call,
    }
}

#[cfg(plugin = "IllegalcordDynamicIsland")]
pub fn island() -> Done {
    let root = made(Node::create(PANEL, &Component::Column(Stack { gap: Space::Sm, align: Align::Center, wrap: false })))?;
    let line = made(Node::create(0, &words(&status(), TextStyle::Label)))?;
    let row = made(Node::create(0, &Component::Row(Stack { gap: Space::Xs, align: Align::Center, wrap: false })))?;
    root.insert(&line, None);
    root.insert(&row, None);
    let mut nodes = vec![line, row, root];
    let mut parts = Vec::new();
    if flag(F::IllegalcordDynamicIsland, "voice") {
        parts.extend([(MUTE, "Mute", "Microphone"), (DEAFEN, "Deafen", "Headphones"), (HANG_UP, "Leave the call", "PhoneHangUp")]);
    }
    if flag(F::IllegalcordDynamicIsland, "music") {
        parts.extend([(PREVIOUS, "Previous", "SkipBackward"), (PLAY, "Play or pause", "Play"), (NEXT, "Next", "SkipForward")]);
    }
    for (tag, label, icon) in parts {
        let part = button(tag, label, icon)?;
        nodes[1].insert(&part, None);
        nodes.push(part);
    }
    let panel = FloatingPanel { drag_anywhere: true, max_height: PanelHeight::Fit, ..floating(280.0) };
    let mounted = ui::open_floating_panel("Island", panel, &nodes[2], None).map_err(|why| format!("The island can't open: {why:?}"))?;
    drop(with(|state| std::mem::replace(&mut state.floating, Floating { channel: 0, mounted: Some(mounted), nodes, lines: vec![] })));
    Ok(())
}

#[cfg(plugin = "IllegalcordDynamicIsland")]
pub fn island_changed(last: Option<String>) {
    if let Some(last) = last.filter(|_| flag(F::IllegalcordDynamicIsland, "messages")) {
        with(|state| state.view.insert("island", last));
    }
    let now = words(&status(), TextStyle::Label);
    with(|state| if let Some(line) = state.floating.nodes.first() { let _ = line.update(&now); });
}

/// A button or box of a panel.
pub async fn pressed(tag: u32, typed: Option<String>) -> Done {
    match (tag, typed) {
        #[cfg(plugin = "SidebarChat")]
        (SAY, Some(typed)) if !typed.trim().is_empty() => {
            let channel = with(|state| state.floating.channel);
            net::post_message(channel, typed.trim()).await?;
            with(|state| if let Some(input) = state.floating.nodes.get(1) { input.set_input("") });
        }
        #[cfg(plugin = "IllegalcordDynamicIsland")]
        (MUTE | DEAFEN | HANG_UP, _) => {
            let action = match tag {
                MUTE => VoiceAction::ToggleMute,
                DEAFEN => VoiceAction::ToggleDeafen,
                _ => VoiceAction::Leave,
            };
            voice(action).await?;
        }
        #[cfg(plugin = "IllegalcordDynamicIsland")]
        (PREVIOUS..=NEXT, _) => {
            let key = ["previous", "play", "next"][(tag - PREVIOUS) as usize];
            crate::extra::media(key);
        }
        _ => {}
    }
    Ok(())
}

// DraftNavigator.

/// Notes what stands in the message box, once a beat.
#[cfg(plugin = "DraftNavigator")]
pub fn draft() {
    let place = ui::current_place();
    let (Some(channel), Some(typed)) = (place.channel, composer_text()) else { return };
    let typed = typed.trim().to_owned();
    let changed = with(|state| {
        let old = state.drafts.get(&channel).map(|(_, text)| text.as_str()).unwrap_or_default();
        if old == typed {
            return false;
        }
        if typed.is_empty() { state.drafts.remove(&channel) } else { state.drafts.insert(channel, (place.guild.unwrap_or(0), typed)) };
        true
    });
    if changed {
        let all: Vec<String> = with(|state| state.drafts.iter().map(|(channel, (guild, text))| format!("\"{channel}\":[\"{guild}\",{}]", state::quoted(text))).collect());
        state::keep("drafts", &format!("{{{}}}", all.join(",")));
    }
}

#[cfg(plugin = "DraftNavigator")]
pub fn load_drafts() {
    let all = kept("drafts").map(|all| all.entries()).unwrap_or_default();
    let all = all.into_iter().filter_map(|(channel, draft)| Some((channel.parse().ok()?, (draft.items().first()?.unsigned()?, draft.items().get(1)?.text()?))));
    let all = all.collect();
    with(|state| state.drafts = all);
}

#[cfg(plugin = "DraftNavigator")]
pub async fn drafts(search: &str) {
    let search = search.to_lowercase();
    let all: Vec<(u64, (u64, String))> = with(|state| state.drafts.iter().map(|(channel, draft)| (*channel, draft.clone())).collect());
    let mut items = Vec::new();
    for (channel, (guild, typed)) in all {
        let (name, _) = state::channel(channel).await;
        if typed.to_lowercase().contains(&search) || name.to_lowercase().contains(&search) {
            items.push(Item::Row(format!("{name}: {}", short(&typed, 200)), vec![("Open", Act::Go(Some(guild).filter(|guild| *guild != 0), channel, None)), ("Copy", Act::Copy(typed))]));
        }
    }
    if items.is_empty() {
        items.push(Item::Line("No unsent drafts. What you leave in a message box shows here".to_owned()));
    }
    pages::open("Drafts", items);
}

// FrequentQuickSwitcher.

#[cfg(plugin = "FrequentQuickSwitcher")]
pub async fn frequent(search: &str) -> Done {
    let search = search.to_lowercase();
    let json = net::read("/users/@me/settings-proto/2").await?;
    let bytes = word(&json, "settings").and_then(|text| reading::unbase64(&text)).ok_or("Discord's list of channels can't be read")?;
    let mut items = Vec::new();
    for (channel, uses) in proto::frequent(&bytes).into_iter().take(80) {
        let (name, _) = state::channel(channel).await;
        // Servers are in the list as well, and have no channel's name.
        if name.is_empty() || !name.to_lowercase().contains(&search) {
            continue;
        }
        let guild = state::channel_guild(channel).await;
        let place = match guild {
            Some(guild) => format!("{name}, in {}", state::guild_name(guild).await),
            None => name,
        };
        items.push(Item::Row(format!("{place} ({uses})"), vec![("Go", Act::Go(guild, channel, None))]));
        if items.len() == 20 {
            break;
        }
    }
    if items.is_empty() {
        items.push(Item::Line("None of your most used channels has that in its name".to_owned()));
    }
    pages::open("Your most used channels", items);
    Ok(())
}

// DragFavoriteEmotes.

#[cfg(plugin = "DragFavoriteEmotes")]
async fn favorites() -> Result<Vec<String>, String> {
    let json = net::read("/users/@me/settings-proto/2").await?;
    let bytes = word(&json, "settings").and_then(|text| reading::unbase64(&text)).ok_or("Your favorite emojis can't be read")?;
    Ok(proto::favorites(&bytes))
}

#[cfg(plugin = "DragFavoriteEmotes")]
pub async fn arrange() -> Done {
    let all = favorites().await?;
    if all.is_empty() {
        return Err("You have no favorite emojis".to_owned());
    }
    let picked = with(|state| state.view.get("emote").cloned());
    let mut items = vec![Item::Line(if picked.is_some() { "Now press the one it should go before" } else { "Press the one to move" }.to_owned())];
    let label = if picked.is_some() { "Put Before" } else { "Move" };
    let (own, plain): (Vec<&String>, Vec<&String>) = all.iter().partition(|emoji| emoji.parse::<u64>().is_ok());
    let picture = |emoji: &String| (format!("https://cdn.discordapp.com/emojis/{emoji}.webp?size=96"), label, Act::Tab("emote", emoji.clone()));
    items.push(Item::Pictures(own.into_iter().map(picture).collect()));
    items.extend(plain.into_iter().map(|emoji| Item::Row(format!(":{emoji}:"), vec![(label, Act::Tab("emote", emoji.clone()))])));
    items.push(Item::Row("In order".to_owned(), vec![("Put Last", Act::Tab("emote", String::new()))]));
    pages::open("Favorite emojis", items);
    Ok(())
}

// Rows and commands.

pub async fn act(what: &str, arg: String) -> Done {
    match what {
        #[cfg(plugin = "DragFavoriteEmotes")]
        "emote" => {
            match with(|state| state.view.remove("emote")) {
                None if arg.is_empty() => return Err("Press an emoji first".to_owned()),
                None => drop(with(|state| state.view.insert("emote", arg))),
                Some(moved) => {
                    let mut all = favorites().await?;
                    all.retain(|emoji| *emoji != moved);
                    let at = all.iter().position(|emoji| *emoji == arg).unwrap_or(all.len());
                    all.insert(at, moved);
                    let body = format!("{{\"settings\":\"{}\"}}", reading::base64(&proto::only_favorites(&all)));
                    net::write(WriteMethod::Patch, "/users/@me/settings-proto/2".to_owned(), Some(body)).await?;
                }
            }
            arrange().await?;
        }
        #[cfg(plugin = "HideServers")]
        "show" => {
            let guild: u64 = arg.parse().unwrap_or(0);
            with(|state| state.hidden.remove(&guild));
            keep_hidden();
            hidden();
            ui::toast("It comes back when Discord starts again");
        }
        #[cfg(plugin = "SoundPad")]
        "sound" if arg.is_empty() => crate::extra::quiet(),
        #[cfg(plugin = "SoundPad")]
        "sound" => crate::extra::play_file(&arg)?,
        #[cfg(plugin = "SekaiStickers")]
        "sekai" => {
            ui::copy(&format!("/sekai character:{arg} text:"));
            ui::toast(&format!("Now type /sekai and choose {arg}. The command is copied"));
        }
        _ => {}
    }
    Ok(())
}

#[cfg(plugin = "HideServers")]
fn keep_hidden() {
    let all: Vec<String> = with(|state| state.hidden.iter().map(|(guild, name)| format!("\"{guild}\":{}", state::quoted(name))).collect());
    state::keep("hidden", &format!("{{{}}}", all.join(",")));
}

#[cfg(plugin = "HideServers")]
pub fn load_hidden() {
    let all = kept("hidden").map(|all| all.entries()).unwrap_or_default().into_iter().filter_map(|(guild, name)| Some((guild.parse().ok()?, name.text()?))).collect();
    with(|state| state.hidden = all);
}

#[cfg(plugin = "HideServers")]
pub async fn hide(guild: u64) -> Done {
    let name = state::guild_name(guild).await;
    with(|state| state.hidden.insert(guild, name));
    keep_hidden();
    crate::sunbird::plugin::rewrite::enqueue("GUILD_DELETE", &format!("{{\"id\":\"{guild}\"}}")).map_err(|_| "It is gone when Discord starts again")?;
    ui::toast("Hidden. /hidden-servers brings it back");
    Ok(())
}

#[cfg(plugin = "HideServers")]
pub fn hidden() {
    let all: Vec<(u64, String)> = with(|state| state.hidden.iter().map(|(guild, name)| (*guild, name.clone())).collect());
    let mut items: Vec<Item> = all.into_iter().map(|(guild, name)| Item::Row(name, vec![("Show", Act::Tab("show", guild.to_string()))])).collect();
    if items.is_empty() {
        items.push(Item::Line("You hide no servers".to_owned()));
    }
    pages::open("Hidden servers", items);
}

/// The sound files to play into a call.
#[cfg(plugin = "SoundPad")]
pub fn sounds() {
    let all = text(F::SoundPad, "sounds");
    let mut items: Vec<Item> = all.lines().filter_map(|line| {
        let path = line.trim().trim_matches('"');
        let name = path.rsplit(['\\', '/']).next().filter(|name| !name.is_empty())?;
        Some(Item::Row(name.trim_end_matches(".wav").to_owned(), vec![("Play", Act::Tab("sound", path.to_owned()))]))
    }).collect();
    if items.is_empty() {
        items.push(Item::Line("Put your WAV files in SoundPad's settings, one path per line".to_owned()));
    } else {
        items.push(Item::Row("Everything that plays".to_owned(), vec![("Stop", Act::Tab("sound", String::new()))]));
    }
    pages::open("SoundPad", items);
}

/// What a message is as BetterForwards sends it.
#[cfg(plugin = "BetterForwards")]
fn forwarded(message: &Message) -> String {
    let from = message.channel().unwrap_or(0);
    let shots = message.snapshots();
    let message = shots.first().unwrap_or(message);
    let line = format!("\n{} ", text(F::BetterForwards, "preface"));
    let mut out = format!("{line}*Forwarded from <#{from}>*{line}{}", message.content().unwrap_or_default().trim().replace('\n', &line));
    let files: Vec<String> = message.attachments().iter().filter_map(|file| file.url()).collect();
    if !files.is_empty() {
        out.push_str(&format!("{line}Attachments:{line}{}", files.join(&line)));
    }
    out.trim_start().to_owned()
}

#[cfg(plugin = "BetterForwards")]
pub async fn forward(message: &Message) -> Done {
    let content = forwarded(message);
    let mut chats: Vec<(u64, u64, String)> = net::read("/users/@me/channels").await?.items().iter().filter_map(|chat| {
        let people: Vec<String> = list(chat, "recipients").iter().filter_map(shown).collect();
        Some((id(chat, "last_message_id").unwrap_or(0), id(chat, "id")?, word(chat, "name").unwrap_or_else(|| people.join(", "))))
    }).collect();
    chats.sort_by_key(|(last, ..)| std::cmp::Reverse(*last));
    chats.truncate(20);
    let mut names = vec!["Copy it, to paste anywhere".to_owned()];
    names.extend(chats.iter().map(|(.., name)| name.clone()));
    match crate::menus::pick("Forward to", names).await {
        Some(0) => {
            ui::copy(&content);
            ui::toast("Copied");
        }
        Some(at) => {
            net::post_message(chats[at - 1].1, &content).await?;
            ui::toast(&format!("Sent to {}", chats[at - 1].2));
        }
        None => {}
    }
    Ok(())
}

#[cfg(plugin = "Dragify")]
pub async fn insert(kind: ui::MenuTarget, id_: u64) -> Done {
    let text = match kind {
        ui::MenuTarget::User => format!("<@{id_}> "),
        ui::MenuTarget::Channel => format!("<#{id_}> "),
        ui::MenuTarget::Guild => {
            let json = net::read(&format!("/guilds/{id_}")).await?;
            match word(&json, "vanity_url_code") {
                Some(code) => format!("https://discord.gg/{code} "),
                None => {
                    let channels = net::read(&format!("/guilds/{id_}/channels")).await?;
                    let first = channels.items().iter().filter(|channel| id(channel, "type") == Some(0)).min_by_key(|channel| id(channel, "position").unwrap_or(0)).and_then(|channel| id(channel, "id"));
                    let channel = id(&json, "system_channel_id").or(first).ok_or("The server has no channel to invite to")?;
                    let hours = number(F::Dragify, "hours").clamp(0.0, 168.0) as u32;
                    let made = net::write(WriteMethod::Post, format!("/channels/{channel}/invites"), Some(format!("{{\"max_age\":{},\"max_uses\":0,\"temporary\":false}}", hours * 3600))).await?;
                    format!("https://discord.gg/{} ", made.as_ref().and_then(|made| word(made, "code")).ok_or("Discord made no invite")?)
                }
            }
        }
    };
    ui::insert_composer(&text).map_err(|_| "Open a chat first")?;
    Ok(())
}

#[cfg(plugin = "BetterRoleDot")]
pub async fn role_color(user: u64) -> Done {
    let guild = ui::current_place().guild.ok_or("Open a server first")?;
    let member = net::read(&format!("/guilds/{guild}/members/{user}")).await?;
    let server = net::read(&format!("/guilds/{guild}")).await?;
    let has: Vec<u64> = list(&member, "roles").iter().filter_map(Value::unsigned).collect();
    let top = list(&server, "roles").into_iter().filter(|role| id(role, "color").unwrap_or(0) != 0 && id(role, "id").is_some_and(|id| has.contains(&id))).max_by_key(|role| id(role, "position").unwrap_or(0));
    let color = format!("#{:06X}", top.and_then(|role| id(&role, "color")).ok_or("They have no colored role")?);
    ui::copy(&color);
    ui::toast(&format!("Copied {color}"));
    Ok(())
}

#[cfg(plugin = "USRBG")]
pub async fn banner(user: u64) -> Done {
    let json = net::web_json("https://usrbg.is-hardly.online/users").await?;
    let tag = json.get("users").and_then(|users| word(&users, &user.to_string())).ok_or("They have no USRBG banner")?;
    let part = |key: &str| word(&json, key).unwrap_or_default();
    let url = format!("{}/{}/{}{user}?{tag}", part("endpoint"), part("bucket"), part("prefix"));
    pages::open(&format!("{}'s banner", state::user_name(user).await), vec![Item::Picture(url.clone(), 600, 212), Item::Row("From USRBG".to_owned(), vec![("Copy Link", Act::Copy(url.clone())), ("Open", Act::Open(url))])]);
    Ok(())
}

#[cfg(plugin = "IconViewer")]
pub fn icons(search: &str) {
    let search = search.to_lowercase();
    let found: Vec<&'static str> = include_str!("icons.txt").lines().filter(|name| name.to_lowercase().contains(&search)).collect();
    let mut items = vec![Item::Line(format!("{} icons. Press one to copy its name{}", found.len(), if found.len() > 120 { ". These are the first 120, /icons with part of a name finds others" } else { "" }))];
    items.push(Item::Icons(found.into_iter().take(120).collect()));
    pages::open("Icons", items);
}

/// One of the jokes the original shows while Discord loads.
#[cfg(any(plugin = "LoadingQuotes", plugin = "IllegalcordEasterEgg"))]
pub fn quote() {
    #[cfg(plugin = "LoadingQuotes")]
    const PRESET: &str = include_str!("quotes.txt");
    #[cfg(plugin = "IllegalcordEasterEgg")]
    const PRESET: &str = "Discord is spying on us\nTelegram is fedded\nThe user of this client has been reported to the nearest law enforcement authorities for participating in violent or illegal activities.\nOneplus, Vivo & IQOO Phones are better than Iphone & Samsung.\nBehave yourself Jesus is watching you.\nDid you know that you can share your screen at rates above 60 Hz with Betterscreenshare?\nPiracy is fundamentally a service problem, not a pricing problem\nWe are Voices38\nstock Windows sucks get ReviOS from revi.cc\nBrave sucks when it comes to privacy get Waterfox / Librewolf browser";
    let own = text(state::ONLY, "quotes");
    let preset = if flag(state::ONLY, "preset") { PRESET } else { "" };
    let all: Vec<&str> = preset.lines().chain(own.lines()).map(str::trim).filter(|line| !line.is_empty()).collect();
    if !all.is_empty() {
        ui::toast(all[(host::now() / 7 % all.len() as u64) as usize]);
    }
}

#[cfg(plugin = "IllegalcordTutorial")]
pub fn tutorial() {
    let step = |title: &str, about: &str| [Item::Heading(title.to_owned()), Item::Line(about.to_owned())];
    let steps = [
        step("Welcome to Legalcord", "Everything is in Discord's settings, in the Legalcord part at the end of the list."),
        step("Turn on plugins", "Open the Plugins tab. Search, or filter by where a plugin comes from: Vencord, Equicord or Illegalcord. All of them start off. The gear or the info button beside a plugin opens its options and how to use it."),
        step("Use them", "Most add a row to the menu you get by right-clicking a message, person, channel or server. Others are slash commands: type / in a chat."),
        step("Themes", "The Themes tab takes theme files and links, and has a box for your own CSS."),
        step("When something breaks", "Turn off the plugin you turned on last. If Discord closes twice while starting, it starts without plugins once, so you can do that."),
        step("Be careful", "Discord doesn't allow changed clients. Plugins that act on their own, like ones that send or react for you, are the ones most likely to cost you your account."),
    ];
    pages::open("Getting started", steps.into_iter().flatten().collect());
}

#[cfg(plugin = "SekaiStickers")]
pub fn characters(search: &str) {
    let search = search.to_lowercase();
    let found: Vec<Vec<&'static str>> = include_str!("sekai.txt").lines().map(|line| line.split('|').collect::<Vec<_>>()).filter(|parts| parts[0].to_lowercase().contains(&search)).collect();
    let mut items = vec![Item::Line("Choose a character, then send /sekai with its name and your words".to_owned())];
    for some in found.chunks(6).take(8) {
        items.push(Item::Line(some.iter().map(|parts| parts[0]).collect::<Vec<_>>().join("  ·  ")));
        items.push(Item::Pictures(some.iter().map(|parts| (format!("https://st.ayaka.one/img/{}", parts[1]), "Use", Act::Tab("sekai", parts[0].to_owned()))).collect()));
    }
    pages::open("Sekai stickers", items);
}

#[cfg(plugin = "SekaiStickers")]
pub async fn sekai(channel: u64, name: &str, said: &str) -> Done {
    let wanted = name.trim().to_lowercase();
    let line = include_str!("sekai.txt").lines().find(|line| line.split('|').next().is_some_and(|name| name.to_lowercase() == wanted)).ok_or("There is no such character. /sekai-characters shows them")?;
    let parts: Vec<&str> = line.split('|').collect();
    let at = |at: usize| parts[at].parse::<f32>().unwrap_or(0.0);
    let color = u32::from_str_radix(parts[2], 16).unwrap_or(0);
    let said = if said.is_empty() { parts[7] } else { said };
    // Long words get smaller, so that they stay in the picture.
    let longest = said.lines().map(|line| line.chars().count()).max().unwrap_or(1).max(1) as f32;
    let size = at(6).min(at(6) * parts[7].chars().count().max(6) as f32 / longest).max(14.0);
    let character = net::download(&format!("https://st.ayaka.one/img/{}", parts[1])).await?;
    let font = net::download("https://raw.githubusercontent.com/google/fonts/main/ofl/mochiypopone/MochiyPopOne-Regular.ttf").await?;
    let words = sekai::Words { text: said, x: at(3), y: at(4), turn: at(5), size, color: [(color >> 16) as u8, (color >> 8) as u8, color as u8] };
    let png = sekai::picture(&character, &font, &words)?;
    net::post_file(channel, "sekai.png", png).await
}

// MessageFetchTimer.

/// Shows how long the messages took, in the bar over the chat.
#[cfg(plugin = "MessageFetchTimer")]
pub fn fetched() {
    let Some(asked) = with(|state| state.fetching.take()) else { return };
    let took = host::now().saturating_sub(asked);
    let said = if took >= 1000 && !flag(F::MessageFetchTimer, "ms") { format!("{:.1} s", took as f64 / 1000.0) } else { format!("{took} ms") };
    let line = words(&format!("⏱ {said}"), TextStyle::Muted);
    let known = with(|state| state.floating.nodes.first().map(|node| node.update(&line).is_ok()));
    if known == Some(true) {
        return;
    }
    let Ok(node) = Node::create(0, &line) else { return };
    match ui::mount("header-actions", &node) {
        Ok(mounted) => drop(with(|state| std::mem::replace(&mut state.floating, Floating { channel: 0, mounted: Some(mounted), nodes: vec![node], lines: vec![] }))),
        Err(why) => state::warn(&format!("the timer: {why:?}")),
    }
}

// BetterActivities.

/// An icon for each thing someone is doing.
#[cfg(plugin = "BetterActivities")]
pub fn doing(presence: &Value) {
    let Some(user) = presence.get("user").and_then(|user| id(&user, "id")) else { return };
    let mut icons = String::new();
    for activity in list(presence, "activities") {
        let icon = match id(&activity, "type") {
            Some(0) => "🎮",
            Some(1) => "📡",
            Some(2) => "🎧",
            Some(3) => "📺",
            Some(5) => "🏆",
            _ => continue,
        };
        icons.push_str(icon);
    }
    let changed = with(|state| if icons.is_empty() { state.doing.remove(&user).is_some() } else { state.doing.insert(user, icons.clone()).as_ref() != Some(&icons) });
    if changed {
        state::redraw(F::BetterActivities, Some(user));
    }
}
