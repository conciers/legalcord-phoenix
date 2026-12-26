//! What reacts to Discord's events, to the clock and to what the client sends.

use std::collections::{BTreeMap, HashSet};

use command_core::{proto, reading};

use crate::{
    catalog::F,
    net,
    state::{self, Verdict, Guild, Job, Role, Seen, Tie, Voice, flag, go, id, ids, list, me, number, on, redraw, short, shown, text, toggle, with, word, words},
    sunbird::plugin::{
        appearance,
        discord::{Response, share_sources},
        discord_write::{WriteMethod, share_screen},
        entities::{Message, MessageFlags},
        gateway::Payload,
        host,
        json::Value,
        log::{self, Level},
        messages::composer_text,
        regex::{Pattern, PatternFlags},
        stores::{Cell, sql},
        ui,
    },
};


pub async fn event(payload: &Payload) {
    let name = payload.event();
    #[cfg(plugin = "GatewayLogger")]
    {
        log::write(Level::Info, &name);
    }
    match name.as_str() {
        #[cfg(hears = "MESSAGE_CREATE")]
        "MESSAGE_CREATE" => {
            if let Some(seen) = state::seen(payload) {
                message(seen, &payload.json()).await;
            }
        }
        #[cfg(hears = "MESSAGE_UPDATE")]
        "MESSAGE_UPDATE" => {
            if let (Some(channel), Some(id), Some(text)) = (payload.channel(), payload.id(), payload.content()) {
                with(|state| {
                    if let Some(seen) = state.recent.get_mut(&channel).and_then(|list| list.iter_mut().find(|seen| seen.id == id)) {
                        seen.text = text;
                    }
                });
            }
        }
        #[cfg(hears = "MESSAGE_DELETE")]
        "MESSAGE_DELETE" => {
            if let (Some(channel), Some(id)) = (payload.channel(), payload.id()) {
                with(|state| {
                    if let Some(list) = state.recent.get_mut(&channel) {
                        list.retain(|seen| seen.id != id);
                    }
                    state.mine.retain(|seen| seen.id != id);
                });
            }
        }
        #[cfg(hears = "MESSAGE_ACK")]
        "MESSAGE_ACK" => {
            if let Some(channel) = payload.channel() {
                read_up(channel);
            }
        }
        #[cfg(hears = "MESSAGE_REACTION_ADD")]
        "MESSAGE_REACTION_ADD" => reaction(&payload.json()).await,
        #[cfg(plugin = "XSOverlay")]
        "CALL_CREATE" | "CALL_UPDATE" | "CALL_DELETE" => crate::apps::rings(&payload.json()).await,
        #[cfg(hears = "TYPING_START")]
        "TYPING_START" => typing(payload).await,
        #[cfg(hears = "READY")]
        "READY" => ready(&payload.json()),
        #[cfg(hears = "GUILD_CREATE")]
        "GUILD_CREATE" => {
            guild(&payload.json());
            keep_servers();
        }
        #[cfg(hears = "GUILD_DELETE")]
        "GUILD_DELETE" => {
            let json = payload.json();
            if json.get("unavailable").and_then(|gone| gone.boolean()) != Some(true)
                && let Some(gone) = id(&json, "id")
            {
                let name = state::guild_name(gone).await;
                parted(gone, &format!("You are no longer in the server {name}"));
                with(|state| state.guild_names.remove(&gone));
                keep_servers();
            }
        }
        #[cfg(hears = "CHANNEL_DELETE")]
        "CHANNEL_DELETE" => {
            let json = payload.json();
            if id(&json, "type") == Some(3)
                && let Some(gone) = id(&json, "id")
            {
                let name = word(&json, "name").unwrap_or_else(|| "without a name".to_owned());
                parted(gone, &format!("You are no longer in the group {name}"));
            }
        }
        #[cfg(hears = "RELATIONSHIP_ADD")]
        "RELATIONSHIP_ADD" => {
            learn_tie(&payload.json());
            keep_friends();
        }
        #[cfg(hears = "RELATIONSHIP_REMOVE")]
        "RELATIONSHIP_REMOVE" => {
            if let Some(user) = id(&payload.json(), "id") {
                let old = with(|state| state.ties.remove(&user));
                if old.is_some_and(|tie| tie.kind == 1) {
                    parted(user, &format!("{} is no longer your friend", state::user_name(user).await));
                }
                keep_friends();
                redraw(F::FriendshipRanks, Some(user));
            }
        }
        #[cfg(hears = "READY_SUPPLEMENTAL")]
        "READY_SUPPLEMENTAL" => {
            with(|state| {
                state.voices.clear();
                state.voices_known = true;
            });
            voices(&payload.json(), None).await;
        }
        #[cfg(any(hears = "VOICE_STATE_UPDATE", hears = "VOICE_STATE_UPDATE_BATCH"))]
        "VOICE_STATE_UPDATE" | "VOICE_STATE_UPDATE_BATCH" => {
            voices(&payload.json(), payload.guild()).await;
            #[cfg(plugin = "IllegalcordDynamicIsland")]
            {
                let channel = with(|state| state.voices.get(&me()).map(|voice| voice.channel));
                if let Some(channel) = channel {
                    state::channel(channel).await;
                }
                crate::fresh::island_changed(None);
            }
        }
        #[cfg(hears = "PASSIVE_UPDATE_V2")]
        "PASSIVE_UPDATE_V2" => {
            let (json, guild) = (payload.json(), payload.guild());
            for voice in list(&json, "updated_voice_states") {
                moved(&voice, guild).await;
            }
            for user in list(&json, "removed_voice_states") {
                if let Some(user) = user.unsigned() {
                    went(user, None).await;
                }
            }
        }
        #[cfg(plugin = "BetterActivities")]
        "PRESENCE_UPDATE" => crate::fresh::doing(&payload.json()),
        #[cfg(plugin = "BetterActivities")]
        "GUILD_MEMBER_LIST_UPDATE" => crate::shape::listed(&payload.json()).iter().for_each(crate::fresh::doing),
        #[cfg(hears = "PRESENCE_UPDATE")]
        "PRESENCE_UPDATE" => {
            let json = payload.json();
            if let Some(user) = json.get("user").and_then(|user| id(&user, "id")) {
                let link = list(&json, "activities").iter().filter_map(|activity| word(activity, "state")).find_map(|said| Some((*reading::urls(&said).first()?).to_owned()));
                with(|state| match link {
                    Some(link) => state.status_links.insert(user, link),
                    None => state.status_links.remove(&user),
                });
            }
        }
        #[cfg(hears = "SESSIONS_REPLACE")]
        "SESSIONS_REPLACE" => {
            let json = payload.json();
            let playing = json.items().iter().flat_map(|session| list(session, "activities")).any(|activity| id(&activity, "type") == Some(0));
            hold(F::AutoDNDWhilePlaying, playing).await;
        }
        #[cfg(hears = "VOICE_SERVER_UPDATE")]
        "VOICE_SERVER_UPDATE" => {
            // The payload also holds a token, which is nobody's business.
            if let Some(server) = word(&payload.json(), "endpoint") {
                ui::toast(&format!("Voice server: {}", server.split(':').next().unwrap_or(&server)));
            }
        }
        #[cfg(any(hears = "STREAM_CREATE", hears = "STREAM_UPDATE"))]
        "STREAM_CREATE" | "STREAM_UPDATE" => watched(&payload.json()).await,
        _ => {}
    }
}

