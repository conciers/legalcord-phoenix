//! Slash commands for Discord Phoenix, run by Sunbird.

mod faces;
mod net;
mod table;

use std::{cell::{Cell, RefCell}, collections::{BTreeMap, HashSet}};

use command_core::{picture, rng::Rng, template, text};
use exports::sunbird::plugin::{
    discord_write_handler::RequestVerdict, gateway_send_handler, messages_handler, rewrite_handler,
};
use faces::FACES;
use sunbird::plugin::{
    commands::{
        Command, CommandOption, CommandShape, DeclareError, File, Invocation, OptionArgument, OptionKind,
        OptionValue, Outcome, declare_command,
    },
    discord::{FavoritesError, Interceptor, Method, Request, Route, favorite_gifs},
    discord_write::{WriteMethod, intercept_requests},
    entities::Body,
    files::save_as,
    gateway::{Filter, Payload, Subscription, subscribe},
    gateway_send::{self, SendHook},
    host,
    http::{self, Method as WebMethod},
    json::Value,
    log::{self, Level},
    messages::{LocalMessage, SendHook as MessageHook, hook_send, show_local},
    rewrite,
    storage,
    types::{Place, Platform},
    ui::toast,
};
use sunbird_sdk::Api;
use table::{Pace, SPECS, Spec};

/// Saved commands and faces take tags past the table's.
const FACE_TAGS: u32 = 500;
const SAVED_TAGS: u32 = 1000;
const JOB: u32 = 1;
const TYPING: u32 = 1;
const UPLOADS: u32 = 2;
const HOOK: u32 = 0;
const AUTHOR: &str = "MoreCommands";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PRESENCE_OP: u32 = 3;
const EVERY: Filter = Filter { channel: None, guild: None, author: None };

#[derive(Clone, Copy, PartialEq, sunbird_sdk::Choice)]
enum Engine {
    #[choice(value = "https://www.google.com/search?q=", label = "Google")]
    Google,
    #[choice(value = "https://duckduckgo.com/?q=", label = "DuckDuckGo")]
    DuckDuckGo,
    #[choice(value = "https://www.bing.com/search?q=", label = "Bing")]
    Bing,
    #[choice(value = "https://search.brave.com/search?q=", label = "Brave")]
    Brave,
    #[choice(value = "https://www.ecosia.org/search?q=", label = "Ecosia")]
    Ecosia,
    #[choice(value = "https://yandex.com/search/?text=", label = "Yandex")]
    Yandex,
    #[choice(value = "https://letmegooglethat.com/?q=", label = "Let Me Google That")]
    LetMe,
}

#[derive(sunbird_sdk::Settings)]
struct Options {
    #[setting(key = "signature_text", title = "Signature", description = "What /signature adds under your messages", default = "")]
    signature_text: String,
    #[setting(key = "engine", title = "Search engine", description = "What /googlethat links to", default = Engine::Google)]
    engine: Engine,
    #[setting(key = "engine_url", title = "Custom search address", description = "Used instead when set. The search goes at the end", default = "")]
    engine_url: String,
    #[setting(key = "embed", title = "Show search previews", description = "Let /googlethat links show a preview", default = true)]
    embed: bool,
    #[setting(key = "freaky_end", title = "Freaky ending", description = "Let /freaky end with an emoji", default = true)]
    freaky_end: bool,
}

/// Spotify ids of what is playing.
#[derive(Clone, Default)]
struct Song {
    track: String,
    album: Option<String>,
    artist: Option<String>,
}

/// Typing is hidden where `everywhere` and a place's own switch disagree.
#[derive(Clone, Default)]
struct Silence {
    everywhere: bool,
    others: bool,
    channels: Vec<u64>,
    guilds: Vec<u64>,
}

struct Job {
    name: &'static str,
    args: Args,
    place: Place,
}

struct Saved {
    tag: u32,
    text: String,
    _command: Command,
}

#[derive(Default)]
struct State {
    started: u64,
    commands: Vec<Command>,
    saved: BTreeMap<String, Saved>,
    next_tag: u32,
    jobs: Vec<(u64, Job)>,
    next_job: u64,
    shown: Vec<LocalMessage>,
    song: Option<Song>,
    silence: Silence,
    /// Channels of `silence.guilds`, since a typing request names no server.
    guild_channels: HashSet<u64>,
    signature: bool,
    spoiler: bool,
    typing: Option<Interceptor>,
    uploads: Option<Interceptor>,
    others: Option<Subscription>,
    sending: Option<MessageHook>,
    presence: Option<SendHook>,
    sessions: Option<Subscription>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
    static SEED: Cell<u64> = const { Cell::new(0) };
}

fn rng() -> Rng {
    SEED.set(SEED.get().wrapping_add(1));
    Rng::new(host::now().rotate_left(20) ^ SEED.get())
}

