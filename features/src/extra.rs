//! Plugins that need Legalcord's own runtime, which takes a few more names through `tweaks.take`,
//! and those that find a place or someone by name.

use command_core::text as words;

use crate::{
    catalog::F,
    menus::Done,
    net,
    pages::{self, Act, Item},
    state::{self, ONLY, Seen, flag, id, list, me, number, short, text, with, word},
    sunbird::plugin::{
        discord_write::{VoiceAction, WriteMethod, voice},
        host,
        json::Value,
        stores::{Cell, sql},
        tweaks::{self, Held},
        types::Icon,
        ui::{self, Panel, PanelButton, UserPanel},
    },
};

/// Tags of what `lib.rs` hands to `press`.
pub const LEAVE: u32 = 40_006;
pub const SEARCH: u32 = 40_007;
pub const PREVIOUS: u32 = 40_008;
pub const PLAY: u32 = 40_009;
pub const NEXT: u32 = 40_010;

/// Asks the runtime for `name`. Sunbird's own runtime knows none of these.
fn take(name: &str) -> Option<Held> {
    // The one switch here that Sunbird has itself.
    let name = if name == "unlock-stream-quality" { name.to_owned() } else { format!("legalcord:{name}") };
    match tweaks::take(&name) {
        Ok(held) => Some(held),
        Err(why) => {
            state::warn(&format!("{} needs Discord started with Legalcord: {why:?}", ONLY.key()));
            None
        }
    }
}

/// Presses one of the keyboard's music keys: `previous`, `play` or `next`.
pub fn media(key: &str) {
    drop(take(&format!("media:{key}")));
}

/// Whole numbers of an option, within what makes sense.
fn whole(option: &str, most: f64) -> u32 {
    number(ONLY, option).clamp(0.0, most) as u32
}

/// Takes what this plugin holds for as long as it is on, with its options as they are now.
pub fn hold() {
    let name = match ONLY {
        F::StreamProofEnhanched => "stream-proof".to_owned(),
        F::Title => format!("title:{}", text(ONLY, "title")),
        F::RamOptimizer => format!("trim-memory:{}", whole("seconds", 3600.0)),
        F::KeyboardSounds => format!("key-sounds:{}", whole("volume", 100.0)),
        F::Snowfall => format!("snow:{}", whole("flakes", 200.0)),
        F::CursorBuddy => format!("buddy:{}", text(ONLY, "buddy")),
        F::ClientIcon => format!("icon:{}", text(ONLY, "file").trim().trim_matches('"')),
        F::PartyMode => format!("party:{}", text(ONLY, "intensity")),
        F::Equissant => format!("clicks:{}", whole("amount", 10_000.0)),
        F::LimitlessScreenshare => "unlock-stream-quality".to_owned(),
        F::SecretRingToneEnabler => "ringtone".to_owned(),
        F::MicLoopbackTester => format!("microphone:{}:", whole("volume", 100.0)),
        F::SoundPad => format!("microphone:{}:{}", whole("microphone", 100.0), text(ONLY, "device").trim()),
        F::DiscordLock => format!("lock:{}:{}\n{}", whole("minutes", 1440.0), text(ONLY, "password"), text(ONLY, "hint").trim()),
        _ => return,
    };
    // The old one goes first, so that its end doesn't undo the new one.
    drop(with(|state| state.held.take()));
    if ONLY as u32 == F::Title as u32 && text(ONLY, "title").trim().is_empty() || ONLY as u32 == F::ClientIcon as u32 && text(ONLY, "file").trim().is_empty() || ONLY as u32 == F::DiscordLock as u32 && text(ONLY, "password").is_empty() || ONLY as u32 == F::SoundPad as u32 && (text(ONLY, "device").trim().is_empty() || whole("microphone", 100.0) == 0) {
        return;
    }
    let held = take(&name);
    if held.is_none() {
        ui::toast(&format!("{} works once Discord is started with Legalcord", ONLY.key()));
    }
    with(|state| state.held = held.map(|held| Box::new(held) as _));
}

/// Plays a sound file, into the call through the chosen device and to you.
pub fn play_file(path: &str) -> Done {
    let device = text(ONLY, "device");
    let device = device.trim();
    if device.is_empty() {
        return Err("Choose the virtual cable's name in SoundPad's settings first".to_owned());
    }
    if take(&format!("sound-file:{}:{device}|{path}", whole("volume", 100.0))).is_none() {
        return Err("It can't be played. It has to be a WAV file on this computer, and the device has to be there".to_owned());
    }
    if flag(ONLY, "monitor") {
        take(&format!("sound-file:{}:|{path}", whole("volume", 100.0)));
    }
    Ok(())
}

pub fn quiet() {
    take("quiet");
}

