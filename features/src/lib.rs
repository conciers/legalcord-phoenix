//! Illegalcord's plugins for Discord Phoenix, run by Sunbird. `PLUGIN` names the one this builds.

// Each build is one plugin and leaves the others' code out.
#![allow(dead_code, unused_imports, unused_mut, unused_variables)]

/// Whether this build is one of these plugins. In async code `#[cfg(plugin = "…")]` guards instead:
/// there the compiler keeps what a constant rules out, and a plugin would ask for permissions it
/// has no use for.
macro_rules! is {
    ($($name:ident)|+) => { const { $($crate::state::on($crate::catalog::F::$name))||+ } };
}

mod apps;
mod calls;
mod catalog;
mod extra;
mod fresh;
mod live;
mod looks;
mod marks;
mod menus;
mod more;
mod needs;
mod net;
mod pages;
mod send;
mod shape;
mod state;
mod styles;
#[cfg(tab)]
mod tabs;

use std::any::Any;

#[cfg(not(web))]
#[path = "web.rs"]
mod http;
#[cfg(web)]
use sunbird::plugin::http;

use catalog::{F, Kind, LIST, Opt};
use needs::{Given, Row};
use command_core::{text as words, wording};
use state::{Job, ONLY, Verdict, later, on, with};
use sunbird::plugin::{
    commands::{CommandOption, CommandShape, Invocation, OptionKind, OptionValue, Outcome, declare_command},
    discord::{self, Endpoint, Method, Pattern, Request, Response, Route},
    discord_write::{intercept_requests, intercept_responses},
    entities::{Body, Message},
    gateway::{Filter, Payload, subscribe},
    gateway_send, host,
    messages::{hook_send, hook_sticker_picks},
    rewrite,
    settings::{self, Choice as Option_, Field, FieldKind, Kind as Basic, Select, SwitchSpec, Value as Setting},
    types::{Icon, Place},
    ui::{self, Choice, Completion, MenuTarget, MessageAction, Rendered, Shortcut},
};
use sunbird_sdk::Api;

const EVERY: Filter = Filter { channel: None, guild: None, author: None };

// Tags of the hooks on requests.
const POSTS: u32 = 1;
const EDITS: u32 = 2;
const RINGS: u32 = 3;
const UPLOADS: u32 = 4;
const LEAVING: u32 = 5;
const HISTORY: u32 = 6;
const PROFILES: u32 = 7;
const INVITES: u32 = 8;
const PREVIEWS: u32 = 9;
const FETCHES: u32 = 10;

// Tags of the shortcuts.
const EARLIER: u32 = 40_001;
const LATER: u32 = 40_002;
const EDIT: u32 = 40_003;
const THEME: u32 = 40_004;
const LAST_DM: u32 = 40_005;

const fn any(features: &[F]) -> bool {
    needs::has(features, ONLY)
}

/// The settings page.
fn page() {
    let fields: Vec<Field> = LIST[ONLY as usize].options.iter()
        .map(|option| Field { key: state::full(ONLY, option.key), title: option.title.to_owned(), description: None, kind: kind(option) }).collect();
    if !fields.is_empty() {
        settings::define_page(&fields);
    }
}

fn kind(option: &Opt) -> FieldKind {
    FieldKind::Basic(match option.kind {
        Kind::Text(text) => Basic::Text(text.to_owned()),
        Kind::Lines(text) => Basic::Multiline(text.to_owned()),
        Kind::Secret => Basic::Secret(String::new()),
        Kind::Number(number) => Basic::Number(number),
        Kind::Switch(on) => Basic::Switch(SwitchSpec { default: on, holds: None }),
        Kind::Color(color) => return FieldKind::Color(color.to_owned()),
        Kind::Pick(options) => Basic::Select(Select {
            options: options.iter().map(|(value, label)| Option_ { value: (*value).to_owned(), label: (*label).to_owned() }).collect(),
            default: options[0].0.to_owned(),
        }),
    })
}

