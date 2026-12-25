//! Features that are one page, one command or one change to a request.

use command_core::{allowed::{self, Overwrite}, proto, reading, text as words};

use crate::{
    catalog::F,
    live, net,
    menus::{Done, sure},
    pages::{self, Act, Item},
    state::{self, id, list, me, on, shown, text, with, word},
    sunbird::plugin::{discord_write::WriteMethod, entities::Message, host, json::Value, ui},
};

// Messages.

/// WhoReacted: everyone who left each reaction.
pub async fn reacted(channel: u64, at: u64, message: &Message) -> Done {
    let mut items = Vec::new();
    for reaction in list(&message.json(), "reactions").iter().take(20) {
        let Some(emoji) = reaction.get("emoji") else { continue };
        let name = word(&emoji, "name").unwrap_or_default();
        let key = id(&emoji, "id").map_or_else(|| name.clone(), |id| format!("{name}:{id}"));
        let people = net::read(&format!("/channels/{channel}/messages/{at}/reactions/{}?limit=100", words::encode(&key))).await?.items();
        items.push(Item::Heading(format!("{name}  {}", id(reaction, "count").unwrap_or(people.len() as u64))));
        items.extend(people.iter().filter_map(shown).map(Item::Line));
        host::sleep(300).await;
    }
    pages::open("Who Reacted", items);
    Ok(())
}

/// ImageFilename: the names of a message's pictures.
pub fn file_names(message: &Message) -> Option<String> {
    let names: Vec<String> = message.attachments().iter().filter(|file| file.content_type().is_some_and(|kind| kind.starts_with("image/") || kind.starts_with("video/"))).filter_map(|file| file.filename()).collect();
    if names.is_empty() { None } else { Some(names.join(", ")) }
}

/// BetterPollDetails: each answer's votes and share.
pub fn poll(message: &Message) -> Option<String> {
    let poll = message.json().get("poll")?;
    let counts = poll.get("results").map(|results| list(&results, "answer_counts")).unwrap_or_default();
    let votes = |answer: u64| counts.iter().find(|count| id(count, "id") == Some(answer)).and_then(|count| id(count, "count")).unwrap_or(0);
    let answers = list(&poll, "answers");
    let all: u64 = answers.iter().filter_map(|answer| id(answer, "answer_id")).map(votes).sum();
    let lines: Vec<String> = answers.iter().filter_map(|answer| {
        let count = votes(id(answer, "answer_id")?);
        let name = answer.get("poll_media").and_then(|media| word(&media, "text")).unwrap_or_else(|| "?".to_owned());
        Some(format!("{name}: {count} ({}%)", if all == 0 { 0 } else { (count * 100 + all / 2) / all }))
    }).collect();
    if lines.is_empty() { None } else { Some(format!("{} · {all} votes", lines.join(", "))) }
}

// Servers and channels.

/// FastDeleteChannels.
pub async fn delete_channel(channel: u64) -> Done {
    let name = state::channel(channel).await.0;
    if !sure("Delete Channel", &format!("Delete {name} and everything in it? This can't be undone."), "Delete").await {
        return Ok(());
    }
    net::write(WriteMethod::Delete, format!("/channels/{channel}"), None).await?;
    ui::toast(&format!("Deleted {name}"));
    Ok(())
}

fn bits(value: &Value, key: &str) -> u64 {
    // Discord writes permissions as text.
    id(value, key).unwrap_or(0)
}

fn overwrites(channel: &Value) -> Vec<Overwrite> {
    list(channel, "permission_overwrites").iter().filter_map(|over| Some(Overwrite { id: id(over, "id")?, allow: bits(over, "allow"), deny: bits(over, "deny") })).collect()
}

