//! What plugins show in a settings tab of their own, where Legalcord's runtime has one for them.
//! The runtime presses the setting `ASK` when the tab opens, and takes a page titled `tab:` and the
//! plugin's name into the tab. In other Sunbirds nothing asks, and the commands still work.

use command_core::{reading, text as words};

use crate::{
    catalog::F,
    menus::{self, Done, sure},
    more, net,
    pages::{self, Act, Item},
    state::{self, ONLY, Seen, flag, id, list, me, number, short, shown, text, with, word},
    sunbird::plugin::{discord_write::WriteMethod, entities::Message, host, json::Value, settings::{self, Value as Setting}, ui},
};

pub const ASK: &str = "legalcord-tab";

const fn tab(what: &'static str) -> Act {
    Act::Tab(what, String::new())
}

fn with_arg(what: &'static str, arg: impl ToString) -> Act {
    Act::Tab(what, arg.to_string())
}

fn line(text: impl Into<String>) -> Item {
    Item::Line(text.into())
}

fn heading(text: &str) -> Item {
    Item::Heading(text.to_owned())
}

/// What the tab was left on.
fn view(key: &'static str) -> String {
    with(|state| state.view.get(key).cloned().unwrap_or_default())
}

fn look(key: &'static str, value: &str) {
    with(|state| state.view.insert(key, value.to_owned()));
}

/// Buttons of which one is chosen, kept in the view `key`. The first is chosen at first.
fn choices(key: &'static str, all: &[(&'static str, &'static str)]) -> Item {
    let now = view(key);
    let now = if now.is_empty() { all[0].0 } else { now.as_str() };
    Item::Choices(all.iter().map(|(value, label)| (*label, *value == now, with_arg(key, value))).collect())
}

/// Draws the tab, in place of what it showed.
pub async fn draw() {
    let mut items: Vec<Item> = Vec::new();
    #[cfg(plugin = "SendTrail")]
    trail(&mut items).await;
    #[cfg(plugin = "ProfileSets")]
    profiles(&mut items);
    #[cfg(plugin = "DiscordHardened")]
    hardened(&mut items);
    #[cfg(plugin = "OSINTToolkit")]
    lookup(&mut items);
    #[cfg(plugin = "MutualScanner")]
    scanner(&mut items);
    #[cfg(plugin = "PresenceLab")]
    lab(&mut items);
    if !items.is_empty() {
        pages::tab(ONLY.key(), items);
    }
}

pub async fn act(what: &'static str, arg: String, typed: Option<String>) -> Done {
    let typed = typed.map(|typed| typed.trim().to_owned()).unwrap_or_default();
    let mut done: Done = Ok(());
    #[cfg(plugin = "SendTrail")]
    {
        done = trail_act(what, &arg, typed).await;
    }
    #[cfg(plugin = "ProfileSets")]
    {
        done = profile_act(what, &arg, typed).await;
    }
    #[cfg(plugin = "DiscordHardened")]
    {
        done = hardened_act(what, &arg, &typed);
    }
    #[cfg(plugin = "OSINTToolkit")]
    {
        done = lookup_act(what, &arg, typed).await;
    }
    #[cfg(plugin = "MutualScanner")]
    {
        done = scanner_act(what, &arg).await;
    }
    #[cfg(plugin = "PresenceLab")]
    {
        done = lab_act(what, &arg, &typed);
    }
    draw().await;
    done
}

// Send Trail.

/// The sent messages the tab's filters leave, newest first.
fn trail_shown() -> Vec<Seen> {
    let (find, kind, when) = (view("find").to_lowercase(), view("kind"), view("when"));
    let since = match when.as_str() {
        "hour" => host::now().saturating_sub(3_600_000),
        "day" => host::now().saturating_sub(86_400_000),
        _ => 0,
    };
    let mine = with(|state| state.mine.clone());
    mine.into_iter().rev().filter(|seen| {
        reading::made(seen.id) >= since
            && match kind.as_str() {
                "text" => !seen.files,
                "files" => seen.files,
                "links" => !reading::urls(&seen.text).is_empty(),
                _ => true,
            }
            && (find.is_empty() || seen.text.to_lowercase().contains(&find))
    }).collect()
}