/// A registered hook, kept while its feature is on.
fn held<T: Any, E: std::fmt::Debug>(hooks: &mut Vec<Box<dyn Any>>, what: &str, made: Result<T, E>) {
    match made {
        Ok(hook) => hooks.push(Box::new(hook)),
        Err(why) => state::warn(&format!("{what}: {why:?}")),
    }
}

fn action(row: &Row) -> MessageAction {
    let choice = |label: &str, icon: Option<&str>, danger| Choice { label: label.to_owned(), icon: icon.map(|icon| Icon::Mana(icon.to_owned())), danger };
    MessageAction {
        row: choice(row.label, Some(row.icon), row.danger),
        priority: 0,
        conditional: true,
        children: row.children.iter().map(|child| choice(child, None, false)).collect(),
    }
}

fn option(kind: OptionKind, name: &str, about: &str) -> CommandOption {
    CommandOption { name: name.to_owned(), description: about.to_owned(), kind, required: true, ..Default::default() }
}

/// Registers what the features that are on need, and nothing else.
fn rewire() {
    let old = with(|state| (std::mem::take(&mut state.hooks), std::mem::take(&mut state.marks)));
    drop(old);
    let mut hooks: Vec<Box<dyn Any>> = Vec::new();
    if const { needs::listens(needs::NEEDS, ONLY) || on(F::GatewayLogger) } {
        for (at, (event, features)) in needs::NEEDS.iter().enumerate() {
            if any(features) || is!(GatewayLogger) {
                held(&mut hooks, event, subscribe(at as u32, event, EVERY));
            }
        }
    }
    if const { needs::listens(needs::REWRITES, ONLY) } {
        for (at, (event, features)) in needs::REWRITES.iter().enumerate() {
            if any(features) {
                held(&mut hooks, event, rewrite::intercept(at as u32, event, EVERY));
            }
        }
    }
    if const { any(needs::PRESENCE) } {
        held(&mut hooks, "presence", gateway_send::intercept(0, 3));
    }
    if const { any(needs::CALLS) } {
        held(&mut hooks, "calls", gateway_send::intercept(0, 4));
    }
    if const { any(needs::HOOKED) } {
        hooks.push(Box::new(hook_send(0)));
    }
    #[cfg(plugin = "StickerPaste")]
    {
        hooks.push(Box::new(hook_sticker_picks(0)));
    }
    let path = |method, prefix: &str, suffix: Option<&str>| Route {
        method: Some(method),
        endpoint: Endpoint::Path(Pattern { prefix: prefix.to_owned(), suffix: suffix.map(str::to_owned) }),
    };
    #[cfg(any(plugin = "StickerPaste", plugin = "FixFileExtensions", plugin = "Securecord"))]
    {
        hooks.push(Box::new(intercept_requests(POSTS, &path(Method::Post, "/channels/", Some("/messages")))));
    }
    #[cfg(plugin = "Securecord")]
    {
        hooks.push(Box::new(intercept_requests(EDITS, &path(Method::Patch, "/channels/", None))));
    }
    #[cfg(plugin = "FixFileExtensions")]
    {
        hooks.push(Box::new(intercept_requests(UPLOADS, &path(Method::Post, "/channels/", Some("/attachments")))));
    }
    #[cfg(plugin = "SilentGroupCall")]
    {
        hooks.push(Box::new(intercept_requests(RINGS, &path(Method::Post, "/channels/", Some("/call/ring")))));
    }
    #[cfg(plugin = "InviteDefaults")]
    {
        hooks.push(Box::new(intercept_requests(INVITES, &path(Method::Post, "/channels/", Some("/invites")))));
    }
    #[cfg(plugin = "MessageFetchTimer")]
    {
        let messages = Route { method: Some(Method::Get), endpoint: Endpoint::Named(Api::Messages.name().to_owned()) };
        hooks.push(Box::new(intercept_requests(FETCHES, &messages)));
        hooks.push(Box::new(discord::observe(FETCHES, &messages)));
    }
    #[cfg(plugin = "CustomStreamPreview")]
    {
        hooks.push(Box::new(intercept_requests(PREVIEWS, &path(Method::Post, "/streams/", Some("/preview")))));
    }
    #[cfg(plugin = "RelationshipNotifier")]
    {
        for (method, prefix) in [(Method::Delete, "/users/@me/"), (Method::Put, "/users/@me/relationships/"), (Method::Delete, "/channels/")] {
            hooks.push(Box::new(discord::observe(LEAVING, &path(method, prefix, None))));
        }
    }
    if const { any(needs::HISTORY) } {
        hooks.push(Box::new(intercept_responses(HISTORY, &Route { method: Some(Method::Get), endpoint: Endpoint::Named(Api::Messages.name().to_owned()) })));
    }
    #[cfg(plugin = "UserMessagesPronouns")]
    {
        hooks.push(Box::new(discord::observe(PROFILES, &Route { method: Some(Method::Get), endpoint: Endpoint::Named(Api::Profile.name().to_owned()) })));
    }
    #[cfg(plugin = "BadgeSelector")]
    {
        hooks.push(Box::new(intercept_responses(PROFILES, &Route { method: Some(Method::Get), endpoint: Endpoint::Named(Api::Profile.name().to_owned()) })));
    }
    for (at, (feature, place)) in needs::PLACES.iter().enumerate() {
        if on(*feature) {
            let tag = *feature as u32 + 1000 * (at as u32 + 1);
            match ui::decorate(tag, place, 0) {
                Ok(mark) => with(|state| state.marks.insert(tag, mark)),
                Err(why) => {
                    state::warn(&format!("{}: {why:?}", feature.key()));
                    None
                }
            };
        }
    }
    for row in needs::MESSAGE.iter().filter(|row| on(row.feature)) {
        held(&mut hooks, row.label, ui::add_message_action(row.feature as u32, &action(row)));
    }
    #[cfg(plugin = "Husk")]
    {
        let button = action(&Row { feature: F::Husk, label: "React", icon: "Reaction", danger: false, children: &[] });
        held(&mut hooks, "Husk", ui::add_message_button(F::Husk as u32, &button));
    }
    for (target, rows) in [(MenuTarget::User, needs::USER), (MenuTarget::Channel, needs::CHANNEL), (MenuTarget::Guild, needs::GUILD)] {
        for row in rows.iter().filter(|row| on(row.feature)) {
            held(&mut hooks, row.label, ui::add_menu_action(row.feature as u32, target, &action(row)));
        }
    }
    let ctrl = |key: &str, shift| Shortcut { key: key.to_owned(), ctrl: true, shift, alt: false };
    for (feature, tag, keys) in [
        (F::QuickReply, EARLIER, ctrl("up", false)),
        (F::QuickReply, LATER, ctrl("down", false)),
        (F::QuickReply, EDIT, ctrl("up", true)),
        (F::QuickThemeSwitcher, THEME, ctrl("y", true)),
        (F::RecentDMSwitcher, LAST_DM, ctrl("tab", false)),
        (F::ExitSounds, extra::LEAVE, ctrl("e", true)),
        (F::ServerSearch, extra::SEARCH, ctrl("s", true)),
        (F::CommandPalette, extra::SEARCH, ctrl("p", true)),
    ] {
        if on(feature) {
            held(&mut hooks, feature.key(), ui::add_shortcut(tag, &keys));
        }
    }
    #[cfg(plugin = "FavoriteEmojiFirst")]
    {
        let all = state::text(F::FavoriteEmojiFirst, "aliases");
        let rows: Vec<Completion> = all.lines().filter_map(|line| line.split_once('=')).filter(|(name, insert)| !name.trim().is_empty() && !insert.trim().is_empty()).take(500)
            .map(|(name, insert)| Completion { name: name.trim().to_owned(), insert: insert.trim().to_owned() }).collect();
        if !rows.is_empty() {
            held(&mut hooks, "names", ui::add_completions(&rows));
        }
    }
    commands(&mut hooks);
    with(|state| {
        state.hooks = hooks;
        state.ticking += 1;
    });
    if const { any(needs::CLOCK) } {
        later(Job::Tick(with(|state| state.ticking)));
    }
}