fn warn(what: &str) {
    log::write(Level::Warn, what);
}

/// Shows `text` to the user alone.
fn tell(place: Place, text: &str) {
    match show_local(place, &text::clip(text, text::MESSAGE_LIMIT), AUTHOR) {
        Some(message) => STATE.with_borrow_mut(|state| {
            state.shown.push(message);
            // Dropping one takes it out of the chat, so only old ones go.
            if state.shown.len() > 200 {
                state.shown.remove(0);
            }
        }),
        None => toast(text),
    }
}

/// The options a command was run with.
struct Args(Vec<OptionArgument>);

impl Args {
    fn value(&self, name: &str) -> Option<&OptionValue> {
        self.0.iter().find(|argument| argument.name == name).map(|argument| &argument.value)
    }

    fn text(&self, name: &str) -> Option<&str> {
        match self.value(name)? {
            OptionValue::Text(text) => Some(text),
            _ => None,
        }
    }

    fn int(&self, name: &str) -> Option<i64> {
        match self.value(name)? {
            OptionValue::Integer(number) => Some(*number),
            _ => None,
        }
    }

    fn side(&self, name: &str) -> Option<u32> {
        u32::try_from(self.int(name)?).ok()
    }

    fn flag(&self, name: &str) -> Option<bool> {
        match self.value(name)? {
            OptionValue::Boolean(flag) => Some(*flag),
            _ => None,
        }
    }

    fn id(&self, name: &str) -> Option<u64> {
        match self.value(name)? {
            OptionValue::User(id) | OptionValue::Role(id) => Some(*id),
            _ => None,
        }
    }

    fn file(&self, name: &str) -> Option<&File> {
        match self.value(name)? {
            OptionValue::Attachment(file) => Some(file),
            _ => None,
        }
    }
}

/// What a command leads to.
enum Done {
    Send(String),
    Tell(String),
    Post { name: String, bytes: Vec<u8> },
    Nothing,
}

type Answer = Result<Done, String>;

fn send(text: impl Into<String>) -> Answer {
    Ok(Done::Send(text.into()))
}

fn say(text: impl Into<String>) -> Answer {
    Ok(Done::Tell(text.into()))
}

fn duration(ms: u64) -> String {
    let minutes = ms / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

const fn system(platform: Platform) -> &'static str {
    match platform {
        Platform::Android => "Android",
        Platform::Ios => "iOS",
        Platform::Windows => "Windows",
        Platform::Linux => "Linux",
        Platform::Macos => "macOS",
    }
}