async fn trail(items: &mut Vec<Item>) {
    let shown = trail_shown();
    let (all, ticked) = with(|state| (state.mine.len(), state.ticked.len()));
    items.push(line(format!("{all} sent since Discord started · {} shown · {ticked} selected", shown.len())));
    items.push(Item::Type { initial: view("find"), hint: "Search what you sent, then press Enter", act: tab("find") });
    items.push(choices("kind", &[("all", "Everything"), ("text", "Text"), ("links", "Links"), ("files", "Files")]));
    items.push(choices("when", &[("all", "Any time"), ("day", "Last day"), ("hour", "Last hour")]));
    items.push(Item::Buttons(vec![
        ("Refresh", false, tab("refresh")), ("Select Shown", false, tab("select")), ("Select None", false, tab("none")),
        ("Delete Selected", true, tab("delete")), ("Purge All", true, tab("purge")),
    ]));
    if shown.is_empty() {
        items.push(line("Nothing here yet. What you send from now on shows up after Refresh. The list is gone when Discord closes."));
    }
    for seen in shown.into_iter().take(100) {
        let ago = reading::lasting(host::now().saturating_sub(reading::made(seen.id)) / 1000);
        let place = state::channel(seen.channel).await.0;
        let what = if seen.text.is_empty() && seen.files { "a file".to_owned() } else { short(&seen.text, 140) };
        items.push(Item::Switch(format!("{place}, {ago} ago: {what}"), with(|state| state.ticked.contains(&seen.id)), with_arg("tick", seen.id)));
    }
}

async fn trail_act(what: &'static str, arg: &str, typed: String) -> Done {
    match what {
        "find" => look("find", &typed),
        "kind" | "when" => look(what, arg),
        "tick" => {
            if let Ok(id) = arg.parse() {
                with(|state| if !state.ticked.remove(&id) { state.ticked.insert(id); });
            }
        }
        "select" => {
            let all: Vec<u64> = trail_shown().iter().take(100).map(|seen| seen.id).collect();
            with(|state| state.ticked.extend(all));
        }
        "none" => with(|state| state.ticked.clear()),
        "delete" => {
            let ticked = with(|state| state.ticked.clone());
            menus::delete_mine(ticked.into_iter().collect()).await?;
        }
        "purge" => menus::delete_mine(with(|state| state.mine.iter().map(|seen| seen.id).collect())).await?,
        _ => {}
    }
    Ok(())
}

// Profile Sets.

fn profiles(items: &mut Vec<Item>) {
    let all = more::sets();
    items.push(line("Keeps your display name, bio, pronouns and colors. Pictures aren't kept, since Discord doesn't hand them back in a form it takes."));
    items.push(Item::Type { initial: String::new(), hint: "Name this profile, then press Enter to save it", act: tab("save") });
    items.push(Item::Type { initial: String::new(), hint: "Paste exported profiles, then press Enter to import them", act: tab("import") });
    items.push(Item::Buttons(vec![("Random", false, tab("random")), ("Export All", false, tab("export"))]));
    items.push(heading(&format!("Saved Profiles ({})", all.len())));
    if all.is_empty() {
        items.push(line("No profile is saved yet."));
    }
    for (name, set) in all {
        let set = Value::parse(&set);
        let user = set.as_ref().and_then(|set| set.get("user")).and_then(|user| word(&user, "global_name"));
        let bio = set.as_ref().and_then(|set| set.get("profile")).and_then(|profile| word(&profile, "bio"));
        let about: Vec<String> = [user, bio.map(|bio| short(&bio, 80))].into_iter().flatten().collect();
        let label = if about.is_empty() { name.clone() } else { format!("{name}: {}", about.join(" · ")) };
        items.push(Item::Row(label, vec![("Use", with_arg("use", &name)), ("Remove", with_arg("remove", &name))]));
    }
}

async fn profile_act(what: &'static str, arg: &str, typed: String) -> Done {
    match what {
        "save" if typed.is_empty() => return Err("Give the profile a name".to_owned()),
        "save" => {
            more::save_profile(&typed).await?;
            ui::toast(&format!("Saved {typed}"));
        }
        "import" => ui::toast(&format!("Imported {} profiles", more::import_sets(&typed)?)),
        "export" => {
            ui::copy(&more::packed(&more::sets()));
            ui::toast("Copied your profiles as text");
        }
        "random" => {
            let all = more::sets();
            if all.is_empty() {
                return Err("Save a profile first".to_owned());
            }
            if let Some((name, _)) = state::rng().pick(&all) {
                use_set(name).await?;
            }
        }
        "use" => use_set(arg).await?,
        "remove" => {
            if !sure("Remove Profile", &format!("Remove the saved profile {arg}? Your profile on Discord stays as it is."), "Remove").await {
                return Ok(());
            }
            let mut all = more::sets();
            all.retain(|(name, _)| name != arg);
            state::keep("profile_sets", &more::packed(&all));
        }
        _ => {}
    }
    Ok(())
}