fn read_up(channel: u64) {
    let had = with(|state| {
        state.heard.remove(&channel);
        state.unread.remove(&channel)
    });
    if had.is_some() {
        redraw(F::UnreadCountBadge, Some(channel));
    }
}

async fn message(seen: Seen, json: &Value) {
    #[cfg(plugin = "SidebarChat")]
    crate::fresh::arrived(json);
    #[cfg(plugin = "IllegalcordDynamicIsland")]
    if seen.author != me() && (seen.guild.is_none() || list(json, "mentions").iter().any(|user| id(user, "id") == Some(me()))) {
        crate::fresh::island_changed(Some(format!("{}: {}", seen.name, short(&seen.text, 60))));
    }
    let me = me();
    let mine = seen.author == me;
    let here = ui::current_place().channel == Some(seen.channel);
    with(|state| {
        let recent = state.recent.entry(seen.channel).or_default();
        recent.push(seen.clone());
        if recent.len() > 100 {
            recent.remove(0);
        }
        if state.recent.len() > 300 {
            let old = state.recent.iter().min_by_key(|(_, list)| list.last().map_or(0, |seen| seen.id)).map(|(channel, _)| *channel);
            if let Some(old) = old {
                state.recent.remove(&old);
            }
        }
        state.names.insert(seen.author, seen.name.clone());
        if let Some(flags) = json.get("author").and_then(|author| id(&author, "public_flags")) {
            state.flags.insert(seen.author, flags);
        }
        if let (Some(guild), Some(member)) = (seen.guild, json.get("member")) {
            state.member_roles.insert((guild, seen.author), list(&member, "roles").iter().filter_map(Value::unsigned).collect());
        }
        if mine {
            state.mine.push(seen.clone());
            if state.mine.len() > 500 {
                state.mine.remove(0);
            }
        }
    });
    #[cfg(plugin = "XSOverlay")]
    if !mine {
        let named = list(json, "mentions").iter().any(|who| id(who, "id") == Some(me)) || json.get("mention_everyone").and_then(|all| all.boolean()) == Some(true);
        crate::apps::vr(&seen, named).await;
    }
    if mine {
        read_up(seen.channel);
    } else if !here && is!(UnreadCountBadge) {
        with(|state| *state.unread.entry(seen.channel).or_default() += 1);
        redraw(F::UnreadCountBadge, Some(seen.channel));
    }
    #[cfg(any(plugin = "MessagePeek", plugin = "Ghosted", plugin = "IRememberYou", plugin = "Streaks"))]
    if seen.guild.is_none() {
        direct(&seen, mine).await;
    }
    if mine {
        return;
    }
    #[cfg(any(plugin = "Moyai", plugin = "Animalese"))]
    {
        crate::extra::heard(&seen, here);
    }
    let mentioned = list(json, "mentions").iter().any(|user| id(user, "id") == Some(me));
    let says = || if seen.text.is_empty() { "sent something without text".to_owned() } else { short(&seen.text, 180) };
    if is!(MessageNotifier) && !here && ids(F::MessageNotifier, "ids").contains(&seen.author) {
        ui::notify(&seen.name, Some(&says()), false);
    } else if is!(ToastNotifications) && !here {
        let direct = seen.guild.is_none() && flag(F::ToastNotifications, "dms");
        if direct || (mentioned && flag(F::ToastNotifications, "mentions")) {
            ui::notify(&seen.name, Some(&says()), false);
        }
    }
    #[cfg(plugin = "BypassStatus")]
    if !here {
        let chosen = ids(F::BypassStatus, "ids");
        let hit = [Some(seen.author), Some(seen.channel), seen.guild].iter().flatten().any(|id| chosen.contains(id));
        if hit && settings().await.and_then(|settings| proto::status(&settings)).as_deref() == Some("dnd") {
            ui::notify(&seen.name, Some(&says()), true);
        }
    }
    // Never pulls the user away from something half written.
    #[cfg(plugin = "AutoJumpToMessage")]
    if !here && ids(F::AutoJumpToMessage, "ids").contains(&seen.author) && composer_text().is_none_or(|text| text.trim().is_empty()) {
        go(seen.guild, seen.channel, Some(seen.id));
    }
    #[cfg(plugin = "HopOn")]
    if here {
        let url = text(F::HopOn, "url");
        match Pattern::parse(&text(F::HopOn, "pattern"), PatternFlags::IGNORE_CASE) {
            Ok(pattern) if !pattern.find(&seen.text).is_empty() && host::now().saturating_sub(with(|state| state.due.get(&F::HopOn).copied()).unwrap_or(0)) > 60_000 => {
                with(|state| state.due.insert(F::HopOn, host::now()));
                if ui::open_url(&url).is_err() {
                    ui::toast("The Hop On link can't be opened");
                }
            }
            Ok(_) => {}
            Err(why) => state::warn(&format!("Hop On's pattern: {why}")),
        }
    }
}