pub fn lock_now() {
    if text(ONLY, "password").is_empty() {
        ui::toast("Set a password in DiscordLock's settings first");
    } else {
        take("lock-now");
    }
}

/// Locks when a listed server, channel or person's chat opens, once each until Discord restarts.
#[cfg(plugin = "DiscordLock")]
pub async fn guard() {
    let place = ui::current_place();
    let mut opened = Vec::new();
    if let Some(guild) = place.guild {
        opened.push(("guilds", guild));
    }
    if let Some(channel) = place.channel {
        opened.push(("channels", channel));
        if place.guild.is_none() && let Some(user) = state::partner(channel).await {
            opened.push(("users", user));
        }
    }
    let new = opened.into_iter().any(|(option, id)| state::ids(ONLY, option).contains(&id) && with(|state| state.shaped.insert(id)));
    if new {
        lock_now();
    }
}

/// Sounds for a message that isn't yours, in the channel you have open.
pub fn heard(seen: &Seen, here: bool) {
    if !here && !flag(ONLY, "everywhere") {
        return;
    }
    let volume = whole("volume", 100.0);
    match ONLY {
        F::Moyai => {
            let faces = seen.text.matches('🗿').count() + seen.text.matches(":moyai:").count() + seen.text.matches(":moai:").count();
            if faces > 0 {
                take(&format!("play:{volume}:boom"));
            }
        }
        F::Animalese => {
            let said: String = seen.text.chars().filter(|letter| !letter.is_control()).take(40).collect();
            if said.chars().any(char::is_alphanumeric) {
                take(&format!("play:{volume}:speak:{said}"));
            }
        }
        _ => {}
    }
}

/// The buttons over the account row that steer the music that plays on this computer.
pub fn controls() {
    let button = |tag, label: &str, icon: &str| PanelButton { tag, label: label.to_owned(), icon: Some(Icon::Mana(icon.to_owned())), active: false };
    let panel = Panel {
        image: None,
        title: text(ONLY, "title"),
        subtitle: "Previous, play or pause, next".to_owned(),
        progress: None,
        buttons: vec![button(PREVIOUS, "Previous", "SkipBackward"), button(PLAY, "Play or pause", "Play"), button(NEXT, "Next", "SkipForward")],
    };
    drop(with(|state| state.held.take()));
    match ui::add_user_panel(Some(&panel)) {
        Ok(panel) => with(|state| state.held = Some(Box::new(panel))),
        Err(why) => state::warn(&format!("the music buttons: {why:?}")),
    }
}

/// Steam's status for yours.
pub fn steam(status: &str) {
    let set = match status {
        "online" | "idle" | "dnd" | "invisible" => text(ONLY, status),
        _ => return,
    };
    if set.is_empty() || with(|state| state.view.insert("steam", set.clone())).as_ref() == Some(&set) {
        return;
    }
    take(&format!("open:steam://friends/status/{set}"));
}

/// The link that opens `content`'s first store, track or profile link in its own app.
pub fn app_link(content: &str) -> Option<String> {
    content.split(|c: char| c.is_whitespace() || "<>()[]\"".contains(c)).find_map(|part| {
        let link = part.strip_prefix("https://")?;
        let plain = link.split(['?', '#']).next()?.trim_end_matches('/');
        let (site, path) = plain.split_once('/')?;
        let safe = path.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/_-.%".contains(&byte));
        if !safe || path.contains("..") {
            return None;
        }
        let steps: Vec<&str> = path.split('/').collect();
        match site.strip_prefix("www.").unwrap_or(site) {
            "open.spotify.com" => {
                // A language may come first, like intl-de.
                let steps = if steps[0].starts_with("intl-") { &steps[1..] } else { &steps[..] };
                let [kind @ ("track" | "album" | "artist" | "playlist" | "episode" | "show"), id, ..] = steps else { return None };
                Some(format!("spotify:{kind}:{id}"))
            }
            "tidal.com" | "listen.tidal.com" => {
                let steps = if steps[0] == "browse" { &steps[1..] } else { &steps[..] };
                let [kind @ ("track" | "album" | "playlist"), id, ..] = steps else { return None };
                Some(format!("tidal://{kind}/{id}"))
            }
            site @ ("store.steampowered.com" | "steamcommunity.com") => Some(format!("steam://openurl/https://{site}/{path}")),
            "store.epicgames.com" => Some(format!("com.epicgames.launcher://store/{}", steps.split_first().filter(|(first, _)| first.len() <= 5).map_or(path.to_owned(), |(_, rest)| rest.join("/")))),
            _ => None,
        }
    })
}

pub fn open_app(content: &str) -> Done {
    let link = app_link(content).ok_or("There is no link to a page in an app")?;
    take(&format!("open:{link}")).map(drop).ok_or_else(|| "This works once Discord is started with Legalcord".to_owned())
}