async fn use_set(name: &str) -> Done {
    if !sure("Change Profile", &format!("Change your profile on Discord to {name}?"), "Change").await {
        return Ok(());
    }
    ui::toast(&more::use_profile(name).await?);
    Ok(())
}

// DiscordHardened.

/// Endings of files that can run something when opened.
const RISKY: &[&str] = &[
    "exe", "scr", "com", "bat", "cmd", "msi", "msix", "ps1", "vbs", "vbe", "js", "jse", "wsf", "hta", "jar", "lnk", "reg", "dll", "cpl", "iso", "img", "vhd", "apk", "docm",
    "xlsm", "pptm", "url", "pif", "gadget", "appinstaller", "chm",
];

/// Why a file named `name` may be risky.
pub fn risky(name: &str) -> Option<String> {
    let lower = name.trim().to_lowercase();
    let (before, ending) = lower.rsplit_once('.')?;
    // An ending written right to left hides the real one.
    if name.contains('\u{202e}') {
        return Some(format!("⚠ {name}: its name hides what kind of file it is"));
    }
    if !RISKY.contains(&ending) {
        return None;
    }
    let disguised = before.rsplit_once('.').is_some_and(|(_, first)| ["png", "jpg", "jpeg", "gif", "mp4", "mp3", "pdf", "txt", "doc", "docx", "zip"].contains(&first));
    Some(if disguised { format!("⚠ {name} is a program dressed up as something else. Don't open it.") } else { format!("⚠ {name} can run a program. Open it only if you trust who sent it.") })
}

/// The line under a message with risky files.
pub fn risky_files(message: &Message) -> Option<String> {
    if !flag(F::DiscordHardened, "files") {
        return None;
    }
    let all: Vec<String> = message.attachments().iter().filter_map(|file| risky(&file.filename()?)).collect();
    if all.is_empty() { None } else { Some(all.join("\n")) }
}

fn allowed(link: &str, sites: &[String]) -> bool {
    reading::host(link).is_some_and(|host| {
        let host = host.to_lowercase();
        sites.iter().any(|site| host == *site || host.strip_suffix(site.as_str()).is_some_and(|before| before.ends_with('.')))
    })
}

/// Takes the embeds you don't want out of `message`, and notes them in the log.
pub fn harden(message: &Message) {
    let json = message.json();
    let sites = state::words(F::DiscordHardened, "domains");
    let (unknown, gifs, videos) = (flag(F::DiscordHardened, "embeds"), flag(F::DiscordHardened, "gifs"), flag(F::DiscordHardened, "videos"));
    let mut kept = Vec::new();
    let mut gone = Vec::new();
    let all = list(&json, "embeds");
    for embed in &all {
        let kind = word(embed, "type").unwrap_or_default();
        let link = word(embed, "url").unwrap_or_default();
        let why = if gifs && kind == "gifv" {
            Some("a GIF")
        } else if videos && kind != "gifv" && embed.get("video").is_some_and(|video| word(&video, "url").is_some()) {
            Some("a video")
        } else if unknown && !link.is_empty() && !allowed(&link, &sites) {
            Some("an embed")
        } else {
            None
        };
        match why {
            Some(why) => gone.push(format!("{why} from {}", reading::host(&link).unwrap_or_else(|| "an unnamed site".to_owned()))),
            None => kept.push(embed.to_text()),
        }
    }
    let files: Vec<String> = if flag(F::DiscordHardened, "files") {
        message.attachments().iter().filter_map(|file| file.filename()).filter(|name| risky(name).is_some()).map(|name| format!("Risky file {name}")).collect()
    } else {
        vec![]
    };
    if !gone.is_empty() {
        json.set("embeds", &format!("[{}]", kept.join(",")));
    }
    if gone.is_empty() && files.is_empty() {
        return;
    }
    let Some(at) = message.id() else { return };
    let time = reading::clock(reading::made(at), state::offset());
    with(|state| {
        // The same message comes again with its history and its edits.
        if state.heard.insert(at) {
            state.log.extend(gone.into_iter().map(|what| format!("{time}  Hid {what}")).chain(files.into_iter().map(|what| format!("{time}  {what}"))));
            let extra = state.log.len().saturating_sub(300);
            state.log.drain(..extra);
        }
    });
}