fn commands(hooks: &mut Vec<Box<dyn Any>>) {
    for (_, tag, name, about, options) in needs::COMMANDS.iter().filter(|(feature, ..)| on(*feature)) {
        let options = options.iter().map(|(name, about, kind)| match kind {
            Given::Text => option(OptionKind::Text, name, about),
            Given::Hint => CommandOption { required: false, ..option(OptionKind::Text, name, about) },
            Given::Yes => option(OptionKind::Boolean, name, about),
            Given::Minutes => CommandOption { min_value: Some(1.0), max_value: Some(100_000.0), ..option(OptionKind::Integer, name, about) },
        });
        held(hooks, name, declare_command(*tag, name, about, None, &CommandShape::Options(options.collect())));
    }
}

/// Everything a feature needs beyond its hooks once it is on.
async fn wake() {
    #[cfg(plugin = "HideServers")]
    fresh::load_hidden();
    #[cfg(plugin = "DraftNavigator")]
    fresh::load_drafts();
    rewire();
    #[cfg(holds)]
    {
        extra::hold();
    }
    // Left alone until chosen: Windows may hold a choice made in its own settings.
    #[cfg(plugin = "GpuBinder")]
    if state::text(ONLY, "card") != "default" {
        said(apps::card());
    }
    #[cfg(plugin = "DiscordCleaner")]
    if state::flag(ONLY, "start") {
        said(apps::clean());
    }
    #[cfg(plugin = "MusicControls")]
    {
        extra::controls();
    }
    looks::apply();
    #[cfg(plugin = "Securecord")]
    {
        send::prepare();
    }
    #[cfg(plugin = "Streaks")]
    {
        live::load_streaks();
    }
    let words = |key| marks::kept_words(key);
    #[cfg(plugin = "Timezones")]
    {
        let zones = words("zones");
        with(|state| state.zones = zones);
    }
    #[cfg(plugin = "UserMessagesPronouns")]
    {
        let pronouns = words("pronouns");
        with(|state| state.pronouns = pronouns);
    }
    #[cfg(any(plugin = "FriendshipRanks", plugin = "TypingFriends", plugin = "VoiceJoinMessages", plugin = "RelationshipNotifier", plugin = "CancelFriendRequest"))]
    if with(|state| state.ties.is_empty()) {
        live::learn_ties().await;
    }
    #[cfg(any(plugin = "RelationshipNotifier", plugin = "MutualScanner"))]
    {
        state::learn_guilds().await;
    }
    #[cfg(plugin = "ChannelBadges")]
    {
        marks::kinds().await;
    }
    #[cfg(plugin = "ChannelTabs")]
    looks::tabs().await;
    #[cfg(any(plugin = "LoadingQuotes", plugin = "IllegalcordEasterEgg"))]
    fresh::quote();
    #[cfg(plugin = "IllegalcordDynamicIsland")]
    said(fresh::island());
    #[cfg(plugin = "IllegalcordTutorial")]
    if state::kept("toured").is_none() {
        state::keep("toured", "true");
        fresh::tutorial();
    }
    #[cfg(plugin = "CustomFolderIcons")]
    looks::folders().await;
    #[cfg(plugin = "CustomStreamPreview")]
    more::load_preview().await;
}