/// A direct message's traces: the last words, the people who wrote and the days both wrote.
async fn direct(seen: &Seen, mine: bool) {
    let Some(user) = (if mine { state::partner(seen.channel).await } else { Some(seen.author) }) else { return };
    #[cfg(any(plugin = "MessagePeek", plugin = "Ghosted"))]
    if state::partner(seen.channel).await.is_some() {
        let text = if seen.text.is_empty() { "📎".to_owned() } else { short(&seen.text, 40) };
        with(|state| state.peeks.insert(user, if mine { format!("You: {text}") } else { text }));
        redraw(F::MessagePeek, Some(user));
        redraw(F::Ghosted, Some(user));
    }
    #[cfg(plugin = "IRememberYou")]
    if !mine && !seen.bot {
        let people = state::kept("people").unwrap_or_else(|| Value::parse("{}").expect("valid"));
        let entry = format!("{{\"name\":{},\"channel\":\"{}\",\"last\":\"{}\"}}", state::quoted(&seen.name), seen.channel, seen.id);
        people.set(&user.to_string(), &entry);
        state::keep("people", &people.to_text());
    }
    #[cfg(plugin = "Streaks")]
    {
        let today = state::today();
        let new = with(|state| {
            let days = state.days.entry(user).or_default();
            let side = if mine { &mut days.1 } else { &mut days.0 };
            if side.contains(&today) {
                return false;
            }
            side.push(today);
            if side.len() > 1000 {
                side.remove(0);
            }
            true
        });
        if new {
            let joined = |days: &[u32]| days.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
            let all = with(|state| state.days.iter().map(|(user, (a, b))| format!("\"{user}\":[[{}],[{}]]", joined(a), joined(b))).collect::<Vec<_>>().join(","));
            state::keep("streaks", &format!("{{{all}}}"));
            redraw(F::Streaks, Some(user));
        }
    }
}

pub fn load_streaks() {
    let Some(kept) = state::kept("streaks") else { return };
    let side = |value: Option<&Value>| value.map(|side| side.items().iter().filter_map(|day| u32::try_from(day.unsigned()?).ok()).collect::<Vec<u32>>()).unwrap_or_default();
    let days = kept.entries().into_iter().filter_map(|(user, sides)| {
        let sides = sides.items();
        Some((user.parse().ok()?, (side(sides.first()), side(sides.get(1)))))
    });
    let days = days.collect();
    with(|state| state.days = days);
}

async fn reaction(json: &Value) {
    let (Some(message), Some(user)) = (id(json, "message_id"), id(json, "user_id")) else { return };
    let emoji = json.get("emoji").and_then(|emoji| word(&emoji, "name")).unwrap_or_else(|| "?".to_owned());
    let name = json.get("member").and_then(|member| shown(&member.get("user")?));
    let name = match name {
        Some(name) => name,
        None => state::user_name(user).await,
    };
    with(|state| {
        state.reactions.push((message, name, emoji, host::now()));
        if state.reactions.len() > 5000 {
            state.reactions.remove(0);
        }
    });
}

async fn typing(payload: &Payload) {
    let Some(user) = id(&payload.json(), "user_id") else { return };
    if with(|state| state.ties.get(&user).is_none_or(|tie| tie.kind != 1)) {
        return;
    }
    let until = host::now() + 10_000;
    with(|state| state.typing.insert(user, until));
    redraw(F::TypingFriends, Some(user));
    state::later(Job::Untype(user));
}

// Friends and servers.

fn learn_tie(json: &Value) {
    let user = json.get("user");
    let Some(who) = user.as_ref().and_then(|user| id(user, "id")).or_else(|| id(json, "id")) else { return };
    let since = word(json, "since").and_then(|since| command_core::text::epoch(&since)).unwrap_or(0);
    let tie = Tie { kind: id(json, "type").unwrap_or(0), since };
    with(|state| {
        state.ties.insert(who, tie);
        if let Some(name) = user.as_ref().and_then(shown) {
            state.names.insert(who, name);
        }
    });
    redraw(F::FriendshipRanks, Some(who));
}

pub fn guild(json: &Value) {
    let Some(guild) = id(json, "id") else { return };
    let properties = json.get("properties");
    let from = |key: &str| properties.as_ref().and_then(|properties| properties.get(key)).or_else(|| json.get(key));
    let roles = list(json, "roles").iter().filter_map(role).collect();
    let owner = from("owner_id").and_then(|owner| owner.unsigned()).unwrap_or(0);
    let name = from("name").and_then(|name| name.text());
    with(|state| {
        state.guilds.insert(guild, Guild { owner, roles });
        if let Some(name) = name {
            state.guild_names.insert(guild, name);
        }
    });
}

pub fn role(json: &Value) -> Option<(u64, Role)> {
    let number = |key: &str| json.get(key).and_then(|value| value.integer()).unwrap_or(0);
    let color = u32::try_from(number("color")).unwrap_or(0);
    Some((id(json, "id")?, Role { name: word(json, "name")?, color, place: number("position") }))
}