/// ShowHiddenChannels: the channels of `guild` that are listed but closed to you.
pub async fn hidden(guild: u64) -> Done {
    let me = me();
    let server = net::read(&format!("/guilds/{guild}")).await?;
    if id(&server, "owner_id") == Some(me) {
        return Err("It's your server, so nothing is hidden from you".to_owned());
    }
    let mine = net::column(&format!("SELECT CAST(v AS TEXT) FROM members WHERE k = '{guild:020}:{me:020}'"), &[]).await?;
    let mine = mine.first().and_then(|row| Value::parse(row)).ok_or("Discord hasn't loaded your roles there yet. Open the server first")?;
    let mine: Vec<u64> = list(&mine, "roles").iter().filter_map(Value::unsigned).collect();
    let listed = net::read(&format!("/guilds/{guild}/roles")).await?.items();
    let roles: Vec<(u64, u64)> = listed.iter().filter_map(|role| Some((id(role, "id")?, bits(role, "permissions")))).collect();
    let mut channels = net::read(&format!("/guilds/{guild}/channels")).await?.items();
    channels.retain(|channel| id(channel, "type") != Some(4) && !allowed::sees(guild, me, &mine, &roles, &overwrites(channel)));
    channels.sort_by_key(|channel| id(channel, "position").unwrap_or(0));
    if channels.is_empty() {
        return Err("No channel there is hidden from you".to_owned());
    }
    let mut items = vec![Item::Line("You can't read these. Discord only tells their names, topics and who may enter.".to_owned())];
    for channel in &channels {
        let sign = match id(channel, "type") { Some(2 | 13) => "🔊", _ => "#" };
        let open = allowed::lets_in(&overwrites(channel));
        let named: Vec<String> = listed.iter().filter(|role| id(role, "id").is_some_and(|id| open.contains(&id))).filter_map(|role| word(role, "name")).collect();
        let topic = word(channel, "topic").filter(|topic| !topic.is_empty()).map(|topic| format!(": {}", state::short(&topic, 200))).unwrap_or_default();
        let active = id(channel, "last_message_id").map(|last| format!(", last used {} ago", reading::lasting(host::now().saturating_sub(reading::made(last)) / 1000))).unwrap_or_default();
        items.push(Item::Heading(format!("{sign}{}", word(channel, "name").unwrap_or_default())));
        items.push(Item::Line(format!("{} people or roles let in{}{active}{topic}", open.len(), if named.is_empty() { String::new() } else { format!(" ({})", named.join(", ")) })));
    }
    pages::open("Hidden Channels", items);
    Ok(())
}

/// The parts of `from` named by `keys`, as JSON, leaving out what isn't set.
fn same(from: &Value, keys: &[&str]) -> Vec<String> {
    keys.iter().filter_map(|key| from.get(key).map(|value| (key, value.to_text()))).filter(|(_, text)| text != "null").map(|(key, text)| format!("\"{key}\":{text}")).collect()
}

