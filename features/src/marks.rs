//! What is drawn under messages and beside names.

use command_core::{reading, secure};

use crate::{
    catalog::F,
    more,
    needs::PLACES,
    net,
    state::{self, Job, id, later, list, note, on, redraw, short, shown, text, with, word},
    sunbird::plugin::{
        entities::Message,
        host,
        json::Value,
        regex::{Pattern, PatternFlags},
        stores::{Cell, drawn_message, find_message, sql},
        ui::{self, Piece, Rendered},
    },
};

const MUTED: u32 = 0xFF94_9BA4;
const RED: u32 = 0xFFF2_3F43;
const GOLD: u32 = 0xFFFA_A61A;


fn piece(text: impl Into<String>, color: u32) -> Piece {
    Piece { text: text.into(), color: Some(color), icons: vec![] }
}

fn line(text: impl Into<String>) -> Option<Rendered> {
    Some(Rendered { pieces: vec![piece(text, MUTED)], tint: None })
}

fn beside(text: impl Into<String>, color: u32) -> Option<Rendered> {
    Some(Rendered { pieces: vec![piece(format!(" {}", text.into()), color)], tint: None })
}

/// Asks for `job` once per thing drawn, since a handler that draws can't wait.
fn ask(feature: F, id: u64, job: impl FnOnce() -> Job) {
    if with(|state| state.asked.insert((feature, id))) {
        later(job());
    }
}

/// A note made earlier for this message, or none while `job` makes it.
fn noted(feature: F, id: u64, job: impl FnOnce() -> Job) -> Option<Rendered> {
    match with(|state| state.notes.get(&(feature, id)).cloned()) {
        Some(note) => line(note?),
        None => {
            ask(feature, id, job);
            None
        }
    }
}

pub fn render(tag: u32, id: u64) -> Option<Rendered> {
    let feature = F::from(tag % 1000)?;
    if !on(feature) {
        return None;
    }
    let of = PLACES.iter().find(|(known, _)| *known == feature)?.1;
    match of {
        "author-name" | "member-name" => person(feature, id),
        "channel-end" => channel(feature, id),
        _ => message(feature, id, &drawn_message(id)?),
    }
}

fn message(feature: F, id: u64, message: &Message) -> Option<Rendered> {
    let content = message.content().unwrap_or_default();
    match feature {
        #[cfg(plugin = "ToneIndicators")]
        F::ToneIndicators => {
            let tones: Vec<String> = reading::tones(&content).into_iter().map(|(tag, what)| format!("{tag}: {what}")).collect();
            if tones.is_empty() { None } else { line(tones.join(", ")) }
        }
        #[cfg(plugin = "UnitConverter")]
        F::UnitConverter => {
            let units: Vec<String> = reading::units(&content).into_iter().take(8).map(|(from, to)| format!("{from} is {to}")).collect();
            if units.is_empty() { None } else { line(units.join(", ")) }
        }
        #[cfg(plugin = "ImageFilename")]
        F::ImageFilename => line(more::file_names(message)?),
        #[cfg(plugin = "BetterPollDetails")]
        F::BetterPollDetails => line(more::poll(message)?),
        #[cfg(plugin = "MessageColors")]
        F::MessageColors => {
            let colors = reading::colors(&content);
            let pieces: Vec<Piece> = colors.into_iter().flat_map(|(name, color)| [piece("⬤ ", 0xFF00_0000 | color), piece(format!("{name}  "), MUTED)]).collect();
            if pieces.is_empty() { None } else { Some(Rendered { pieces, tint: None }) }
        }
        #[cfg(plugin = "RichMagnetLinks")]
        F::RichMagnetLinks => {
            let names = reading::magnets(&content);
            if names.is_empty() { None } else { line(format!("🧲 {}", names.join(", "))) }
        }
        #[cfg(plugin = "MarkdownTables")]
        F::MarkdownTables => {
            let table = reading::table(&content)?;
            Some(Rendered { pieces: vec![Piece { text: format!("```\n{table}```"), color: None, icons: vec![] }], tint: None })
        }
        #[cfg(plugin = "ReplyTimestamp")]
        F::ReplyTimestamp => {
            let to = message.reply_to()?;
            let ago = host::now().saturating_sub(reading::made(to)) / 1000;
            line(format!("Reply to a message from {} ago", reading::lasting(ago)))
        }
        #[cfg(plugin = "ScamLinkDetector")]
        F::ScamLinkDetector => {
            let host = crate::live::scam(&content)?;
            Some(Rendered { pieces: vec![piece(format!("⚠ {host} is on the Discord AntiScam list. Don't open it."), RED)], tint: None })
        }
        #[cfg(plugin = "DiscordHardened")]
        F::DiscordHardened => Some(Rendered { pieces: vec![piece(crate::tabs::risky_files(message)?, RED)], tint: None }),
        #[cfg(any(plugin = "DecodeBase64", plugin = "VoiceMessageTranscriber"))]
        F::DecodeBase64 | F::VoiceMessageTranscriber => with(|state| state.notes.get(&(feature, id)).cloned())?.and_then(line),
        #[cfg(plugin = "Securecord")]
        F::Securecord => {
            if !secure::sealed(&content) {
                return None;
            }
            noted(feature, id, || Job::Open(id))
        }
        #[cfg(plugin = "MessageLinkEmbeds")]
        F::MessageLinkEmbeds => {
            if reading::message_links(&content).is_empty() {
                return None;
            }
            noted(feature, id, || Job::Linked(id))
        }
        #[cfg(plugin = "BetterInvites")]
        F::BetterInvites => {
            if reading::invites(&content).is_empty() {
                return None;
            }
            noted(feature, id, || Job::Invites(id))
        }
        #[cfg(plugin = "PinIcon")]
        F::PinIcon => {
            let pinned = message.json().get("pinned").and_then(|pinned| pinned.boolean()) == Some(true);
            if pinned { beside("📌", GOLD) } else { None }
        }
        #[cfg(plugin = "UrlHighlighter")]
        F::UrlHighlighter => {
            let urls = reading::urls(&content);
            let hit = !urls.is_empty() && text(feature, "patterns").lines().filter(|line| !line.trim().is_empty()).any(|line| {
                Pattern::parse(line.trim(), PatternFlags::IGNORE_CASE).is_ok_and(|pattern| urls.iter().any(|url| !pattern.find(url).is_empty()))
            });
            let color = reading::hex(&text(feature, "tint")).unwrap_or(0xFA_A61A);
            if hit { Some(Rendered { pieces: vec![], tint: Some(0x3300_0000 | color) }) } else { None }
        }
        _ => None,
    }
}