fn said(result: Result<(), String>) {
    if let Err(why) = result {
        ui::toast(&why);
    }
}

async fn changed(key: String) {
    let known = with(|state| state.settings.get(&key).cloned());
    let now = settings::get(&key);
    if known.as_ref().is_some_and(|known| same(known, &now)) {
        return;
    }
    with(|state| state.settings.insert(key.clone(), now));
    match ONLY {
        F::Securecord if key.ends_with("_password") => later(Job::Prepare),
        #[cfg(any(plugin = "ClientTheme", plugin = "FontLoader"))]
        F::ClientTheme | F::FontLoader => looks::apply(),
        #[cfg(holds)]
        _ => extra::hold(),
        #[cfg(plugin = "GpuBinder")]
        F::GpuBinder => said(apps::card()),
        #[cfg(any(plugin = "MusicRichPresence", plugin = "RichPresence"))]
        F::MusicRichPresence | F::RichPresence => apps::again(),
        #[cfg(plugin = "MusicControls")]
        F::MusicControls => extra::controls(),
        #[cfg(plugin = "FakeMuteAndDeafen")]
        F::FakeMuteAndDeafen => said(calls::tell().await),
        #[cfg(plugin = "FavoriteEmojiFirst")]
        F::FavoriteEmojiFirst => rewire(),
        #[cfg(anew)]
        _ => shape::again().await,
        #[cfg(plugin = "IllegalcordDynamicIsland")]
        F::IllegalcordDynamicIsland => said(fresh::island()),
        #[cfg(plugin = "ChannelTabs")]
        F::ChannelTabs => looks::tabs().await,
        #[cfg(plugin = "CustomFolderIcons")]
        F::CustomFolderIcons => looks::folders().await,
        #[cfg(plugin = "CustomStreamPreview")]
        F::CustomStreamPreview => more::load_preview().await,
        #[cfg(not(any(anew, holds)))]
        _ => state::redraw(ONLY, None),
    }
}