const HARDENED: &[(&str, &str, &str)] = &[
    ("files", "Warn Suspicious Attachments", "Puts a warning under files that can run a program, and under ones that hide it."),
    ("embeds", "Block Unknown Embeds", "Hides previews of links to sites that aren't in the list below."),
    ("gifs", "Block GIF Embeds", "Hides GIFs from Tenor, Giphy and the like, so they never load or play."),
    ("videos", "Block Video Embeds", "Hides embedded videos, so they never load or play."),
];

fn hardened(items: &mut Vec<Item>) {
    items.push(choices("part", &[("settings", "Settings"), ("log", "Security and logs")]));
    if view("part") == "log" {
        let log = with(|state| state.log.clone());
        items.push(Item::Buttons(vec![("Refresh", false, tab("refresh")), ("Copy", false, tab("copy")), ("Clear", true, tab("clear"))]));
        items.push(line(format!("{} things since Discord started", log.len())));
        items.extend(log.into_iter().rev().take(150).map(Item::Line));
        return;
    }
    for (key, title, about) in HARDENED {
        items.push(Item::Switch((*title).to_owned(), flag(F::DiscordHardened, key), with_arg("flip", key)));
        items.push(line(*about));
    }
    items.push(heading("Allowed Embed Domains"));
    items.push(Item::Type { initial: String::new(), hint: "A site like youtube.com, then press Enter to allow it", act: tab("allow") });
    for site in state::words(F::DiscordHardened, "domains") {
        items.push(Item::Row(site.clone(), vec![("Remove", with_arg("forbid", site))]));
    }
    items.push(heading("Not here"));
    items.push(line("This Discord is a native app and loads no third-party scripts, so there is nothing to block there. The Block Discord Analytics switch is on the Legalcord tab."));
}

fn hardened_act(what: &'static str, arg: &str, typed: &str) -> Done {
    let feature = F::DiscordHardened;
    match what {
        "part" => look("part", arg),
        "flip" => {
            if let Some((key, ..)) = HARDENED.iter().find(|(key, ..)| *key == arg) {
                let on = Setting::Switch(!flag(feature, key));
                settings::set(&state::full(feature, key), &on);
                with(|state| state.settings.insert(state::full(feature, key), on));
                state::redraw(feature, None);
            }
        }
        "allow" => {
            let site = reading::host(typed).unwrap_or_else(|| typed.to_lowercase());
            let site = site.trim_start_matches("www.");
            if !site.contains('.') || !site.chars().all(|c| c.is_alphanumeric() || ".-".contains(c)) {
                return Err("Write a site like youtube.com".to_owned());
            }
            let mut all = state::words(feature, "domains");
            if !all.iter().any(|known| known == site) {
                all.push(site.to_owned());
            }
            state::choose_text(feature, "domains", &all.join("\n"));
        }
        "forbid" => {
            let mut all = state::words(feature, "domains");
            all.retain(|site| site != arg);
            state::choose_text(feature, "domains", &all.join("\n"));
        }
        "copy" => {
            ui::copy(&with(|state| state.log.join("\n")));
            ui::toast("Copied");
        }
        "clear" => with(|state| state.log.clear()),
        _ => {}
    }
    Ok(())
}

// Lookups.

fn lookup(items: &mut Vec<Item>) {
    items.push(choices("kind", &[("invite", "Invite"), ("server", "Server Widget"), ("person", "User"), ("domain", "Domain"), ("status", "Discord Status")]));
    let kind = view("kind");
    let (hint, about) = match kind.as_str() {
        "server" => ("A server's id, then press Enter", "What a server shows the public, if it turned its widget on."),
        "person" => ("A user's id, then press Enter", "What Discord itself shows of an account: its name, age and badges."),
        "domain" => ("A domain like example.com, then press Enter", "When a domain was registered, by whom it's run, and where it points."),
        "status" => ("", "Whether Discord's own services work right now."),
        _ => ("An invite link or code, then press Enter", "The server behind an invite, without joining it."),
    };
    items.push(line(about));
    if kind == "status" {
        items.push(Item::Buttons(vec![("Check", false, tab("status"))]));
    } else {
        items.push(Item::Type { initial: view("asked"), hint, act: tab("ask") });
    }
    let (lines, links) = with(|state| (state.found.clone(), state.found_links.clone()));
    if !lines.is_empty() {
        items.push(heading("Result"));
        items.extend(lines.into_iter().map(Item::Line));
        items.extend(links.into_iter().map(|(what, url)| Item::Row(what, vec![("Open", Act::Open(url.clone())), ("Copy", Act::Copy(url))])));
    }
    items.push(heading("Left out"));
    items.push(line("Illegalcord's tab also searches leaked data and other sites for people's identities and places. Those lookups aren't here."));
}