/// ServerCloner: a new server of your own with the roles, channels and permissions of `guild`.
pub async fn clone_server(guild: u64) -> Done {
    let server = net::read(&format!("/guilds/{guild}")).await?;
    let name = word(&server, "name").unwrap_or_default();
    let mut roles = net::read(&format!("/guilds/{guild}/roles")).await?.items();
    // Roles of bots can't be made, and everyone's has to come first.
    roles.retain(|role| role.get("managed").and_then(|managed| managed.boolean()) != Some(true));
    roles.sort_by_key(|role| (id(role, "id") != Some(guild), id(role, "position").unwrap_or(0)));
    let mut channels = net::read(&format!("/guilds/{guild}/channels")).await?.items();
    channels.sort_by_key(|channel| (id(channel, "type") != Some(4), id(channel, "position").unwrap_or(0)));
    if !sure("Copy Server", &format!("This makes a new server called {name} with {} roles and {} channels. Members, messages, emojis and bots aren't copied.", roles.len() - 1, channels.len()), "Copy").await {
        return Ok(());
    }
    let known: Vec<u64> = roles.iter().filter_map(|role| id(role, "id")).collect();
    let made: Vec<String> = roles.iter().map(|role| format!("{{{}}}", same(role, &["id", "name", "color", "hoist", "mentionable", "permissions"]).join(","))).collect();
    let rooms: Vec<String> = channels.iter().filter_map(|channel| {
        // A new server has no community, so its special channels become plain ones.
        let kind = match id(channel, "type")? { 0 | 5 | 15 | 16 => 0, 2 | 13 => 2, 4 => 4, _ => return None };
        let mut parts = same(channel, &["id", "name", "topic", "nsfw", "bitrate", "user_limit", "rate_limit_per_user", "parent_id", "position"]);
        parts.push(format!("\"type\":{kind}"));
        let rules: Vec<String> = list(channel, "permission_overwrites").iter().filter(|over| id(over, "id").is_some_and(|id| known.contains(&id))).map(Value::to_text).collect();
        parts.push(format!("\"permission_overwrites\":[{}]", rules.join(",")));
        Some(format!("{{{}}}", parts.join(",")))
    }).collect();
    let mut parts = same(&server, &["verification_level", "default_message_notifications", "explicit_content_filter", "system_channel_id", "afk_channel_id", "afk_timeout"]);
    parts.push(format!("\"name\":{}", state::quoted(&name)));
    if let Some(hash) = word(&server, "icon")
        && let Ok(icon) = net::download(&format!("https://cdn.discordapp.com/icons/{guild}/{hash}.png?size=512")).await
    {
        parts.push(format!("\"icon\":\"data:image/png;base64,{}\"", reading::base64(&icon)));
    }
    parts.push(format!("\"roles\":[{}],\"channels\":[{}]", made.join(","), rooms.join(",")));
    net::write(WriteMethod::Post, "/guilds".to_owned(), Some(format!("{{{}}}", parts.join(",")))).await?;
    ui::toast(&format!("Made a copy of {name}"));
    Ok(())
}

/// FolderNotificationSettings: mutes or unmutes every server in a folder.
pub async fn mute_folder(name: &str, muted: bool) -> Result<String, String> {
    let settings = live::settings().await.ok_or("Your settings can't be read")?;
    let guilds = proto::folder_guilds(&settings, name);
    if guilds.is_empty() {
        let names: Vec<String> = proto::folders(&settings).into_iter().map(|(_, name)| name).filter(|name| !name.is_empty()).collect();
        return Err(format!("There is no folder called that. You have: {}", names.join(", ")));
    }
    let each: Vec<String> = guilds.iter().map(|guild| format!("\"{guild}\":{{\"muted\":{muted}}}")).collect();
    net::write(WriteMethod::Patch, "/users/@me/guilds/settings".to_owned(), Some(format!("{{\"guilds\":{{{}}}}}", each.join(",")))).await?;
    Ok(format!("{} {} servers.", if muted { "Muted" } else { "Unmuted" }, guilds.len()))
}

// People.

/// BetterMutualServers.
pub async fn shared(user: u64) -> Done {
    let profile = net::read(&format!("/users/{user}/profile?with_mutual_guilds=true&with_mutual_friends=false")).await?;
    let mut items = Vec::new();
    for guild in list(&profile, "mutual_guilds").iter().filter_map(|guild| Some((id(guild, "id")?, word(guild, "nick")))) {
        let (guild, nick) = guild;
        let member = net::column(&format!("SELECT CAST(v AS TEXT) FROM members WHERE k = '{guild:020}:{user:020}'"), &[]).await?;
        let member = member.first().and_then(|row| Value::parse(row));
        let roles = member.as_ref().map(|member| list(member, "roles").len()).filter(|count| *count > 0).map(|count| format!(", {count} roles")).unwrap_or_default();
        let joined = member.and_then(|member| words::epoch(&word(&member, "joined_at")?)).and_then(|at| u64::try_from(state::seconds() - at).ok()).map(|ago| format!(", joined {} ago", reading::lasting(ago))).unwrap_or_default();
        let nick = nick.map(|nick| format!(" as {nick}")).unwrap_or_default();
        items.push(Item::Row(format!("{}{nick}{roles}{joined}", state::guild_name(guild).await), vec![("Open", Act::Open(format!("discord://-/channels/{guild}")))]));
    }
    if items.is_empty() {
        return Err("You share no servers".to_owned());
    }
    pages::open("Shared Servers", items);
    Ok(())
}