fn ready(json: &Value) {
    for user in list(json, "users") {
        if let (Some(user), Some(name)) = (id(&user, "id"), shown(&user)) {
            with(|state| state.names.insert(user, name));
        }
    }
    with(|state| {
        state.ties.clear();
        state.guild_names.clear();
    });
    list(json, "relationships").iter().for_each(learn_tie);
    list(json, "guilds").iter().for_each(guild);
    #[cfg(plugin = "RelationshipNotifier")]
    {
        let gone = |key: &str, now: &dyn Fn(u64) -> bool| -> Vec<String> {
            let Some(old) = state::kept(&format!("{key}_{}", me())) else { return vec![] };
            let old = old.entries().into_iter().filter(|(id, _)| id.parse().is_ok_and(|id| !now(id)));
            old.filter_map(|(_, name)| name.text()).collect()
        };
        let (friends, servers) = with(|state| {
            let friends: HashSet<u64> = state.ties.iter().filter(|(_, tie)| tie.kind == 1).map(|(user, _)| *user).collect();
            (friends, state.guild_names.keys().copied().collect::<HashSet<u64>>())
        });
        for (what, names) in [("Friends", gone("friends", &|id| friends.contains(&id))), ("Servers", gone("servers", &|id| servers.contains(&id)))] {
            if !names.is_empty() {
                ui::notify(&format!("{what} gone while you were away"), Some(&names.join(", ")), true);
            }
        }
        keep_friends();
        keep_servers();
    }
    state::later(Job::Ready);
}

fn keep_named(key: &str, list: &BTreeMap<u64, String>) {
    let all: Vec<String> = list.iter().map(|(id, name)| format!("\"{id}\":{}", state::quoted(name))).collect();
    state::keep(&format!("{key}_{}", me()), &format!("{{{}}}", all.join(",")));
}

fn keep_friends() {
    #[cfg(plugin = "RelationshipNotifier")]
    {
        let list = with(|state| {
            let friends = state.ties.iter().filter(|(_, tie)| tie.kind == 1);
            friends.map(|(user, _)| (*user, state.names.get(user).cloned().unwrap_or_else(|| format!("User {user}")))).collect()
        });
        keep_named("friends", &list);
    }
}

fn keep_servers() {
    #[cfg(plugin = "RelationshipNotifier")]
    {
        keep_named("servers", &with(|state| state.guild_names.iter().map(|(id, name)| (*id, name.clone())).collect()));
    }
}

/// Tells of something the user lost, unless they left it themself.
fn parted(id: u64, what: &str) {
    if !with(|state| state.parted.remove(&id)) && is!(RelationshipNotifier) {
        ui::notify("Relationship Notifier", Some(what), true);
    }
}

/// Friends as the cache has them, for when the plugin starts after Discord did.
pub async fn learn_ties() {
    let Ok(rows) = sql("SELECT CAST(v AS TEXT) FROM relationships".to_owned(), vec![]).await else { return };
    for row in rows.rows {
        if let Some(Cell::Text(json)) = row.first()
            && let Some(json) = Value::parse(json)
        {
            learn_tie(&json);
        }
    }
}

// Voice.

async fn voices(json: &Value, guild: Option<u64>) {
    // One state, a list of them, or either under servers.
    let guild = id(json, "guild_id").or(guild);
    if id(json, "user_id").is_some() {
        moved(json, guild).await;
        return;
    }
    let mut lists: Vec<(Option<u64>, Value)> = json.items().into_iter().map(|item| (guild, item)).collect();
    lists.extend(list(json, "voice_states").into_iter().map(|state| (guild, state)));
    for server in list(json, "guilds").iter().chain(&list(json, "merged_voice_states")) {
        let guild = id(server, "id").or(id(server, "guild_id"));
        lists.extend(list(server, "voice_states").into_iter().map(|state| (guild, state)));
    }
    for (guild, state) in lists {
        moved(&state, guild).await;
    }
}

async fn moved(json: &Value, guild: Option<u64>) {
    let Some(user) = id(json, "user_id") else { return };
    let is = |key: &str| json.get(key).and_then(|value| value.boolean()) == Some(true);
    if let Some(name) = json.get("member").and_then(|member| shown(&member.get("user")?)) {
        with(|state| state.names.insert(user, name));
    }
    let voice = id(json, "channel_id").map(|channel| Voice {
        channel,
        guild: id(json, "guild_id").or(guild),
        stream: is("self_stream"),
        video: is("self_video"),
    });
    went(user, voice).await;
}

