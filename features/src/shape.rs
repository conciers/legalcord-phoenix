//! What changes servers, channels and what people are doing before Discord takes it in.

#![allow(unused)]

use command_core::clean;

use crate::{
    catalog::F,
    net,
    state::{self, Verdict, flag, id, ids, list, me, text, with, word},
    sunbird::plugin::{discord, discord_write, gateway::Payload, json::Value, rewrite, ui},
};

const SHOWS_IN_RESOURCES: u64 = 1 << 7;
const VOICE_ACTIVITY: u64 = 1 << 25;

/// A bit field, which Discord writes as words where it can be long.
fn bits(json: &Value, key: &str) -> Option<u64> {
    let value = json.get(key)?;
    value.unsigned().or_else(|| value.text()?.parse().ok())
}

fn set(json: &Value, key: &str, value: &str) {
    if json.get(key).map(|old| old.to_text()).as_deref() != Some(value) {
        json.set(key, value);
    }
}

/// Whether everything shows as it really is for now.
fn paused() -> bool {
    state::has_option("real") && flag(state::ONLY, "real")
}

fn channel(json: &Value) {
    if paused() {
        return;
    }
    let kind = id(json, "type").unwrap_or(0);
    #[cfg(plugin = "CleanChannelName")]
    if !matches!(kind, 1 | 3) && !id(json, "id").is_some_and(|id| ids(F::CleanChannelName, "ignored").contains(&id)) && let Some(name) = word(json, "name") {
        set(json, "name", &state::quoted(&clean::channel_name(&name, matches!(kind, 2 | 4 | 13))));
    }
    #[cfg(plugin = "ShowResourceChannels")]
    if let Some(flags) = bits(json, "flags").filter(|flags| flags & SHOWS_IN_RESOURCES != 0) {
        set(json, "flags", &(flags & !SHOWS_IN_RESOURCES).to_string());
    }
    #[cfg(plugin = "OverrideForumDefaults")]
    if kind == 15 {
        set(json, "default_forum_layout", &text(F::OverrideForumDefaults, "layout"));
        set(json, "default_sort_order", &text(F::OverrideForumDefaults, "sort"));
    }
    #[cfg(plugin = "NoPushToTalk")]
    for rule in list(json, "permission_overwrites") {
        if let Some(deny) = bits(&rule, "deny").filter(|deny| deny & VOICE_ACTIVITY != 0) {
            set(&rule, "deny", &format!("\"{}\"", deny & !VOICE_ACTIVITY));
        }
    }
}

fn role(json: &Value) {
    #[cfg(plugin = "NoPushToTalk")]
    if !paused() && let Some(may) = bits(json, "permissions").filter(|may| may & VOICE_ACTIVITY == 0) {
        set(json, "permissions", &format!("\"{}\"", may | VOICE_ACTIVITY));
    }
}

fn server(guild: Option<u64>, json: &Value) {
    if paused() {
        return;
    }
    #[cfg(plugin = "HideModeratorTwoFactor")]
    set(json, "mfa_level", "0");
    #[cfg(plugin = "ServerBadges")]
    if let Some(worn) = guild.and_then(|guild| state::kept("server_badges")?.get(&guild.to_string())?.unsigned())
        && let Some(features) = json.get("features")
        && id(json, "owner_id") == Some(me())
    {
        let mut all: Vec<String> = features.items().iter().filter_map(Value::text).filter(|name| name != "VERIFIED" && name != "PARTNERED").collect();
        for (bit, name) in [(1, "VERIFIED"), (2, "PARTNERED")] {
            if worn & bit != 0 {
                all.push(name.to_owned());
            }
        }
        set(json, "features", &format!("[{}]", all.iter().map(|name| state::quoted(name)).collect::<Vec<_>>().join(",")));
    }
}

fn whole(json: &Value) {
    let guild = id(json, "id");
    server(guild, json);
    if let Some(properties) = json.get("properties") {
        server(guild, &properties);
    }
    // A server Discord still knows comes as only what changed.
    let changes = json.get("partial_updates");
    for part in [Some(json), changes.as_ref()].into_iter().flatten() {
        list(part, "channels").iter().for_each(channel);
        list(part, "threads").iter().for_each(channel);
        #[cfg(plugin = "NoPushToTalk")]
        list(part, "roles").iter().for_each(role);
    }
}

/// Leaves the hidden servers out. What Discord lists beside the servers has to keep the same order.
#[cfg(plugin = "HideServers")]
fn leave_out(json: &Value) {
    let hidden = with(|state| state.hidden.clone());
    let gone: Vec<bool> = list(json, "guilds").iter().map(|guild| id(guild, "id").is_some_and(|id| hidden.contains_key(&id))).collect();
    if !gone.contains(&true) {
        return;
    }
    for key in ["guilds", "merged_members"] {
        let all = list(json, key);
        if all.len() == gone.len() {
            let kept: Vec<String> = all.iter().zip(&gone).filter(|(_, gone)| !**gone).map(|(guild, _)| guild.to_text()).collect();
            json.set(key, &format!("[{}]", kept.join(",")));
        }
    }
}