/// The people with one of `kinds` of tie to you, newest first.
async fn tied(kinds: &[u64]) -> Vec<(u64, u64, i64, String)> {
    let rows = net::column("SELECT CAST(v AS TEXT) FROM relationships", &[]).await.unwrap_or_default();
    let mut all = Vec::new();
    for tie in rows.iter().filter_map(|row| Value::parse(row)) {
        let (Some(user), Some(kind)) = (id(&tie, "id"), id(&tie, "type")) else { continue };
        if kinds.contains(&kind) {
            let since = word(&tie, "since").and_then(|since| words::epoch(&since)).unwrap_or(0);
            all.push((user, kind, since, state::user_name(user).await));
        }
    }
    all.sort_by_key(|(_, _, since, _)| std::cmp::Reverse(*since));
    all
}

/// SortFriends: friend requests by date.
pub async fn requests() {
    let mut items = Vec::new();
    for (user, kind, since, name) in tied(&[3, 4]).await {
        let ago = u64::try_from(state::seconds() - since).ok().filter(|_| since > 0).map(|ago| format!(", {} ago", reading::lasting(ago))).unwrap_or_default();
        items.push(Item::Row(format!("{} {name}{ago}", if kind == 3 { "From" } else { "To" }), vec![("Copy Mention", Act::Copy(format!("<@{user}>")))]));
    }
    if items.is_empty() {
        items.push(Item::Line("There are no friend requests.".to_owned()));
    }
    pages::open("Friend Requests", items);
}

/// ImplicitRelationships.
pub async fn implicit() {
    let mut items = vec![Item::Line("People you talk to who aren't your friends, as Discord counts them.".to_owned())];
    items.extend(tied(&[5]).await.into_iter().map(|(user, _, _, name)| Item::Row(name, vec![("Copy Mention", Act::Copy(format!("<@{user}>")))])));
    pages::open("Implicit Relationships", items);
}

/// BetterBlockedUsers.
pub async fn blocked(search: &str) {
    let search = search.to_lowercase();
    let mut all = tied(&[2]).await;
    all.retain(|(user, _, _, name)| name.to_lowercase().contains(&search) || user.to_string() == search);
    let mut items = vec![Item::Line(format!("{} blocked", all.len()))];
    items.extend(all.into_iter().map(|(user, _, _, name)| Item::Row(name, vec![("Unblock", Act::Unblock(user)), ("Copy ID", Act::Copy(user.to_string()))])));
    pages::open("Blocked People", items);
}

pub async fn unblock(user: u64) -> Done {
    let name = state::user_name(user).await;
    if !sure("Unblock", &format!("Unblock {name}?"), "Unblock").await {
        return Ok(());
    }
    net::write(WriteMethod::Delete, format!("/users/@me/relationships/{user}"), None).await?;
    ui::toast(&format!("Unblocked {name}"));
    Ok(())
}

// Your own profile.

const USER: &[&str] = &["global_name"];
const PROFILE: &[&str] = &["bio", "pronouns", "accent_color", "theme_colors"];

/// ProfileSets: keeps your name, bio, pronouns and colors as they are now.
pub async fn save_profile(name: &str) -> Result<String, String> {
    let me = me();
    let profile = net::read(&format!("/users/{me}/profile?with_mutual_guilds=false&with_mutual_friends=false")).await?;
    let user = profile.get("user").map(|user| same(&user, USER)).unwrap_or_default();
    let rest = profile.get("user_profile").map(|profile| same(&profile, PROFILE)).unwrap_or_default();
    let mut all = sets();
    all.retain(|(known, _)| *known != name.to_lowercase());
    all.push((name.to_lowercase(), format!("{{\"user\":{{{}}},\"profile\":{{{}}}}}", user.join(","), rest.join(","))));
    state::keep("profile_sets", &packed(&all));
    Ok(format!("Kept your name, bio, pronouns and colors. /profile-use {name} brings them back."))
}