fn quick(name: &str, path: &[String], args: &Args) -> Answer {
    let message = args.text("message").unwrap_or_default();
    match name {
        "choose" => {
            let choices = text::choices(args.text("choices").unwrap_or_default());
            let choice = rng().pick(&choices).copied().ok_or("Give some choices, separated by commas")?;
            send(format!("I pick **{choice}**"))
        }
        "rolldice" => {
            let sides = args.int("sides").unwrap_or(6);
            send(format!("🎲 {} (out of {sides})", rng().between(1, sides)))
        }
        "flipcoin" => send(if rng().between(0, 1) == 0 { "🪙 Heads" } else { "🪙 Tails" }),
        "ask" => {
            const REPLIES: &[&str] = &[
                "Yes.", "No.", "Without a doubt.", "Not a chance.", "Probably.", "I wouldn't count on it.",
                "Too early to tell.", "Only if you believe in it.",
            ];
            send(format!("> {}\n🔮 {}", message.replace('\n', " "), rng().pick(REPLIES).unwrap_or(&"Yes.")))
        }
        "randomnumber" => {
            let (low, high) = (args.int("min").unwrap_or(0), args.int("max").unwrap_or(100));
            send(format!("{} (from {} to {})", rng().between(low, high), low.min(high), low.max(high)))
        }
        "mock" => send(text::mock(message)),
        "freaky" => {
            let mut out = text::script(message);
            if Options::load().freaky_end {
                out.push_str(rng().pick(&[" 👅", " ❤️", " 😈"]).unwrap_or(&""));
            }
            send(out)
        }
        "uwuify" => send(text::uwuify(message, &mut rng())),
        "morse" => send(text::morse(message).ok_or("Nothing in that has Morse code")?),
        "slap" => {
            let victim = args.text("victim").unwrap_or_default();
            let me = host::current_user().map_or_else(|| "Someone".to_owned(), |id| format!("<@{id}>"));
            send(format!("{me} slaps {victim} with a very wet fish 🐟"))
        }
        "transform" => text::transform(
            args.text("text").unwrap_or_default(),
            args.text("case").unwrap_or("same"),
            args.text("normalize"),
            args.flag("reverse").unwrap_or(false),
            args.int("repeat").unwrap_or(1),
        )
        .map(Done::Send),
        "googlethat" => {
            let options = Options::load();
            let custom = options.engine_url.trim();
            let engine = if custom.starts_with("https://") { custom } else { options.engine.as_str() };
            let link = format!("{engine}{}", text::encode(args.text("input").unwrap_or_default()));
            send(if options.embed { link } else { format!("<{link}>") })
        }
        "wordcount" => {
            let (words, letters) = (message.split_whitespace().count(), message.chars().count());
            say(format!("Words: {words}. Characters: {letters}."))
        }
        "ping" => say("Pong! 🏓"),
        "echo" => say(message),
        "systeminfo" | "pack-debug" => {
            let up = duration(host::now().saturating_sub(STATE.with_borrow(|state| state.started)));
            let mut lines = vec![
                format!("**Client:** Discord Phoenix on {}", system(host::running_on())),
                format!("**Sunbird:** {}", host::sunbird_version()),
                format!("**Open for:** {up}"),
            ];
            if name == "pack-debug" {
                let (ready, saved) = STATE.with_borrow(|state| (state.commands.len(), state.saved.len()));
                lines.push(format!("**MoreCommands:** {VERSION}, {ready} of {} commands ready, {saved} saved", SPECS.len() + FACES.len()));
            } else if let Some(offset) = host::local_offset(host::now()) {
                let (sign, minutes) = (if offset < 0 { '-' } else { '+' }, offset.unsigned_abs() / 60);
                lines.push(format!("**Time zone:** UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60));
            }
            send(lines.join("\n"))
        }
        "getuptime" => {
            let up = host::now().saturating_sub(STATE.with_borrow(|state| state.started));
            send(format!("Discord has been open for {}", duration(up)))
        }
        "gettime" => send(format!("<t:{}:F>", host::now() / 1000)),
        "pack-commands" => {
            let list = |names: Vec<&str>| names.iter().map(|name| format!("`/{name}`")).collect::<Vec<_>>().join(" ");
            say(format!(
                "{}\n**Faces:** {}",
                list(SPECS.iter().map(|spec| spec.name).collect()),
                list(FACES.iter().map(|(name, _)| *name).collect())
            ))
        }
        "signature" => {
            let on = STATE.with_borrow_mut(|state| {
                state.signature = args.flag("value").unwrap_or(!state.signature);
                state.signature
            });
            keep("signature", on);
            hook_messages();
            say(match (on, Options::load().signature_text.trim().is_empty()) {
                (true, true) => "Signature on. Write it in MoreCommands' settings first",
                (true, false) => "Signature on",
                (false, _) => "Signature off",
            })
        }
        "spoiler" => {
            let on = STATE.with_borrow_mut(|state| {
                state.spoiler = args.flag("value").unwrap_or(!state.spoiler);
                state.spoiler
            });
            keep("spoiler", on);
            hook_uploads();
            say(if on { "Files you send are now spoilers" } else { "Files you send are no longer spoilers" })
        }
        "tags" => tags(path.first().map_or("", String::as_str), args),
        _ => Ok(Done::Nothing),
    }
}

// Saved commands

fn command_name(typed: &str) -> Result<String, String> {
    let name = typed.trim().trim_start_matches('/').to_lowercase();
    let fits = (1..=32).contains(&name.len())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'));
    if !fits {
        return Err("Names take up to 32 letters, digits, - and _".to_owned());
    }
    if SPECS.iter().any(|spec| spec.name == name) || FACES.iter().any(|(face, _)| *face == name) {
        return Err(format!("/{name} is already in this pack"));
    }
    Ok(name)
}

fn add_saved(name: String, message: &str) -> Result<(), String> {
    let mut options: Vec<CommandOption> = template::blanks(message)
        .into_iter()
        .filter(|blank| blank.name != "ephemeral")
        .map(|blank| CommandOption {
            description: blank.default.as_ref().map_or_else(|| blank.name.clone(), |value| text::clip(&format!("{value} by default"), 100)),
            required: blank.default.is_none(),
            name: blank.name,
            ..Default::default()
        })
        .collect();
    if options.len() > 24 {
        return Err("A command fits at most 24 values".to_owned());
    }
    options.push(CommandOption {
        name: "ephemeral".to_owned(),
        description: "Show it only to you".to_owned(),
        kind: OptionKind::Boolean,
        ..Default::default()
    });
    // The old one goes first, since names can't be shared.
    let (old, tag) = STATE.with_borrow_mut(|state| {
        state.next_tag += 1;
        (state.saved.remove(&name).map(|saved| saved.text), SAVED_TAGS + state.next_tag)
    });
    match declare_command(tag, &name, "Sends your saved text", None, &CommandShape::Options(options)) {
        Ok(command) => {
            let saved = Saved { tag, text: message.to_owned(), _command: command };
            STATE.with_borrow_mut(|state| state.saved.insert(name, saved));
            Ok(())
        }
        Err(err) => {
            if let Some(old) = old
                && old != message
            {
                add_saved(name.clone(), &old)?;
            }
            Err(refused(&name, err))
        }
    }
}

fn refused(name: &str, err: DeclareError) -> String {
    match err {
        DeclareError::NotOnThisPlatform => "Commands don't work here".to_owned(),
        DeclareError::Taken => format!("/{name} is taken by Discord or another plugin"),
        DeclareError::InvalidParameter(why) => format!("/{name}: {why}"),
    }
}

fn store_saved() -> Result<(), String> {
    let pairs = STATE.with_borrow(|state| {
        state.saved.iter().map(|(name, saved)| format!("{}:{}", net::quoted(name), net::quoted(&saved.text))).collect::<Vec<_>>()
    });
    storage::set("tags", &format!("{{{}}}", pairs.join(","))).map_err(|_| "Couldn't save your commands".to_owned())
}

fn tags(action: &str, args: &Args) -> Answer {
    match action {
        "create" => {
            let name = command_name(args.text("name").unwrap_or_default())?;
            let message = args.text("message").unwrap_or_default();
            if message.trim().is_empty() {
                return Err("Give it something to send".to_owned());
            }
            add_saved(name.clone(), message)?;
            store_saved()?;
            say(format!("/{name} is ready"))
        }
        "delete" => {
            let name = command_name(args.text("name").unwrap_or_default())?;
            STATE.with_borrow_mut(|state| state.saved.remove(&name)).ok_or_else(|| format!("You have no /{name}"))?;
            store_saved()?;
            say(format!("/{name} is gone"))
        }
        _ => {
            let lines = STATE.with_borrow(|state| {
                state.saved.iter().map(|(name, saved)| format!("`/{name}` {}", text::clip(&saved.text, 70))).collect::<Vec<_>>()
            });
            say(if lines.is_empty() { "No commands yet. Make one with /tags create".to_owned() } else { lines.join("\n") })
        }
    }
}

// Background commands

async fn favorites() -> Result<Vec<String>, String> {
    let gifs = favorite_gifs().await.map_err(|err| match err {
        FavoritesError::NoSessionYet => "Discord isn't signed in yet",
        FavoritesError::Network => "Couldn't reach Discord",
        FavoritesError::Unreadable => "Your favorite GIFs can't be read",
    })?;
    if gifs.is_empty() {
        return Err("You have no favorite GIFs".to_owned());
    }
    Ok(gifs.into_iter().map(|gif| gif.url).collect())
}

async fn save(name: &str, bytes: &[u8]) -> Answer {
    let Some(file) = save_as(name.to_owned()).await? else { return Ok(Done::Nothing) };
    for chunk in bytes.chunks(64 << 10) {
        file.write(chunk.to_vec()).await?;
    }
    say(format!("Saved {}", file.name()))
}

async fn slow(name: &str, args: &Args, place: Place) -> Answer {
    match name {
        "countdown" => {
            for left in (0..=args.int("number").unwrap_or(5).clamp(1, 10)).rev() {
                let text = if left == 0 { "Go! 🎉".to_owned() } else { format!("{left}…") };
                let shown = show_local(place, &text, AUTHOR);
                if left == 0 {
                    STATE.with_borrow_mut(|state| state.shown.extend(shown));
                    break;
                }
                host::sleep(1000).await;
            }
            Ok(Done::Nothing)
        }
        "randomanimal" => {
            let url = if args.text("animal") == Some("dog") {
                net::web_json("https://dog.ceo/api/breeds/image/random").await?.get("message").and_then(|url| url.text())
            } else {
                let answer = net::web_json("https://api.thecatapi.com/v1/images/search").await?;
                answer.items().first().and_then(|picture| picture.get("url")?.text())
            };
            send(url.ok_or("No picture came back, try again")?)
        }
        "nekos" => neko("neko").await,
        "anime-boys" if args.flag("cat") == Some(true) => neko("search?query=cat%20boy&type=1&category=husbando&amount=20").await,
        "anime-boys" => neko("husbando").await,
        "gifroulette" => send(rng().pick(&favorites().await?).cloned().unwrap_or_default()),
        "savegifs" => save("favorite-gifs.txt", favorites().await?.join("\n").as_bytes()).await,
        "saveworkinggifs" => {
            let all = favorites().await?;
            tell(place, &format!("Checking {} GIFs. This can take a while", all.len()));
            let mut working = Vec::new();
            for url in &all {
                if net::web(WebMethod::Head, url).await.is_ok_and(|(status, _)| status < 400) {
                    working.push(url.as_str());
                }
            }
            if working.is_empty() {
                return Err("None of your favorite GIFs answered".to_owned());
            }
            tell(place, &format!("{} of {} still work", working.len(), all.len()));
            save("working-gifs.txt", working.join("\n").as_bytes()).await
        }
        "petpet" => {
            let bytes = if let Some(file) = args.file("image") {
                file.bytes.clone()
            } else if let Some(url) = args.text("url") {
                net::download(url).await?
            } else if let Some(user) = args.id("user") {
                let guild = place.guild.filter(|_| args.flag("no-server-pfp") != Some(true));
                net::avatar(user, guild, 256).await?
            } else {
                return Err("Give an image, a link or a person".to_owned());
            };
            let bytes = picture::petpet(&bytes, args.side("resolution").unwrap_or(128), args.side("delay").unwrap_or(50))?;
            Ok(Done::Post { name: "petpet.gif".to_owned(), bytes })
        }
        "imgtogif" => {
            let file = args.file("image").ok_or("Give an image")?;
            let bytes = picture::to_gif(&file.bytes, args.side("width"), args.side("height"))?;
            let stem = file.filename.rsplit_once('.').map_or(file.filename.as_str(), |(stem, _)| stem);
            Ok(Done::Post { name: format!("{stem}.gif"), bytes })
        }
        "friendcloud" => {
            let people = closest(args.int("count").unwrap_or(20).clamp(1, 40) as usize).await?;
            let most = people.iter().map(|(_, score)| *score).fold(f64::MIN_POSITIVE, f64::max);
            let mut drawn = Vec::with_capacity(people.len());
            for (user, score) in people {
                drawn.push((net::avatar(user, None, 128).await.ok(), (score / most) as f32));
            }
            let bytes = picture::cloud(&drawn)?;
            if args.flag("send") == Some(true) {
                Ok(Done::Post { name: "friends.png".to_owned(), bytes })
            } else {
                save("friends.png", &bytes).await
            }
        }
        "track" | "album" | "artist" => {
            let song = STATE.with_borrow(|state| state.song.clone())
                .ok_or("Nothing is playing on Spotify, or Discord hasn't noticed yet")?;
            let id = match name {
                "track" => Some(song.track),
                "album" => song.album,
                _ => song.artist,
            };
            let id = id.ok_or_else(|| format!("Discord hasn't said which {name} this is. Try after the next song starts"))?;
            let link = format!("https://open.spotify.com/{name}/{id}");
            send(args.text("message").map_or_else(|| link.clone(), |message| format!("{message} {link}")))
        }
        "musiclink" => music(args.text("url").unwrap_or_default()).await,
        "create-friend-invite" => {
            let invite = net::write(WriteMethod::Post, "/users/@me/invites".to_owned(), Some("{}".to_owned())).await?;
            say(invite.as_ref().and_then(invite_line).ok_or("Discord made no invite")?)
        }
        "view-friend-invites" => {
            let lines: Vec<String> = net::read("/users/@me/invites").await?.items().iter().filter_map(invite_line).collect();
            say(if lines.is_empty() { "You have no friend invites".to_owned() } else { lines.join("\n") })
        }
        "revoke-friend-invites" => {
            net::write(WriteMethod::Delete, "/users/@me/invites".to_owned(), None).await?;
            say("All your friend invites are off")
        }
        "inrole" => {
            let guild = place.guild.ok_or("Use this in a server")?;
            let role = args.id("role").ok_or("Pick a role")?;
            let query = "SELECT ltrim(substr(k, 22), '0') FROM members WHERE k GLOB ? AND EXISTS (SELECT 1 FROM \
                         json_each(CAST(v AS TEXT), '$.roles') WHERE CAST(value AS TEXT) = ?)";
            let found = net::column(query, &[format!("{guild:020}:*"), role.to_string()]).await?;
            if found.is_empty() {
                return Err("Nobody Discord has loaded here has that role. Scroll the member list to load more".to_owned());
            }
            let shown: Vec<String> = found.iter().take(75).map(|id| format!("<@{id}>")).collect();
            let more = found.len() - shown.len();
            let rest = if more > 0 { format!(" and {more} more") } else { String::new() };
            say(format!("**<@&{role}>: {}** (of the members Discord has loaded)\n{}{rest}", found.len(), shown.join(" ")))
        }
        "refresh" | "refresh-commands" => {
            let mut paths = vec!["/users/@me/application-command-index".to_owned()];
            match (place.guild, place.channel) {
                (Some(guild), _) => paths.push(format!("/guilds/{guild}/application-command-index")),
                (None, Some(channel)) => paths.push(format!("/channels/{channel}/application-command-index")),
                _ => {}
            }
            paths.extend(args.id("user").map(|bot| format!("/applications/{bot}/application-command-index")));
            let mut count = 0;
            for path in paths {
                let index = net::read(&path).await?;
                count += index.get("application_commands").map_or(0, |list| list.items().len());
            }
            say(format!("Discord lists {count} app commands here. If one is missing, restart Discord to reload its own list"))
        }
        "silent-typing" => silent_typing(args, place).await,
        _ => Ok(Done::Nothing),
    }
}

/// One of the pictures nekos.best answers `what` with.
async fn neko(what: &str) -> Answer {
    let answer = net::web_json(&format!("https://nekos.best/api/v2/{what}")).await?;
    let urls: Vec<String> = answer
        .get("results")
        .map(|list| list.items().iter().filter_map(|picture| picture.get("url")?.text()).collect())
        .unwrap_or_default();
    send(rng().pick(&urls).cloned().ok_or("No picture came back, try again")?)
}

fn invite_line(invite: &Value) -> Option<String> {
    let code = invite.get("code")?.text()?;
    let number = |key: &str| invite.get(key).and_then(|value| value.integer()).unwrap_or(0);
    let expires = invite.get("expires_at").and_then(|at| text::epoch(&at.text()?));
    let expires = expires.map_or_else(|| "never expires".to_owned(), |at| format!("expires <t:{at}:R>"));
    Some(format!("<https://discord.gg/{code}> used {} of {}, {expires}", number("uses"), number("max_uses")))
}

/// People by how much the user talks to them, as Discord rates it.
async fn closest(count: usize) -> Result<Vec<(u64, f64)>, String> {
    let answer = match net::read("/users/@me/affinities/v2/users").await {
        Ok(answer) => answer,
        Err(_) => net::read("/users/@me/affinities/users").await?,
    };
    let mut people: Vec<(u64, f64)> = answer
        .get("user_affinities")
        .map(|list| list.items())
        .unwrap_or_default()
        .iter()
        .filter_map(|person| {
            let id = ["other_user_id", "user_id"].iter().find_map(|key| person.get(key)?.unsigned())?;
            let parts: Vec<f64> = [
                "affinity", "communication_probability", "dm_probability", "vc_probability", "server_message_probability",
            ]
            .iter()
            .filter_map(|key| person.get(key)?.number())
            .collect();
            Some((id, parts.iter().sum::<f64>() / parts.len().max(1) as f64))
        })
        .collect();
    if people.is_empty() {
        return Err("Discord shares no such list. It needs \"Use data to personalize my Discord experience\" in Data & Privacy".to_owned());
    }
    people.sort_by(|a, b| b.1.total_cmp(&a.1));
    people.truncate(count);
    Ok(people)
}

/// The page song.link keeps for a song, which lists it on every service.
async fn music(link: &str) -> Answer {
    if !link.starts_with("https://") {
        return Err("Give a link to a song, starting with https://".to_owned());
    }
    let page = format!("https://song.link/{link}");
    let body = net::download(&page).await.map_err(|err| format!("Couldn't look that song up ({err})"))?;
    if !String::from_utf8_lossy(&body).contains("\"entityUniqueId\"") {
        return Err("song.link doesn't know that song".to_owned());
    }
    send(page)
}

// Switches

fn keep(key: &str, on: bool) {
    if storage::set(key, if on { "true" } else { "false" }).is_err() {
        warn(&format!("couldn't save {key}"));
    }
}

fn kept(key: &str) -> bool {
    storage::get(key).as_deref() == Some("true")
}

/// Hooks only what is on, so nothing runs for a switch that is off.
fn hook_messages() {
    STATE.with_borrow_mut(|state| state.sending = state.signature.then(|| hook_send(HOOK)));
}

fn hook_uploads() {
    STATE.with_borrow_mut(|state| {
        let route = Route { method: Some(Method::Post), endpoint: Api::Messages.into() };
        state.uploads = state.spoiler.then(|| intercept_requests(UPLOADS, &route));
    });
}

async fn hook_typing() {
    let silence = STATE.with_borrow(|state| state.silence.clone());
    let mut channels = HashSet::new();
    for guild in &silence.guilds {
        let query = "SELECT ltrim(substr(k, 22), '0') FROM channels WHERE k GLOB ?";
        let found = net::column(query, &[format!("{guild:020}:*")]).await.unwrap_or_default();
        channels.extend(found.iter().filter_map(|id| id.parse::<u64>().ok()));
    }
    STATE.with_borrow_mut(|state| {
        let any = silence.everywhere || !silence.channels.is_empty() || !silence.guilds.is_empty();
        let route = Route { method: Some(Method::Post), endpoint: Api::Typing.into() };
        state.typing = any.then(|| intercept_requests(TYPING, &route));
        state.others = silence
            .others
            .then(|| rewrite::intercept(HOOK, "TYPING_START", EVERY).map_err(|_| warn("can't hide others typing")).ok())
            .flatten();
        state.guild_channels = channels;
    });
}

fn flip(list: &mut Vec<u64>, id: u64) {
    match list.iter().position(|known| *known == id) {
        Some(at) => drop(list.remove(at)),
        None => list.push(id),
    }
}

async fn silent_typing(args: &Args, place: Place) -> Answer {
    let mut silence = STATE.with_borrow(|state| state.silence.clone());
    match args.text("toggle") {
        Some("channel") => flip(&mut silence.channels, place.channel.ok_or("Open a channel first")?),
        Some("guild") => flip(&mut silence.guilds, place.guild.ok_or("Use this in a server")?),
        Some(_) => silence.everywhere = !silence.everywhere,
        None => {}
    }
    silence.everywhere = args.flag("default-hidden").unwrap_or(silence.everywhere);
    silence.others = args.flag("hide-others").unwrap_or(silence.others);
    let ids = |list: &[u64]| list.iter().map(|id| format!("\"{id}\"")).collect::<Vec<_>>().join(",");
    let json = format!(
        "{{\"everywhere\":{},\"others\":{},\"channels\":[{}],\"guilds\":[{}]}}",
        silence.everywhere, silence.others, ids(&silence.channels), ids(&silence.guilds)
    );
    storage::set("silence", &json).map_err(|_| "Couldn't save that")?;
    let others = silence.others;
    STATE.with_borrow_mut(|state| state.silence = silence);
    hook_typing().await;
    let here = place.channel.is_some_and(hidden);
    say(format!(
        "Your typing is {} here. Others' typing is {}",
        if here { "hidden" } else { "shown" },
        if others { "hidden" } else { "shown" }
    ))
}

fn hidden(channel: u64) -> bool {
    STATE.with_borrow(|state| {
        let switched = state.silence.channels.contains(&channel) != state.guild_channels.contains(&channel);
        state.silence.everywhere != switched
    })
}

fn load_silence() -> Option<Silence> {
    let saved = Value::parse(&storage::get("silence")?)?;
    let flag = |key: &str| saved.get(key).and_then(|value| value.boolean()).unwrap_or(false);
    let ids = |key: &str| {
        saved.get(key).map(|list| list.items().iter().filter_map(|id| id.unsigned()).collect()).unwrap_or_default()
    };
    Some(Silence { everywhere: flag("everywhere"), others: flag("others"), channels: ids("channels"), guilds: ids("guilds") })
}

// Spotify, from the activity the client itself reports

fn song(activities: &Value) -> Option<Song> {
    activities.items().iter().find_map(|activity| {
        let text = |value: Option<Value>| value.and_then(|value| value.text()).filter(|text| !text.is_empty());
        if text(activity.get("name"))? != "Spotify" {
            return None;
        }
        let more = activity.get("metadata");
        Some(Song {
            track: text(activity.get("sync_id"))?,
            album: more.as_ref().and_then(|more| text(more.get("album_id"))),
            artist: more.as_ref().and_then(|more| text(more.get("artist_ids")?.items().into_iter().next())),
        })
    })
}

/// Keeps the album and artist when a later report of the same song lacks them.
fn heard(new: Option<Song>) {
    STATE.with_borrow_mut(|state| {
        state.song = match (state.song.take(), new) {
            (Some(old), Some(new)) if old.track == new.track => {
                Some(Song { album: new.album.or(old.album), artist: new.artist.or(old.artist), track: new.track })
            }
            (_, new) => new,
        };
    });
}

fn settle(answer: Answer, place: Place) -> Outcome {
    match answer {
        Ok(Done::Send(text)) if text.chars().count() > text::MESSAGE_LIMIT => {
            tell(place, "That is too long for one message");
            Outcome::None
        }
        Ok(Done::Send(text)) => Outcome::Send(text),
        Ok(Done::Tell(text)) | Err(text) => {
            tell(place, &text);
            Outcome::None
        }
        Ok(Done::Post { .. } | Done::Nothing) => Outcome::None,
    }
}

struct CommandPack;

#[sunbird_sdk::plugin(
    settings: Options,
    grants: [rewrite, discord_write, http, files, messages, gateway_send],
    description: "Adds 68 slash commands: dice, faces, GIFs, Spotify links, your own commands and more",
    version: "0.2.0",
    enabled: false,
    author: "phoenix-commands",
    platform: ["windows", "linux", "macos"],
    min_sunbird: "2026.12.19.2012",
)]
impl Plugin for CommandPack {
    async fn init() -> Result<(), String> {
        STATE.with_borrow_mut(|state| {
            state.started = host::now();
            state.signature = kept("signature");
            state.spoiler = kept("spoiler");
            state.silence = load_silence().unwrap_or_default();
        });
        let declare = |tag: u32, name: &str, about: &str, shape: CommandShape| {
            match declare_command(tag, name, about, None, &shape) {
                Ok(command) => STATE.with_borrow_mut(|state| state.commands.push(command)),
                Err(err) => warn(&refused(name, err)),
            }
        };
        for (tag, spec) in (0u32..).zip(SPECS) {
            declare(tag, spec.name, spec.about, (spec.shape)());
        }
        for (tag, (name, face)) in (FACE_TAGS..).zip(FACES) {
            declare(tag, name, &format!("Adds {face}"), table::face());
        }
        if let Some(saved) = storage::get("tags").and_then(|json| Value::parse(&json)) {
            for (name, message) in saved.entries() {
                if let Some(message) = message.text()
                    && let Err(why) = add_saved(name, &message)
                {
                    warn(&why);
                }
            }
        }
        hook_messages();
        hook_uploads();
        hook_typing().await;
        let presence = gateway_send::intercept(HOOK, PRESENCE_OP).map_err(|_| warn("can't see Spotify")).ok();
        let sessions = subscribe(HOOK, "SESSIONS_REPLACE", EVERY).ok();
        STATE.with_borrow_mut(|state| (state.presence, state.sessions) = (presence, sessions));
        Ok(())
    }