/// Spotify's activity shows its song's name where Discord would show the artist.
#[cfg(plugin = "ShowSongName")]
fn song(presence: &Value) {
    for activity in list(presence, "activities") {
        if id(&activity, "type") == Some(2) && word(&activity, "name").as_deref() == Some("Spotify") {
            activity.set("status_display_type", "2");
        }
    }
}

/// The presences in a change to the member list.
pub fn listed(json: &Value) -> Vec<Value> {
    let mut found = Vec::new();
    for op in list(json, "ops") {
        found.extend(list(&op, "items").into_iter().chain(op.get("item")).filter_map(|item| item.get("member")?.get("presence")));
    }
    found
}

/// None for events this has nothing to do with.
pub fn rewrite(payload: &Payload) -> Option<Verdict> {
    let json = payload.json();
    match payload.event().as_str() {
        "READY" => {
            #[cfg(plugin = "HideServers")]
            leave_out(&json);
            #[cfg(plugin = "NoNitroUpsell")]
            if let Some(user) = json.get("user") {
                user.set("premium_type", "2");
            }
            #[cfg(not(any(plugin = "HideServers", plugin = "NoNitroUpsell")))]
            list(&json, "guilds").iter().for_each(whole);
        }
        "GUILD_CREATE" => {
            #[cfg(plugin = "HideServers")]
            if id(&json, "id").is_some_and(|id| with(|state| state.hidden.contains_key(&id))) {
                return Some(Verdict::Drop);
            }
            whole(&json);
        }
        "GUILD_UPDATE" => server(id(&json, "id"), &json),
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" => channel(&json),
        "GUILD_ROLE_CREATE" | "GUILD_ROLE_UPDATE" => {
            if let Some(changed) = json.get("role") {
                role(&changed);
            }
        }
        #[cfg(plugin = "NoNitroUpsell")]
        "USER_UPDATE" => {
            json.set("premium_type", "2");
        }
        #[cfg(plugin = "ShowSongName")]
        "PRESENCE_UPDATE" => song(&json),
        #[cfg(plugin = "ShowSongName")]
        "GUILD_MEMBER_LIST_UPDATE" => listed(&json).iter().for_each(song),
        #[cfg(plugin = "DisableCameras")]
        "VOICE_STATE_UPDATE" => {
            if id(&json, "user_id") != Some(me()) && !flag(F::DisableCameras, "show") {
                json.set("self_video", "false");
            }
        }
        _ => return None,
    }
    Some(Verdict::Keep)
}

/// Hands Discord `event` anew where this plugin changes it, or whenever `all`.
fn renew(event: &str, json: &Value, all: bool, change: impl Fn(&Value)) {
    let before = json.to_text();
    change(json);
    let now = json.to_text();
    if (all || now != before) && let Err(why) = rewrite::enqueue(event, &now) {
        state::warn(&format!("{event}: {why:?}"));
    }
}

/// Changes the server you look at, once, since Discord may have had it before the plugin was on.
#[cfg(anew)]
pub async fn visit(guild: Option<u64>) {
    let Some(guild) = guild.filter(|guild| with(|state| state.shaped.insert(*guild))) else { return };
    let all = with(|state| state.all_anew);
    if !matches!(state::ONLY, F::HideModeratorTwoFactor | F::ServerBadges) && let Ok(channels) = net::read(&format!("/guilds/{guild}/channels")).await {
        for each in channels.items() {
            if each.get("guild_id").is_none() {
                each.set("guild_id", &format!("\"{guild}\""));
            }
            renew("CHANNEL_UPDATE", &each, all, channel);
        }
    }
    if matches!(state::ONLY, F::HideModeratorTwoFactor | F::ServerBadges | F::NoPushToTalk) && let Ok(json) = net::read(&format!("/guilds/{guild}")).await {
        if matches!(state::ONLY, F::NoPushToTalk) {
            for each in list(&json, "roles") {
                if let Some(event) = Value::parse(&format!("{{\"guild_id\":\"{guild}\",\"role\":{}}}", each.to_text())) {
                    renew("GUILD_ROLE_UPDATE", &event, all, |event| if let Some(each) = event.get("role") { role(&each) });
                }
            }
        } else {
            renew("GUILD_UPDATE", &json, all, |json| server(Some(guild), json));
        }
    }
}

/// After an option changed: every server gets it as you open it again.
#[cfg(anew)]
pub async fn again() {
    with(|state| {
        state.shaped.clear();
        state.all_anew = true;
    });
    visit(ui::current_place().guild).await;
}