fn person(feature: F, user: u64) -> Option<Rendered> {
    let guild = ui::current_place().guild;
    match feature {
        #[cfg(plugin = "BetterActivities")]
        F::BetterActivities => beside(with(|state| state.doing.get(&user).cloned())?, MUTED),
        #[cfg(plugin = "ShowBadgesInChat")]
        F::ShowBadgesInChat => {
            let badges = reading::badges(with(|state| state.flags.get(&user).copied())?);
            if badges.is_empty() { None } else { beside(badges.join(" · "), GOLD) }
        }
        #[cfg(plugin = "ShowRolesInChat")]
        F::ShowRolesInChat => {
            let guild = guild?;
            let role = with(|state| {
                let roles = &state.guilds.get(&guild)?.roles;
                Some(state.member_roles.get(&(guild, user))?.iter().filter_map(|role| roles.get(role)).max_by_key(|role| role.place).cloned())
            });
            match role {
                Some(role) => role.and_then(|role| beside(role.name, if role.color == 0 { MUTED } else { 0xFF00_0000 | role.color })),
                None => {
                    ask(feature, guild ^ user.rotate_left(32), || Job::Member { guild, user });
                    None
                }
            }
        }
        #[cfg(plugin = "UserMessagesPronouns")]
        F::UserMessagesPronouns => beside(with(|state| state.pronouns.get(&user).cloned())?, MUTED),
        #[cfg(plugin = "IrcColors")]
        F::IrcColors => {
            // Spread by the golden angle, light enough for dark themes and dark enough for light.
            let hue = (user.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) % 360;
            beside("●", 0xFF00_0000 | from_hue(hue as f64))
        }
        #[cfg(plugin = "Timezones")]
        F::Timezones => {
            let zone = with(|state| state.zones.get(&user).cloned())?;
            beside(format!("🕒 {}", reading::clock(host::now(), reading::zone(&zone)?)), MUTED)
        }
        #[cfg(plugin = "FriendshipRanks")]
        F::FriendshipRanks => {
            let tie = with(|state| state.ties.get(&user).copied()).filter(|tie| tie.kind == 1 && tie.since > 0)?;
            let days = u64::try_from((state::seconds() - tie.since) / 86400).ok()?;
            let (sign, name) = reading::rank(days);
            beside(format!("{sign} {name}"), MUTED)
        }
        #[cfg(plugin = "ForceOwnerCrown")]
        F::ForceOwnerCrown => {
            let guild = guild?;
            match with(|state| state.guilds.get(&guild).map(|guild| guild.owner)) {
                Some(owner) if owner == user => beside("👑", GOLD),
                Some(_) => None,
                None => {
                    ask(feature, guild, || Job::Guild(guild));
                    None
                }
            }
        }
        #[cfg(plugin = "Streaks")]
        F::Streaks => {
            let today = state::today();
            let days = with(|state| {
                let (theirs, mine) = state.days.get(&user)?;
                let both: Vec<u32> = theirs.iter().filter(|day| mine.contains(day)).copied().collect();
                Some(reading::streak(&both, today))
            })?;
            if days < 2 { None } else { beside(format!("🔥 {days}"), GOLD) }
        }
        #[cfg(plugin = "Ghosted")]
        F::Ghosted => {
            let ghosted = guild.is_none() && with(|state| state.peeks.get(&user).is_some_and(|last| !last.starts_with("You: ")));
            if ghosted { beside("👻", MUTED) } else { None }
        }
        #[cfg(plugin = "MessagePeek")]
        F::MessagePeek => {
            // Only the list of direct messages, not a server's members.
            if guild.is_some() {
                return None;
            }
            beside(with(|state| state.peeks.get(&user).cloned())?, MUTED)
        }
        #[cfg(plugin = "TypingFriends")]
        F::TypingFriends => {
            let typing = with(|state| state.typing.get(&user).is_some_and(|until| *until > host::now()));
            if typing { beside("✎ typing", GOLD) } else { None }
        }
        _ => None,
    }
}