    async fn invoked(tag: u32, invocation: Invocation, place: Place) -> Outcome {
        let args = Args(invocation.arguments);
        if tag >= SAVED_TAGS {
            let Some(saved) = STATE.with_borrow(|state| {
                state.saved.values().find(|saved| saved.tag == tag).map(|saved| saved.text.clone())
            }) else {
                return Outcome::None;
            };
            let filled = template::fill(&saved, |name| args.text(name).map(str::to_owned));
            let done = if args.flag("ephemeral") == Some(true) { Done::Tell(filled) } else { Done::Send(filled) };
            return settle(Ok(done), place);
        }
        if let Some((_, face)) = tag.checked_sub(FACE_TAGS).and_then(|at| FACES.get(at as usize)) {
            let text = args.text("message").map_or_else(|| (*face).to_owned(), |message| format!("{message} {face}"));
            return settle(send(text), place);
        }
        let Some(Spec { name, pace, .. }) = SPECS.get(tag as usize) else { return Outcome::None };
        if *pace == Pace::Quick {
            return settle(quick(name, &invocation.path, &args), place);
        }
        let id = STATE.with_borrow_mut(|state| {
            state.next_job += 1;
            state.jobs.push((state.next_job, Job { name, args, place }));
            state.next_job
        });
        host::defer(JOB, id);
        Outcome::None
    }

