//! Runs the packed plugins without Discord, one at a time as each case asks. Every call they make is
//! answered here with made-up data, and nothing leaves the computer.
//!
//! `cargo run --bin features -- <folder of plugins> [folder for the files they make]`

#[allow(dead_code)]
#[path = "../../../features/src/catalog.rs"]
mod catalog;

use std::{collections::{BTreeMap, BTreeSet}, time::{Duration, Instant}};

use serde_json::{Value as Json, json};
use wasmtime::{
    AsContextMut, Config, Engine, Result, Store, StoreContextMut, bail,
    component::{Component, Instance, Linker, ResourceDynamic, ResourceType, Val, types::ComponentItem},
};

const CHANNEL: u64 = 555_000_000_000_000_001;
const DM: u64 = 555_000_000_000_000_002;
const VOICE: u64 = 555_000_000_000_000_003;
const GUILD: u64 = 777_000_000_000_000_001;
const ME: u64 = 100_100_000_000_000_001;
const ANN: u64 = 200_200_000_000_000_001;
const BOB: u64 = 200_200_000_000_000_002;
const CAT: u64 = 200_200_000_000_000_003;
const NOW: u64 = 1_800_000_000_000;

/// The id of something made at `ms`.
const fn born(ms: u64) -> u64 {
    (ms - 1_420_070_400_000) << 22
}

enum Object {
    /// A place in one of the JSON documents, shared by every handle to it.
    Json { root: usize, path: String },
    Payload { root: usize, event: String },
    Pattern(regex::Regex, bool),
    File(usize),
    Other,
}

#[derive(Default)]
struct Host {
    roots: Vec<Json>,
    objects: Vec<Object>,
    /// Hooks, rows and marks that are registered now, by handle.
    live: BTreeMap<u32, String>,
    decorators: BTreeMap<u32, (u32, String)>,
    rows: BTreeMap<u32, (u32, String)>,
    commands: BTreeMap<u32, (u32, String)>,
    nodes: BTreeMap<u32, (u32, String)>,
    pages: Vec<String>,
    storage: BTreeMap<String, String>,
    settings: BTreeMap<String, Val>,
    /// Whether the plugin asked for the web.
    web: bool,
    fields: Vec<String>,
    deferred: Vec<(u32, u64)>,
    shown: Vec<String>,
    copied: Vec<String>,
    opened: Vec<String>,
    looks: Vec<String>,
    composer: String,
    writes: Vec<(String, String, String)>,
    fetched: Vec<String>,
    /// Each web request whole: its address, headers and body.
    asks: Vec<String>,
    /// What the music services say plays.
    song: String,
    files: Vec<(String, Vec<u8>)>,
    enqueued: Vec<(String, String)>,
    gestures: Vec<String>,
    logs: Vec<String>,
    messages: BTreeMap<u64, usize>,
    channel: u64,
    clock: u64,
    /// What `choose` picks.
    choice: Option<u32>,
    asked: Vec<String>,
    status: String,
    /// Discord refuses writes while set.
    refusing: bool,
    shared: Vec<String>,
    /// What was asked of Legalcord's runtime, and whether this one is only Sunbird's.
    taken: Vec<String>,
    plain: bool,
    queries: BTreeSet<String>,
    restarts: u32,
    picture: Vec<u8>,
}

fn text(value: impl Into<String>) -> Val {
    Val::String(value.into())
}
fn some(value: Option<Val>) -> Val {
    Val::Option(value.map(Box::new))
}
fn ok(value: Option<Val>) -> Val {
    Val::Result(Ok(value.map(Box::new)))
}
fn variant(name: &str, value: Option<Val>) -> Val {
    Val::Variant(name.to_owned(), value.map(Box::new))
}
fn record(fields: Vec<(&str, Val)>) -> Val {
    Val::Record(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}
fn string(value: &Val) -> String {
    match value {
        Val::String(text) | Val::Enum(text) => text.clone(),
        other => panic!("not text: {other:?}"),
    }
}
fn field<'a>(value: &'a Val, name: &str) -> &'a Val {
    let Val::Record(fields) = value else { panic!("not a record: {value:?}") };
    &fields.iter().find(|(key, _)| key == name).unwrap_or_else(|| panic!("no {name}")).1
}
fn bytes(value: &Val) -> Vec<u8> {
    let Val::List(items) = value else { panic!("not bytes") };
    items.iter().map(|item| if let Val::U8(byte) = item { *byte } else { panic!("not a byte") }).collect()
}
fn u64_of(value: &Val) -> u64 {
    match value {
        Val::U64(id) => *id,
        Val::U32(id) => u64::from(*id),
        other => panic!("not a number: {other:?}"),
    }
}
fn number(json: &Json) -> Option<u64> {
    json.as_u64().or_else(|| json.as_str()?.parse().ok())
}
fn type_id(name: &str) -> u32 {
    name.bytes().fold(7, |hash: u32, byte| hash.wrapping_mul(31).wrapping_add(byte.into()))
}

type Cx<'a> = StoreContextMut<'a, Host>;

fn hand(cx: &mut Cx, name: &str, object: Object) -> Result<(Val, u32)> {
    let rep = cx.data().objects.len() as u32;
    cx.data_mut().objects.push(object);
    Ok((Val::Resource(ResourceDynamic::new_own(rep, type_id(name)).try_into_resource_any(cx.as_context_mut())?), rep))
}

/// A hook that stays registered until its handle is dropped.
fn hook(cx: &mut Cx, name: &str, what: String) -> Result<(Val, u32)> {
    let made = hand(cx, name, Object::Other)?;
    cx.data_mut().live.insert(made.1, what);
    Ok(made)
}

fn rep(cx: &mut Cx, value: &Val) -> Result<u32> {
    let Val::Resource(handle) = value else { bail!("not a handle: {value:?}") };
    Ok(ResourceDynamic::try_from_resource_any(*handle, cx.as_context_mut())?.rep())
}

fn spot(cx: &mut Cx, value: &Val) -> Result<(usize, String)> {
    let rep = rep(cx, value)?;
    match &cx.data().objects[rep as usize] {
        Object::Json { root, path } => Ok((*root, path.clone())),
        Object::Payload { root, .. } => Ok((*root, String::new())),
        _ => bail!("not json"),
    }
}

fn at<'a>(cx: &'a mut Cx, spot: &(usize, String)) -> &'a mut Json {
    cx.data_mut().roots[spot.0].pointer_mut(&spot.1).expect("the place is still there")
}

