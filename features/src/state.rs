//! What the features remember while Discord runs, and small helpers they share.

use std::{any::Any, cell::RefCell, collections::{BTreeMap, BTreeSet, HashMap, HashSet}};

use command_core::{reading, rng::Rng, secure::Key};

use crate::{
    catalog::{F, Kind, LIST},
    net,
    pages::Page,
    sunbird::plugin::{
        appearance::Look,
        entities::Message,
        gateway::Payload,
        host,
        json::Value,
        log::{self, Level},
        settings::{self, Value as Setting},
        storage,
        stores::{Cell, sql},
        types::Place,
        ui::{self, Decorator},
    },
};

include!(concat!(env!("OUT_DIR"), "/only.rs"));

/// What becomes of something a plugin may stop or change.
pub enum Verdict {
    Keep,
    Drop,
    Replace(String),
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Voice {
    pub channel: u64,
    pub guild: Option<u64>,
    pub stream: bool,
    pub video: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Tie {
    /// 1 a friend, 3 asks you, 4 asked by you.
    pub kind: u64,
    /// Unix seconds.
    pub since: i64,
}

/// What a message event says, copied out of it.
#[derive(Clone, Default)]
pub struct Seen {
    pub id: u64,
    pub channel: u64,
    pub guild: Option<u64>,
    pub author: u64,
    pub name: String,
    pub text: String,
    pub bot: bool,
    pub files: bool,
}

#[derive(Clone)]
pub struct Role {
    pub name: String,
    pub color: u32,
    pub place: i64,
}

#[derive(Default)]
pub struct Guild {
    pub owner: u64,
    pub roles: HashMap<u64, Role>,
}

/// Work a handler that can't wait leaves for later.
pub enum Job {
    Tick(u64),
    React { channel: u64, back: usize, emoji: String },
    Sed { place: Place, find: String, with: String, flags: String },
    Merge { channel: u64, id: u64, text: String },
    Parts { channel: u64, parts: Vec<String> },
    Prepare,
    Open(u64),
    Linked(u64),
    Invites(u64),
    Guild(u64),
    Member { guild: u64, user: u64 },
    Dump(u64),
    Untype(u64),
    Scan,
    Ready,
}

#[derive(Default)]
pub struct State {
    pub settings: HashMap<String, Setting>,
    pub hooks: Vec<Box<dyn Any>>,
    pub looks: Vec<Look>,
    /// What the runtime does for as long as this is kept.
    pub held: Option<Box<dyn Any>>,
    pub library_look: Option<Look>,
    pub marks: HashMap<u32, Decorator>,
    pub jobs: HashMap<u64, Job>,
    pub next: u64,
    pub started: bool,
    pub ticking: u64,
    pub page: Option<Page>,
    /// The settings tab's page, and what it was left on.
    pub tab: Option<Page>,
    pub view: HashMap<&'static str, String>,
    pub found: Vec<String>,
    pub found_links: Vec<(String, String)>,
    pub scanning: bool,
    pub tabs: Vec<Box<dyn Any>>,
    pub tab_ids: Vec<u64>,

    /// Newest messages of each channel, newest last.
    pub recent: HashMap<u64, Vec<Seen>>,
    pub names: HashMap<u64, String>,
    pub channels: HashMap<u64, (String, u64)>,
    pub guild_names: HashMap<u64, String>,
    pub guilds: HashMap<u64, Guild>,
    pub asked: HashSet<(F, u64)>,
    pub zones: HashMap<u64, String>,
    /// Each channel's type, and whether it is NSFW.
    pub kinds: HashMap<u64, (i64, bool)>,
    pub folder_icons: Vec<ui::Mounted>,
    pub status_links: HashMap<u64, String>,
    pub vault: Option<Key>,
    pub member_roles: HashMap<(u64, u64), Vec<u64>>,
    pub flags: HashMap<u64, u64>,
    pub pronouns: HashMap<u64, String>,
    pub ties: HashMap<u64, Tie>,
    pub voices: HashMap<u64, Voice>,
    /// Whether the first list of who is in voice has come.
    pub voices_known: bool,
    pub typing: HashMap<u64, u64>,
    pub unread: HashMap<u64, u32>,
    pub peeks: HashMap<u64, String>,
    pub dms: HashMap<u64, u64>,
    pub days: HashMap<u64, (Vec<u32>, Vec<u32>)>,
    pub heard: HashSet<u64>,

    /// Lines under messages, by feature and message.
    pub notes: HashMap<(F, u64), Option<String>>,
    pub scams: HashSet<String>,
    pub scams_at: u64,
    pub reactions: Vec<(u64, String, String, u64)>,
    pub mine: Vec<Seen>,
    pub ticked: BTreeSet<u64>,
    pub log: Vec<String>,
    pub watchers: HashSet<u64>,
    pub waiting: Option<(u64, usize)>,
    /// When each person of a server was looked at, and what was found.
    pub checked: HashMap<(u64, u64), (u64, bool)>,
    pub sticker: Option<u64>,
    /// The picture shown as your stream's preview.
    pub preview: Option<String>,
    pub away: Option<u64>,
    pub holds: Vec<(F, String)>,
    pub before: Option<String>,
    pub due: HashMap<F, u64>,
    pub turn: HashMap<F, usize>,
    pub parted: HashSet<u64>,
    pub visited: Vec<u64>,
    pub quick: (u64, Vec<(u64, bool)>, usize),
    pub key: Option<Key>,
    /// Servers whose channels were changed since the plugin was on, and whether to hand all of them over again.
    pub shaped: HashSet<u64>,
    pub all_anew: bool,
    pub hidden: BTreeMap<u64, String>,
    pub drafts: BTreeMap<u64, (u64, String)>,
    pub floating: crate::fresh::Floating,
    /// When the client last asked for messages.
    pub fetching: Option<u64>,
    /// What people are doing, as icons.
    pub doing: HashMap<u64, String>,
    /// Keys of messages read, newest first.
    pub keys: Vec<Key>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub fn with<T>(run: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(run)
}

pub fn warn(text: &str) {
    log::write(Level::Warn, text);
}

pub fn quoted(text: &str) -> String {
    net::quoted(text)
}

pub fn rng() -> Rng {
    let count = with(|state| {
        state.next += 1;
        state.next
    });
    Rng::new(host::now() ^ count.rotate_left(32))
}

pub fn me() -> u64 {
    host::current_user().unwrap_or(0)
}

pub fn seconds() -> i64 {
    i64::try_from(host::now() / 1000).unwrap_or(0)
}

pub fn offset() -> i64 {
    host::local_offset(host::now()).map_or(0, i64::from)
}

pub fn today() -> u32 {
    u32::try_from((seconds() + offset()).div_euclid(86400)).unwrap_or(0)
}

// Settings.

pub fn load_settings() {
    let all = LIST[ONLY as usize].options.iter().map(|option| full(ONLY, option.key)).map(|key| (key.clone(), settings::get(&key))).collect();
    with(|state| state.settings = all);
}

pub fn full(feature: F, option: &str) -> String {
    format!("{}_{option}", feature.key())
}

/// Whether this build is the plugin `feature`. Known when it is compiled, so the rest is left out.
#[inline(always)]
pub const fn on(feature: F) -> bool {
    feature as u32 == ONLY as u32
}

pub fn text(feature: F, option: &str) -> String {
    let found = with(|state| match state.settings.get(&full(feature, option)) {
        Some(Setting::Text(text)) => Some(text.clone()),
        _ => None,
    });
    found.unwrap_or_else(|| match kind(feature, option) {
        Some(Kind::Text(text) | Kind::Lines(text) | Kind::Color(text)) => (*text).to_owned(),
        Some(Kind::Pick(options)) => options[0].0.to_owned(),
        _ => String::new(),
    })
}

pub fn number(feature: F, option: &str) -> f64 {
    let found = with(|state| match state.settings.get(&full(feature, option)) {
        Some(Setting::Number(number)) => Some(*number),
        _ => None,
    });
    found.unwrap_or_else(|| match kind(feature, option) {
        Some(Kind::Number(number)) => *number,
        _ => 0.0,
    })
}

pub fn flag(feature: F, option: &str) -> bool {
    let found = with(|state| match state.settings.get(&full(feature, option)) {
        Some(Setting::Switch(on)) => Some(*on),
        _ => None,
    });
    found.unwrap_or(matches!(kind(feature, option), Some(Kind::Switch(true))))
}

pub fn has_option(option: &str) -> bool {
    kind(ONLY, option).is_some()
}

fn kind(feature: F, option: &str) -> Option<&'static Kind> {
    LIST[feature as usize].options.iter().find(|known| known.key == option).map(|option| &option.kind)
}

pub fn ids(feature: F, option: &str) -> Vec<u64> {
    reading::ids(&text(feature, option))
}

/// Words of a list setting, in lower case.
pub fn words(feature: F, option: &str) -> Vec<String> {
    text(feature, option).split([',', '\n']).map(|word| word.trim().to_lowercase()).filter(|word| !word.is_empty()).collect()
}

/// Adds `id` to a list setting, or takes it out. Whether it is in it now.
pub fn toggle(feature: F, option: &str, id: u64) -> bool {
    let mut list = ids(feature, option);
    let added = !list.contains(&id);
    if added { list.push(id) } else { list.retain(|known| *known != id) }
    let joined = list.iter().map(u64::to_string).collect::<Vec<_>>().join(", ");
    settings::set(&full(feature, option), &Setting::Text(joined.clone()));
    with(|state| state.settings.insert(full(feature, option), Setting::Text(joined)));
    added
}

/// Sets a text option from outside the settings page.
pub fn choose_text(feature: F, option: &str, value: &str) {
    settings::set(&full(feature, option), &Setting::Text(value.to_owned()));
    with(|state| state.settings.insert(full(feature, option), Setting::Text(value.to_owned())));
}

// Storage.

pub fn kept(key: &str) -> Option<Value> {
    Value::parse(&storage::get(key)?)
}

pub fn keep(key: &str, json: &str) {
    if storage::set(key, json).is_err() {
        warn(&format!("couldn't save {key}"));
    }
}

// Jobs.

pub fn later(job: Job) {
    let id = with(|state| {
        state.next += 1;
        state.jobs.insert(state.next, job);
        state.next
    });
    host::defer(0, id);
}

// Reading Discord's objects.

pub fn id(value: &Value, key: &str) -> Option<u64> {
    value.get(key)?.unsigned()
}

pub fn word(value: &Value, key: &str) -> Option<String> {
    value.get(key)?.text().filter(|text| !text.is_empty())
}

pub fn list(value: &Value, key: &str) -> Vec<Value> {
    value.get(key).map(|list| list.items()).unwrap_or_default()
}

/// The name a user object shows.
pub fn shown(user: &Value) -> Option<String> {
    word(user, "global_name").or_else(|| word(user, "username"))
}

pub fn seen(payload: &Payload) -> Option<Seen> {
    let mut seen = read(&payload.message()?)?;
    seen.guild = seen.guild.or(payload.guild());
    Some(seen)
}

pub fn read(message: &Message) -> Option<Seen> {
    let author = message.author();
    let json = message.json();
    let name = json.get("author").and_then(|author| shown(&author)).or_else(|| author.as_ref()?.username()).unwrap_or_default();
    Some(Seen {
        id: message.id()?,
        channel: message.channel()?,
        guild: message.guild(),
        author: author.as_ref().and_then(|author| author.id()).unwrap_or(0),
        name,
        text: message.content().unwrap_or_default(),
        bot: author.is_some_and(|author| author.bot()),
        files: !message.attachments().is_empty(),
    })
}

// Names.

async fn cell(query: String) -> Option<String> {
    match sql(query, vec![]).await {
        Ok(rows) => match rows.rows.first()?.first()? {
            Cell::Text(text) if !text.is_empty() => Some(text.clone()),
            Cell::Integer(number) => Some(number.to_string()),
            _ => None,
        },
        Err(why) => {
            warn(&why);
            None
        }
    }
}

pub async fn user_name(id: u64) -> String {
    if let Some(name) = with(|state| state.names.get(&id).cloned()) {
        return name;
    }
    let found = cell(format!(
        "SELECT coalesce(json_extract(CAST(v AS TEXT), '$.global_name'), json_extract(CAST(v AS TEXT), '$.username')) FROM users WHERE k IN ('{id:020}', '{id}')"
    ));
    let Some(name) = found.await else { return format!("User {id}") };
    with(|state| state.names.insert(id, name.clone()));
    name
}

/// A channel's name and type.
pub async fn channel(id: u64) -> (String, u64) {
    if let Some(found) = with(|state| state.channels.get(&id).cloned()) {
        return found;
    }
    let query = format!("SELECT CAST(v AS TEXT) FROM channels WHERE k LIKE '%{id:020}'");
    let Some(json) = cell(query).await.and_then(|json| Value::parse(&json)) else { return ("a channel".to_owned(), 0) };
    let found = (word(&json, "name").unwrap_or_else(|| "a call".to_owned()), json.get("type").and_then(|kind| kind.unsigned()).unwrap_or(0));
    with(|state| state.channels.insert(id, found.clone()));
    found
}

/// The server `id` is in.
pub async fn channel_guild(channel: u64) -> Option<u64> {
    let query = format!("SELECT CAST(v AS TEXT) FROM channels WHERE k LIKE '%{channel:020}'");
    cell(query).await.and_then(|json| Value::parse(&json)).and_then(|json| id(&json, "guild_id"))
}

/// The other person in a direct message.
pub async fn partner(channel: u64) -> Option<u64> {
    if let Some(user) = with(|state| state.dms.get(&channel).copied()) {
        return Some(user);
    }
    let query = format!("SELECT CAST(v AS TEXT) FROM channels WHERE k LIKE '%{channel:020}'");
    let json = Value::parse(&cell(query).await?)?;
    let others = list(&json, "recipient_ids");
    let [user] = &others[..] else { return None };
    let user = user.unsigned()?;
    with(|state| state.dms.insert(channel, user));
    Some(user)
}

pub async fn guild_name(id: u64) -> String {
    if let Some(name) = with(|state| state.guild_names.get(&id).cloned()) {
        return name;
    }
    let found = cell(format!(
        "SELECT coalesce(json_extract(CAST(v AS TEXT), '$.properties.name'), json_extract(CAST(v AS TEXT), '$.name')) FROM guilds WHERE k IN ('{id:020}', '{id}')"
    ));
    let Some(name) = found.await else { return "a server".to_owned() };
    with(|state| state.guild_names.insert(id, name.clone()));
    name
}

/// Names of every server, so one that is gone can still be named.
pub async fn learn_guilds() {
    let query = "SELECT k, coalesce(json_extract(CAST(v AS TEXT), '$.properties.name'), json_extract(CAST(v AS TEXT), '$.name')) FROM guilds";
    let Ok(rows) = sql(query.to_owned(), vec![]).await else { return };
    with(|state| {
        for row in rows.rows {
            if let [Cell::Text(id), Cell::Text(name)] = &row[..]
                && let Ok(id) = id.parse()
            {
                state.guild_names.insert(id, name.clone());
            }
        }
    });
}

// Showing things.

pub fn link(guild: Option<u64>, channel: u64, message: Option<u64>) -> String {
    let guild = guild.filter(|guild| *guild != 0).map_or_else(|| "@me".to_owned(), |guild| guild.to_string());
    let message = message.map(|message| format!("/{message}")).unwrap_or_default();
    format!("discord://-/channels/{guild}/{channel}{message}")
}

pub fn go(guild: Option<u64>, channel: u64, message: Option<u64>) {
    if ui::open_url(&link(guild, channel, message)).is_err() {
        ui::toast("Discord couldn't open that");
    }
}

pub fn redraw(feature: F, id: Option<u64>) {
    with(|state| {
        for (tag, mark) in &state.marks {
            if tag % 1000 == feature as u32 {
                mark.invalidate(id);
            }
        }
    });
}

/// Puts `text` under message `id`.
pub fn note(feature: F, id: u64, text: Option<String>) {
    with(|state| {
        if state.notes.len() > 2000 {
            state.notes.clear();
        }
        state.notes.insert((feature, id), text);
    });
    redraw(feature, Some(id));
}

/// `text` cut to `limit` characters, on one line.
pub fn short(text: &str, limit: usize) -> String {
    command_core::text::clip(&text.split_whitespace().collect::<Vec<_>>().join(" "), limit)
}