    async fn deferred(_tag: u32, id: u64) {
        let job = STATE.with_borrow_mut(|state| {
            let at = state.jobs.iter().position(|(job, _)| *job == id)?;
            Some(state.jobs.swap_remove(at).1)
        });
        let Some(Job { name, args, place }) = job else { return };
        let answer = slow(name, &args, place).await;
        let sent = match (answer, place.channel) {
            (Ok(Done::Send(text)), Some(channel)) => net::post_message(channel, &text).await,
            (Ok(Done::Post { name, bytes }), Some(channel)) => net::post_file(channel, &name, bytes).await,
            (Ok(Done::Send(_) | Done::Post { .. }), None) => Err("Open a channel first".to_owned()),
            (other, _) => {
                settle(other, place);
                Ok(())
            }
        };
        if let Err(why) = sent {
            tell(place, &why);
        }
    }

    fn send(_tag: u32, text: String, _place: Place) -> messages_handler::Verdict {
        let signature = Options::load().signature_text;
        let signature = signature.trim();
        if signature.is_empty() || text.trim().is_empty() || text.chars().count() + signature.chars().count() + 1 > text::MESSAGE_LIMIT {
            return messages_handler::Verdict::Keep;
        }
        messages_handler::Verdict::Replace(format!("{text}\n{signature}"))
    }

    fn discord_request(tag: u32, request: Request, body: &Body) -> RequestVerdict {
        if tag == TYPING {
            return if request.channel.is_some_and(hidden) { RequestVerdict::Drop } else { RequestVerdict::Keep };
        }
        for upload in body.uploads() {
            if let Some(name) = upload.filename()
                && !name.starts_with("SPOILER_")
                && upload.set_filename(&format!("SPOILER_{name}")).is_err()
            {
                warn("couldn't mark a file as a spoiler");
            }
        }
        RequestVerdict::Keep
    }

    fn rewrite(_tag: u32, _payload: &Payload) -> rewrite_handler::Verdict {
        rewrite_handler::Verdict::Drop
    }

    fn gateway_send(_tag: u32, _op: u32, d: String) -> gateway_send_handler::Verdict {
        if let Some(activities) = Value::parse(&d).and_then(|frame| frame.get("activities")) {
            heard(song(&activities));
        }
        gateway_send_handler::Verdict::Keep
    }

    async fn gateway_event(_tag: u32, payload: &Payload) {
        let found = payload.json().items().iter().find_map(|session| song(&session.get("activities")?));
        if found.is_some() {
            heard(found);
        }
    }
}