type Found = (Vec<String>, Vec<(String, String)>);

fn ago(ms: u64) -> String {
    reading::lasting(host::now().saturating_sub(ms) / 1000)
}

async fn ask_invite(typed: &str) -> Result<Found, String> {
    let code = reading::invites(typed).first().map_or_else(|| typed.trim().to_owned(), |code| (*code).to_owned());
    if code.is_empty() || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err("That isn't an invite".to_owned());
    }
    let invite = net::read(&format!("/invites/{code}?with_counts=true&with_expiration=true")).await?;
    let mut lines = Vec::new();
    let mut links = vec![("Invite".to_owned(), format!("https://discord.gg/{code}"))];
    if let Some(guild) = invite.get("guild") {
        let at = id(&guild, "id").unwrap_or(0);
        lines.push(format!("Server: {} ({at}), made {} ago", word(&guild, "name").unwrap_or_default(), ago(reading::made(at))));
        lines.extend(word(&guild, "description"));
        let level = id(&guild, "verification_level").unwrap_or(0);
        lines.push(format!("Verification level {level}, {} boosts", id(&guild, "premium_subscription_count").unwrap_or(0)));
        let features: Vec<String> = list(&guild, "features").iter().filter_map(Value::text).collect();
        if !features.is_empty() {
            lines.push(format!("Features: {}", features.join(", ").to_lowercase().replace('_', " ")));
        }
        if let Some(icon) = word(&guild, "icon") {
            links.push(("Icon".to_owned(), format!("https://cdn.discordapp.com/icons/{at}/{icon}.png?size=1024")));
        }
    }
    lines.push(format!("{} members, {} online", id(&invite, "approximate_member_count").unwrap_or(0), id(&invite, "approximate_presence_count").unwrap_or(0)));
    if let Some(channel) = invite.get("channel") {
        lines.push(format!("Opens: {}", word(&channel, "name").unwrap_or_default()));
    }
    if let Some(by) = invite.get("inviter") {
        lines.push(format!("Made by: {} ({})", shown(&by).unwrap_or_default(), id(&by, "id").unwrap_or(0)));
    }
    lines.push(word(&invite, "expires_at").map_or_else(|| "Never ends".to_owned(), |at| format!("Ends: {}", at.replace('T', " ").chars().take(16).collect::<String>())));
    Ok((lines, links))
}

async fn ask_server(typed: &str) -> Result<Found, String> {
    let at: u64 = typed.parse().map_err(|_| "Give the server's id, which is a number".to_owned())?;
    let widget = net::read(&format!("/guilds/{at}/widget.json")).await.map_err(|why| format!("No public widget: {why}"))?;
    let mut lines = vec![
        format!("{}, made {} ago", word(&widget, "name").unwrap_or_default(), ago(reading::made(at))),
        format!("{} online", id(&widget, "presence_count").unwrap_or(0)),
    ];
    let rooms: Vec<String> = list(&widget, "channels").iter().filter_map(|room| word(room, "name")).collect();
    if !rooms.is_empty() {
        lines.push(format!("Public voice channels: {}", rooms.join(", ")));
    }
    Ok((lines, word(&widget, "instant_invite").map(|url| ("Invite".to_owned(), url)).into_iter().collect()))
}

async fn ask_person(typed: &str) -> Result<Found, String> {
    let at: u64 = typed.trim_matches(['<', '@', '!', '>']).parse().map_err(|_| "Give the user's id, which is a number".to_owned())?;
    let user = net::read(&format!("/users/{at}")).await?;
    let mut lines = vec![format!("{} (@{})", shown(&user).unwrap_or_default(), word(&user, "username").unwrap_or_default()), format!("Account made {} ago", ago(reading::made(at)))];
    let badges = reading::badges(id(&user, "public_flags").unwrap_or(0));
    if !badges.is_empty() {
        lines.push(format!("Badges: {}", badges.join(", ")));
    }
    if user.get("bot").is_some_and(|bot| bot.to_text() == "true") {
        lines.push("This is an app, not a person".to_owned());
    }
    let mut links = Vec::new();
    for (what, key, part) in [("Avatar", "avatar", "avatars"), ("Banner", "banner", "banners")] {
        if let Some(hash) = word(&user, key) {
            links.push((what.to_owned(), format!("https://cdn.discordapp.com/{part}/{at}/{hash}.png?size=1024")));
        }
    }
    Ok((lines, links))
}