/// Work left for later. What only another plugin leaves is not compiled in.
async fn run(job: Job) {
    match job {
        #[cfg(clock)]
        Job::Tick(serial) => live::run(serial).await,
        #[cfg(plugin = "BetterPlusReacts")]
        Job::React { channel, back, emoji } => said(send::react(channel, back, &emoji).await),
        #[cfg(plugin = "SedEnhanced")]
        Job::Sed { place, find, with, flags } => said(send::sed(place, &find, &with, &flags).await),
        #[cfg(plugin = "MessageBurst")]
        Job::Merge { channel, id, text } => send::merge(channel, id, &text).await,
        #[cfg(plugin = "SplitLargeMessages")]
        Job::Parts { channel, parts } => send::parts(channel, &parts).await,
        #[cfg(plugin = "Securecord")]
        Job::Prepare => send::prepare(),
        #[cfg(plugin = "Securecord")]
        Job::Open(id) => menus::open_locked(id).await,
        #[cfg(plugin = "MessageLinkEmbeds")]
        Job::Linked(id) => marks::linked(id).await,
        #[cfg(plugin = "BetterInvites")]
        Job::Invites(id) => marks::invites(id).await,
        #[cfg(any(plugin = "ShowRolesInChat", plugin = "ForceOwnerCrown"))]
        Job::Guild(id) => marks::guild(id).await,
        #[cfg(any(plugin = "ShowRolesInChat", plugin = "ShowBadgesInChat"))]
        Job::Member { guild, user } => marks::member(guild, user).await,
        #[cfg(plugin = "GuildPickerDumper")]
        Job::Dump(guild) => said(menus::dump(guild).await),
        #[cfg(plugin = "TypingFriends")]
        Job::Untype(user) => {
            host::sleep(10_100).await;
            state::redraw(F::TypingFriends, Some(user));
        }
        #[cfg(plugin = "MutualScanner")]
        Job::Scan => tabs::scan().await,
        Job::Ready => {
            #[cfg(plugin = "VoiceRejoin")]
            calls::rejoin();
            looks::started().await;
            live::settled().await;
            host::sleep(10_000).await;
            with(|state| state.voices_known = true);
        }
        _ => {}
    }
}