/// A shortcut, or a button of the music panel.
pub async fn press(tag: u32) -> Done {
    match tag {
        #[cfg(plugin = "ExitSounds")]
        LEAVE => leave().await?,
        #[cfg(any(plugin = "ServerSearch", plugin = "CommandPalette"))]
        SEARCH => search("").await,
        PREVIOUS => drop(take("media:previous")),
        PLAY => drop(take("media:play")),
        NEXT => drop(take("media:next")),
        _ => {}
    }
    Ok(())
}

/// Plays your soundboard sound in the call, then leaves it.
#[cfg(plugin = "ExitSounds")]
async fn leave() -> Done {
    let mine = with(|state| state.voices.get(&me()).copied()).ok_or("You aren't in a call")?;
    let sound: u64 = text(ONLY, "sound").trim().parse().map_err(|_| "Put the sound's id in ExitSounds' settings")?;
    let server = text(ONLY, "server").trim().parse::<u64>().ok();
    let from = server.map(|server| format!(",\"source_guild_id\":\"{server}\"")).unwrap_or_default();
    let played = net::write(WriteMethod::Post, format!("/channels/{}/send-soundboard-sound", mine.channel), Some(format!("{{\"sound_id\":\"{sound}\"{from}}}"))).await;
    if played.is_ok() {
        host::sleep((number(ONLY, "seconds").clamp(0.0, 5.0) * 1000.0) as u32).await;
    } else {
        ui::toast("The sound couldn't be played");
    }
    voice(VoiceAction::Leave).await
}

/// Places and people whose names hold `typed`, the ones that start with it first.
#[cfg(any(plugin = "ServerSearch", plugin = "CommandPalette"))]
pub async fn search(typed: &str) {
    let typed = short(typed, 60);
    let like = format!("%{}%", typed.replace(['%', '_', '\\'], ""));
    let mut items = vec![Item::Type { initial: typed.clone(), hint: "Type part of a name and press Enter", act: Act::Tab("search", String::new()) }];
    let servers = rows("SELECT k, coalesce(json_extract(CAST(v AS TEXT), '$.properties.name'), json_extract(CAST(v AS TEXT), '$.name')) AS name FROM guilds WHERE name LIKE ?1 ORDER BY instr(lower(name), lower(?2)), name LIMIT 60", &like, &typed).await;
    let guilds: Vec<(u64, String)> = servers.iter().filter_map(|row| Some((row.first()?.parse().ok()?, row.get(1)?.clone()))).collect();
    if is!(CommandPalette) {
        items.push(Item::Buttons(vec![
            ("Mute", false, Act::Tab("voice", "mute".to_owned())), ("Deafen", false, Act::Tab("voice", "deafen".to_owned())), ("Leave Call", false, Act::Tab("voice", "leave".to_owned())),
        ]));
    }
    if !guilds.is_empty() {
        items.push(Item::Heading("Servers".to_owned()));
    }
    items.extend(guilds.into_iter().map(|(guild, name)| Item::Row(name, vec![("Open", Act::Open(format!("discord://-/channels/{guild}")))])));
    if is!(CommandPalette) && !typed.is_empty() {
        let channels = rows("SELECT json_extract(CAST(v AS TEXT), '$.id'), json_extract(CAST(v AS TEXT), '$.name') AS name, CAST(substr(k, 1, 20) AS INTEGER) FROM channels WHERE name LIKE ?1 AND json_extract(CAST(v AS TEXT), '$.type') <> 4 ORDER BY instr(lower(name), lower(?2)), name LIMIT 40", &like, &typed).await;
        if !channels.is_empty() {
            items.push(Item::Heading("Channels".to_owned()));
        }
        for row in channels {
            let [channel, name, guild] = &row[..] else { continue };
            let (Ok(channel), Ok(guild)) = (channel.parse(), guild.parse::<u64>()) else { continue };
            let guild = Some(guild).filter(|guild| *guild != 0);
            let place = match guild {
                Some(guild) => state::guild_name(guild).await,
                None => "Group".to_owned(),
            };
            items.push(Item::Row(format!("{name} · {place}"), vec![("Open", Act::Go(guild, channel, None))]));
        }
        let people = rows("SELECT json_extract(CAST(c.v AS TEXT), '$.id'), coalesce(json_extract(CAST(u.v AS TEXT), '$.global_name'), json_extract(CAST(u.v AS TEXT), '$.username')) AS name FROM channels c JOIN users u ON CAST(u.k AS INTEGER) = CAST(json_extract(CAST(c.v AS TEXT), '$.recipient_ids[0]') AS INTEGER) WHERE json_extract(CAST(c.v AS TEXT), '$.type') = 1 AND name LIKE ?1 ORDER BY instr(lower(name), lower(?2)), name LIMIT 30", &like, &typed).await;
        if !people.is_empty() {
            items.push(Item::Heading("Direct messages".to_owned()));
        }
        for row in people {
            if let [channel, name] = &row[..]
                && let Ok(channel) = channel.parse()
            {
                items.push(Item::Row(name.clone(), vec![("Open", Act::Go(None, channel, None))]));
            }
        }
    }
    if items.len() < 3 {
        items.push(Item::Line("Nothing has that in its name".to_owned()));
    }
    pages::open(if is!(CommandPalette) { "Command Palette" } else { "Servers" }, items);
}