async fn ask_domain(typed: &str) -> Result<Found, String> {
    let name = reading::host(typed).unwrap_or_else(|| typed.to_lowercase());
    if !name.contains('.') || name.len() > 253 || !name.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) {
        return Err("Write a domain like example.com".to_owned());
    }
    let mut lines = vec![name.clone()];
    match net::web_json(&format!("https://rdap.org/domain/{name}")).await {
        Ok(rdap) => {
            for event in list(&rdap, "events") {
                let what = match word(&event, "eventAction").as_deref() {
                    Some("registration") => "Registered",
                    Some("expiration") => "Runs out",
                    Some("last changed") => "Last changed",
                    _ => continue,
                };
                lines.push(format!("{what}: {}", word(&event, "eventDate").unwrap_or_default().chars().take(10).collect::<String>()));
            }
            let servers: Vec<String> = list(&rdap, "nameservers").iter().filter_map(|server| word(server, "ldhName")).collect();
            if !servers.is_empty() {
                lines.push(format!("Name servers: {}", servers.join(", ").to_lowercase()));
            }
        }
        Err(why) => lines.push(format!("No registration data: {why}")),
    }
    for (kind, label) in [("A", "Addresses"), ("MX", "Mail")] {
        let found = net::web_json(&format!("https://dns.google/resolve?name={name}&type={kind}")).await?;
        let all: Vec<String> = list(&found, "Answer").iter().filter_map(|answer| word(answer, "data")).take(8).collect();
        lines.push(format!("{label}: {}", if all.is_empty() { "none".to_owned() } else { all.join(", ") }));
    }
    Ok((lines, vec![]))
}

async fn ask_status() -> Result<Found, String> {
    let summary = net::web_json("https://discordstatus.com/api/v2/summary.json").await?;
    let mut lines: Vec<String> = summary.get("status").and_then(|status| word(&status, "description")).into_iter().collect();
    for part in list(&summary, "components") {
        let how = word(&part, "status").unwrap_or_default().replace('_', " ");
        lines.push(format!("{}: {how}", word(&part, "name").unwrap_or_default()));
    }
    for incident in list(&summary, "incidents") {
        lines.push(format!("Now: {}", word(&incident, "name").unwrap_or_default()));
    }
    lines.truncate(25);
    Ok((lines, vec![("Status page".to_owned(), "https://discordstatus.com".to_owned())]))
}

async fn lookup_act(what: &'static str, arg: &str, typed: String) -> Done {
    let found = match what {
        "kind" => {
            look("kind", arg);
            look("asked", "");
            Ok(Default::default())
        }
        "status" => ask_status().await,
        "ask" if typed.is_empty() => return Ok(()),
        "ask" => {
            look("asked", &typed);
            match view("kind").as_str() {
                "server" => ask_server(&typed).await,
                "person" => ask_person(&typed).await,
                "domain" => ask_domain(&typed).await,
                _ => ask_invite(&typed).await,
            }
        }
        _ => return Ok(()),
    };
    let (lines, links) = found.unwrap_or_else(|why| (vec![why], vec![]));
    with(|state| (state.found, state.found_links) = (lines, links));
    Ok(())
}

// Mutual Scanner.

fn scanner(items: &mut Vec<Item>) {
    let limit = number(F::MutualScanner, "limit").clamp(1.0, 50.0) as u64;
    let gap = number(F::MutualScanner, "seconds").clamp(2.0, 60.0);
    items.push(line("⚠ This opens the profiles of people you may not know, one after another. Discord can see that as a bot and act against your account. Scan little and rarely."));
    items.push(line(format!("Each scan looks at up to {limit} members Discord has already loaded, one every {gap} seconds, and skips the ones it looked at before.")));
    let (scanning, progress) = with(|state| (state.scanning, state.found.first().cloned()));
    items.extend(progress.map(Item::Line));
    items.push(Item::Buttons(if scanning {
        vec![("Stop", true, tab("stop"))]
    } else {
        vec![("Scan Chosen Servers", false, tab("scan")), ("Forget Results", true, tab("forget"))]
    }));
    let results = state::kept("mutuals").map(|kept| kept.entries()).unwrap_or_default();
    let mut hits: Vec<(String, String, String)> = results.iter().filter_map(|(user, hit)| Some((word(hit, "name")?, word(hit, "with")?, user.clone()))).collect();
    hits.sort();
    items.push(heading(&format!("Found ({} of {} looked at)", hits.len(), results.len())));
    for (name, friends, user) in hits.into_iter().take(100) {
        items.push(Item::Row(format!("{name}, friends with {friends}"), vec![("Copy Mention", Act::Copy(format!("<@{user}>")))]));
    }
    items.push(heading("Servers"));
    let mut servers: Vec<(String, u64)> = with(|state| state.guild_names.iter().map(|(id, name)| (name.clone(), *id)).collect());
    servers.sort();
    for (name, server) in servers {
        items.push(Item::Switch(name, with(|state| state.ticked.contains(&server)), with_arg("server", server)));
    }
}