fn under(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// A handle to `key` under `spot`, when it is there and not null.
fn part(cx: &mut Cx, spot: &(usize, String), key: &str, name: &str) -> Result<Val> {
    let path = under(&spot.1, key);
    let there = cx.data().roots[spot.0].pointer(&path).is_some_and(|json| name == "value" || !json.is_null());
    Ok(some(if there { Some(hand(cx, name, Object::Json { root: spot.0, path })?.0) } else { None }))
}

fn parts(cx: &mut Cx, spot: &(usize, String), name: &str) -> Result<Val> {
    let count = cx.data().roots[spot.0].pointer(&spot.1).and_then(Json::as_array).map_or(0, Vec::len);
    let all = (0..count).map(|at| Ok(hand(cx, name, Object::Json { root: spot.0, path: format!("{}/{at}", spot.1) })?.0));
    Ok(Val::List(all.collect::<Result<_>>()?))
}

const MESSAGE_FLAGS: &[&str] = &["crossposted", "is-crosspost", "suppress-embeds", "source-message-deleted", "urgent", "has-thread", "ephemeral", "loading",
    "failed-to-mention-some-roles-in-thread", "guild-feed-hidden", "should-show-link-not-discord-warning", "suppress-notifications"];
const FILE_FLAGS: &[&str] = &["is-clip", "is-thumbnail", "is-remix", "is-spoiler"];

fn read_flags(json: &Json, names: &[&str], shifts: &[u32]) -> Val {
    let bits = json["flags"].as_u64().unwrap_or(0);
    Val::Flags(names.iter().zip(shifts).filter(|(_, shift)| bits >> **shift & 1 == 1).map(|(name, _)| (*name).to_owned()).collect())
}

fn write_flags(value: &Val, names: &[&str], shifts: &[u32]) -> u64 {
    let Val::Flags(on) = value else { panic!("not flags") };
    names.iter().zip(shifts).filter(|(name, _)| on.iter().any(|on| on == *name)).map(|(_, shift)| 1 << shift).sum()
}

fn default_of(kind: &Val) -> Val {
    let Val::Variant(name, Some(inner)) = kind else { return variant("none", None) };
    match name.as_str() {
        "basic" => default_of(inner),
        "switch" => variant("switch", Some(field(inner, "default").clone())),
        "select" => variant("text", Some(field(inner, "default").clone())),
        "text" | "multiline" | "secret" | "color" => variant("text", Some((**inner).clone())),
        "number" => variant("number", Some((**inner).clone())),
        "notice" => variant("none", None),
        other => panic!("unexpected setting kind {other}"),
    }
}

fn person(id: u64, name: &str) -> Json {
    json!({"id": id.to_string(), "username": name.to_lowercase(), "global_name": name, "public_flags": 0})
}

/// The account's settings: online, with a custom status, and a folder called Games.
fn settings(status: &str) -> Vec<u8> {
    fn part(number: u8, bytes: &[u8]) -> Vec<u8> {
        [&[number << 3 | 2, bytes.len() as u8], bytes].concat()
    }
    let word = |text: &str| part(1, text.as_bytes());
    let status = [part(1, &word(status)), part(2, &word("old words"))].concat();
    let folder = [part(1, &[1, 0, 0, 0, 0, 0, 0, 0]), part(2, &[8, 77]), part(3, &word("Games"))].concat();
    [part(11, &status), part(14, &part(1, &folder))].concat()
}

/// Favorite emojis, and the general channel used seven times.
fn habits() -> Vec<u8> {
    fn part(number: u8, bytes: &[u8]) -> Vec<u8> {
        [&[number << 3 | 2, bytes.len() as u8], bytes].concat()
    }
    let used = [vec![9], CHANNEL.to_le_bytes().to_vec(), part(2, &[8, 7])].concat();
    [part(5, &[part(1, b"wave"), part(1, b"31")].concat()), part(12, &part(1, &used))].concat()
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes.chunks(3).flat_map(|chunk| {
        let all = chunk.iter().fold(0u32, |all, byte| all << 8 | u32::from(*byte)) << (8 * (3 - chunk.len()));
        (0..4).map(move |at| if at <= chunk.len() { LETTERS[(all >> (18 - 6 * at) & 63) as usize] as char } else { '=' })
    }).collect()
}

fn discord(path: &str) -> (u16, Json) {
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let message = |id: u64, author: Json, text: &str| json!({"id": id.to_string(), "channel_id": CHANNEL.to_string(), "author": author, "content": text, "timestamp": "2027-01-15T08:00:00+00:00", "attachments": []});
    let channel = |id: u64, name: &str, kind: u8, parent: Option<u64>| json!({"id": id.to_string(), "name": name, "type": kind, "parent_id": parent.map(|id| id.to_string()), "topic": null, "permission_overwrites": [{"id": "1", "type": 0, "allow": "0", "deny": "1024"}]});
    match path {
        _ if path == format!("/users/{CAT}/profile") => (200, json!({"user": person(CAT, "Cat"), "mutual_friends": [person(ANN, "Ann")]})),
        _ if path == "/users/@me/channels" => (200, json!([{"id": DM.to_string(), "type": 1, "last_message_id": "9", "recipients": [person(ANN, "Ann")]}])),
        _ if path == "/users/@me/relationships" && query.is_empty() => (200, json!([{"id": ANN.to_string(), "type": 1, "user": person(ANN, "Ann")}])),
        _ if path == format!("/users/{ANN}") => (200, person(ANN, "Ann")),
        _ if path == format!("/users/{BOB}/profile") => (200, json!({"user": person(BOB, "Bob"), "user_profile": null})),
        _ if path == format!("/guilds/{GUILD}/members/{BOB}") => (200, json!({"roles": ["9003"]})),
        _ if path == format!("/guilds/{GUILD}/members/{CAT}") => (200, json!({"roles": ["9002"]})),
        _ if path.ends_with("/widget.json") => (200, json!({"id": GUILD.to_string(), "name": "Rustaceans", "presence_count": 12, "channels": [{"id": "1", "name": "Lounge"}], "instant_invite": "https://discord.gg/crab"})),
        _ if path.ends_with("/profile") => (200, json!({
            "user": person(ANN, "Ann"),
            "mutual_guilds": [{"id": GUILD.to_string(), "nick": "Annie"}],
            "user_profile": {"pronouns": "she/they", "theme_colors": [0x112233, 0x445566], "bio": "hi \"there\"", "accent_color": null},
            "connected_accounts": [{"type": "github", "id": "42", "name": "ann-codes", "verified": true}, {"type": "xbox", "id": "7", "name": "annbox", "verified": false}],
        })),
        _ if path.starts_with("/invites/gone") => (404, json!({})),
        _ if path.starts_with("/invites/") => (200, json!({"guild": {"id": GUILD.to_string(), "name": "Rustaceans"}, "approximate_member_count": 1200, "approximate_presence_count": 300, "expires_at": null, "inviter": person(ANN, "Ann")})),
        _ if path.ends_with("/messages") && query.contains("after=") => (200, json!([
            {"id": born(NOW - 1000).to_string(), "message_reference": {"message_id": born(NOW - 90_000).to_string()}},
            {"id": born(NOW - 2000).to_string(), "message_reference": {"message_id": born(NOW - 90_000).to_string()}},
            {"id": born(NOW - 3000).to_string()},
        ])),
        _ if path.ends_with("/messages") => (200, json!([
            message(born(NOW - 10_000), person(ANN, "Ann"), "newest"),
            message(born(NOW - 20_000), person(ME, "Me"), "my last wrods"),
            message(born(NOW - 30_000), person(BOB, "Bob"), "older"),
        ])),
        _ if path.contains("/reactions/") => (200, json!([person(ANN, "Ann"), person(BOB, "Bob")])),
        _ if path.starts_with("/sticker-packs/") => (200, json!({"stickers": [{"id": "11", "name": "Wave"}, {"id": "12", "name": "Hug"}]})),
        _ if path.ends_with("/premium/subscriptions") => (200, json!([{"user": person(ANN, "Ann")}, {"user": person(BOB, "Bob")}, {"user": person(ANN, "Ann")}])),
        _ if path.ends_with("/roles") => (200, json!([{"id": GUILD.to_string(), "name": "@everyone", "color": 0, "position": 0, "permissions": "1024"}, {"id": "9003", "name": "A bot", "managed": true, "position": 9, "permissions": "8"}, {"id": "9001", "name": "Admin", "color": 0xFF0000, "position": 5}, {"id": "9002", "name": "Guest", "color": 0, "position": 1}])),
        _ if path.ends_with("/emojis") => (200, json!([{"id": "31", "name": "cat", "animated": false}, {"id": "32", "name": "dance", "animated": true}])),
        _ if path.ends_with("/stickers") => (200, json!([{"id": "41", "name": "Hi / there", "format_type": 1}])),
        _ if path.ends_with("/channels") => (200, json!([channel(50, "Talk", 4, None), channel(51, "general", 0, Some(50)), channel(52, "voice", 2, Some(50)), channel(53, "other", 0, None), json!({"id": "54", "name": "secret", "type": 5, "topic": "plans", "position": 9, "last_message_id": born(NOW - 7_200_000).to_string(), "permission_overwrites": [{"id": GUILD.to_string(), "type": 0, "allow": "0", "deny": "1024"}, {"id": "9001", "type": 0, "allow": "1024", "deny": "0"}, {"id": BOB.to_string(), "type": 1, "allow": "1024", "deny": "0"}]})])),
        _ if path == "/users/@me/settings-proto/2" => (200, json!({"settings": base64(&habits())})),
        _ if path == format!("/guilds/{GUILD}") => (200, json!({"id": GUILD.to_string(), "name": "Rustaceans", "description": "Crabs", "owner_id": ANN.to_string(), "features": ["COMMUNITY"], "approximate_member_count": 1200,
            "approximate_presence_count": 300, "premium_subscription_count": 3, "premium_tier": 1, "roles": [{"id": GUILD.to_string(), "permissions": "1024"}, {"id": "9003", "permissions": "8192"}], "emojis": [1], "stickers": [], "icon": "abc", "banner": null, "splash": null})),
        _ => (404, json!({})),
    }
}

fn site(host: &Host, url: &str) -> (u16, Vec<u8>) {
    match url {
        _ if url.contains("litterbox.catbox.moe") => (200, b"https://files.example/x.txt\n".to_vec()),
        "https://zip.example/api/upload" => (200, json!({"files": [{"url": "https://zip.example/u/x.txt"}]}).to_string().into_bytes()),
        "http://127.0.0.1:8080/inference" => (200, json!({"text": " hello there"}).to_string().into_bytes()),
        "https://usrbg.is-hardly.online/users" => (200, json!({"endpoint": "https://pic.example", "bucket": "usrbg", "prefix": "v2/", "users": {ANN.to_string(): "e1"}}).to_string().into_bytes()),
        _ if url.starts_with("https://st.ayaka.one/img/") => (200, host.picture.clone()),
        _ if url.ends_with("MochiyPopOne-Regular.ttf") => (200, std::fs::read("C:/Windows/Fonts/arial.ttf").unwrap_or_default()),
        _ if url.contains("scam-links") => (200, b"evil-nitro.example\nbad.example.org\n".to_vec()),
        "https://themes.equicord.org/api/themes" => {
            let theme = |id: u32, name: &str, kind: &str, css: &str| json!({"id": id, "name": name, "type": kind, "author": {"discord_name": "maker"}, "content": base64(css.as_bytes())});
            (200, json!([
                theme(1, "Direct", "theme", ":root { --bg-primary: #101112; }"),
                theme(2, "Imported", "theme", "@import url('https://css.example/a/main.css');\n:root { --accent-color: #ff0000; }"),
                theme(3, "Layout Only", "theme", ".x { width: 3px }"),
                theme(4, "Bit", "snippet", ".x { width: 3px }"),
            ]).to_string().into_bytes())
        }
        "https://css.example/a/main.css" => (200, b"@import '../deep.css'; .theme-dark { --bg-secondary: #202122 }".to_vec()),
        "https://css.example/deep.css" => (200, b":root { --text-normal: #fefefe; --accent-color: #00ff00 }".to_vec()),
        _ if url.contains("api.github.com/user/42/repos") => (200, json!([{"name": "crab", "description": "A crab", "stargazers_count": 7, "html_url": "https://github.com/ann-codes/crab"}]).to_string().into_bytes()),
        _ if url.contains("rdap.org/domain/") => (200, json!({"events": [{"eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z"}], "nameservers": [{"ldhName": "NS1.EXAMPLE"}]}).to_string().into_bytes()),
        _ if url.contains("dns.google/resolve") => (200, json!({"Answer": [{"data": "192.0.2.1"}]}).to_string().into_bytes()),
        _ if url.contains("discordstatus.com") => (200, json!({"status": {"description": "All Systems Operational"}, "components": [{"name": "API", "status": "operational"}], "incidents": []}).to_string().into_bytes()),
        _ if url.contains("ws.audioscrobbler.com") && url.contains("api_key=bad") => (403, json!({"error": 10, "message": "Invalid API key"}).to_string().into_bytes()),
        _ if url.contains("ws.audioscrobbler.com") => {
            let mut track = json!({"name": host.song, "artist": {"#text": "Noisestorm"}, "album": {"#text": "Crab & Co"}, "url": "https://www.last.fm/music/Noisestorm/_/Crab+Rave", "image": [{"size": "small", "#text": "https://lastfm.example/small.png"}, {"size": "large", "#text": "https://lastfm.example/large.png"}]});
            if !host.song.is_empty() {
                track["@attr"] = json!({"nowplaying": "true"});
            }
            (200, json!({"recenttracks": {"track": [track]}}).to_string().into_bytes())
        }
        _ if url.ends_with("/playing-now") => {
            let listens = if host.song.is_empty() { json!([]) } else { json!([{"track_metadata": {"track_name": host.song, "artist_name": "Noisestorm", "release_name": "Monstercat", "additional_info": {"release_mbid": "rel-1", "recording_mbid": "rec-1", "artist_mbids": ["art-1"], "music_service_name": "Tidal"}}}]) };
            (200, json!({"payload": {"listens": listens}}).to_string().into_bytes())
        }
        _ if url.contains("coverartarchive.org/release/rel-1") => (200, json!({"images": [{"thumbnails": {"large": "https://covers.example/1.jpg"}}]}).to_string().into_bytes()),
        _ if url.contains("api.stats.fm") => (200, json!({"item": {"track": {"id": 77, "name": host.song, "artists": [{"name": "Noisestorm"}], "albums": [{"name": "Monstercat", "image": "https://sfm.example/a.png"}]}}}).to_string().into_bytes()),
        "https://jelly.example/Sessions" => (200, json!([
            {"UserId": "other", "NowPlayingItem": {"Id": "1", "Name": "Not mine", "Type": "Movie"}},
            {"UserId": "u1", "PlayState": {"PositionTicks": 600_000_000_u64, "IsPaused": false}, "NowPlayingItem": {"Id": "9", "SeriesId": "8", "Name": "Pilot", "Type": "Episode", "SeriesName": "Crabs", "ParentIndexNumber": 1, "IndexNumber": 2, "RunTimeTicks": 12_000_000_000_u64, "ImageTags": {"Primary": "x"}}},
        ]).to_string().into_bytes()),
        "https://plex.example/status/sessions" => (200, json!({"MediaContainer": {"Metadata": [{"type": "movie", "title": "Crab Film", "year": 2020, "viewOffset": 1000, "duration": 9000, "thumb": "/t", "User": {"title": "ann"}, "Player": {"state": "playing"}}]}}).to_string().into_bytes()),
        _ if url.starts_with("https://navi.example/rest/getNowPlaying?") => (200, json!({"subsonic-response": {"status": "ok", "nowPlaying": {"entry": [{"username": "ann", "title": "Shell", "artist": "The Crabs", "album": "Sea", "duration": 200, "minutesAgo": 1}]}}}).to_string().into_bytes()),
        "https://abs.example/login" => (200, json!({"user": {"token": "abs-token"}}).to_string().into_bytes()),
        "https://abs.example/api/me/listening-sessions" => (200, json!({"sessions": [{"updatedAt": NOW + host.clock - 5000, "libraryItemId": "li-1", "currentTime": 60.0, "duration": 600.0, "mediaMetadata": {"title": "Moby Crab", "author": "H. Shell", "series": [{"name": "Sea Tales"}]}}]}).to_string().into_bytes()),
        "https://gensokyoradio.net/api/station/playing/" => (200, json!({"SONGINFO": {"TITLE": "Bad Crab", "ARTIST": "ZUN", "ALBUM": "East"}, "SONGTIMES": {"SONGSTART": (NOW + host.clock) / 1000 - 30, "SONGEND": (NOW + host.clock) / 1000 + 90}, "MISC": {"ALBUMART": "a.jpg"}}).to_string().into_bytes()),
        "http://127.0.0.1:24050/json/v2" => (200, json!({"state": {"number": 2}, "beatmap": {"artist": "Camellia", "title": "Crab", "version": "Hard", "set": 42}, "profile": {"mode": {"number": 3}}, "play": {"mods": {"name": "HD"}, "accuracy": 98.756, "combo": {"current": 321}, "pp": {"current": 87.6}}}).to_string().into_bytes()),
        "https://ai.example/v1/chat/completions" => (200, json!({"choices": [{"message": {"content": "Paris"}}]}).to_string().into_bytes()),
        "https://ai.example/broken" => (429, json!({"error": {"message": "Slow down"}}).to_string().into_bytes()),
        "https://store.line.me/stickershop/product/1252985/en" => (200, br#"<p data-test="sticker-name-title">Pop &amp; Pipi</p><li data-preview='{"staticUrl":"https://stickershop.line-scdn.net/stickershop/v1/sticker/11/android/sticker.png"}'><li data-preview='{"staticUrl":"https://stickershop.line-scdn.net/stickershop/v1/sticker/12/android/sticker.png"}'>"#.to_vec()),
        _ if url.starts_with("https://store.line.me/") => (200, b"<html>Not here</html>".to_vec()),
        _ if url.starts_with("https://stickershop.line-scdn.net/stickershop/v1/sticker/") => (200, host.picture.clone()),
        _ if url.contains("files.example/notes.txt") => (200, b"the notes".to_vec()),
        _ if url.contains("files.example/pack.zip") => (200, zip()),
        _ if url.contains("cdn.discordapp.com") || url.contains("files.example") => (200, host.picture.clone()),
        _ => (404, vec![]),
    }
}

/// A ZIP file with one stored file, a.txt.
fn zip() -> Vec<u8> {
    let mut file = b"PK\x03\x04\x0a\0\0\0\0\0\0\0\0\0\0\0\0\0\x02\0\0\0\x02\0\0\0\x05\0\0\0a.txthi".to_vec();
    let start = file.len() as u32;
    file.extend(b"PK\x01\x02\x14\0\x0a\0\0\0\0\0\0\0\0\0\0\0\0\0\x02\0\0\0\x02\0\0\0\x05\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0a.txt");
    let len = file.len() as u32 - start;
    file.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    file.extend(len.to_le_bytes());
    file.extend(start.to_le_bytes());
    file.extend([0, 0]);
    file
}

/// Rows for a query, told apart by its words. The queries themselves run on real SQLite in
/// `queries.py`.
fn sql(host: &Host, query: &str) -> Vec<Vec<Val>> {
    let word = |value: String| variant("text", Some(text(value)));
    let whole = |value: i64| variant("integer", Some(Val::S64(value)));
    let one = |value: String| vec![vec![word(value)]];
    let channel = |id: u64, name: &str, kind: u8| json!({"id": id.to_string(), "name": name, "type": kind, "guild_id": GUILD.to_string(), "user_limit": 2, "recipient_ids": [ANN.to_string()]}).to_string();
    match query {
        _ if query.contains("user_settings_proto") => one(base64(&settings(&host.status))),
        _ if query.contains("json_each") && query.contains("recipient_ids") => one(json!({"id": "600", "name": "", "recipient_ids": [ANN.to_string(), BOB.to_string()]}).to_string()),
        _ if query.contains("json_each") => one(ANN.to_string()),
        _ if query.contains("JOIN messages") => vec![vec![word(ANN.to_string()), word(json!({"content": "see you then", "author": {"id": ANN.to_string()}}).to_string())]],
        _ if query.contains("FROM relationships") => [(ANN, 1), (BOB, 2), (BOB, 3), (ANN, 5)].iter().map(|(id, kind)| vec![word(json!({"id": id.to_string(), "type": kind, "since": "2025-01-15T00:00:00+00:00"}).to_string())]).collect(),
        _ if query.contains("NOT IN (1, 3, 4)") => vec![vec![word(format!("{CHANNEL:020}")), whole(15), whole(1)]],
        _ if query.starts_with("SELECT k,") && query.contains("FROM guilds") => vec![vec![word(format!("{GUILD:020}")), word("Rustaceans".to_owned())]],
        _ if query.contains("$.properties.name") => one("Rustaceans".to_owned()),
        _ if query.contains("FROM guilds WHERE name LIKE") => vec![vec![word(format!("{GUILD:020}")), word("Rustaceans".to_owned())]],
        _ if query.contains("FROM channels WHERE name LIKE") => vec![vec![word(CHANNEL.to_string()), word("general".to_owned()), whole(GUILD as i64)]],
        _ if query.contains("JOIN users u") => vec![vec![word(DM.to_string()), word("Ann".to_owned())]],
        _ if query.contains("FROM guilds") => one(json!({"properties": {"name": "Rustaceans", "owner_id": ANN.to_string()}}).to_string()),
        _ if query.starts_with("SELECT k FROM members") => [ME, ANN, CAT].iter().map(|id| vec![word(format!("{GUILD:020}:{id:020}"))]).collect(),
        _ if query.contains("FROM members") && query.contains("avatar") => vec![],
        _ if query.contains("FROM members") => one(json!({"roles": if query.contains(&ME.to_string()) { json!(["9002"]) } else { json!(["9002", "9001"]) }, "joined_at": "2026-01-15T00:00:00+00:00"}).to_string()),
        _ if query.contains("FROM users") && query.contains("avatar") => one("hash".to_owned()),
        _ if query.contains("FROM users") && query.contains(&ANN.to_string()) => one("Ann".to_owned()),
        _ if query.contains("FROM users") => one("Bob".to_owned()),
        _ if query.contains("substr(k, 1, 20) FROM channels") => one(format!("{GUILD:020}")),
        _ if query.contains("FROM messages") => vec![],
        _ if query.contains("FROM channels") => {
            let id = query.split('%').find_map(|part| part.split('\'').next()?.parse::<u64>().ok()).unwrap_or(0);
            one(match id { DM => channel(id, "", 1), VOICE => channel(id, "Lounge", 2), 50 => channel(id, "Talk", 4), _ => channel(id, "general", 0) })
        }
        _ => panic!("no rows for {query}"),
    }
}

fn answer(cx: &mut Cx, interface: &str, func: &str, args: &[Val]) -> Result<Option<Val>> {
    let done = Ok(None);
    Ok(Some(match (interface, func) {
        ("host", "running-on") => Val::Enum("windows".to_owned()),
        ("host", "current-user") => some(Some(Val::U64(ME))),
        ("host", "now") => {
            cx.data_mut().clock += 1;
            Val::U64(NOW + cx.data().clock)
        }
        ("host", "local-offset") => some(Some(Val::S32(3600))),
        ("host", "sleep") => {
            cx.data_mut().clock += u64_of(&args[0]);
            return done;
        }
        ("host", "defer") => {
            let (tag, id) = (u64_of(&args[0]) as u32, u64_of(&args[1]));
            cx.data_mut().deferred.push((tag, id));
            return done;
        }
        ("log", "write") => {
            let line = format!("{}: {}", string(&args[0]), string(&args[1]));
            cx.data_mut().logs.push(line);
            return done;
        }
        ("storage", "get") => some(cx.data().storage.get(&string(&args[0])).map(text)),
        ("storage", "set") => {
            let json = string(&args[1]);
            serde_json::from_str::<Json>(&json).map_err(|err| wasmtime::Error::msg(format!("stored bad JSON {json}: {err}")))?;
            cx.data_mut().storage.insert(string(&args[0]), json);
            ok(None)
        }
        ("settings", "define-page") => {
            let Val::List(fields) = &args[0] else { bail!("define") };
            let host = cx.data_mut();
            host.fields.clear();
            for item in fields {
                let key = string(field(item, "key"));
                if host.fields.contains(&key) {
                    bail!("two settings named {key}");
                }
                host.settings.entry(key.clone()).or_insert_with(|| default_of(field(item, "kind")));
                host.fields.push(key);
            }
            return done;
        }
        ("settings", "get") => {
            let (host, key) = (cx.data(), string(&args[0]));
            if host.fields.contains(&key) { host.settings[&key].clone() } else { variant("none", None) }
        }
        ("settings", "set") => {
            let key = string(&args[0]);
            let known = cx.data().fields.contains(&key);
            if known {
                cx.data_mut().settings.insert(key, args[1].clone());
            }
            Val::Bool(known)
        }
        ("commands", "declare-command") => {
            let (made, rep) = hook(cx, "command", format!("/{}", string(&args[1])))?;
            cx.data_mut().commands.insert(rep, (u64_of(&args[0]) as u32, string(&args[1])));
            ok(Some(made))
        }
        ("json", "[static]value.parse") => match serde_json::from_str(&string(&args[0])) {
            Ok(json) => {
                let root = cx.data().roots.len();
                cx.data_mut().roots.push(json);
                some(Some(hand(cx, "value", Object::Json { root, path: String::new() })?.0))
            }
            Err(_) => some(None),
        },
        ("json", "[method]value.get") => {
            let spot = spot(cx, &args[0])?;
            part(cx, &spot, &string(&args[1]), "value")?
        }
        ("json", "[method]value.items") => {
            let spot = spot(cx, &args[0])?;
            parts(cx, &spot, "value")?
        }
        ("json", "[method]value.entries") => {
            let spot = spot(cx, &args[0])?;
            let keys: Vec<String> = at(cx, &spot).as_object().map(|map| map.keys().cloned().collect()).unwrap_or_default();
            let pairs = keys.into_iter().map(|key| Ok(Val::Tuple(vec![text(&key), hand(cx, "value", Object::Json { root: spot.0, path: under(&spot.1, &key) })?.0])));
            Val::List(pairs.collect::<Result<_>>()?)
        }
        ("json", "[method]value.set") => {
            let spot = spot(cx, &args[0])?;
            let new: Json = serde_json::from_str(&string(&args[2])).map_err(|err| wasmtime::Error::msg(format!("set bad JSON: {err}: {}", string(&args[2]))))?;
            let key = string(&args[1]);
            Val::Bool(at(cx, &spot).as_object_mut().map(|map| map.insert(key, new)).is_some())
        }
        ("json", "[method]value.remove") => {
            let spot = spot(cx, &args[0])?;
            let key = string(&args[1]);
            Val::Bool(at(cx, &spot).as_object_mut().is_some_and(|map| map.remove(&key).is_some()))
        }
        ("json", method) => {
            let spot = spot(cx, &args[0])?;
            let json = at(cx, &spot);
            match method {
                "[method]value.text" => some(json.as_str().map(text)),
                "[method]value.boolean" => some(json.as_bool().map(Val::Bool)),
                "[method]value.number" => some(json.as_f64().map(Val::Float64)),
                "[method]value.integer" => some(json.as_i64().or_else(|| json.as_str()?.parse().ok()).map(Val::S64)),
                "[method]value.unsigned" => some(number(json).map(Val::U64)),
                "[method]value.to-text" => text(json.to_string()),
                _ => bail!("the test host has no json.{method}"),
            }
        }
        ("gateway", "[method]payload.event") => {
            let own = rep(cx, &args[0])?;
            let Object::Payload { event, .. } = &cx.data().objects[own as usize] else { bail!("payload") };
            text(event)
        }
        ("gateway", "[method]payload.message") => {
            let spot = spot(cx, &args[0])?;
            some(Some(hand(cx, "message", Object::Json { root: spot.0, path: String::new() })?.0))
        }
        ("gateway", "[method]payload.json") | ("entities", "[method]message.json") => {
            let (root, path) = spot(cx, &args[0])?;
            hand(cx, "value", Object::Json { root, path })?.0
        }
        ("entities", "[method]body.json") => {
            let (root, path) = spot(cx, &args[0])?;
            some(Some(hand(cx, "value", Object::Json { root, path })?.0))
        }
        ("gateway" | "entities", method) => entity(cx, method, args)?,
        ("rewrite", "enqueue") => {
            let json = string(&args[1]);
            serde_json::from_str::<Json>(&json).map_err(|err| wasmtime::Error::msg(format!("enqueued bad JSON: {err}")))?;
            cx.data_mut().enqueued.push((string(&args[0]), json));
            ok(None)
        }
        ("rewrite", "enqueue-update") => {
            let spot = spot(cx, &args[0])?;
            let json = at(cx, &spot).to_string();
            cx.data_mut().enqueued.push(("MESSAGE_UPDATE".to_owned(), json));
            ok(None)
        }
        ("rewrite", "intercept") => ok(Some(hook(cx, "subscription", format!("rewrite {}", string(&args[1])))?.0)),
        ("gateway-send", "intercept") => ok(Some(hook(cx, "send-hook", "op 3".to_owned())?.0)),
        ("discord", "get") => {
            let path = string(&args[0]);
            let (status, body) = discord(&path);
            cx.data_mut().fetched.push(format!("discord {path}"));
            ok(Some(record(vec![("status", Val::U16(status)), ("body", text(body.to_string()))])))
        }
        ("discord", "observe") | ("discord-write", "intercept-requests" | "intercept-responses") => hook(cx, "interceptor", format!("{func} {:?}", args[1]))?.0,
        ("discord", "share-sources") => {
            let screen = record(vec![("id", text("screen:1")), ("name", text("Screen"))]);
            ok(Some(record(vec![("screens", Val::List(vec![screen])), ("cameras", Val::List(vec![])), ("front-window", some(None))])))
        }
        ("discord-write", "voice") => {
            let what = format!("{:?}", args[0]);
            cx.data_mut().taken.push(what);
            ok(None)
        }
        ("tweaks", "take") => {
            let name = string(&args[0]);
            if cx.data().plain {
                return Ok(Some(Val::Result(Err(Some(Box::new(Val::Enum("not-found-in-this-build".to_owned())))))));
            }
            cx.data_mut().taken.push(name.clone());
            ok(Some(hook(cx, "held", format!("hold {name}"))?.0))
        }
        ("discord-write", "share-screen") => {
            let shared = format!("{:?}", args);
            cx.data_mut().shared.push(shared);
            ok(None)
        }
        ("discord-write", "send") => {
            let (method, path) = (string(field(&args[0], "method")), string(field(&args[0], "path")));
            let Val::Option(body) = field(&args[0], "body") else { bail!("body") };
            let body = body.as_deref().map(string).unwrap_or_default();
            if !body.is_empty() {
                serde_json::from_str::<Json>(&body).map_err(|err| wasmtime::Error::msg(format!("sent bad JSON {body}: {err}")))?;
            }
            if !cx.data().web && foreign(&body) {
                bail!("{path} with a link needs web access");
            }
            let reply = if path == "/unfurler/embed-urls" {
                json!({"embeds": [{"title": "A page", "url": "https://a.example/"}]})
            } else if path.ends_with("/attachments") {
                json!({"attachments": [{"upload_url": "https://uploads.example/slot", "upload_filename": "up/loaded"}]})
            } else {
                json!({"id": "999"})
            };
            let host = cx.data_mut();
            host.writes.push((method, path, body));
            let status = if host.refusing { 403 } else { 200 };
            ok(Some(record(vec![("status", Val::U16(status)), ("body", text(reply.to_string()))])))
        }
        ("http", "require-grant") => return done,
        ("http", "fetch") => {
            let (method, url) = (string(field(&args[0], "method")), string(field(&args[0], "url")));
            let (status, body) = if method == "put" { (200, vec![]) } else { site(cx.data(), &url) };
            cx.data_mut().fetched.push(format!("{method} {url}"));
            let mut ask = url.clone();
            if let Val::List(headers) = field(&args[0], "headers") {
                for header in headers {
                    if let Val::Tuple(pair) = header {
                        ask.push_str(&format!("\n{}: {}", string(&pair[0]), string(&pair[1])));
                    }
                }
            }
            if let Val::Option(Some(body)) = field(&args[0], "body") {
                ask.push_str(&format!("\n{}", String::from_utf8_lossy(&bytes(body))));
            }
            cx.data_mut().asks.push(ask);
            let body = Val::List(body.into_iter().map(Val::U8).collect());
            ok(Some(record(vec![("status", Val::U16(status)), ("headers", Val::List(vec![])), ("body", body)])))
        }
        ("files", "save-as") => {
            cx.data_mut().files.push((string(&args[0]), vec![]));
            let at = cx.data().files.len() - 1;
            ok(Some(some(Some(hand(cx, "file", Object::File(at))?.0))))
        }
        ("files", "new-folder") => ok(Some(hand(cx, "folder", Object::Other)?.0)),
        ("files", "[method]folder.create") => {
            rep(cx, &args[0])?;
            let name = string(&args[1]);
            if name.contains(['/', '\\', ':']) {
                return Ok(Some(Val::Result(Err(Some(Box::new(Val::Enum("invalid-name".to_owned())))))));
            }
            cx.data_mut().files.push((name, vec![]));
            let at = cx.data().files.len() - 1;
            ok(Some(hand(cx, "file", Object::File(at))?.0))
        }
        ("files", "[method]folder.show") => {
            rep(cx, &args[0])?;
            ok(None)
        }
        ("files", method) => {
            let own = rep(cx, &args[0])?;
            let Object::File(at) = cx.data().objects[own as usize] else { bail!("not a file") };
            if method == "[method]file.name" {
                text(cx.data().files[at].0.clone())
            } else {
                let chunk = bytes(&args[1]);
                cx.data_mut().files[at].1.extend(chunk);
                ok(None)
            }
        }
        ("messages", "hook-send") => hook(cx, "send-hook", "send".to_owned())?.0,
        ("messages", "hook-sticker-picks") => hook(cx, "pick-hook", "stickers".to_owned())?.0,
        ("messages", "composer-text") => some(Some(text(cx.data().composer.clone()))),
        ("stores", "sql") => {
            cx.data_mut().queries.insert(string(&args[0]));
            let rows = sql(cx.data(), &string(&args[0])).into_iter().map(Val::List).collect();
            ok(Some(record(vec![("columns", Val::List(vec![text("a")])), ("rows", Val::List(rows))])))
        }
        ("stores", "find-message" | "drawn-message") => {
            let root = cx.data().messages.get(&u64_of(&args[0])).copied();
            some(match root {
                Some(root) => Some(hand(cx, "message", Object::Json { root, path: String::new() })?.0),
                None => None,
            })
        }
        ("regex", "[static]pattern.parse") => {
            let Val::Flags(flags) = &args[1] else { bail!("flags") };
            let has = |name: &str| flags.iter().any(|flag| flag == name);
            match regex::RegexBuilder::new(&string(&args[0])).case_insensitive(has("ignore-case")).build() {
                Ok(pattern) => ok(Some(hand(cx, "pattern", Object::Pattern(pattern, has("global")))?.0)),
                Err(why) => Val::Result(Err(Some(Box::new(text(why.to_string()))))),
            }
        }
        ("regex", method) => {
            let own = rep(cx, &args[0])?;
            let Object::Pattern(pattern, every) = &cx.data().objects[own as usize] else { bail!("not a pattern") };
            let inside = string(&args[1]);
            if method == "[method]pattern.replace" {
                text(pattern.replacen(&inside, usize::from(!every), string(&args[2]).as_str()))
            } else {
                let span = |start: usize, end: usize| record(vec![("start", Val::U32(start as u32)), ("end", Val::U32(end as u32))]);
                Val::List(pattern.find(&inside).iter().map(|found| record(vec![("whole", span(found.start(), found.end())), ("groups", Val::List(vec![]))])).collect())
            }
        }
        ("appearance", "themes") => {
            let theme = |file: &str, name: &str| record(vec![("file", text(file)), ("name", text(name)), ("description", some(None)), ("author", some(None))]);
            ok(Some(Val::List(vec![theme("a.css", "Alpha"), theme("b.css", "Beta")])))
        }
        ("appearance", "restart") => {
            cx.data_mut().restarts += 1;
            ok(None)
        }
        ("appearance", how) => {
            let what = format!("{how} {}", args.iter().map(string).collect::<Vec<_>>().join("|"));
            cx.data_mut().looks.push(what.clone());
            ok(Some(hook(cx, "look", what)?.0))
        }
        ("ui", _) => return ui(cx, func, args),
        _ => bail!("the test host has no {interface}.{func}"),
    }))
}

fn entity(cx: &mut Cx, method: &str, args: &[Val]) -> Result<Val> {
    if method == "subscribe" {
        return Ok(ok(Some(hook(cx, "subscription", format!("event {}", string(&args[1])))?.0)));
    }
    let own = spot(cx, &args[0])?;
    let json = at(cx, &own).clone();
    let id = |key: &str| some(number(&json[key]).map(Val::U64));
    let word = |key: &str| some(json[key].as_str().map(text));
    let shifts: Vec<u32> = (0..9).chain([10, 11, 12]).collect();
    let file_shifts = [0, 1, 2, 3];
    let set = |cx: &mut Cx, key: &str, value: Json| {
        at(cx, &own)[key] = value;
        ok(None)
    };
    Ok(match method {
        "[method]payload.id" | "[method]message.id" | "[method]user.id" | "[method]attachment.id" => id("id"),
        "[method]payload.channel" | "[method]message.channel" => id("channel_id"),
        "[method]payload.guild" | "[method]message.guild" => id("guild_id"),
        "[method]payload.content" | "[method]message.content" => word("content"),
        "[method]message.set-content" => set(cx, "content", json!(string(&args[1]))),
        "[method]message.author" => part(cx, &own, "author", "user")?,
        "[method]user.username" => word("username"),
        "[method]user.bot" => Val::Bool(json["bot"] == json!(true)),
        "[method]message.referenced" => part(cx, &own, "referenced_message", "message")?,
        "[method]message.reply-to" => some(number(&json["message_reference"]["message_id"]).map(Val::U64)),
        "[method]message.flags" => read_flags(&json, MESSAGE_FLAGS, &shifts),
        "[method]message.set-flags" => set(cx, "flags", json!(write_flags(&args[1], MESSAGE_FLAGS, &shifts))),
        "[method]message.embeds" => parts(cx, &(own.0, under(&own.1, "embeds")), "embed")?,
        "[method]embed.video" => part(cx, &own, "video", "media")?,
        "[method]media.url" => word("url"),
        "[method]media.proxy-url" => word("proxy_url"),
        "[method]message.snapshots" => parts(cx, &(own.0, under(&own.1, "message_snapshots")), "message")?,
        "[method]message.attachments" => parts(cx, &(own.0, under(&own.1, "attachments")), "attachment")?,
        "[method]body.uploads" => parts(cx, &(own.0, under(&own.1, "files")), "attachment")?,
        "[method]body.messages" => parts(cx, &own, "message")?,
        "[method]message.sticker-items" => {
            let items = json["sticker_items"].as_array().cloned().unwrap_or_default();
            Val::List(items.iter().map(|item| record(vec![("id", Val::U64(number(&item["id"]).unwrap())), ("name", text(item["name"].as_str().unwrap())), ("format", Val::Enum("png".to_owned()))])).collect())
        }
        "[method]message.set-sticker-items" => {
            let Val::List(items) = &args[1] else { bail!("stickers") };
            let items = items.iter().map(|item| json!({"id": u64_of(field(item, "id")).to_string(), "name": string(field(item, "name"))})).collect();
            set(cx, "sticker_items", Json::Array(items))
        }
        "[method]message.detach" => {
            let root = cx.data().roots.len();
            cx.data_mut().roots.push(json);
            ok(Some(hand(cx, "message", Object::Json { root, path: String::new() })?.0))
        }
        "[method]attachment.filename" => word("filename"),
        "[method]attachment.set-filename" => set(cx, "filename", json!(string(&args[1]))),
        "[method]attachment.content-type" => word("content_type"),
        "[method]attachment.url" => word("url"),
        "[method]attachment.flags" => read_flags(&json, FILE_FLAGS, &[0, 1, 2, 5]),
        "[method]attachment.set-flags" => set(cx, "flags", json!(write_flags(&args[1], FILE_FLAGS, &[0, 1, 2, 5]))),
        _ => {
            let _ = file_shifts;
            bail!("the test host has no {method}")
        }
    })
}

fn ui(cx: &mut Cx, func: &str, args: &[Val]) -> Result<Option<Val>> {
    let label = |action: &Val| string(field(field(action, "row"), "label"));
    Ok(Some(match func {
        "toast" => {
            cx.data_mut().shown.push(string(&args[0]));
            return Ok(None);
        }
        "notify" => {
            let Val::Option(body) = &args[1] else { bail!("body") };
            let line = format!("{} | {}", string(&args[0]), body.as_deref().map(string).unwrap_or_default());
            cx.data_mut().shown.push(line);
            return Ok(None);
        }
        "copy" => {
            cx.data_mut().copied.push(string(&args[0]));
            return Ok(None);
        }
        "open-url" => {
            let url = string(&args[0]);
            if !["https://", "http://", "discord://"].iter().any(|start| url.starts_with(start)) {
                return Ok(Some(Val::Result(Err(Some(Box::new(Val::Enum("invalid".to_owned())))))));
            }
            if !cx.data().web && foreign(&url) {
                bail!("{url} needs web access");
            }
            cx.data_mut().opened.push(url);
            ok(None)
        }
        "insert-composer" => {
            let text = string(&args[0]);
            cx.data_mut().composer.push_str(&text);
            ok(None)
        }
        "current-place" => place(cx.data().channel),
        "start-gesture" => {
            let what = format!("{} {}", string(&args[1]), u64_of(&args[0]));
            cx.data_mut().gestures.push(what);
            ok(None)
        }
        "choose" => {
            let Val::List(options) = &args[2] else { bail!("options") };
            let names = options.iter().map(|option| string(field(option, "label"))).collect::<Vec<_>>().join("|");
            cx.data_mut().asked.push(names);
            some(cx.data().choice.map(Val::U32))
        }
        "decorate" => {
            let place = string(&args[1]);
            let (made, rep) = hook(cx, "decorator", format!("mark {place}"))?;
            cx.data_mut().decorators.insert(rep, (u64_of(&args[0]) as u32, place));
            ok(Some(made))
        }
        "[method]decorator.invalidate" => {
            rep(cx, &args[0])?;
            return Ok(None);
        }
        "add-message-action" | "add-message-button" | "add-menu-action" => {
            let name = label(args.last().unwrap());
            let (made, rep) = hook(cx, "action", format!("row {name}"))?;
            cx.data_mut().rows.insert(rep, (u64_of(&args[0]) as u32, name));
            ok(Some(made))
        }
        "add-shortcut" => ok(Some(hook(cx, "mounted", format!("keys {:?}", args[1]))?.0)),
        "add-completions" => ok(Some(hook(cx, "completions", format!("names {:?}", args[0]))?.0)),
        "set-folder-icon" if !cx.data().web => bail!("a picture needs web access"),
        "set-folder-icon" => ok(Some(hook(cx, "mounted", format!("folder {} {}", u64_of(&args[0]), string(&args[1])))?.0)),
        "mount" => {
            rep(cx, &args[1])?;
            ok(Some(hook(cx, "mounted", format!("slot {}", string(&args[0])))?.0))
        }
        "open-floating-panel" => {
            rep(cx, &args[2])?;
            let name = string(&args[0]);
            cx.data_mut().pages.push(name.clone());
            ok(Some(hook(cx, "mounted", format!("panel {name}"))?.0))
        }
        "[method]node.update" => {
            let at = rep(cx, &args[0])?;
            let Val::Variant(_, Some(inner)) = &args[1] else { bail!("component") };
            if let Val::Record(fields) = inner.as_ref() && let Some((_, words)) = fields.iter().find(|(name, _)| name == "value" || name == "label") {
                let words = string(words);
                cx.data_mut().nodes.entry(at).and_modify(|node| node.1 = words);
            }
            ok(None)
        }
        "[method]node.set-input" | "[method]node.remove" => {
            rep(cx, &args[0])?;
            return Ok(None);
        }
        "add-user-panel" => {
            let shown = format!("{:?}", args[0]);
            cx.data_mut().shown.push(shown);
            ok(Some(hook(cx, "user-panel", "panel".to_owned())?.0))
        }
        "open-page" => {
            rep(cx, &args[1])?;
            cx.data_mut().pages.push(string(&args[0]));
            ok(Some(hand(cx, "mounted", Object::Other)?.0))
        }
        "[static]node.create" => {
            let Val::Variant(kind, inner) = &args[1] else { bail!("component") };
            let words = inner.as_deref().map(|inner| match kind.as_str() {
                "text" => string(field(inner, "value")),
                "button" | "toggle" => string(field(inner, "label")),
                "input" => format!("[{}]", string(field(inner, "initial"))),
                "image" => string(field(inner, "url")),
                _ => String::new(),
            });
            let (made, rep) = hand(cx, "node", Object::Other)?;
            cx.data_mut().nodes.insert(rep, (u64_of(&args[0]) as u32, words.unwrap_or_default()));
            ok(Some(made))
        }
        "[method]node.insert" => {
            rep(cx, &args[0])?;
            rep(cx, &args[1])?;
            if let Val::Option(Some(before)) = &args[2] {
                rep(cx, before)?;
            }
            return Ok(None);
        }
        _ => bail!("the test host has no ui.{func}"),
    }))
}

fn place(channel: u64) -> Val {
    let guild = if channel == DM { None } else { Some(Val::U64(GUILD)) };
    record(vec![("channel", some(Some(Val::U64(channel)))), ("guild", some(guild))])
}

fn typed(value: &str) -> Val {
    variant("text", Some(text(value)))
}

/// A message by `author` in the open channel.
fn message(id: u64, author: u64, content: &str, more: Json) -> Json {
    let name = match author { ME => "Me", ANN => "Ann", _ => "Bob" };
    let mut json = json!({"id": id.to_string(), "channel_id": CHANNEL.to_string(), "guild_id": GUILD.to_string(), "author": person(author, name), "content": content, "mentions": [], "attachments": [], "embeds": [], "flags": 0});
    for (key, value) in more.as_object().cloned().unwrap_or_default() {
        json[&key] = value;
    }
    json
}

struct Run {
    engine: Engine,
    folder: std::path::PathBuf,
    /// The plugins loaded so far, compiled.
    known: BTreeMap<String, Component>,
    /// Each plugin's own storage, while another one runs.
    kept: BTreeMap<String, BTreeMap<String, String>>,
    /// The plugin that runs.
    on: String,
    store: Store<Host>,
    instance: Option<Instance>,
    names: Vec<String>,
    seen: BTreeSet<String>,
    failed: usize,
    passed: usize,
    slowest: BTreeMap<String, Duration>,
}

impl Run {
    fn new(engine: Engine, folder: std::path::PathBuf, host: Host) -> Self {
        let store = Store::new(&engine, host);
        let names = catalog::LIST.iter().map(|plugin| plugin.key.to_owned()).collect();
        Self { engine, folder, known: BTreeMap::new(), kept: BTreeMap::new(), on: String::new(), store, instance: None, names, seen: BTreeSet::new(), failed: 0, passed: 0, slowest: BTreeMap::new() }
    }

    fn component(&mut self, name: &str) -> Result<Component> {
        if !self.known.contains_key(name) {
            self.known.insert(name.to_owned(), Component::from_file(&self.engine, self.folder.join(format!("{name}.wasm")))?);
        }
        Ok(self.known[name].clone())
    }

    /// Unloads what runs, and starts `names`, of which there is one or none, with a clean slate of
    /// what was seen. Its settings and storage are as it left them.
    async fn only(&mut self, names: &[&str]) -> Result<()> {
        let mut host = std::mem::take(self.store.data_mut());
        self.kept.insert(std::mem::take(&mut self.on), std::mem::take(&mut host.storage));
        (host.objects, host.live, host.decorators, host.rows, host.commands) = Default::default();
        (host.nodes, host.fields, host.deferred) = Default::default();
        self.instance = None;
        let engine = self.engine.clone();
        let [name] = names else {
            self.store = Store::new(&engine, host);
            return Ok(());
        };
        self.on = (*name).to_owned();
        host.storage = self.kept.remove(*name).unwrap_or_default();
        let component = self.component(name)?;
        host.web = component.component_type().imports(&engine).any(|(import, _)| import.starts_with("sunbird:plugin/http@"));
        self.store = Store::new(&engine, host);
        self.instance = Some(link(&engine, &component)?.instantiate_async(&mut self.store, &component).await?);
        let init = self.call("lifecycle", "init", &[], true).await?;
        if !matches!(init, Val::Result(Ok(_))) {
            self.check(name, false, &init);
        }
        self.settle(2).await?;
        self.wipe();
        Ok(())
    }

    async fn call(&mut self, interface: &str, name: &str, args: &[Val], returns: bool) -> Result<Val> {
        let path = format!("sunbird:plugin/{interface}@0.1.0");
        let Some(instance) = self.instance else { bail!("nothing runs") };
        let Some(outer) = instance.get_export_index(&mut self.store, None, &path) else { bail!("no {path}") };
        let Some(inner) = instance.get_export_index(&mut self.store, Some(&outer), name) else { bail!("no {path} {name}") };
        let func = instance.get_func(&mut self.store, inner).ok_or_else(|| wasmtime::Error::msg("not a function"))?;
        let mut results = vec![Val::Bool(false); usize::from(returns)];
        let started = Instant::now();
        if let Err(why) = func.call_async(&mut self.store, args, &mut results).await {
            println!("{interface} {name} {args:?} failed in {}, after {:?}", self.on, self.store.data().logs.last());
            return Err(why);
        }
        let most = self.slowest.entry(format!("{interface} {name}")).or_default();
        *most = started.elapsed().max(*most);
        Ok(results.pop().unwrap_or(Val::Bool(false)))
    }

    /// Runs what waits, `rounds` times over, since the clock always asks for its next beat.
    async fn settle(&mut self, rounds: usize) -> Result<()> {
        for _ in 0..rounds {
            for (tag, id) in std::mem::take(&mut self.store.data_mut().deferred) {
                self.call("lifecycle", "deferred", &[Val::U32(tag), Val::U64(id)], false).await?;
            }
        }
        Ok(())
    }

    /// Whether the plugin asked for `what`. Sunbird tells it of nothing else.
    fn asked(&mut self, what: &str) -> bool {
        let asked = self.host().live.values().any(|hook| hook.starts_with(what));
        if !asked {
            let on = self.on.clone();
            self.check(&on, false, format!("never asked for {what}"));
        }
        asked
    }

    fn host(&mut self) -> &mut Host {
        self.store.data_mut()
    }

    fn check(&mut self, what: &str, good: bool, detail: impl std::fmt::Debug) {
        self.seen.insert(what.split(':').next().unwrap_or(what).to_owned());
        if good {
            self.passed += 1;
        } else {
            self.failed += 1;
            println!("FAILED {what}: {detail:.900?}");
        }
    }

    async fn set(&mut self, key: &str, value: Val) -> Result<()> {
        self.host().settings.insert(key.to_owned(), value.clone());
        self.call("settings-handler", "on-change", &[text(key), value], false).await?;
        self.settle(2).await
    }

    fn wipe(&mut self) {
        let host = self.host();
        (host.shown, host.copied, host.opened, host.looks, host.writes) = Default::default();
        (host.fetched, host.files, host.enqueued, host.gestures, host.asked, host.pages, host.shared) = Default::default();
        host.composer.clear();
        host.taken.clear();
        host.asks.clear();
    }

    fn json(&mut self, name: &str, json: Json) -> Result<(Val, usize)> {
        let root = self.host().roots.len();
        self.host().roots.push(json);
        Ok((hand(&mut self.store.as_context_mut(), name, Object::Json { root, path: String::new() })?.0, root))
    }

    async fn emit(&mut self, event: &str, json: Json) -> Result<()> {
        if !self.asked(&format!("event {event}")) {
            return Ok(());
        }
        let root = self.host().roots.len();
        self.host().roots.push(json);
        let payload = hand(&mut self.store.as_context_mut(), "payload", Object::Payload { root, event: event.to_owned() })?.0;
        self.call("gateway-handler", "on-event", &[Val::U32(0), payload], false).await?;
        self.settle(1).await
    }

    /// The event as the plugin leaves it, or none when it drops it.
    async fn rewritten(&mut self, event: &str, json: Json) -> Result<Option<Json>> {
        if !self.asked(&format!("rewrite {event}")) {
            return Ok(Some(json));
        }
        let root = self.host().roots.len();
        self.host().roots.push(json);
        let payload = hand(&mut self.store.as_context_mut(), "payload", Object::Payload { root, event: event.to_owned() })?.0;
        let verdict = self.call("rewrite-handler", "on-event", &[Val::U32(0), payload], true).await?;
        Ok(if verdict == Val::Enum("keep".to_owned()) { Some(self.host().roots[root].clone()) } else { None })
    }

    /// What `words` go out as: the text, or none when the plugin takes them.
    async fn sent(&mut self, words: &str) -> Result<Option<String>> {
        if !self.asked("send") {
            return Ok(None);
        }
        let here = place(self.host().channel);
        let verdict = self.call("messages-handler", "on-send", &[Val::U32(0), text(words), here], true).await?;
        self.settle(1).await?;
        Ok(match verdict {
            Val::Variant(kind, _) if kind == "keep" => Some(words.to_owned()),
            Val::Variant(_, Some(new)) => Some(string(&new)),
            _ => None,
        })
    }

    async fn sends(&mut self, feature: &str, words: &str, want: &str) -> Result<()> {
        let sent = self.sent(words).await?;
        self.check(feature, sent.as_deref() == Some(want), (words, sent));
        Ok(())
    }

    /// What a request's body goes out as, or none when it is dropped.
    async fn request(&mut self, method: &str, path: &str, body: Json) -> Result<Option<Json>> {
        if !self.asked("intercept-requests") {
            return Ok(Some(body));
        }
        let (body, root) = self.json("body", body)?;
        let verdict = self.call("discord-write-handler", "on-request", &[Val::U32(1), request(method, path), body], true).await?;
        self.settle(1).await?;
        Ok(match verdict {
            Val::Variant(kind, _) if kind == "keep" => Some(self.host().roots[root].clone()),
            Val::Variant(_, Some(new)) => Some(serde_json::from_str(&string(&new)).unwrap()),
            _ => None,
        })
    }

    fn index(&self, feature: &str) -> u32 {
        catalog::LIST.iter().find(|plugin| plugin.key == feature).unwrap_or_else(|| panic!("no plugin {feature}")).id as u32
    }

    /// The words `feature` draws for `id`, drawing twice so that work done in between counts.
    async fn drawn(&mut self, feature: &str, id: u64) -> Result<Option<String>> {
        let index = self.index(feature);
        let tag = self.host().decorators.values().find(|(tag, _)| tag % 1000 == index).map(|(tag, _)| *tag);
        let Some(tag) = tag else { bail!("{feature} draws nowhere") };
        self.call("ui-handler", "render", &[Val::U32(tag), Val::U64(id)], true).await?;
        self.settle(2).await?;
        let Val::Option(rendered) = self.call("ui-handler", "render", &[Val::U32(tag), Val::U64(id)], true).await? else { bail!("render") };
        Ok(rendered.map(|rendered| {
            let Val::List(pieces) = field(&rendered, "pieces") else { panic!("pieces") };
            let tint = if let Val::Option(Some(tint)) = field(&rendered, "tint") { format!("tint {tint:?}") } else { String::new() };
            pieces.iter().map(|piece| string(field(piece, "text"))).collect::<String>() + &tint
        }))
    }

    /// Draws `json` as a message, and gives the words `feature` puts by it.
    async fn under(&mut self, feature: &str, json: Json) -> Result<Option<String>> {
        let id = self.show(json);
        self.drawn(feature, id).await
    }

    fn show(&mut self, json: Json) -> u64 {
        let id = number(&json["id"]).unwrap();
        let host = self.host();
        host.roots.push(json);
        host.messages.insert(id, host.roots.len() - 1);
        id
    }

    /// Whether `feature`'s row shows on a message, and presses it if so.
    async fn press(&mut self, feature: &str, child: Option<u32>, json: Json) -> Result<bool> {
        let tag = Val::U32(self.index(feature));
        let (handle, root) = self.json("message", json)?;
        let borrowed = handle;
        let shows = self.call("ui-handler", "action-visible", &[tag.clone(), borrowed], true).await? == Val::Bool(true);
        if shows {
            let again = hand(&mut self.store.as_context_mut(), "message", Object::Json { root, path: String::new() })?.0;
            self.call("ui-handler", "on-message-action", &[tag, some(child.map(Val::U32)), again], false).await?;
            self.settle(1).await?;
        }
        Ok(shows)
    }

    async fn menu(&mut self, feature: &str, target: &str, child: Option<u32>, id: u64) -> Result<bool> {
        let (tag, target) = (Val::U32(self.index(feature)), Val::Enum(target.to_owned()));
        let shows = self.call("menu-handler", "menu-action-visible", &[tag.clone(), target.clone(), Val::U64(id)], true).await? == Val::Bool(true);
        if shows {
            self.call("menu-handler", "on-menu-action", &[tag, some(child.map(Val::U32)), target, Val::U64(id)], false).await?;
            self.settle(1).await?;
        }
        Ok(shows)
    }

    async fn event(&mut self, tag: u32, event: Val) -> Result<()> {
        let here = place(self.host().channel);
        self.call("ui-handler", "on-event", &[Val::U32(tag), event, here], false).await?;
        self.settle(1).await
    }

    /// Presses the newest part of a page whose words are `label`.
    async fn click(&mut self, label: &str) -> Result<()> {
        let tag = self.host().nodes.values().rev().find(|(_, words)| words == label).map(|(tag, _)| *tag);
        let Some(tag) = tag else {
            self.check(label, false, "no such button");
            return Ok(());
        };
        self.event(tag, variant("press", None)).await
    }

    /// Types `words` into the page's box and submits them.
    async fn submit(&mut self, words: &str) -> Result<()> {
        let tag = self.host().nodes.values().rev().find(|(_, words)| words.starts_with('[')).map(|(tag, _)| *tag).expect("a box");
        self.event(tag, variant("submit", Some(text(words)))).await
    }

    /// All words on the open page.
    fn page(&mut self) -> String {
        self.host().nodes.values().map(|(_, words)| words.clone()).collect::<Vec<_>>().join("\n")
    }

    /// Opens the plugin's settings tab as Legalcord's runtime does.
    async fn tab(&mut self) -> Result<String> {
        self.call("settings-handler", "on-press", &[text("legalcord-tab")], false).await?;
        Ok(self.page())
    }

    /// Submits `words` in the box whose text is `[start]`.
    async fn fill(&mut self, at: usize, words: &str) -> Result<()> {
        let tag = self.host().nodes.values().filter(|(_, words)| words.starts_with('[')).nth(at).map(|(tag, _)| *tag).expect("a box");
        self.event(tag, variant("submit", Some(text(words)))).await
    }

    async fn command(&mut self, name: &str, args: &[(&str, Val)]) -> Result<String> {
        let tag = self.host().commands.values().find(|(_, known)| known == name).map(|(tag, _)| *tag);
        let Some(tag) = tag else { bail!("/{name} isn't declared") };
        let arguments = args.iter().map(|(name, value)| record(vec![("name", text(*name)), ("value", value.clone())])).collect();
        let here = place(self.host().channel);
        let outcome = self.call("invocations-handler", "run", &[Val::U32(tag), record(vec![("path", Val::List(vec![])), ("arguments", Val::List(arguments))]), here], true).await?;
        self.settle(1).await?;
        Ok(if let Val::Variant(_, Some(value)) = outcome { string(&value) } else { String::new() })
    }

    async fn voice(&mut self, user: u64, channel: Option<u64>, more: Json) -> Result<()> {
        let mut json = json!({"user_id": user.to_string(), "channel_id": channel.map(|id| id.to_string()), "guild_id": GUILD.to_string(), "self_stream": false, "self_video": false});
        for (key, value) in more.as_object().cloned().unwrap_or_default() {
            json[&key] = value;
        }
        self.emit("VOICE_STATE_UPDATE", json).await
    }

    fn shown(&mut self, part: &str) -> bool {
        self.host().shown.iter().any(|line| line.contains(part))
    }

    fn wrote(&mut self, method: &str, path: &str, part: &str) -> bool {
        self.host().writes.iter().any(|write| write.0 == method && write.1 == path && write.2.contains(part))
    }
}

fn link(engine: &Engine, component: &Component) -> Result<Linker<Host>> {
    let mut linker = Linker::<Host>::new(engine);
    for (name, item) in component.component_type().imports(engine) {
        let ComponentItem::ComponentInstance(types) = item.ty else { continue };
        let short = name.trim_start_matches("sunbird:plugin/").split('@').next().unwrap_or_default().to_owned();
        let mut into = linker.instance(name)?;
        for (func, item) in types.exports(engine) {
            match item.ty {
                ComponentItem::Resource(_) => into.resource(func, ResourceType::host_dynamic(type_id(func)), |mut cx, rep| {
                    let host = cx.data_mut();
                    host.live.remove(&rep);
                    host.decorators.remove(&rep);
                    host.rows.remove(&rep);
                    host.commands.remove(&rep);
                    host.nodes.remove(&rep);
                    Ok(())
                })?,
                ComponentItem::ComponentFunc(ty) => {
                    let (short, label) = (short.clone(), func.to_owned());
                    if ty.async_() {
                        into.func_new_concurrent(func, move |accessor, _, args, results| {
                            let (short, label) = (short.clone(), label.clone());
                            Box::pin(async move {
                                tokio::task::yield_now().await;
                                if let Some(value) = accessor.with(|mut access| answer(&mut access.as_context_mut(), &short, &label, args))? {
                                    results[0] = value;
                                }
                                Ok(())
                            })
                        })?;
                    } else {
                        into.func_new(func, move |mut cx, _, args, results| {
                            if let Some(value) = answer(&mut cx, &short, &label, args)? {
                                results[0] = value;
                            }
                            Ok(())
                        })?;
                    }
                }
                _ => {}
            }
        }
    }
    Ok(linker)
}

/// Whether `text` holds a web link to somewhere other than Discord.
fn foreign(text: &str) -> bool {
    text.split("https://").skip(1).any(|rest| {
        let host = rest.split(['/', '"', ' ', '\\', '?']).next().unwrap_or_default();
        !["discord.com", "discordapp.com", "discord.gg"].iter().any(|own| host == *own || host.ends_with(&format!(".{own}")))
    })
}

fn request(method: &str, path: &str) -> Val {
    record(vec![("method", Val::Enum(method.to_owned())), ("path", text(path)), ("endpoint", some(None)), ("channel", some(None)), ("guild", some(None)),
        ("message", some(None)), ("user", some(None)), ("query", Val::List(vec![]))])
}

include!("features/cases.rs");

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else { bail!("give the folder of plugins") };
    let out = args.next().map(std::path::PathBuf::from);
    let mut config = Config::new();
    config.wasm_component_model_async(true).concurrency_support(true).max_wasm_stack(256 << 10).async_stack_size(2 << 20);
    let engine = Engine::new(&config)?;
    let host = Host { picture: include_bytes!("../../picture.png").to_vec(), channel: CHANNEL, status: "online".to_owned(), ..Host::default() };
    let mut run = Run::new(engine, path.into(), host);
    // ONLY=apps skips to the last two parts, ONLY=last to the last.
    let only = std::env::var("ONLY").unwrap_or_default();
    if only.is_empty() {
        each(&mut run).await?;
        sending(&mut run).await?;
        arriving(&mut run).await?;
        marks(&mut run).await?;
        menus(&mut run).await?;
        voice(&mut run).await?;
        more(&mut run).await?;
        rest(&mut run).await?;
        tabs(&mut run).await?;
        native(&mut run).await?;
        calls(&mut run).await?;
    }
    if only != "last" {
        apps(&mut run).await?;
    }
    last(&mut run).await?;
    let missing: Vec<String> = run.names.iter().filter(|name| !run.seen.contains(*name)).cloned().collect();
    println!("plugins without a check of their own: {missing:?}");
    if let Some(out) = out {
        std::fs::create_dir_all(&out)?;
        let queries: Vec<&String> = run.store.data().queries.iter().collect();
        std::fs::write(out.join("queries.json"), serde_json::to_string_pretty(&queries).unwrap())?;
        for (name, bytes) in &run.store.data().files {
            std::fs::write(out.join(name), bytes)?;
        }
    }
    // Sunbird stops a handler that can't wait after 100 ms, and one that can after 5 s.
    for (handler, most) in &run.slowest {
        println!("{:>6} ms at most: {handler}", most.as_millis());
    }
    println!("{} passed, {} failed", run.passed, run.failed);
    if run.failed > 0 {
        std::process::exit(1);
    }
    Ok(())
}
