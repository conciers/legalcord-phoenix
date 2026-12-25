//! Plugins about the call you are in, and the text styles.

use command_core::reading;

use crate::{
    catalog::F,
    menus::{self, Done},
    net,
    state::{self, ONLY, Verdict, Voice, flag, id, ids, list, me, number, with},
    styles,
    sunbird::plugin::{
        discord_write::{VoiceAction, voice},
        host,
        json::Value,
        ui,
    },
};

/// Kick, ban, administrator, manage channels, server, messages and roles, mute, deafen and move
/// members, and time out.
const STAFF: u64 = 1 << 1 | 1 << 2 | 1 << 3 | 1 << 4 | 1 << 5 | 1 << 13 | 1 << 22 | 1 << 23 | 1 << 24 | 1 << 28 | 1 << 40;
/// How long what was found about someone holds, in milliseconds.
const FRESH: u64 = 5 * 60_000;
/// How many people of a call are looked at when you join it.
const MOST: usize = 15;

/// `sent` in `style`, but for links, mentions and emojis.
pub fn styled(sent: &str, style: &str) -> String {
    let letters: std::collections::HashMap<char, &str> = styles::letters(style).split(' ').filter_map(|pair| {
        let first = pair.chars().next()?;
        Some((first, &pair[first.len_utf8()..]))
    }).collect();
    sent.split_inclusive(char::is_whitespace).map(|word| {
        let plain = word.starts_with("http://") || word.starts_with("https://") || word.starts_with("www.") || word.contains("@everyone") || word.contains("@here");
        if plain {
            return word.to_owned();
        }
        let mut out = String::new();
        let mut rest = word;
        while let Some(c) = rest.chars().next() {
            // <@1>, <#1>, <:name:1>, <t:1> and the like stay as they are.
            if c == '<'
                && let Some(end) = rest.find('>')
                && rest[1..].starts_with(['@', '#', ':', 'a', 't', '/', 'h'])
            {
                out.push_str(&rest[..=end]);
                rest = &rest[end + 1..];
                continue;
            }
            match letters.get(&c) {
                Some(new) => out.push_str(new),
                None => out.push(c),
            }
            rest = &rest[c.len_utf8()..];
        }
        out
    }).collect()
}

/// The voice state the client is about to send.
pub fn seem(d: &str) -> Verdict {
    let Some(json) = Value::parse(d) else { return Verdict::Keep };
    let (mute, deafen) = (flag(ONLY, "mute"), flag(ONLY, "deafen"));
    // Deafened people are muted too, so one without the other would look odd.
    if id(&json, "channel_id").is_none() || !(mute || deafen) {
        return Verdict::Keep;
    }
    json.set("self_mute", "true");
    if deafen {
        json.set("self_deaf", "true");
    }
    Verdict::Replace(json.to_text())
}

/// Has the client say again how you are in the call, as it does when you mute.
pub async fn tell() -> Done {
    if with(|state| state.voices.contains_key(&me())) {
        voice(VoiceAction::ToggleMute).await?;
        voice(VoiceAction::ToggleMute).await?;
    }
    Ok(())
}

/// Someone changed calls. `mine` is yours.
pub async fn moved(user: u64, new: Option<Voice>, mine: Option<u64>, known: bool) {
    if user != me() {
        if let Some(new) = new.filter(|new| known && mine == Some(new.channel)) {
            look(user, new.guild).await;
        }
        return;
    }
    if ONLY as u32 == F::VoiceRejoin as u32 {
        let last = new.map_or_else(|| "null".to_owned(), |new| format!("{{\"channel\":\"{}\",\"guild\":\"{}\"}}", new.channel, new.guild.unwrap_or(0)));
        return state::keep("call", &last);
    }
    let Some(new) = new else { return };
    let mut here: Vec<u64> = with(|state| state.voices.iter().filter(|(user, voice)| voice.channel == new.channel && **user != me()).map(|(user, _)| *user).collect());
    here.sort_unstable();
    for user in here.into_iter().take(MOST) {
        // Not once you are gone again.
        if with(|state| state.voices.get(&me()).is_none_or(|voice| voice.channel != new.channel)) {
            return;
        }
        look(user, new.guild).await;
        host::sleep(700).await;
    }
}