#[cfg(any(plugin = "ServerSearch", plugin = "CommandPalette"))]
async fn rows(query: &str, like: &str, typed: &str) -> Vec<Vec<String>> {
    match sql(query.to_owned(), vec![like.to_owned(), typed.to_owned()]).await {
        Ok(rows) => rows.rows.into_iter().map(|row| row.into_iter().map(|cell| match cell {
            Cell::Text(text) => text,
            Cell::Integer(number) => number.to_string(),
            _ => String::new(),
        }).collect()).collect(),
        Err(why) => {
            state::warn(&why);
            vec![]
        }
    }
}

/// What a page of these plugins does.
pub async fn act(what: &str, arg: String, typed: Option<String>) -> Done {
    match (what, typed) {
        #[cfg(any(plugin = "ServerSearch", plugin = "CommandPalette"))]
        ("search", Some(typed)) => search(&typed).await,
        #[cfg(plugin = "CommandPalette")]
        ("voice", _) => voice(match arg.as_str() {
            "mute" => VoiceAction::ToggleMute,
            "deafen" => VoiceAction::ToggleDeafen,
            _ => VoiceAction::Leave,
        }).await?,
        #[cfg(plugin = "FriendTags")]
        ("edit-tag", _) => tag(arg.parse().unwrap_or(0)).await,
        #[cfg(plugin = "FriendTags")]
        ("tag", Some(typed)) => {
            let user: u64 = arg.parse().map_err(|_| "Nobody is chosen")?;
            let mut all = tags();
            let new: Vec<String> = typed.split(',').map(|tag| short(tag, 30)).filter(|tag| !tag.is_empty()).take(20).collect();
            if new.is_empty() { all.remove(&user) } else { all.insert(user, new) };
            keep_tags(&all);
            state::redraw(F::FriendTags, None);
            pages::close();
            ui::toast("Saved");
        }
        _ => {}
    }
    Ok(())
}

/// The tags you gave people.
pub fn tags() -> std::collections::BTreeMap<u64, Vec<String>> {
    let all = state::kept("tags").map(|kept| kept.entries()).unwrap_or_default();
    all.into_iter().filter_map(|(user, tags)| Some((user.parse().ok()?, tags.items().iter().filter_map(Value::text).collect()))).collect()
}

fn keep_tags(all: &std::collections::BTreeMap<u64, Vec<String>>) {
    let all: Vec<String> = all.iter().map(|(user, tags)| format!("\"{user}\":[{}]", tags.iter().map(|tag| state::quoted(tag)).collect::<Vec<_>>().join(","))).collect();
    state::keep("tags", &format!("{{{}}}", all.join(",")));
}

pub async fn tag(user: u64) {
    let now = tags().remove(&user).unwrap_or_default().join(", ");
    pages::open(&format!("Tags for {}", state::user_name(user).await), vec![
        Item::Line("Only you see these. Separate them with commas, and leave the box empty to remove them.".to_owned()),
        Item::Type { initial: now, hint: "work, chess, from school", act: Act::Tab("tag", user.to_string()) },
    ]);
}

/// Everyone with a tag, or with one that holds `wanted`.
pub async fn tagged(wanted: &str) {
    let wanted = wanted.to_lowercase();
    let mut items = Vec::new();
    for (user, tags) in tags() {
        if wanted.is_empty() || tags.iter().any(|tag| tag.to_lowercase().contains(&wanted)) {
            items.push(Item::Row(format!("{}: {}", state::user_name(user).await, tags.join(", ")), vec![("Edit", Act::Tab("edit-tag", user.to_string())), ("Copy Id", Act::Copy(user.to_string()))]));
        }
    }
    if items.is_empty() {
        items.push(Item::Line("Nobody has such a tag. Give one from a person's menu.".to_owned()));
    }
    pages::open("Friend Tags", items);
}

/// Opens the call a person you follow went to.
pub async fn followed(user: u64, channel: u64, guild: Option<u64>) {
    if !state::ids(ONLY, "ids").contains(&user) {
        return;
    }
    let name = state::user_name(user).await;
    let place = state::channel(channel).await.0;
    ui::toast(&format!("{name} went to {place}. Press Join there to follow."));
    state::go(guild, channel, None);
}