fn from_hue(hue: f64) -> u32 {
    let part = |shift: f64| {
        let at = (hue / 60.0 + shift) % 6.0;
        let rise = (2.0 - (at - 3.0).abs()).clamp(0.0, 1.0);
        (rise.mul_add(150.0, 80.0)) as u32
    };
    part(3.0) << 16 | part(1.0) << 8 | part(5.0)
}

fn channel(feature: F, channel: u64) -> Option<Rendered> {
    match feature {
        #[cfg(plugin = "UnreadCountBadge")]
        F::UnreadCountBadge => {
            let count = with(|state| state.unread.get(&channel).copied()).filter(|count| *count > 0)?;
            beside(if count > 99 { "99+".to_owned() } else { count.to_string() }, RED)
        }
        #[cfg(plugin = "ChannelBadges")]
        F::ChannelBadges => {
            let kind = with(|state| state.kinds.get(&channel).copied())?;
            let name = match kind.0 {
                0 => "Text",
                2 => "Voice",
                5 => "News",
                13 => "Stage",
                14 => "Directory",
                15 => "Forum",
                16 => "Media",
                _ => return None,
            };
            beside(if kind.1 { format!("{name} · NSFW") } else { name.to_owned() }, MUTED)
        }
        _ => None,
    }
}

// What takes its time.

pub async fn linked(id: u64) {
    let content = find_message(id).await.and_then(|message| message.content()).unwrap_or_default();
    let mut lines = Vec::new();
    for (_, channel, target) in reading::message_links(&content).into_iter().take(3) {
        let found = match find_message(target).await {
            Some(message) => Some(message.json()),
            // Discord only lists messages around one, even for a single message.
            None => match net::read(&format!("/channels/{channel}/messages?limit=1&around={target}")).await {
                Ok(list) => list.items().into_iter().find(|message| state::id(message, "id") == Some(target)),
                Err(_) => None,
            },
        };
        let Some(found) = found else {
            lines.push("↪ A message you can't see".to_owned());
            continue;
        };
        let name = found.get("author").and_then(|author| shown(&author)).unwrap_or_else(|| "Someone".to_owned());
        let files = list(&found, "attachments").len();
        let text = word(&found, "content").unwrap_or_default();
        let files = if files > 0 { format!(" 📎 {files}") } else { String::new() };
        lines.push(format!("↪ {name} in {}: {}{files}", state::channel(channel).await.0, short(&text, 300)));
    }
    note(F::MessageLinkEmbeds, id, Some(lines.join("\n")));
}