async fn scanner_act(what: &'static str, arg: &str) -> Done {
    match what {
        "server" => {
            if let Ok(server) = arg.parse() {
                with(|state| if !state.ticked.remove(&server) { state.ticked.insert(server); });
            }
        }
        "stop" => with(|state| state.scanning = false),
        "forget" => {
            state::keep("mutuals", "{}");
            with(|state| state.found.clear());
        }
        "scan" => {
            if with(|state| state.ticked.is_empty()) {
                return Err("Switch on a server to scan first".to_owned());
            }
            if with(|state| std::mem::replace(&mut state.scanning, true)) {
                return Ok(());
            }
            state::later(state::Job::Scan);
        }
        _ => {}
    }
    Ok(())
}

fn progress(text: String) {
    with(|state| state.found = vec![text]);
}

/// Looks for people in the chosen servers who share a friend with you.
pub async fn scan() {
    let told = match scanned().await {
        Ok(count) => format!("Done. Looked at {count} people."),
        Err(why) => format!("Stopped: {why}"),
    };
    progress(told);
    with(|state| state.scanning = false);
    draw().await;
}

async fn scanned() -> Result<usize, String> {
    let limit = number(F::MutualScanner, "limit").clamp(1.0, 50.0) as usize;
    let gap = (number(F::MutualScanner, "seconds").clamp(2.0, 60.0) * 1000.0) as u32;
    let friends: Vec<u64> = net::read("/users/@me/relationships").await?.items().iter().filter(|tie| id(tie, "type") == Some(1)).filter_map(|tie| id(tie, "id")).collect();
    let mut known = state::kept("mutuals").map(|kept| kept.entries()).unwrap_or_default().into_iter().map(|(user, hit)| (user, hit.to_text())).collect::<Vec<_>>();
    let mut people = Vec::new();
    for server in with(|state| state.ticked.clone()) {
        for key in net::column(&format!("SELECT k FROM members WHERE k LIKE '{server:020}:%' LIMIT 1000"), &[]).await? {
            let Some(user) = key.rsplit(':').next().and_then(|user| user.parse::<u64>().ok()) else { continue };
            if user != me() && !friends.contains(&user) && !people.contains(&user) && !known.iter().any(|(known, _)| *known == user.to_string()) {
                people.push(user);
            }
        }
    }
    people.truncate(limit);
    let total = people.len();
    for (at, user) in people.into_iter().enumerate() {
        if !with(|state| state.scanning) {
            return Ok(at);
        }
        if at > 0 {
            host::sleep(gap).await;
        }
        let hit = match net::read(&format!("/users/{user}/profile?with_mutual_guilds=false&with_mutual_friends=true")).await {
            Ok(profile) => {
                let shared: Vec<String> = list(&profile, "mutual_friends").iter().filter_map(shown).collect();
                let name = profile.get("user").and_then(|user| shown(&user)).unwrap_or_else(|| user.to_string());
                if shared.is_empty() { "{}".to_owned() } else { format!("{{\"name\":{},\"with\":{}}}", state::quoted(&name), state::quoted(&shared.join(", "))) }
            }
            // Asked to slow down, so it ends here rather than trying on.
            Err(why) if why.contains("slow down") => return Err(why),
            Err(_) => "{}".to_owned(),
        };
        known.push((user.to_string(), hit));
        let all: Vec<String> = known.iter().map(|(user, hit)| format!("\"{user}\":{hit}")).collect();
        state::keep("mutuals", &format!("{{{}}}", all.join(",")));
        progress(format!("Looked at {} of {total}", at + 1));
        if at % 5 == 4 {
            draw().await;
        }
    }
    Ok(total)
}

// Presence Lab.

struct Session {
    name: String,
    start: u64,
    end: u64,
}