pub fn sets() -> Vec<(String, String)> {
    state::kept("profile_sets").map(|kept| kept.entries()).unwrap_or_default().into_iter().map(|(name, set)| (name, set.to_text())).collect()
}

pub fn packed(sets: &[(String, String)]) -> String {
    let all: Vec<String> = sets.iter().map(|(name, set)| format!("{}:{set}", state::quoted(name))).collect();
    format!("{{{}}}", all.join(","))
}

/// Adds the profiles in `text`, as `packed` writes them, with only what a profile has.
pub fn import_sets(text: &str) -> Result<usize, String> {
    let new = Value::parse(text).ok_or("That isn't an exported profile list")?.entries();
    let mut all = sets();
    let mut count = 0;
    for (name, set) in new {
        let part = |key: &str, fields: &[&str]| set.get(key).map(|part| same(&part, fields)).unwrap_or_default().join(",");
        let (user, profile) = (part("user", USER), part("profile", PROFILE));
        if user.is_empty() && profile.is_empty() {
            continue;
        }
        let name = name.to_lowercase();
        all.retain(|(known, _)| *known != name);
        all.push((name, format!("{{\"user\":{{{user}}},\"profile\":{{{profile}}}}}")));
        count += 1;
    }
    if count == 0 {
        return Err("There are no profiles in that".to_owned());
    }
    state::keep("profile_sets", &packed(&all));
    Ok(count)
}

pub async fn use_profile(name: &str) -> Result<String, String> {
    let all = sets();
    let Some((_, set)) = all.iter().find(|(known, _)| *known == name.to_lowercase()) else {
        return Err(format!("There is no such profile. You have: {}", all.into_iter().map(|(name, _)| name).collect::<Vec<_>>().join(", ")));
    };
    let set = Value::parse(set).ok_or("That profile can't be read")?;
    for (key, path) in [("user", "/users/@me"), ("profile", "/users/@me/profile")] {
        let Some(part) = set.get(key).map(|part| part.to_text()).filter(|part| part != "{}") else { continue };
        net::write(WriteMethod::Patch, path.to_owned(), Some(part)).await?;
    }
    Ok("Your profile is changed.".to_owned())
}

// Requests.

/// InviteDefaults: a new invite's limits, unless you picked others.
pub fn invite(json: &Value) -> bool {
    let mut edited = false;
    // What Discord sends when nothing was picked: a week, with no limit on uses.
    if matches!(id(json, "max_age"), None | Some(604_800)) {
        let hours = state::number(F::InviteDefaults, "hours").clamp(0.0, 168.0);
        edited |= json.set("max_age", &format!("{}", (hours * 3600.0) as u64));
    }
    if matches!(id(json, "max_uses"), None | Some(0)) {
        edited |= json.set("max_uses", &format!("{}", state::number(F::InviteDefaults, "uses").clamp(0.0, 100.0) as u64));
    }
    if state::flag(F::InviteDefaults, "temporary") {
        edited |= json.set("temporary", "true");
    }
    edited
}

/// CustomStreamPreview: loads the picture ahead, since a request can't wait for it.
pub async fn load_preview() {
    let link = text(F::CustomStreamPreview, "image");
    let picture = if is!(CustomStreamPreview) && !link.trim().is_empty() {
        match net::download(link.trim()).await {
            Ok(bytes) if bytes.len() > 300_000 => {
                ui::toast("Custom Stream Preview's picture is over 300 KB");
                None
            }
            Ok(bytes) => {
                let kind = if bytes.starts_with(b"\x89PNG") { "png" } else { "jpeg" };
                Some(format!("data:image/{kind};base64,{}", reading::base64(&bytes)))
            }
            Err(why) => {
                ui::toast(&format!("Custom Stream Preview's picture can't be loaded: {why}"));
                None
            }
        }
    } else {
        None
    };
    with(|state| state.preview = picture);
}