/// A shortcut or a part of a page.
async fn pressed(tag: u32, typed: Option<String>) {
    match tag {
        #[cfg(plugin = "QuickReply")]
        EARLIER => said(menus::quick(1, false).await),
        #[cfg(plugin = "QuickReply")]
        LATER => said(menus::quick(-1, false).await),
        #[cfg(plugin = "QuickReply")]
        EDIT => said(menus::quick(0, true).await),
        #[cfg(plugin = "QuickThemeSwitcher")]
        THEME => looks::next_theme(),
        #[cfg(plugin = "RecentDMSwitcher")]
        LAST_DM => {
            // The newest direct message that isn't the open channel.
            let visited = with(|state| state.visited.clone());
            for channel in visited.into_iter().rev().skip(1) {
                if matches!(state::channel(channel).await.1, 1 | 3) {
                    return state::go(None, channel, None);
                }
            }
            ui::toast("No other direct message was open yet");
        }
        #[cfg(any(plugin = "ExitSounds", plugin = "ServerSearch", plugin = "CommandPalette", plugin = "MusicControls"))]
        extra::LEAVE..=extra::NEXT => said(extra::press(tag).await),
        #[cfg(plugin = "ChannelTabs")]
        looks::TABS..pages::TAGS => looks::open_tab(tag - looks::TABS).await,
        fresh::FIRST..=fresh::LAST => said(fresh::pressed(tag, typed).await),
        _ => {
            if let Some(act) = pages::act(tag) {
                said(menus::act(act, typed).await);
            }
        }
    }
}

include!(concat!(env!("OUT_DIR"), "/plugin.rs"));

fn same(a: &Setting, b: &Setting) -> bool {
    match (a, b) {
        (Setting::Switch(a), Setting::Switch(b)) => a == b,
        (Setting::Text(a), Setting::Text(b)) => a == b,
        (Setting::Number(a), Setting::Number(b)) => a == b,
        (Setting::None, Setting::None) => true,
        _ => false,
    }
}

/// When `text` means, in Unix seconds.
fn moment(text: &str) -> Option<i64> {
    let stamp = wording::times(&format!("@time {text}"), state::seconds(), state::offset());
    stamp.strip_prefix("<t:")?.split([':', '>']).next()?.parse().ok()
}