async fn look(user: u64, guild: Option<u64>) {
    let staff = ONLY as u32 == F::StaffDetector as u32;
    if staff && (guild.is_none() || ids(ONLY, "ignore").contains(&user)) {
        return;
    }
    let key = (guild.unwrap_or(0), user);
    let kept = with(|state| state.checked.get(&key).copied()).filter(|(at, _)| host::now().saturating_sub(*at) < FRESH);
    let found = match kept {
        Some((_, found)) => Ok(found),
        None if staff => moderates(guild.unwrap_or(0), user).await,
        None => blocked(user).await,
    };
    match found {
        Ok(found) => {
            if kept.is_none() {
                with(|state| state.checked.insert(key, (host::now(), found)));
            }
            if found {
                let name = state::user_name(user).await;
                let (title, what) = if staff { ("Staff in your call", "can moderate this server") } else { ("Blocked", "is in your call and seems to have blocked you") };
                ui::notify(title, Some(&format!("{name} {what}")), false);
            }
        }
        Err(why) => state::warn(&format!("{user}: {why}")),
    }
}

/// Whether `user` owns `guild` or has a role there that can moderate.
async fn moderates(guild: u64, user: u64) -> Result<bool, String> {
    let server = net::read(&format!("/guilds/{guild}")).await?;
    if id(&server, "owner_id") == Some(user) {
        return Ok(true);
    }
    let member = net::read(&format!("/guilds/{guild}/members/{user}")).await?;
    let has: Vec<u64> = list(&member, "roles").iter().filter_map(Value::unsigned).collect();
    Ok(list(&server, "roles").iter().any(|role| id(role, "id").is_some_and(|role| has.contains(&role)) && id(role, "permissions").unwrap_or(0) & STAFF != 0))
}

/// Discord leaves the profile out of its answer about someone who blocked you.
async fn blocked(user: u64) -> Result<bool, String> {
    let json = menus::profile(user).await?;
    Ok(json.get("user").is_some() && json.get("user_profile").is_none_or(|profile| profile.entries().is_empty()))
}

pub async fn check_block(user: u64) -> Done {
    let name = state::user_name(user).await;
    ui::toast(&if blocked(user).await? { format!("{name} seems to have blocked you") } else { format!("{name} hasn't blocked you") });
    Ok(())
}

pub fn random() -> Done {
    let (only, least) = (ids(ONLY, "servers"), number(ONLY, "people").max(1.0) as usize);
    let mut calls: std::collections::BTreeMap<u64, (Option<u64>, usize)> = std::collections::BTreeMap::new();
    with(|state| {
        let mine = state.voices.get(&me()).map(|voice| voice.channel);
        for (_, voice) in state.voices.iter().filter(|(_, voice)| Some(voice.channel) != mine) {
            calls.entry(voice.channel).or_insert((voice.guild, 0)).1 += 1;
        }
    });
    let all: Vec<(u64, Option<u64>)> = calls.into_iter()
        .filter(|(_, (guild, people))| *people >= least && guild.is_some_and(|guild| only.is_empty() || only.contains(&guild))).map(|(channel, (guild, _))| (channel, guild)).collect();
    let Some((channel, guild)) = state::rng().pick(&all).copied() else { return Err("No call like that is known yet".to_owned()) };
    ui::toast("Press Join there to come in");
    state::go(guild, channel, None);
    Ok(())
}

/// Opens the call you were in when Discord closed. Leaving one forgets it.
pub fn rejoin() {
    let Some(last) = state::kept("call") else { return };
    let Some(channel) = id(&last, "channel") else { return };
    if with(|state| state.voices.contains_key(&me())) {
        return;
    }
    ui::toast("You were in this call. Press Join to go back.");
    state::go(id(&last, "guild").filter(|guild| *guild != 0), channel, None);
}