fn sessions() -> Vec<Session> {
    let kept = state::kept("lab").map(|kept| list(&kept, "sessions")).unwrap_or_default();
    kept.iter().filter_map(|one| Some(Session { name: word(one, "name")?, start: id(one, "start")?, end: id(one, "end")? })).collect()
}

fn notes() -> Vec<String> {
    state::kept("lab").map(|kept| list(&kept, "notes")).unwrap_or_default().iter().filter_map(Value::text).collect()
}

fn keep_lab(sessions: &[Session], notes: &[String]) {
    let sessions: Vec<String> = sessions.iter().map(|one| format!("{{\"name\":{},\"start\":{},\"end\":{}}}", state::quoted(&one.name), one.start, one.end)).collect();
    let notes: Vec<String> = notes.iter().map(|note| state::quoted(note)).collect();
    state::keep("lab", &format!("{{\"sessions\":[{}],\"notes\":[{}]}}", sessions.join(","), notes.join(",")));
}

fn lab(items: &mut Vec<Item>) {
    let now = host::now();
    let (all, notes) = (sessions(), notes());
    let running = all.iter().filter(|one| one.start <= now && now < one.end).count();
    let waiting = all.iter().filter(|one| now < one.start).count();
    items.push(line("Local operator sandbox. Sessions here are made up and only counted on this computer. Nothing is sent to Discord and nobody is watched."));
    items.push(line(format!("{waiting} waiting · {running} running · {} ended · {} notes", all.len() - running - waiting, notes.len())));
    let part = |key| number(F::PresenceLab, key);
    items.push(line(format!("Runtime profile: starts after {} s, give or take {} s, and lasts {} min. Change it in the plugin's settings.", part("entry"), part("jitter"), part("dwell"))));
    items.push(heading("Simulated Sessions"));
    items.push(Item::Type { initial: String::new(), hint: "Name a session, then press Enter to start it", act: tab("start") });
    items.push(Item::Buttons(vec![("Refresh", false, tab("refresh")), ("Clear Everything", true, tab("clear"))]));
    for (at, one) in all.iter().enumerate().rev() {
        let how = if now < one.start {
            format!("starts in {}", reading::lasting((one.start - now) / 1000))
        } else if now < one.end {
            format!("running, {} left", reading::lasting((one.end - now) / 1000))
        } else {
            format!("ended {} ago", reading::lasting((now - one.end) / 1000))
        };
        let mut buttons = Vec::new();
        if now < one.end {
            buttons.push(("Stop", with_arg("stop", at)));
        }
        buttons.push(("Remove", with_arg("remove", at)));
        items.push(Item::Row(format!("{}: {how}", one.name), buttons));
    }
    items.push(heading("Manual Notes"));
    items.push(Item::Type { initial: String::new(), hint: "Write a note, then press Enter to keep it", act: tab("note") });
    for (at, note) in notes.iter().enumerate().rev() {
        items.push(Item::Row(note.clone(), vec![("Remove", with_arg("unnote", at))]));
    }
}

fn lab_act(what: &'static str, arg: &str, typed: &str) -> Done {
    let (mut all, mut notes) = (sessions(), notes());
    let at = arg.parse::<usize>().ok();
    let now = host::now();
    match (what, at) {
        ("start" | "note", _) if typed.is_empty() => return Ok(()),
        ("start", _) => {
            let part = |key, most: f64| number(F::PresenceLab, key).clamp(0.0, most);
            let jitter = (part("jitter", 3600.0) * 1000.0) as i64;
            let entry = (part("entry", 86_400.0) * 1000.0) as i64;
            let start = now + u64::try_from(entry + state::rng().between(-jitter, jitter)).unwrap_or(0);
            all.push(Session { name: words::clip(typed, 80), start, end: start + (part("dwell", 10_080.0) * 60_000.0) as u64 });
            let extra = all.len().saturating_sub(100);
            all.drain(..extra);
        }
        ("note", _) => {
            notes.push(words::clip(typed, 500));
            let extra = notes.len().saturating_sub(100);
            notes.drain(..extra);
        }
        ("stop", Some(at)) if at < all.len() => {
            all[at].end = now;
            all[at].start = all[at].start.min(now);
        }
        ("remove", Some(at)) if at < all.len() => drop(all.remove(at)),
        ("unnote", Some(at)) if at < notes.len() => drop(notes.remove(at)),
        ("clear", _) => {
            all.clear();
            notes.clear();
        }
        _ => return Ok(()),
    }
    keep_lab(&all, &notes);
    Ok(())
}