/// `user` is now in `new`, or in no voice channel.
async fn went(user: u64, new: Option<Voice>) {
    let me = me();
    let (old, mine, known) = with(|state| {
        let old = state.voices.remove(&user);
        if let Some(new) = new {
            state.voices.insert(user, new);
        }
        (old, state.voices.get(&me).map(|voice| voice.channel), state.voices_known)
    });
    let (from, to) = (old.map(|voice| voice.channel), new.map(|voice| voice.channel));
    #[cfg(plugin = "FollowVoiceUser")]
    if let Some(new) = new.filter(|new| known && user != me && from != Some(new.channel) && mine != Some(new.channel)) {
        crate::extra::followed(user, new.channel, new.guild).await;
    }
    #[cfg(any(plugin = "StaffDetector", plugin = "DetectBlock", plugin = "VoiceRejoin"))]
    if from != to {
        crate::calls::moved(user, new, mine, known).await;
    }
    if user == me {
        if from != to {
            if to.is_none() {
                with(|state| state.watchers.clear());
            }
            #[cfg(plugin = "StatusWhileActive")]
            hold(F::StatusWhileActive, to.is_some()).await;
            #[cfg(plugin = "InstantScreenshare")]
            if from.is_none() {
                share().await;
            }
        }
        return;
    }
    if let Some((channel, limit)) = with(|state| state.waiting)
        && with(|state| state.voices.values().filter(|voice| voice.channel == channel).count()) < limit
    {
        with(|state| state.waiting = None);
        ui::notify("There's room", Some(&format!("You can join {} now", state::channel(channel).await.0)), true);
    }
    // The first list of who is where is not news.
    if !known {
        return;
    }
    if from != to {
        let name = state::user_name(user).await;
        let near = mine.is_some() && (from == mine || to == mine);
        if near {
            let what = match (from == mine, to) {
                (false, _) => format!("{name} joined"),
                (true, None) => format!("{name} left"),
                (true, Some(channel)) => format!("{name} moved to {}", state::channel(channel).await.0),
            };
            #[cfg(plugin = "VcNarrator")]
            {
                ui::toast(&what);
            }
            note(&what);
        } else if let (None, Some(channel)) = (from, to)
            && is!(VoiceJoinMessages)
        {
            let only = ids(F::VoiceJoinMessages, "only");
            let friend = with(|state| state.ties.get(&user).is_some_and(|tie| tie.kind == 1));
            if if only.is_empty() { friend } else { only.contains(&user) } {
                ui::toast(&format!("{name} joined {}", state::channel(channel).await.0));
            }
        }
    }
    if let Some(new) = new.filter(|new| Some(new.channel) == mine) {
        let before = old.filter(|old| old.channel == new.channel);
        let began = |now: bool, then: fn(&Voice) -> bool| now && !before.as_ref().is_some_and(then);
        for (began, what) in [
            (began(new.stream, |old| old.stream), "is sharing their screen"),
            (began(new.video, |old| old.video) && flag(F::ScreenShareAlert, "camera"), "turned on their camera"),
        ] {
            if began {
                let what = format!("{} {what}", state::user_name(user).await);
                #[cfg(plugin = "ScreenShareAlert")]
                {
                    ui::notify("Voice", Some(&what), false);
                }
                note(&what);
            }
        }
    }
}

fn note(what: &str) {
    #[cfg(plugin = "VoiceChannelLog")]
    {
        let line = format!("{}  {what}", reading::clock(host::now(), state::offset()));
        with(|state| {
            state.log.push(line);
            if state.log.len() > 500 {
                state.log.remove(0);
            }
        });
    }
}

async fn share() {
    let why = match share_sources().await {
        Ok(sources) => match sources.screens.into_iter().next() {
            Some(screen) => share_screen(screen.id, Some(flag(F::InstantScreenshare, "sound"))).await.err(),
            None => Some("no screen was found".to_owned()),
        },
        Err(why) => Some(why),
    };
    if let Some(why) = why {
        ui::toast(&format!("Your screen isn't shared: {why}"));
    }
}

async fn watched(json: &Value) {
    let me = me();
    if !word(json, "stream_key").is_some_and(|key| key.ends_with(&format!(":{me}"))) {
        return;
    }
    let now: HashSet<u64> = list(json, "viewer_ids").iter().filter_map(Value::unsigned).filter(|user| *user != me).collect();
    let new: Vec<u64> = with(|state| {
        let new = now.difference(&state.watchers).copied().collect();
        state.watchers = now;
        new
    });
    for user in new {
        ui::toast(&format!("{} is watching your stream", state::user_name(user).await));
    }
}

// Status.

/// Discord's settings of the account, as the client last kept them.
pub async fn settings() -> Option<Vec<u8>> {
    match sql(sunbird_sdk::USER_SETTINGS.to_owned(), vec![]).await.ok()?.rows.into_iter().next()?.into_iter().next()? {
        Cell::Text(text) => reading::unbase64(text.trim_matches('"')),
        Cell::Blob(bytes) => Some(match std::str::from_utf8(&bytes).ok().and_then(|text| reading::unbase64(text.trim_matches('"'))) {
            Some(decoded) => decoded,
            None => bytes,
        }),
        _ => None,
    }
}

async fn put(settings: Option<Vec<u8>>) -> Result<(), String> {
    let settings = settings.ok_or("Your status settings can't be read")?;
    let body = format!("{{\"settings\":\"{}\"}}", reading::base64(&settings));
    net::write(WriteMethod::Patch, "/users/@me/settings-proto/1".to_owned(), Some(body)).await?;
    Ok(())
}

pub async fn set_custom(custom: Option<&proto::Custom>) -> Result<(), String> {
    let now = settings().await.ok_or("Your status settings can't be read")?;
    put(proto::with_custom(&now, custom)).await
}

/// Holds the status `feature` asks for while it is active, and puts the old one back after.
async fn hold(feature: F, active: bool) {
    let held = with(|state| state.holds.iter().any(|(by, _)| *by == feature));
    if held == active || (active && !on(feature)) {
        return;
    }
    let Some(now) = settings().await else { return };
    let current = proto::status(&now).unwrap_or_else(|| "online".to_owned());
    let to = with(|state| {
        if active {
            if state.holds.is_empty() {
                state.before = Some(current.clone());
            }
            None
        } else {
            let held = state.holds.iter().position(|(by, _)| *by == feature).map(|at| state.holds.remove(at));
            let next = state.holds.last().map(|(_, status)| status.clone());
            // A status the user picked meanwhile stays.
            let kept = held.is_some_and(|(_, status)| status == current);
            next.or_else(|| state.before.take().filter(|_| kept))
        }
    });
    let to = if active { Some(text(feature, "status")) } else { to };
    let Some(to) = to else { return };
    if active {
        with(|state| state.holds.push((feature, to.clone())));
    }
    if to != current
        && let Err(why) = put(proto::with_status(&now, &to)).await
    {
        ui::toast(&format!("Your status didn't change: {why}"));
    }
}

// The clock.

/// One beat, which asks for the next. A feature turned on or off starts the count anew.
pub async fn run(serial: u64) {
    let quick = is!(RecentDMSwitcher) || is!(DraftNavigator) || is!(KeepCurrentChannel);
    host::sleep(if quick { 1000 } else { 5000 }).await;
    if with(|state| state.ticking) == serial {
        tick().await;
        state::later(Job::Tick(serial));
    }
}