pub async fn invites(id: u64) {
    let content = find_message(id).await.and_then(|message| message.content()).unwrap_or_default();
    let mut lines = Vec::new();
    for code in reading::invites(&content).into_iter().take(3) {
        let Ok(invite) = net::read(&format!("/invites/{code}?with_counts=true&with_expiration=true")).await else {
            lines.push(format!("{code}: this invite no longer works"));
            continue;
        };
        let name = invite.get("guild").and_then(|guild| word(&guild, "name")).unwrap_or_else(|| "A group".to_owned());
        let count = |key: &str| state::id(&invite, key).unwrap_or(0);
        let ends = word(&invite, "expires_at").and_then(|at| command_core::text::epoch(&at)).map_or_else(
            || "never ends".to_owned(),
            |at| format!("ends in {}", reading::lasting(u64::try_from(at - state::seconds()).unwrap_or(0))),
        );
        let made = invite.get("guild").and_then(|guild| state::id(&guild, "id")).map_or(0, |guild| host::now().saturating_sub(reading::made(guild)) / 1000);
        let by = invite.get("inviter").and_then(|by| shown(&by)).map(|by| format!(", from {by}")).unwrap_or_default();
        lines.push(format!("{name}: {} members, {} online, made {} ago{by}, {ends}", count("approximate_member_count"), count("approximate_presence_count"), reading::lasting(made)));
    }
    note(F::BetterInvites, id, Some(lines.join("\n")));
}

/// A server's owner and roles, for a server that was loaded before the plugin.
pub async fn guild(guild: u64) {
    let query = format!("SELECT CAST(v AS TEXT) FROM guilds WHERE k IN ('{guild:020}', '{guild}')");
    if let Some(json) = net::column(&query, &[]).await.ok().and_then(|rows| Value::parse(rows.first()?)) {
        json.set("id", &format!("\"{guild}\""));
        crate::live::guild(&json);
    }
    if with(|state| state.guilds.get(&guild).is_none_or(|guild| guild.roles.is_empty()))
        && let Ok(roles) = net::read(&format!("/guilds/{guild}/roles")).await
    {
        let roles = roles.items().iter().filter_map(crate::live::role).collect();
        with(|state| state.guilds.entry(guild).or_default().roles = roles);
    }
    redraw(F::ForceOwnerCrown, None);
    redraw(F::ShowRolesInChat, None);
}

pub async fn member(server: u64, user: u64) {
    if with(|state| state.guilds.get(&server).is_none_or(|guild| guild.roles.is_empty())) {
        guild(server).await;
    }
    let query = format!("SELECT CAST(v AS TEXT) FROM members WHERE k = '{server:020}:{user:020}'");
    let Some(json) = net::column(&query, &[]).await.ok().and_then(|rows| Value::parse(rows.first()?)) else { return };
    let roles = list(&json, "roles").iter().filter_map(Value::unsigned).collect();
    with(|state| state.member_roles.insert((server, user), roles));
    redraw(F::ShowRolesInChat, Some(user));
}

/// What kind each channel is.
pub async fn kinds() {
    let query = "SELECT substr(k, -20), json_extract(CAST(v AS TEXT), '$.type'), json_extract(CAST(v AS TEXT), '$.nsfw') FROM channels \
                 WHERE json_extract(CAST(v AS TEXT), '$.type') NOT IN (1, 3, 4) LIMIT 10000";
    let Ok(rows) = sql(query.to_owned(), vec![]).await else { return };
    with(|state| {
        for row in rows.rows {
            if let [Cell::Text(id), Cell::Integer(kind), nsfw] = &row[..]
                && let Ok(id) = id.parse()
            {
                state.kinds.insert(id, (*kind, matches!(nsfw, Cell::Integer(1))));
            }
        }
    });
    redraw(F::ChannelBadges, None);
}

/// Keeps the pronouns of a profile Discord just loaded.
pub fn profile(json: &Value) {
    let Some(user) = json.get("user").and_then(|user| id(&user, "id")) else { return };
    let of = |key: &str| json.get(key).and_then(|profile| word(&profile, "pronouns"));
    let Some(pronouns) = of("guild_member_profile").or_else(|| of("user_profile")) else { return };
    let pronouns = short(&pronouns, 40);
    let new = with(|state| state.pronouns.insert(user, pronouns.clone()) != Some(pronouns));
    if new {
        keep_words("pronouns", &with(|state| state.pronouns.clone()));
        redraw(F::UserMessagesPronouns, Some(user));
    }
}

pub fn keep_words(key: &str, all: &std::collections::HashMap<u64, String>) {
    let all: Vec<String> = all.iter().map(|(id, word)| format!("\"{id}\":{}", state::quoted(word))).collect();
    state::keep(key, &format!("{{{}}}", all.join(",")));
}

pub fn kept_words(key: &str) -> std::collections::HashMap<u64, String> {
    let kept = state::kept(key).map(|kept| kept.entries()).unwrap_or_default();
    kept.into_iter().filter_map(|(id, word)| Some((id.parse().ok()?, word.text()?))).collect()
}