async fn command(tag: u32, invocation: &Invocation, place: Place) -> Result<Option<String>, String> {
    let find = |name: &str| invocation.arguments.iter().find(|argument| argument.name == name).map(|argument| &argument.value);
    let text = |name: &str| match find(name) {
        Some(OptionValue::Text(text)) => text.trim().to_owned(),
        _ => String::new(),
    };
    match tag {
        #[cfg(plugin = "HideServers")]
        24 => fresh::hidden(),
        #[cfg(plugin = "DraftNavigator")]
        25 => fresh::drafts(&text("search")).await,
        #[cfg(plugin = "FrequentQuickSwitcher")]
        26 => fresh::frequent(&text("search")).await?,
        #[cfg(plugin = "DragFavoriteEmotes")]
        27 => fresh::arrange().await?,
        #[cfg(plugin = "IconViewer")]
        28 => fresh::icons(&text("search")),
        #[cfg(plugin = "IllegalcordTutorial")]
        29 => fresh::tutorial(),
        #[cfg(plugin = "SekaiStickers")]
        30 => fresh::sekai(place.channel.ok_or("No channel is open")?, &text("character"), &text("text")).await?,
        #[cfg(plugin = "SekaiStickers")]
        31 => fresh::characters(&text("search")),
        #[cfg(plugin = "IllegalcordDynamicIsland")]
        32 => fresh::island()?,
        #[cfg(plugin = "SoundPad")]
        33 => fresh::sounds(),
        #[cfg(plugin = "DiscordLock")]
        34 => extra::lock_now(),
        #[cfg(plugin = "ScheduledMessages")]
        0 => {
            let channel = place.channel.ok_or("No channel is open")?;
            let at = moment(&text("when")).ok_or("Write the time like 10m, 2 hours or 15:30")?;
            // A time of day that has passed means tomorrow's.
            let at = if at <= state::seconds() && text("when").contains(':') { at + 86400 } else { at };
            if at <= state::seconds() {
                return Err("That time has passed".to_owned());
            }
            let mut all = live::schedule();
            // The time names the message in the list, so each has its own.
            let mut at = at as u64 * 1000;
            while all.iter().any(|(known, ..)| *known == at) {
                at += 1;
            }
            all.push((at, channel, text("message")));
            live::keep_schedule(&all);
            return Ok(Some(format!("Goes out <t:{}:R> if Discord is running. /scheduled lists it.", at / 1000)));
        }
        #[cfg(plugin = "ScheduledMessages")]
        1 => menus::scheduled().await,
        #[cfg(plugin = "SendTrail")]
        2 => menus::trail().await,
        #[cfg(plugin = "SecureBookmarks")]
        3 => menus::bookmarks(None),
        #[cfg(plugin = "IRememberYou")]
        4 => menus::people(),
        #[cfg(plugin = "VoiceChannelLog")]
        5 => menus::voice_log(),
        #[cfg(plugin = "StatusPresets")]
        6 => {
            let mut all = marks_presets();
            all.insert(text("name").to_lowercase(), text("status"));
            let all: Vec<String> = all.iter().map(|(name, status)| format!("{}:{}", state::quoted(name), state::quoted(status))).collect();
            state::keep("presets", &format!("{{{}}}", all.join(",")));
            return Ok(Some(format!("Kept. /status-use {} sets it.", text("name"))));
        }
        #[cfg(plugin = "StatusPresets")]
        7 => {
            let all = marks_presets();
            let Some(status) = all.get(&text("name").to_lowercase()) else {
                return Err(format!("There is no such status. You have: {}", all.into_keys().collect::<Vec<_>>().join(", ")));
            };
            live::set_custom(Some(&live::phrase(status))).await?;
            return Ok(Some("Your status is set.".to_owned()));
        }
        #[cfg(plugin = "CustomStatusTimeouts")]
        8 => {
            let Some(OptionValue::Integer(minutes)) = find("minutes") else { return Err("Give the minutes".to_owned()) };
            let mut custom = live::phrase(&text("status"));
            custom.until = host::now() + u64::try_from(*minutes).unwrap_or(1) * 60_000;
            live::set_custom(Some(&custom)).await?;
            return Ok(Some(format!("Your status is set until <t:{}:t>.", custom.until / 1000)));
        }
        #[cfg(plugin = "ThemeLibrary")]
        9 => looks::library().await,
        #[cfg(plugin = "ProfileSets")]
        10 => return more::save_profile(&text("name")).await.map(Some),
        #[cfg(plugin = "ProfileSets")]
        11 => return more::use_profile(&text("name")).await.map(Some),
        #[cfg(plugin = "BetterBlockedUsers")]
        12 => more::blocked(&text("search")).await,
        #[cfg(plugin = "SortFriends")]
        13 => more::requests().await,
        #[cfg(plugin = "ImplicitRelationships")]
        14 => more::implicit().await,
        #[cfg(plugin = "FolderNotificationSettings")]
        15 => {
            let muted = !matches!(find("muted"), Some(OptionValue::Boolean(false)));
            return more::mute_folder(&text("folder"), muted).await.map(Some);
        }
        #[cfg(plugin = "ServerSearch")]
        16 => extra::search(&text("search")).await,
        #[cfg(plugin = "CommandPalette")]
        17 => extra::search(&text("search")).await,
        #[cfg(plugin = "FriendTags")]
        18 => extra::tagged(&text("tag")).await,
        #[cfg(plugin = "RandomVoice")]
        19 => calls::random()?,
        #[cfg(plugin = "MoreStickers")]
        20 => apps::stickers(None),
        #[cfg(plugin = "MoreStickers")]
        21 => return apps::add_pack(&text("link")).await.map(Some),
        #[cfg(plugin = "PrivateSearchBrowser")]
        22 => apps::private()?,
        #[cfg(plugin = "DiscordCleaner")]
        23 => {
            apps::clean()?;
            return Ok(Some("Discord's log files older than a day are gone.".to_owned()));
        }
        _ => {}
    }
    Ok(None)
}

fn marks_presets() -> std::collections::BTreeMap<String, String> {
    let kept = state::kept("presets").map(|kept| kept.entries()).unwrap_or_default();
    kept.into_iter().filter_map(|(name, status)| Some((name, words::clip(&status.text()?, 200)))).collect()
}