/// Whether `every` milliseconds have passed since this last said so.
fn due(feature: F, every: u64) -> bool {
    let now = host::now();
    with(|state| {
        let last = state.due.entry(feature).or_insert(now);
        let due = now.saturating_sub(*last) >= every;
        if due {
            *last = now;
        }
        due
    })
}

async fn tick() {
    #[cfg(plugin = "DiscordLock")]
    crate::extra::guard().await;
    #[cfg(anew)]
    crate::shape::visit(ui::current_place().guild).await;
    #[cfg(plugin = "DraftNavigator")]
    crate::fresh::draft();
    #[cfg(any(plugin = "MusicRichPresence", plugin = "RichPresence"))]
    {
        crate::apps::beat().await;
    }
    let place = ui::current_place();
    if let Some(channel) = place.channel {
        let new = with(|state| {
            let new = state.visited.last() != Some(&channel);
            if new {
                state.visited.retain(|known| *known != channel);
                state.visited.push(channel);
                if state.visited.len() > 50 {
                    state.visited.remove(0);
                }
            }
            new
        });
        if new && is!(KeepCurrentChannel) && with(|state| state.started) {
            state::keep("last_place", &format!("{{\"guild\":\"{}\",\"channel\":\"{channel}\"}}", place.guild.unwrap_or(0)));
        }
    }
    #[cfg(plugin = "VoiceStats")]
    if due(F::VoiceStats, 60_000) {
        let me = me();
        let near: Vec<u64> = with(|state| {
            let Some(mine) = state.voices.get(&me).map(|voice| voice.channel) else { return vec![] };
            state.voices.iter().filter(|(user, voice)| **user != me && voice.channel == mine).map(|(user, _)| *user).collect()
        });
        if !near.is_empty() {
            let kept = state::kept("voice_minutes").unwrap_or_else(|| Value::parse("{}").expect("valid"));
            for user in near {
                let minutes = id(&kept, &user.to_string()).unwrap_or(0) + 1;
                kept.set(&user.to_string(), &minutes.to_string());
            }
            state::keep("voice_minutes", &kept.to_text());
        }
    }
    #[cfg(plugin = "ScheduledMessages")]
    {
        scheduled().await;
    }
    #[cfg(plugin = "StatusCycler")]
    if due(F::StatusCycler, minutes(F::StatusCycler, 1.0)) {
        cycle_status().await;
    }
    #[cfg(plugin = "ClanSwitcher")]
    if due(F::ClanSwitcher, minutes(F::ClanSwitcher, 10.0)) {
        let list = ids(F::ClanSwitcher, "ids");
        if !list.is_empty() {
            let guild = list[turn(F::ClanSwitcher) % list.len()];
            let body = format!("{{\"identity_enabled\":true,\"identity_guild_id\":\"{guild}\"}}");
            if let Err(why) = net::write(WriteMethod::Put, "/users/@me/clan".to_owned(), Some(body)).await {
                state::warn(&format!("server tag: {why}"));
            }
        }
    }
    #[cfg(plugin = "ScamLinkDetector")]
    if host::now().saturating_sub(with(|state| state.scams_at)) > 86_400_000 {
        learn_scams().await;
    }
    #[cfg(plugin = "IdleAutoRestart")]
    {
        let wait = minutes(F::IdleAutoRestart, 10.0);
        let me = me();
        let idle = with(|state| state.away.filter(|_| !state.voices.contains_key(&me)));
        let writing = composer_text().is_some_and(|text| !text.trim().is_empty());
        if !writing && idle.is_some_and(|since| host::now().saturating_sub(since) > wait) {
            with(|state| state.away = None);
            if let Err(why) = appearance::restart() {
                state::warn(&format!("restart: {why:?}"));
            }
        }
    }
}

fn minutes(feature: F, least: f64) -> u64 {
    (number(feature, "minutes").clamp(least, 100_000.0) * 60_000.0) as u64
}

fn turn(feature: F) -> usize {
    with(|state| {
        let turn = state.turn.entry(feature).or_default();
        *turn += 1;
        *turn - 1
    })
}

/// A line of a status list: an emoji first if there is one, then the text.
pub fn phrase(line: &str) -> proto::Custom {
    let (first, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
    let emoji = !first.is_empty() && first.chars().all(|c| !c.is_ascii() && !c.is_alphabetic());
    let (emoji, text) = if emoji { (first, rest.trim()) } else { ("", line.trim()) };
    proto::Custom { text: command_core::text::clip(text, 128), emoji: emoji.to_owned(), until: 0 }
}

async fn cycle_status() {
    let all = text(F::StatusCycler, "phrases");
    let lines: Vec<&str> = all.lines().filter(|line| !line.trim().is_empty()).collect();
    if lines.is_empty() {
        return;
    }
    let at = if flag(F::StatusCycler, "random") { state::rng().next() as usize } else { turn(F::StatusCycler) };
    if let Err(why) = set_custom(Some(&phrase(lines[at % lines.len()]))).await {
        state::warn(&format!("status: {why}"));
    }
}

/// Messages waiting to go out: when, where and what.
pub fn schedule() -> Vec<(u64, u64, String)> {
    let kept = state::kept(&format!("scheduled_{}", me())).map(|kept| kept.items()).unwrap_or_default();
    kept.iter().filter_map(|item| Some((id(item, "at")?, id(item, "channel")?, word(item, "text")?))).collect()
}

pub fn keep_schedule(all: &[(u64, u64, String)]) {
    let all: Vec<String> = all.iter().map(|(at, channel, text)| format!("{{\"at\":\"{at}\",\"channel\":\"{channel}\",\"text\":{}}}", state::quoted(text))).collect();
    state::keep(&format!("scheduled_{}", me()), &format!("[{}]", all.join(",")));
}

async fn scheduled() {
    let now = host::now();
    let (due, waiting): (Vec<_>, Vec<_>) = schedule().into_iter().partition(|(at, ..)| *at <= now);
    if due.is_empty() {
        return;
    }
    // Saved first, so that nothing can go out twice.
    keep_schedule(&waiting);
    for (at, channel, text) in due {
        let name = state::channel(channel).await.0;
        if now - at > 600_000 {
            ui::notify("Scheduled message not sent", Some(&format!("Discord wasn't running at its time. For {name}: {}", short(&text, 200))), true);
        } else if let Err(why) = crate::send::say(channel, &text).await {
            ui::notify("Scheduled message not sent", Some(&format!("{why}. For {name}: {}", short(&text, 200))), true);
        } else {
            ui::toast(&format!("Sent your scheduled message to {name}"));
        }
    }
}

pub async fn learn_scams() {
    with(|state| state.scams_at = host::now());
    match net::download("https://raw.githubusercontent.com/Discord-AntiScam/scam-links/main/list.txt").await {
        Ok(list) => {
            let list = String::from_utf8_lossy(&list).lines().map(|line| line.trim().to_ascii_lowercase()).filter(|line| line.contains('.')).collect();
            with(|state| state.scams = list);
            redraw(F::ScamLinkDetector, None);
        }
        Err(why) => state::warn(&format!("scam list: {why}")),
    }
}

/// The host in `text` on the scam list, its parent domains counted.
pub fn scam(text: &str) -> Option<String> {
    reading::urls(text).into_iter().filter_map(reading::host).find(|host| {
        with(|state| {
            let mut part = host.as_str();
            loop {
                if state.scams.contains(part) {
                    return true;
                }
                match part.split_once('.') {
                    Some((_, rest)) if rest.contains('.') => part = rest,
                    _ => return false,
                }
            }
        })
    })
}

/// Once Discord has its data.
pub async fn settled() {
    #[cfg(plugin = "KeepCurrentChannel")]
    if !with(|state| std::mem::replace(&mut state.started, true)) {
        host::sleep(3000).await;
        let last = state::kept("last_place");
        if let Some((guild, channel)) = last.and_then(|last| Some((id(&last, "guild")?, id(&last, "channel")?)))
            && ui::current_place().channel != Some(channel)
        {
            go(Some(guild), channel, None);
        }
    }
    #[cfg(any(plugin = "MessagePeek", plugin = "Ghosted"))]
    {
        peeks().await;
    }
    #[cfg(plugin = "CustomFolderIcons")]
    crate::looks::folders().await;
}

async fn peeks() {
    let query = "SELECT json_extract(CAST(c.v AS TEXT), '$.recipient_ids[0]'), CAST(m.v AS TEXT) FROM channels c JOIN messages m \
                 ON m.k = printf('%020d:%020d', json_extract(CAST(c.v AS TEXT), '$.id'), json_extract(CAST(c.v AS TEXT), '$.last_message_id')) \
                 WHERE json_extract(CAST(c.v AS TEXT), '$.type') = 1 LIMIT 500";
    let rows = match sql(query.to_owned(), vec![]).await {
        Ok(rows) => rows.rows,
        Err(why) => return state::warn(&why),
    };
    for row in rows {
        let user = match row.first() {
            Some(Cell::Text(user)) => user.parse().ok(),
            Some(Cell::Integer(user)) => u64::try_from(*user).ok(),
            _ => None,
        };
        if let (Some(user), Some(Cell::Text(json))) = (user, row.get(1))
            && let Some(json) = Value::parse(json)
        {
            let text = word(&json, "content").map_or_else(|| "📎".to_owned(), |text| short(&text, 40));
            let mine = json.get("author").and_then(|author| id(&author, "id")) == Some(me());
            with(|state| state.peeks.insert(user, if mine { format!("You: {text}") } else { text }));
        }
    }
    redraw(F::MessagePeek, None);
    redraw(F::Ghosted, None);
}

// Changes to what arrives.

/// Changes `message` as the features ask. False when it should not show at all.
fn cleaned(message: &Message) -> bool {
    let author = message.author().and_then(|author| author.id()).unwrap_or(0);
    #[cfg(plugin = "ClientSideBlock")]
    if ids(F::ClientSideBlock, "ids").contains(&author) {
        return false;
    }
    let old = message.content().unwrap_or_default();
    let mut text = old.clone();
    #[cfg(plugin = "WhitelistedEmojis")]
    if let Some(plain) = reading::plain_emojis(&text, &words(F::WhitelistedEmojis, "allowed"))
    {
        text = plain;
    }
    #[cfg(plugin = "ContentWarning")]
    if author != me() && !text.starts_with("||") {
        let lower = text.to_lowercase();
        if words(F::ContentWarning, "words").iter().any(|word| lower.contains(word.as_str())) {
            text = format!("||{}||", text.replace("||", ""));
        }
    }
    if text != old {
        let _ = message.set_content(&text);
    }
    #[cfg(plugin = "StickerBlocker")]
    {
        let blocked = ids(F::StickerBlocker, "ids");
        let stickers = message.sticker_items();
        let kept: Vec<_> = stickers.iter().filter(|sticker| !blocked.contains(&sticker.id)).cloned().collect();
        if kept.len() < stickers.len() {
            if kept.is_empty() && text.is_empty() {
                let _ = message.set_content("*Blocked sticker*");
            }
            let _ = message.set_sticker_items(&kept);
        }
    }
    #[cfg(plugin = "DiscordHardened")]
    crate::tabs::harden(message);
    // Discord leaves out a link that is the whole message and shows only its picture.
    #[cfg(plugin = "ImageLink")]
    if !message.embeds().is_empty() && !text.ends_with('\u{200b}') && text.split_whitespace().all(|word| word.starts_with("https://") || word.starts_with("http://")) && !text.is_empty() {
        let _ = message.set_content(&format!("{text}\u{200b}"));
    }
    #[cfg(plugin = "FixImagesQuality")]
    {
        let json = message.json();
        for file in list(&json, "attachments") {
            let picture = word(&file, "content_type").is_some_and(|kind| kind.starts_with("image/"));
            if picture && let Some(url) = word(&file, "url").filter(|url| url.starts_with("https://cdn.discordapp.com/")) {
                file.set("proxy_url", &state::quoted(&url));
            }
        }
    }
    #[cfg(plugin = "ILoveSpam")]
    if let Some(author) = message.json().get("author")
        && let Some(flags) = id(&author, "public_flags").filter(|flags| flags >> 20 & 1 == 1)
    {
        author.set("public_flags", &(flags & !(1 << 20)).to_string());
    }
    true
}

pub fn rewrite(payload: &Payload) -> Verdict {
    #[cfg(shapes)]
    if let Some(verdict) = crate::shape::rewrite(payload) {
        return verdict;
    }
    let Some(message) = payload.message() else { return Verdict::Keep };
    if !cleaned(&message) {
        return Verdict::Drop;
    }
    if payload.event() != "MESSAGE_CREATE" {
        return Verdict::Keep;
    }
    let me = me();
    let author = message.author().and_then(|author| author.id()).unwrap_or(0);
    let json = message.json();
    let others = || list(&json, "mentions").iter().filter(|user| id(user, "id") != Some(me)).map(Value::to_text).collect::<Vec<_>>().join(",");
    let mut quiet = false;
    #[cfg(plugin = "ReplyPingControl")]
    if author != me && message.referenced().and_then(|to| to.author()?.id()) == Some(me) {
        if ids(F::ReplyPingControl, "deny").contains(&author) {
            json.set("mentions", &format!("[{}]", others()));
        } else if (flag(F::ReplyPingControl, "always") || ids(F::ReplyPingControl, "allow").contains(&author))
            && !list(&json, "mentions").iter().any(|user| id(user, "id") == Some(me))
        {
            let others = others();
            let comma = if others.is_empty() { "" } else { "," };
            json.set("mentions", &format!("[{others}{comma}{{\"id\":\"{me}\",\"username\":\"\",\"discriminator\":\"0\",\"avatar\":null}}]"));
        }
    }
    #[cfg(plugin = "SilenceUsers")]
    if ids(F::SilenceUsers, "ids").contains(&author) {
        json.set("mentions", &format!("[{}]", others()));
        json.set("mention_everyone", "false");
        json.set("mention_roles", "[]");
        quiet = true;
    }
    #[cfg(plugin = "OnePingPerDM")]
    if payload.guild().is_none() && author != me {
        quiet |= payload.channel().is_some_and(|channel| !with(|state| state.heard.insert(channel)));
    }
    if quiet {
        let _ = message.set_flags(message.flags() | MessageFlags::SUPPRESS_NOTIFICATIONS);
    }
    Verdict::Keep
}

/// The messages of a page of history as the features leave them.
pub fn history(status: u16, messages: &[Message]) -> Option<Response> {
    if !(200..300).contains(&status) {
        return None;
    }
    let shown: Vec<bool> = messages.iter().map(cleaned).collect();
    if shown.iter().all(|shown| *shown) {
        return None;
    }
    let kept: Vec<String> = messages.iter().zip(shown).filter(|(_, shown)| *shown).map(|(message, _)| message.json().to_text()).collect();
    Some(Response { status, body: format!("[{}]", kept.join(",")) })
}

/// The presence the client is about to send.
pub fn presence(d: &str) -> Verdict {
    let Some(json) = Value::parse(d) else { return Verdict::Keep };
    let since = id(&json, "since").filter(|since| *since > 0);
    with(|state| state.away = since);
    #[cfg(plugin = "SteamStatusSync")]
    {
        crate::extra::steam(&word(&json, "status").unwrap_or_default());
    }
    let hidden = if is!(IgnoreActivities) { words(F::IgnoreActivities, "names") } else { vec![] };
    let rules = if is!(RPCEditor) { text(F::RPCEditor, "rules") } else { String::new() };
    let mut changed = false;
    let mut all = Vec::new();
    for activity in list(&json, "activities") {
        let name = word(&activity, "name").unwrap_or_default();
        // Those of games and apps carry the application's id.
        let app = is!(NoRPC) && id(&activity, "application_id").is_some();
        if app || hidden.contains(&name.to_lowercase()) {
            changed = true;
            continue;
        }
        let new = rules.lines().filter_map(|rule| rule.split_once('=')).find(|(old, _)| old.trim().eq_ignore_ascii_case(&name));
        if let Some((_, new)) = new {
            changed |= activity.set("name", &state::quoted(new.trim()));
        }
        all.push(activity.to_text());
    }
    #[cfg(plugin = "CustomRPC")]
    {
        let of = |key| text(F::CustomRPC, key).trim().to_owned();
        let mut own = format!("{{\"name\":{},\"type\":{}", state::quoted(&of("name")), of("type"));
        for key in ["details", "state"] {
            if !of(key).is_empty() {
                own.push_str(&format!(",\"{key}\":{}", state::quoted(&of(key))));
            }
        }
        if of("app").parse::<u64>().is_ok() {
            own.push_str(&format!(",\"application_id\":\"{}\"", of("app")));
            if !of("image").is_empty() {
                own.push_str(&format!(",\"assets\":{{\"large_image\":{}}}", state::quoted(&of("image"))));
            }
        }
        own.push('}');
        all.push(own);
        changed = true;
    }
    if !changed {
        return Verdict::Keep;
    }
    json.set("activities", &format!("[{}]", all.join(",")));
    Verdict::Replace(json.to_text())
}

/// Adds `user` to a feature's list or takes them out, and says which.
pub fn choose(feature: F, user: u64, added: &str, gone: &str) {
    ui::toast(if toggle(feature, "ids", user) { added } else { gone });
}
