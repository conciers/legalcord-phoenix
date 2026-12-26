//! Plugins that work with other apps and services: music and media as your activity, mpv, XSOverlay,
//! an AI, LINE's stickers, and the badges only you see.

use command_core::{reading, text as words};

use crate::{
    catalog::F,
    http::{Method, Request, fetch},
    menus::{self, Done},
    net,
    pages::{self, Act, Item},
    state::{self, ONLY, Seen, flag, id, list, me, number, quoted, short, shown, text, with, word},
    sunbird::plugin::{
        discord::Response,
        discord_write::WriteMethod,
        entities::{Body, Message},
        host,
        json::Value,
        log,
        messages::show_local,
        tweaks,
        types::Place,
        ui,
    },
};

fn option(key: &str) -> String {
    text(ONLY, key).trim().to_owned()
}

/// Asks the web, and gives back the status and the JSON that came.
async fn ask(method: Method, url: String, headers: &[(&str, &str)], body: Option<String>) -> Result<(u16, Option<Value>), String> {
    let mut all = vec![("User-Agent".to_owned(), "phoenix-commands/0.1".to_owned()), ("Accept".to_owned(), "application/json".to_owned())];
    all.extend(headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
    let answer = fetch(Request { method, url, headers: all, body: body.map(String::into_bytes) }).await.map_err(|why| format!("No answer: {why:?}"))?;
    Ok((answer.status, Value::parse(&String::from_utf8_lossy(&answer.body))))
}

async fn get(url: String, headers: &[(&str, &str)]) -> Result<Value, String> {
    match ask(Method::Get, url, headers, None).await? {
        (200..=299, Some(json)) => Ok(json),
        (200..=299, None) => Err("It answered with something else than JSON".to_owned()),
        (status, _) => Err(format!("It answered {status}")),
    }
}

/// The value at a path of keys, where a number is a place in a list.
fn at(json: &Value, path: &str) -> Option<Value> {
    let mut parts = path.split('/');
    let first = |json: &Value, part: &str| match part.parse::<usize>() {
        Ok(nth) => json.items().into_iter().nth(nth),
        Err(_) => json.get(part),
    };
    let mut now = first(json, parts.next()?)?;
    for part in parts {
        now = first(&now, part)?;
    }
    Some(now)
}

fn string(json: &Value, path: &str) -> Option<String> {
    at(json, path)?.text().filter(|text| !text.trim().is_empty())
}

fn amount(json: &Value, path: &str) -> Option<f64> {
    at(json, path)?.number()
}

/// The address of one's own server, `https` unless it says otherwise.
fn server(typed: &str) -> String {
    let typed = typed.trim().trim_end_matches('/');
    if typed.starts_with("http://") || typed.starts_with("https://") { typed.to_owned() } else { format!("https://{typed}") }
}

// Activities.

/// What plays now.
#[derive(Default, Clone)]
struct Now {
    app: &'static str,
    /// Discord's number for it: 0 playing, 2 listening, 3 watching.
    kind: u8,
    name: String,
    details: String,
    state: Option<String>,
    image: Option<String>,
    image_text: Option<String>,
    small: Option<(&'static str, &'static str)>,
    /// Where it is and how long it takes, in milliseconds.
    position: Option<(f64, Option<f64>)>,
    links: Vec<(String, String)>,
    /// Links on the title, the artist and the picture.
    urls: [Option<String>; 3],
    /// What the member list shows: 0 the name, 1 the state, 2 the details.
    display: Option<u8>,
}

/// Discord refuses texts of one letter or more than 128.
fn fit(text: &str) -> String {
    let text = short(text.trim(), 120);
    if text.chars().count() < 2 { format!("{text}\u{2800}\u{2800}") } else { text }
}

/// What starts and ends when, rounded so that asking again doesn't change it.
fn times(now: &Now) -> Option<(u64, Option<u64>)> {
    let (position, length) = now.position?;
    let start = host::now().saturating_sub(position.max(0.0) as u64);
    Some((start, length.filter(|length| *length > 0.0).map(|length| start + length as u64)))
}

fn activity(now: &Now, times: Option<(u64, Option<u64>)>) -> String {
    let mut fields = vec![format!("\"type\":{}", now.kind), format!("\"name\":{}", quoted(&fit(&now.name))), format!("\"details\":{}", quoted(&fit(&now.details)))];
    let mut add = |key: &str, value: &Option<String>| {
        if let Some(value) = value.as_ref().filter(|value| !value.trim().is_empty()) {
            fields.push(format!("\"{key}\":{}", quoted(value)));
        }
    };
    add("state", &now.state.as_deref().map(fit));
    add("details_url", &now.urls[0]);
    add("state_url", &now.urls[1]);
    if let Some(display) = now.display {
        fields.push(format!("\"status_display_type\":{display}"));
    }
    if let Some((start, end)) = times {
        fields.push(format!("\"timestamps\":{{\"start\":{start}{}}}", end.map(|end| format!(",\"end\":{end}")).unwrap_or_default()));
    }
    let mut assets = Vec::new();
    // Discord takes a picture's address of at most 300 letters.
    if let Some(image) = now.image.as_ref().filter(|image| image.len() <= 300) {
        assets.push(format!("\"large_image\":{}", quoted(image)));
        if let Some(text) = now.image_text.as_ref().filter(|text| !text.trim().is_empty()) {
            assets.push(format!("\"large_text\":{}", quoted(&fit(text))));
        }
        if let Some(url) = &now.urls[2] {
            assets.push(format!("\"large_url\":{}", quoted(url)));
        }
    }
    if let Some((image, text)) = now.small {
        assets.push(format!("\"small_image\":{},\"small_text\":{}", quoted(image), quoted(text)));
    }
    if !assets.is_empty() {
        fields.push(format!("\"assets\":{{{}}}", assets.join(",")));
    }
    if !now.links.is_empty() {
        let links: Vec<String> = now.links.iter().take(2).map(|(label, url)| format!("{{\"label\":{},\"url\":{}}}", quoted(label), quoted(url))).collect();
        fields.push(format!("\"buttons\":[{}]", links.join(",")));
    }
    format!("{{{}}}", fields.join(","))
}

/// Shows `now` as your activity, or takes the one before away.
fn show(now: Option<&Now>) {
    let Some(now) = now else {
        drop(with(|state| {
            state.view.remove("shown");
            state.held.take()
        }));
        return;
    };
    // The same song a few seconds off is the same song.
    const SLACK: u64 = 4000;
    let times = times(now);
    let same = activity(now, None);
    let known = with(|state| (state.view.get("shown").cloned(), state.view.get("shown_at").and_then(|at| at.parse::<u64>().ok())));
    let moved = match (known.1, times) {
        (Some(before), Some((start, _))) => before.abs_diff(start) > SLACK,
        (None, None) => false,
        _ => true,
    };
    if known.0.as_ref() == Some(&same) && !moved {
        return;
    }
    match tweaks::take(&format!("legalcord:activity:{}:{}", now.app, activity(now, times))) {
        Ok(held) => {
            // The old one goes after the new one has come, so that it doesn't blink.
            let old = with(|state| {
                state.view.insert("shown", same);
                match times {
                    Some((start, _)) => state.view.insert("shown_at", start.to_string()),
                    None => state.view.remove("shown_at"),
                };
                state.held.replace(Box::new(held))
            });
            drop(old);
        }
        Err(why) => trouble(&format!("{} needs Discord started with Legalcord ({why:?})", ONLY.key())),
    }
}

/// Tells of a problem once, until another comes.
fn trouble(what: &str) {
    if with(|state| state.view.insert("trouble", what.to_owned())).as_deref() != Some(what) {
        log::write(log::Level::Info, what);
        ui::toast(what);
    }
}

/// Asks what plays, every `16` seconds and right after the options change.
pub async fn beat() {
    const EVERY: u64 = 16_000;
    let now = host::now();
    let due = with(|state| match state.due.get(&ONLY) {
        Some(last) if now.saturating_sub(*last) < EVERY => false,
        _ => {
            state.due.insert(ONLY, now);
            true
        }
    });
    if !due {
        return;
    }
    #[cfg(plugin = "MusicRichPresence")]
    let playing = music().await;
    #[cfg(not(plugin = "MusicRichPresence"))]
    let playing = media().await;
    match playing {
        Ok(playing) => {
            with(|state| {
                state.view.remove("trouble");
                state.view.remove("failed");
            });
            show(playing.as_ref());
        }
        // A service that stumbles once doesn't take the song away.
        Err(why) if with(|state| state.held.is_some() && state.view.insert("failed", why.clone()).is_none()) => {}
        Err(why) => {
            show(None);
            trouble(&format!("{}: {why}", ONLY.key()));
        }
    }
}

/// The options changed.
pub fn again() {
    with(|state| {
        state.due.remove(&ONLY);
        for key in ["trouble", "login"] {
            state.view.remove(key);
        }
    });
}

struct Track {
    name: String,
    artist: String,
    album: String,
    /// Links to the song, the artist and the album.
    urls: [Option<String>; 3],
    image: Option<String>,
    service: Option<String>,
}

async fn music() -> Result<Option<Now>, String> {
    let user = option("user");
    if user.is_empty() {
        return Err("Write your user name in its options".to_owned());
    }
    let service = option("service");
    let (track, title, small, profile) = match service.as_str() {
        "lastfm" => (lastfm(&user).await?, "Last.fm", "lastfm-small", format!("https://www.last.fm/user/{}", words::encode(&user))),
        _ => {
            let own = service != "listenbrainz";
            if own && (option("api").is_empty() || option("site").is_empty()) {
                return Err("Write the addresses of your ListenBrainz server in its options".to_owned());
            }
            let (api, site) = if own { (server(&option("api")), server(&option("site"))) } else { ("https://api.listenbrainz.org".to_owned(), "https://listenbrainz.org".to_owned()) };
            (listenbrainz(&api, &site, &user).await?, "ListenBrainz", "listenbrainz-small", format!("{site}/user/{}", words::encode(&user)))
        }
    };
    let Some(track) = track else { return Ok(None) };
    let name = match option("name").as_str() {
        "artist-first" => format!("{} - {}", track.artist, track.name),
        "song-first" => format!("{} - {}", track.name, track.artist),
        "artist" => track.artist.clone(),
        "song" => track.name.clone(),
        "album" if !track.album.is_empty() => track.album.clone(),
        "service" if track.service.is_some() => track.service.clone().unwrap_or_default(),
        _ => text(ONLY, "custom").replace("{artist}", &track.artist).replace("{album}", &track.album).replace("{title}", &track.name),
    };
    let cover = track.image.filter(|image| flag(ONLY, "cover") && !image.contains("2a96cbd8b46e442fc41c2b86b821562f"));
    let mut links = Vec::new();
    if flag(ONLY, "profile") {
        links.push((format!("{title} Profile"), profile));
    }
    let clickable = flag(ONLY, "links");
    Ok(Some(Now {
        app: "1108588077900898414",
        kind: if flag(ONLY, "listening") { 2 } else { 0 },
        name: if name.trim().is_empty() { "some music".to_owned() } else { name },
        details: track.name,
        state: Some(track.artist),
        small: (flag(ONLY, "logo") && cover.is_some()).then_some((small, title)),
        image: cover.or_else(|| Some(if service == "lastfm" { "lastfm-large" } else { "listenbrainz-large" }.to_owned())),
        image_text: Some(track.album),
        links,
        urls: if clickable { track.urls } else { [None, None, None] },
        display: Some(match option("shown").as_str() { "artist" => 1, "track" => 2, _ => 0 }),
        position: None,
    }))
}

async fn lastfm(user: &str) -> Result<Option<Track>, String> {
    let key = option("key");
    if key.is_empty() {
        return Err("Last.fm needs an API key in its options. ListenBrainz doesn't".to_owned());
    }
    let url = format!("https://ws.audioscrobbler.com/2.0/?method=user.getrecenttracks&api_key={}&user={}&limit=1&format=json", words::encode(&key), words::encode(user));
    let (status, json) = ask(Method::Get, url, &[], None).await?;
    let json = json.ok_or_else(|| format!("Last.fm answered {status}"))?;
    if let Some(why) = string(&json, "message") {
        return Err(format!("Last.fm says: {why}"));
    }
    let Some(track) = at(&json, "recenttracks/track/0") else { return Ok(None) };
    if string(&track, "@attr/nowplaying").as_deref() != Some("true") {
        return Ok(None);
    }
    let (artist, album) = (string(&track, "artist/#text").unwrap_or_else(|| "Unknown".to_owned()), string(&track, "album/#text").unwrap_or_default());
    let page = format!("https://www.last.fm/music/{}", words::encode(&artist));
    let image = list(&track, "image").iter().find(|image| word(image, "size").as_deref() == Some("large")).and_then(|image| string(image, "#text"));
    Ok(Some(Track {
        name: string(&track, "name").unwrap_or_else(|| "Unknown".to_owned()),
        urls: [string(&track, "url"), Some(page.clone()), (!album.is_empty()).then(|| format!("{page}/{}", words::encode(&album)))],
        artist,
        album,
        image,
        service: None,
    }))
}

async fn listenbrainz(api: &str, site: &str, user: &str) -> Result<Option<Track>, String> {
    let json = get(format!("{api}/1/user/{}/playing-now", words::encode(user)), &[]).await.map_err(|why| format!("ListenBrainz: {why}"))?;
    let Some(track) = at(&json, "payload/listens/0/track_metadata") else { return Ok(None) };
    let more = |key: &str| string(&track, &format!("additional_info/{key}"));
    let page = |kind: &str, id: Option<String>| id.map(|id| format!("{site}/{kind}/{id}"));
    // Asked for once a song: the cover archive answers with a list of pictures.
    let release = more("release_mbid");
    let key = release.clone().unwrap_or_default();
    let known = with(|state| state.view.get("cover_of") == Some(&key));
    if !known {
        let found = match &release {
            Some(release) => get(format!("https://coverartarchive.org/release/{release}"), &[]).await.ok().and_then(|found| string(&found, "images/0/thumbnails/large")),
            None => None,
        };
        with(|state| {
            state.view.insert("cover_of", key);
            state.view.insert("cover", found.unwrap_or_default());
        });
    }
    Ok(Some(Track {
        name: string(&track, "track_name").unwrap_or_else(|| "Unknown".to_owned()),
        artist: string(&track, "artist_name").unwrap_or_else(|| "Unknown".to_owned()),
        album: string(&track, "release_name").unwrap_or_default(),
        urls: [page("track", more("recording_mbid")), page("artist", more("artist_mbids/0")), page("release", release)],
        image: with(|state| state.view.get("cover").cloned()).filter(|cover| !cover.is_empty()),
        service: more("music_service_name").or_else(|| more("submission_client")),
    }))
}

async fn statsfm(user: &str) -> Result<Option<Track>, String> {
    let json = get(format!("https://api.stats.fm/api/v1/users/{}/streams/current", words::encode(user)), &[]).await.map_err(|why| format!("stats.fm: {why}"))?;
    let Some(track) = at(&json, "item/track") else { return Ok(None) };
    Ok(Some(Track {
        name: string(&track, "name").unwrap_or_else(|| "Unknown".to_owned()),
        artist: string(&track, "artists/0/name").unwrap_or_else(|| "Unknown".to_owned()),
        album: string(&track, "albums/0/name").unwrap_or_default(),
        urls: [id(&track, "id").map(|id| format!("https://stats.fm/track/{id}")), None, None],
        image: string(&track, "albums/0/image"),
        service: Some("stats.fm".to_owned()),
    }))
}

/// `S01E02` and its name.
fn episode(season: Option<f64>, number: Option<f64>, name: &str) -> String {
    let mut out = String::new();
    if let Some(season) = season {
        out.push_str(&format!("S{season:02.0}"));
    }
    if let Some(number) = number {
        out.push_str(&format!("E{number:02.0}"));
    }
    match (out.is_empty(), name.is_empty()) {
        (true, _) => name.to_owned(),
        (false, true) => out,
        (false, false) => format!("{out} - {name}"),
    }
}

async fn media() -> Result<Option<Now>, String> {
    let service = option("service");
    if service == "statsfm" {
        let user = needs("user", "your user name")?;
        return Ok(statsfm(&user).await?.map(|track| Now {
            app: "1325126169179197500",
            kind: 2,
            name: "Stats.fm".to_owned(),
            details: track.name,
            state: Some(track.artist),
            image: track.image.filter(|_| flag(ONLY, "cover")).or_else(|| Some("statsfm-large".to_owned())),
            image_text: Some(track.album),
            links: track.urls[0].iter().map(|url| ("View Song".to_owned(), url.clone())).collect(),
            ..Now::default()
        }));
    }
    let found = match service.as_str() {
        "gensokyo" => gensokyo().await?,
        "jellyfin" => jellyfin().await?,
        "plex" => plex().await?,
        "navidrome" => navidrome().await?,
        "audiobookshelf" => audiobookshelf().await?,
        _ => tosu().await?,
    };
    let typed = option("server");
    let own = if typed.is_empty() { "none".to_owned() } else { server(&typed) };
    Ok(found.map(|mut now| {
        if flag(ONLY, "private") {
            now.details = match now.kind { 2 => "Listening to something", 3 => "Watching something", _ => "Playing something" }.to_owned();
            (now.state, now.image_text, now.image) = (None, None, None);
            now.name = now.name.split(": ").next().unwrap_or_default().to_owned();
        } else if !flag(ONLY, "cover") || (!flag(ONLY, "servercover") && now.image.as_ref().is_some_and(|image| image.starts_with(&own))) {
            now.image = None;
        }
        now
    }))
}

fn needs(key: &str, what: &str) -> Result<String, String> {
    let value = option(key);
    if value.is_empty() { Err(format!("Write {what} in its options")) } else { Ok(value) }
}

async fn gensokyo() -> Result<Option<Now>, String> {
    let json = get("https://gensokyoradio.net/api/station/playing/".to_owned(), &[]).await.map_err(|why| format!("Gensokyo Radio: {why}"))?;
    let Some(title) = string(&json, "SONGINFO/TITLE") else { return Ok(None) };
    let time = |key: &str| amount(&json, &format!("SONGTIMES/{key}")).map(|seconds| seconds * 1000.0);
    let now = host::now() as f64;
    Ok(Some(Now {
        app: "1253772057926303804",
        kind: 2,
        name: "Gensokyo Radio".to_owned(),
        details: title,
        state: string(&json, "SONGINFO/ARTIST"),
        image: Some(string(&json, "MISC/ALBUMART").map_or_else(|| "logo".to_owned(), |art| format!("https://gensokyoradio.net/images/albums/500/{art}"))),
        image_text: string(&json, "SONGINFO/ALBUM"),
        small: Some(("logo", "Gensokyo Radio")),
        position: time("SONGSTART").map(|start| (now - start, time("SONGEND").map(|end| end - start))),
        ..Now::default()
    }))
}

async fn jellyfin() -> Result<Option<Now>, String> {
    let (base, key, user) = (server(&needs("server", "your server's address")?), needs("secret", "an API key")?, needs("user", "your user id")?);
    let sessions = get(format!("{base}/Sessions"), &[("Authorization", &format!("MediaBrowser Token=\"{key}\""))]).await.map_err(|why| format!("Jellyfin: {why}"))?;
    let Some(session) = sessions.items().into_iter().find(|session| word(session, "UserId").as_deref() == Some(&user) && session.get("NowPlayingItem").is_some_and(|item| item.get("Id").is_some())) else { return Ok(None) };
    if at(&session, "PlayState/IsPaused").and_then(|paused| paused.boolean()) == Some(true) {
        return Ok(None);
    }
    let Some(item) = session.get("NowPlayingItem") else { return Ok(None) };
    let of = |key: &str| string(&item, key);
    let (name, kind, series) = (of("Name").unwrap_or_else(|| "Unknown".to_owned()), of("Type").unwrap_or_default(), of("SeriesName"));
    let year = amount(&item, "ProductionYear").map(|year| format!("({year:.0})"));
    let (details, state) = match (&series, kind.as_str()) {
        (Some(series), "Episode") => (series.clone(), Some(episode(amount(&item, "ParentIndexNumber"), amount(&item, "IndexNumber"), &name))),
        (_, "Audio") => (name.clone(), of("Artists/0").or_else(|| of("AlbumArtist"))),
        _ => (name.clone(), year),
    };
    let picture = if kind == "Episode" { of("SeriesId") } else { of("Id") };
    Ok(Some(Now {
        app: "1381368130164625469",
        kind: if kind == "Audio" { 2 } else { 3 },
        name: "Jellyfin".to_owned(),
        details,
        state,
        image: at(&item, "ImageTags/Primary").and(picture).map(|id| format!("{base}/Items/{id}/Images/Primary")),
        image_text: series.or_else(|| of("Album")),
        // Jellyfin counts in tenths of a microsecond.
        position: amount(&session, "PlayState/PositionTicks").map(|at| (at / 1e4, amount(&item, "RunTimeTicks").map(|ticks| ticks / 1e4))),
        ..Now::default()
    }))
}

async fn plex() -> Result<Option<Now>, String> {
    let (base, token, user) = (server(&needs("server", "your server's address")?), needs("secret", "your Plex token")?, needs("user", "your user name")?);
    let json = get(format!("{base}/status/sessions"), &[("X-Plex-Token", &token)]).await.map_err(|why| format!("Plex: {why}"))?;
    let all = at(&json, "MediaContainer/Metadata").map(|all| all.items()).unwrap_or_default();
    let mine = all.into_iter().find(|session| {
        string(session, "User/title").is_some_and(|name| name.eq_ignore_ascii_case(&user)) && string(session, "Player/state").as_deref() == Some("playing")
    });
    let Some(item) = mine else { return Ok(None) };
    let of = |key: &str| string(&item, key);
    let (name, kind) = (of("title").unwrap_or_else(|| "Unknown".to_owned()), of("type").unwrap_or_default());
    let (details, state) = match kind.as_str() {
        "episode" => (of("grandparentTitle").unwrap_or_else(|| name.clone()), Some(episode(amount(&item, "parentIndex"), amount(&item, "index"), &name))),
        "track" => (name, of("originalTitle").or_else(|| of("grandparentTitle"))),
        _ => (name, amount(&item, "year").map(|year| format!("({year:.0})"))),
    };
    Ok(Some(Now {
        app: "1571314810077843628",
        kind: if kind == "track" { 2 } else { 3 },
        name: "Plex".to_owned(),
        details,
        state,
        // A cover's address would have to hold your token, for everyone to see.
        image: Some("plex".to_owned()),
        image_text: of("parentTitle"),
        position: amount(&item, "viewOffset").map(|at| (at, amount(&item, "duration"))),
        ..Now::default()
    }))
}

async fn navidrome() -> Result<Option<Now>, String> {
    let (base, password, user) = (server(&needs("server", "your server's address")?), needs("secret", "your password")?, needs("user", "your user name")?);
    if !base.starts_with("https://") {
        return Err("Navidrome's address must start with https://".to_owned());
    }
    let salt = format!("{:016x}", state::rng().next());
    let token = words::md5(format!("{password}{salt}").as_bytes());
    let url = format!("{base}/rest/getNowPlaying?u={}&t={token}&s={salt}&v=1.12.0&c=legalcord&f=json", words::encode(&user));
    let json = get(url, &[]).await.map_err(|why| format!("Navidrome: {why}"))?;
    if let Some(why) = string(&json, "subsonic-response/error/message") {
        return Err(format!("Navidrome says: {why}"));
    }
    let all = at(&json, "subsonic-response/nowPlaying/entry").map(|all| all.items()).unwrap_or_default();
    let Some(track) = all.into_iter().find(|track| word(track, "username").is_some_and(|name| name.eq_ignore_ascii_case(&user))) else { return Ok(None) };
    if word(&track, "state").is_some_and(|state| state.eq_ignore_ascii_case("paused")) {
        return Ok(None);
    }
    let length = amount(&track, "duration").map(|seconds| seconds * 1000.0);
    let position = amount(&track, "positionMs").unwrap_or_else(|| amount(&track, "minutesAgo").unwrap_or(0.0) * 60_000.0);
    if length.is_some_and(|length| position > length) {
        return Ok(None);
    }
    Ok(Some(Now {
        app: "1470554657506984069",
        kind: 2,
        name: "Navidrome".to_owned(),
        details: string(&track, "title").unwrap_or_else(|| "Unknown".to_owned()),
        state: string(&track, "artist"),
        image_text: string(&track, "album"),
        // Without a position it is only known to the minute, which would jump about.
        position: amount(&track, "positionMs").map(|at| (at, length)),
        ..Now::default()
    }))
}

async fn audiobookshelf() -> Result<Option<Now>, String> {
    let base = server(&needs("server", "your server's address")?);
    let token = match with(|state| state.view.get("login").cloned()) {
        Some(token) => token,
        None => {
            let (user, password) = (needs("user", "your user name")?, needs("secret", "your password")?);
            let body = format!("{{\"username\":{},\"password\":{}}}", quoted(&user), quoted(&password));
            let (status, json) = ask(Method::Post, format!("{base}/login"), &[("Content-Type", "application/json")], Some(body)).await?;
            let token = json.and_then(|json| string(&json, "user/token")).ok_or_else(|| format!("Audiobookshelf answered {status} to your name and password"))?;
            with(|state| state.view.insert("login", token.clone()));
            token
        }
    };
    let (status, json) = ask(Method::Get, format!("{base}/api/me/listening-sessions"), &[("Authorization", &format!("Bearer {token}"))], None).await?;
    if status == 401 {
        with(|state| state.view.remove("login"));
        return Ok(None);
    }
    let sessions = json.map(|json| list(&json, "sessions")).unwrap_or_default();
    let now = host::now() as f64;
    let Some(session) = sessions.into_iter().find(|session| amount(session, "updatedAt").is_some_and(|at| now - at < 30_000.0)) else { return Ok(None) };
    let of = |key: &str| string(&session, &format!("mediaMetadata/{key}"));
    let (author, series) = (of("author").or_else(|| of("publisher")).or_else(|| string(&session, "displayAuthor")), of("series/0/name"));
    Ok(Some(Now {
        app: "1381423044907503636",
        kind: 2,
        name: "Audiobookshelf".to_owned(),
        details: of("title").unwrap_or_else(|| "Unknown".to_owned()),
        state: match (&series, &author) {
            (Some(series), Some(author)) => Some(format!("{series} \u{2022} {author}")),
            _ => author.clone(),
        },
        image: Some(string(&session, "libraryItemId").map_or_else(|| "audiobookshelf".to_owned(), |id| format!("{base}/api/items/{id}/cover"))),
        image_text: series.or(author),
        position: amount(&session, "currentTime").map(|at| (at * 1000.0, amount(&session, "duration").map(|length| length * 1000.0))),
        ..Now::default()
    }))
}

async fn tosu() -> Result<Option<Now>, String> {
    let typed = option("server");
    let base = if typed.is_empty() { "http://127.0.0.1:24050".to_owned() } else { server(&typed) };
    // Without tosu running there is nothing to show, which is no problem to tell of.
    let Ok(json) = get(format!("{base}/json/v2"), &[]).await else { return Ok(None) };
    let of = |path: &str| string(&json, path);
    let Some(state) = amount(&json, "state/number") else { return Ok(None) };
    let song = format!("{} - {} [{}]", of("beatmap/artist").unwrap_or_default(), of("beatmap/title").unwrap_or_default(), of("beatmap/version").unwrap_or_default());
    let mode = match amount(&json, "profile/mode/number").unwrap_or(0.0) as u8 {
        1 => ("373370519891738624", "osu!taiko"),
        2 => ("373370543161999361", "osu!catch"),
        3 => ("373370588703621136", "osu!mania"),
        _ => ("373370493127884800", "osu!"),
    };
    let score = || {
        let mut parts = Vec::new();
        parts.extend(of("play/mods/name").map(|mods| format!("+{mods}")));
        parts.extend(amount(&json, "play/accuracy").map(|accuracy| format!("{accuracy:.2}%")));
        parts.extend(amount(&json, "play/combo/current").map(|combo| format!("{combo:.0}x")));
        parts.extend(amount(&json, "play/pp/current").map(|pp| format!("{pp:.0}pp")));
        parts.join(" | ")
    };
    // osu!'s own numbers for where the player is.
    let (details, state) = match state as i64 {
        2 => (song, Some(score())),
        7 => (song, Some("Looking at a result".to_owned())),
        1 | 4 => (song, Some("Editing a beatmap".to_owned())),
        5 | 13 => (song, Some("Choosing a song".to_owned())),
        11 | 12 => ("In multiplayer".to_owned(), None),
        _ => ("Idle".to_owned(), None),
    };
    Ok(Some(Now {
        app: "367827983903490050",
        name: "osu!".to_owned(),
        details,
        state,
        image: id(&json.get("beatmap").unwrap_or(json), "set").filter(|set| *set > 0).map(|set| format!("https://assets.ppy.sh/beatmaps/{set}/covers/list@2x.jpg")),
        small: Some(mode),
        ..Now::default()
    }))
}

// Other programs.

/// The first video of a message on Discord's own servers.
pub fn video(message: &Message) -> Option<String> {
    const ENDS: &[&str] = &[".mp4", ".m4v", ".webm", ".mov", ".mkv", ".ogv", ".avi"];
    const HOSTS: &[&str] = &["cdn.discordapp.com", "media.discordapp.net", "images-ext-1.discordapp.net", "images-ext-2.discordapp.net"];
    let ours = |url: &String| url.starts_with("https://") && reading::host(url).is_some_and(|host| HOSTS.contains(&host.as_str()));
    let film = |url: &str| ENDS.iter().any(|end| url.split('?').next().unwrap_or_default().to_ascii_lowercase().ends_with(end));
    let attached = message.attachments().into_iter().filter(|file| file.content_type().is_some_and(|kind| kind.starts_with("video/")) || file.url().is_some_and(|url| film(&url))).find_map(|file| file.url().filter(ours));
    attached.or_else(|| {
        let shown = message.embeds().into_iter().filter_map(|embed| embed.video()).flat_map(|video| [video.url(), video.proxy_url()]);
        shown.flatten().find(|url| ours(url) && film(url))
    })
}

/// Asks the runtime for something it does once.
fn once(ask: &str, missing: &str) -> Done {
    use ui::UiError;
    match tweaks::take(&format!("legalcord:{ask}")) {
        Ok(_) => Ok(()),
        Err(UiError::Failed) => Err(missing.to_owned()),
        Err(_) => Err(format!("{} needs Discord started with Legalcord", ONLY.key())),
    }
}

pub fn mpv(message: &Message) -> Done {
    let url = video(message).ok_or("There is no video of Discord's in it")?;
    once(&format!("mpv:{url}"), "mpv isn't installed, or Windows can't find it. It has to be in your PATH")
}

pub fn pip(message: &Message) -> Done {
    let url = video(message).ok_or("There is no video of Discord's in it")?;
    once(&format!("pip:{url}"), "mpv isn't installed, or Windows can't find it. It has to be in your PATH")
}

pub fn private() -> Done {
    once(&format!("private:{}:{}", option("browser"), option("engine")), "That browser isn't installed. Choose another one in the options")
}

/// Shows a notification in XSOverlay.
fn overlay(title: &str, said: &str, icon: Option<&str>) {
    let timeout = number(ONLY, "seconds").clamp(1.0, 60.0);
    // Longer ones stay longer, and are taller, as the original has it.
    let (timeout, height) = match said.chars().count() {
        0..=100 => (timeout, 100),
        101..=200 => (timeout + 1.0, 150),
        201..=300 => (timeout + 2.0, 200),
        _ => (timeout + 3.0, 250),
    };
    let share = |key: &str| number(ONLY, key).clamp(0.0, 100.0) / 100.0;
    let notice = format!(
        "{{\"messageType\":1,\"type\":1,\"timeout\":{timeout},\"height\":{height},\"opacity\":{},\"volume\":{},\"audioPath\":\"default\",\"title\":{},\"content\":{},\"useBase64Icon\":{},\"icon\":{},\"sourceApp\":\"Legalcord\"}}",
        share("opacity"), share("volume"), quoted(title), quoted(said), icon.is_some(), quoted(icon.unwrap_or("default")),
    );
    if let Err(why) = once(&format!("xsoverlay:{notice}"), "XSOverlay can't be reached") {
        trouble(&why);
    }
}

/// A message that Discord would tell you of, more or less.
pub async fn vr(seen: &Seen, mentioned: bool) {
    let group = seen.guild.is_none() && state::channel(seen.channel).await.1 == 3;
    let wanted = match (seen.guild, group) {
        (Some(_), _) => mentioned && flag(ONLY, "servers"),
        (None, true) => flag(ONLY, "groups"),
        (None, false) => flag(ONLY, "dms"),
    };
    if !wanted || (seen.bot && !flag(ONLY, "bots")) {
        return;
    }
    let title = match seen.guild {
        Some(guild) => format!("{} ({}, #{})", seen.name, state::guild_name(guild).await, state::channel(seen.channel).await.0),
        None if group => format!("{} ({})", seen.name, state::channel(seen.channel).await.0),
        None => seen.name.clone(),
    };
    let said = if seen.text.is_empty() { "sent something without text".to_owned() } else { short(&seen.text, 500) };
    let picture = net::avatar(seen.author, None, 64).await.ok().filter(|picture| picture.len() < 30_000).map(|picture| reading::base64(&picture));
    overlay(&title, &said, picture.as_deref());
}

/// Someone calls you.
pub async fn rings(json: &Value) {
    let ringing = list(json, "ringing").iter().any(|who| who.unsigned().or_else(|| who.text()?.parse().ok()) == Some(me()));
    let Some(channel) = id(json, "channel_id").filter(|_| flag(ONLY, "calls")) else { return };
    // Told once a call, not with each person who joins.
    let new = with(|state| {
        if !ringing {
            state.heard.remove(&channel);
        }
        ringing && state.heard.insert(channel)
    });
    if new {
        let name = state::channel(channel).await.0;
        overlay("Incoming call", &if name.is_empty() { "Someone is calling you...".to_owned() } else { format!("{name} is calling you...") }, None);
    }
}

// An AI.

pub async fn answer(message: &Message, channel: u64) -> Done {
    let (url, key, model) = (option("endpoint"), option("key"), option("model"));
    if key.is_empty() || url.is_empty() || model.is_empty() {
        return Err("Write your AI service's key, address and model in TriviaAI's options first".to_owned());
    }
    let local = ["http://127.0.0.1", "http://localhost"].iter().any(|start| url.starts_with(start));
    if !url.starts_with("https://") && !local {
        return Err("The AI service's address must start with https://".to_owned());
    }
    let at = message.id().ok_or("That message can't be read")?;
    let mut asked = Vec::new();
    let before = number(ONLY, "context").clamp(0.0, 50.0) as u32;
    if before > 0 {
        asked = net::read(&format!("/channels/{channel}/messages?limit={before}&before={at}")).await?.items();
        asked.reverse();
    }
    asked.push(message.json());
    let mut turns = vec![format!("{{\"role\":\"system\",\"content\":{}}}", quoted(&text(ONLY, "prompt")))];
    turns.extend(asked.iter().filter_map(turn));
    if turns.len() < 2 {
        return Err("There is nothing in it to ask about".to_owned());
    }
    ui::toast("Asking the AI…");
    let body = format!("{{\"model\":{},\"max_tokens\":{},\"messages\":[{}]}}", quoted(&model), number(ONLY, "tokens").clamp(1.0, 32_000.0) as u32, turns.join(","));
    let (status, json) = ask(Method::Post, url, &[("Content-Type", "application/json"), ("Authorization", &format!("Bearer {key}"))], Some(body)).await?;
    let said = json.as_ref().and_then(|json| string(json, "choices/0/message/content"));
    let Some(said) = said else {
        let why = json.and_then(|json| string(&json, "error/message")).unwrap_or_else(|| format!("it answered {status}"));
        return Err(format!("The AI gave no answer: {}", short(&why, 200)));
    };
    match option("mode").as_str() {
        "reply" => {
            let body = format!("{{\"content\":{},\"message_reference\":{{\"channel_id\":\"{channel}\",\"message_id\":\"{at}\"}}}}", quoted(&short(&said, 1990)));
            net::write(WriteMethod::Post, format!("/channels/{channel}/messages"), Some(body)).await?;
        }
        "local" => {
            let place = Place { channel: Some(channel), guild: ui::current_place().guild };
            let shown = show_local(place, &short(&said, 1990), "TriviaAI").ok_or("The answer can't be shown here")?;
            // It stays for as long as the plugin is on.
            with(|state| state.hooks.push(Box::new(shown)));
        }
        _ => ui::insert_composer(&said).map_err(|_| "Open a chat to put the answer in")?,
    }
    Ok(())
}

/// One message as the AI gets it.
fn turn(message: &Value) -> Option<String> {
    let author = message.get("author");
    let mine = author.as_ref().and_then(|author| id(author, "id")) == Some(me());
    let mut said = word(message, "content").unwrap_or_default();
    let mut pictures: Vec<String> = Vec::new();
    for file in list(message, "attachments") {
        if word(&file, "content_type").is_some_and(|kind| kind.starts_with("image/")) {
            pictures.extend(word(&file, "url"));
        }
    }
    for embed in list(message, "embeds") {
        for part in ["author/name", "title", "description"] {
            if let Some(part) = string(&embed, part) {
                said.push_str(&format!("\n{part}"));
            }
        }
        for field in list(&embed, "fields") {
            said.push_str(&format!("\n{}: {}", word(&field, "name").unwrap_or_default(), word(&field, "value").unwrap_or_default()));
        }
        pictures.extend(string(&embed, "image/url"));
    }
    let said = said.trim();
    if !flag(ONLY, "images") {
        pictures.clear();
    }
    if said.is_empty() && pictures.is_empty() {
        return None;
    }
    let name = author.and_then(|author| shown(&author)).filter(|_| !mine && flag(ONLY, "names"));
    let said = name.map_or_else(|| said.to_owned(), |name| format!("{name}: {said}"));
    if pictures.is_empty() {
        return Some(format!("{{\"role\":\"user\",\"content\":{}}}", quoted(&said)));
    }
    let mut parts = vec![format!("{{\"type\":\"text\",\"text\":{}}}", quoted(&said))];
    parts.extend(pictures.iter().take(4).map(|url| format!("{{\"type\":\"image_url\",\"image_url\":{{\"url\":{}}}}}", quoted(url))));
    Some(format!("{{\"role\":\"user\",\"content\":[{}]}}", parts.join(",")))
}

// Badges.

/// Each badge Illegalcord offers: its id, its name and its picture.
const BADGES: &[(&str, &str, &str)] = &[
    ("staff", "Discord Staff", "5e74e9b61934fc1f67c65515d1f7e60d"),
    ("premium", "Nitro Subscriber", "2ba85e8026a8614b640c2837bcdfe21b"),
    ("premium_tenure_1_month_v2", "Nitro Bronze (1 month)", "4f33c4a9c64ce221936bd256c356f91f"),
    ("premium_tenure_3_month_v2", "Nitro Silver (3 months)", "4514fab914bdbfb4ad2fa23df76121a6"),
    ("premium_tenure_6_month_v2", "Nitro Gold (6 months)", "2895086c18d5531d499862e41d1155a6"),
    ("premium_tenure_12_month_v2", "Nitro Platinum (1 year)", "0334688279c8359120922938dcb1d6f8"),
    ("premium_tenure_24_month_v2", "Nitro Diamond (2 years)", "0d61871f72bb9a33a7ae568c1fb4f20a"),
    ("premium_tenure_36_month_v2", "Nitro Emerald (3 years)", "11e2d339068b55d3a506cff34d3780f3"),
    ("premium_tenure_60_month_v2", "Nitro Ruby (5 years)", "cd5e2cfd9d7f27a8cdcd3e8a8d5dc9f4"),
    ("premium_tenure_72_month_v2", "Nitro Opal (6+ years)", "5b154df19c53dce2af92c9b61e6be5e2"),
    ("partner", "Partnered Server Owner", "3f9748e53446a137a052f3454e2de41e"),
    ("certified_moderator", "Moderator Programs Alumni", "fee1624003e2fee35cb398e125dc479b"),
    ("hypesquad", "HypeSquad Events", "bf01d1073931f921909045f3a39fd264"),
    ("hypesquad_house_1", "HypeSquad Bravery", "8a88d63823d8a71cd5e390baa45efa02"),
    ("hypesquad_house_2", "HypeSquad Brilliance", "011940fd013da3f7fb926e4a1cd2e618"),
    ("hypesquad_house_3", "HypeSquad Balance", "3aa41de486fa12454c3761e8e223442e"),
    ("bug_hunter_level_1", "Discord Bug Hunter", "2717692c7dca7289b35297368a940dd0"),
    ("bug_hunter_level_2", "Discord Bug Hunter Gold", "848f79194d4be5ff5f81505cbd0ce1e6"),
    ("active_developer", "Active Developer", "6bdc42827a38498929a4920da12695d9"),
    ("verified_developer", "Early Verified Bot Developer", "6df5892e0f35b051f8b61eace34f4967"),
    ("early_supporter", "Early Supporter", "7060786766c9c840eb3019e725d2b358"),
    ("guild_booster_lvl1", "Server Boost 1 Month", "51040c70d4f20a921ad6674ff86fc95c"),
    ("guild_booster_lvl2", "Server Boost 2 Months", "0e4080d1d333bc7ad29ef6528b6f2fb7"),
    ("guild_booster_lvl3", "Server Boost 3 Months", "72bed924410c304dbe3d00a6e593ff59"),
    ("guild_booster_lvl4", "Server Boost 6 Months", "df199d2050d3ed4ebf84d64ae83989f8"),
    ("guild_booster_lvl5", "Server Boost 9 Months", "996b3e870e8a22ce519b3a50e6bdd52f"),
    ("guild_booster_lvl6", "Server Boost 12 Months", "991c9f39ee33d7537d9f408c3e53141e"),
    ("guild_booster_lvl7", "Server Boost 15 Months", "cb3ae83c15e970e8f3d410bc62cb8b99"),
    ("guild_booster_lvl8", "Server Boost 18 Months", "7142225d31238f6387d9f09efaa02759"),
    ("guild_booster_lvl9", "Server Boost 24 Months", "ec92202290b48d0879b7413d2dde3bab"),
    ("legacy_username", "Legacy Username", "6de6d34650760ba5551a79732e98ed60"),
    ("quest_completed", "Quest Completer", "7d9ae358c8c5e118768335dbe68b4fb8"),
    ("bot_commands", "Supports Commands", "6f9e37f9029ff57aef81db857890005e"),
    ("automod", "Uses AutoMod", "f2459b691ac7453ed6039bbcfaccbfcd"),
    ("application_guild_subscription", "Server Subscription", "d2010c413a8da2208b7e4311042a4b9d"),
    ("orb_profile_badge", "Orbs", "83d8a1eb09a8d64e59233eec5d4d5c2d"),
];
const HIDE_OWN: &str = "-";

/// The badges chosen for `user`, by id.
fn chosen(user: u64) -> Vec<String> {
    let kept = state::kept("badges").and_then(|kept| word(&kept, &user.to_string())).unwrap_or_default();
    kept.split(',').filter(|badge| !badge.is_empty()).map(str::to_owned).collect()
}

/// Lists the badges to add to someone's profile or take off it.
pub fn badges(user: u64) {
    let now = chosen(user);
    let on = |badge: &str| now.iter().any(|known| known == badge);
    let switch = |label: &str, badge: &str| Item::Switch(label.to_owned(), on(badge), Act::Tab("badge", format!("{user}:{badge}")));
    let mut items = vec![
        Item::Line("Only you see these. Open their profile again after a change.".to_owned()),
        Item::Buttons(vec![("Reset", false, Act::Tab("badge", format!("{user}:")))]),
        switch("Hide the badges they really have", HIDE_OWN),
    ];
    items.extend(BADGES.iter().map(|(badge, name, _)| switch(name, badge)));
    pages::open("Badges", items);
}

fn set_badge(arg: &str) {
    let Some((user, badge)) = arg.split_once(':') else { return };
    let Ok(user) = user.parse::<u64>() else { return };
    let mut now = chosen(user);
    if badge.is_empty() {
        now.clear();
    } else if !now.iter().any(|known| known == badge) {
        now.push(badge.to_owned());
    } else {
        now.retain(|known| known != badge);
    }
    let kept = state::kept("badges").unwrap_or_else(|| Value::parse("{}").expect("valid"));
    if now.is_empty() {
        kept.remove(&user.to_string());
    } else {
        kept.set(&user.to_string(), &quoted(&now.join(",")));
    }
    state::keep("badges", &kept.to_text());
    if badge.is_empty() {
        pages::close();
        ui::toast("Their own badges are back");
    }
}

/// A profile with the badges you chose for them.
pub fn wear(status: u16, body: &Body) -> Option<Response> {
    let json = body.json().filter(|_| (200..300).contains(&status))?;
    let now = chosen(json.get("user").and_then(|user| id(&user, "id"))?);
    if now.is_empty() {
        return None;
    }
    let own = list(&json, "badges");
    let mut all: Vec<String> = if now.iter().any(|badge| badge == HIDE_OWN) { vec![] } else { own.iter().map(Value::to_text).collect() };
    for (badge, name, icon) in BADGES.iter().filter(|(badge, ..)| now.iter().any(|known| known == badge)) {
        if all.len() < own.len() || !own.iter().any(|own| word(own, "id").as_deref() == Some(badge)) || now.iter().any(|badge| badge == HIDE_OWN) {
            all.push(format!("{{\"id\":\"{badge}\",\"description\":{},\"icon\":\"{icon}\"}}", quoted(name)));
        }
    }
    json.set("badges", &format!("[{}]", all.join(",")));
    Some(Response { status, body: json.to_text() })
}

// LINE's stickers.

/// The number of a sticker pack in a link to LINE's store, or on its own.
fn pack(typed: &str) -> Option<u64> {
    let typed = typed.trim();
    let number = match typed.split_once("store.line.me/stickershop/product/") {
        Some((_, rest)) => rest.split(['/', '?']).next()?,
        None => typed,
    };
    number.parse().ok()
}

fn packs() -> Vec<(u64, String, Vec<u64>)> {
    let kept = state::kept("packs").map(|kept| kept.items()).unwrap_or_default();
    kept.iter().filter_map(|pack| Some((id(pack, "id")?, word(pack, "name")?, list(pack, "stickers").iter().filter_map(Value::unsigned).collect()))).collect()
}

fn keep_packs(all: &[(u64, String, Vec<u64>)]) {
    let all: Vec<String> = all.iter().map(|(id, name, stickers)| {
        let stickers: Vec<String> = stickers.iter().map(u64::to_string).collect();
        format!("{{\"id\":{id},\"name\":{},\"stickers\":[{}]}}", quoted(name), stickers.join(","))
    }).collect();
    state::keep("packs", &format!("[{}]", all.join(",")));
}

pub async fn add_pack(typed: &str) -> Result<String, String> {
    let number = pack(typed).ok_or("Give a link like https://store.line.me/stickershop/product/1252985/en")?;
    let mut all = packs();
    if all.iter().any(|(known, ..)| *known == number) {
        return Err("You have that pack already. /stickers shows it".to_owned());
    }
    let page = net::download(&format!("https://store.line.me/stickershop/product/{number}/en")).await?;
    let (name, stickers) = reading::line_pack(&String::from_utf8_lossy(&page)).ok_or("LINE's store has no stickers there. Some packs are sold in some countries only")?;
    let told = format!("Added {name} with {} stickers. /stickers shows them.", stickers.len());
    all.push((number, name, stickers));
    keep_packs(&all);
    Ok(told)
}

fn sticker_url(sticker: u64) -> String {
    format!("https://stickershop.line-scdn.net/stickershop/v1/sticker/{sticker}/android/sticker.png")
}

/// Your packs, or the stickers of the one you opened.
pub fn stickers(open: Option<u64>) {
    let all = packs();
    let open = open.or_else(|| Some(all.first()?.0));
    let mut items = vec![Item::Type { initial: String::new(), hint: "A pack's link from store.line.me, then Enter", act: Act::Tab("pack", String::new()) }];
    if all.is_empty() {
        items.push(Item::Line("No packs yet. Find one at store.line.me and paste its link above.".to_owned()));
    }
    for (number, name, _) in all.iter().filter(|(number, ..)| Some(*number) != open) {
        items.push(Item::Row(name.clone(), vec![("Open", Act::Tab("open-pack", number.to_string()))]));
    }
    if let Some((number, name, stickers)) = all.iter().find(|(number, ..)| Some(*number) == open) {
        items.push(Item::Heading(name.clone()));
        items.push(Item::Buttons(vec![("Remove Pack", true, Act::Tab("drop-pack", number.to_string()))]));
        items.push(Item::Pictures(stickers.iter().map(|sticker| (sticker_url(*sticker), "Send", Act::Tab("sticker", sticker.to_string()))).collect()));
    }
    pages::open("Stickers", items);
}

/// Something pressed on one of the pages above.
pub async fn act(what: &str, arg: String, typed: Option<String>) -> Done {
    match what {
        #[cfg(plugin = "BadgeSelector")]
        "badge" => set_badge(&arg),
        #[cfg(plugin = "MoreStickers")]
        "pack" => {
            ui::toast(&add_pack(&typed.unwrap_or_default()).await?);
            stickers(packs().last().map(|(number, ..)| *number));
        }
        #[cfg(plugin = "MoreStickers")]
        "open-pack" => stickers(arg.parse().ok()),
        #[cfg(plugin = "MoreStickers")]
        "drop-pack" => {
            let mut all = packs();
            all.retain(|(number, ..)| number.to_string() != arg);
            keep_packs(&all);
            stickers(None);
        }
        #[cfg(plugin = "MoreStickers")]
        "sticker" => {
            let channel = ui::current_place().channel.ok_or("Open a chat first")?;
            let picture = net::download(&sticker_url(arg.parse().map_err(|_| "There is no such sticker")?)).await?;
            net::post_file(channel, "sticker.png", picture).await?;
            pages::close();
        }
        _ => {}
    }
    Ok(())
}

// Files sent elsewhere.

/// A web form with `fields` and one file: what kind of form it says it is, and the form.
fn form(fields: &[(&str, &str)], part: &str, name: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    const EDGE: &str = "legalcord-5d0c1f7e9b3a4826";
    let mut body = String::new();
    for (key, value) in fields {
        body.push_str(&format!("--{EDGE}\r\nContent-Disposition: form-data; name=\"{key}\"\r\n\r\n{value}\r\n"));
    }
    let name: String = name.chars().filter(|c| !c.is_control() && !matches!(c, '"' | '\\' | '/')).collect();
    body.push_str(&format!("--{EDGE}\r\nContent-Disposition: form-data; name=\"{part}\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"));
    let mut body = body.into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{EDGE}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={EDGE}"), body)
}

/// Posts a form with a file, and gives back what came.
async fn hand_in(url: &str, headers: &[(&str, &str)], (kind, body): (String, Vec<u8>)) -> Result<String, String> {
    let mut all = vec![("User-Agent".to_owned(), "phoenix-commands/0.1".to_owned()), ("Content-Type".to_owned(), kind)];
    all.extend(headers.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
    let answer = fetch(Request { method: Method::Post, url: url.to_owned(), headers: all, body: Some(body) }).await.map_err(|why| format!("No answer: {why:?}"))?;
    let said = String::from_utf8_lossy(&answer.body).trim().to_owned();
    if (200..300).contains(&answer.status) { Ok(said) } else { Err(format!("It answered {}: {}", answer.status, short(&said, 150))) }
}

async fn host_file(name: &str, bytes: &[u8]) -> Result<String, String> {
    let (service, key) = (option("service"), option("key"));
    if matches!(service.as_str(), "zipline" | "nest" | "ezhost") && key.is_empty() {
        return Err("Write that file host's token or key in FileUpload's options first".to_owned());
    }
    let found = |said: String, path: &str| Value::parse(&said).and_then(|json| string(&json, path));
    let url = match service.as_str() {
        "catbox" => Some(hand_in("https://catbox.moe/user/api.php", &[], form(&[("reqtype", "fileupload")], "fileToUpload", name, bytes)).await?),
        "0x0" => Some(hand_in("https://0x0.st", &[], form(&[], "file", name, bytes)).await?),
        "tmpfiles" => found(hand_in("https://tmpfiles.org/api/v1/upload", &[], form(&[], "file", name, bytes)).await?, "data/url")
            .map(|url| if url.contains("/dl/") { url } else { url.replacen("tmpfiles.org/", "tmpfiles.org/dl/", 1) }),
        "zipline" => {
            let server = server(&option("server"));
            if !server.starts_with("https://") || server == "https://" {
                return Err("Write your Zipline server's address in the options, starting with https://".to_owned());
            }
            found(hand_in(&format!("{server}/api/upload"), &[("Authorization", &key)], form(&[], "file", name, bytes)).await?, "files/0/url")
        }
        "nest" => found(hand_in("https://nest.rip/api/files/upload", &[("Authorization", &key)], form(&[], "file", name, bytes)).await?, "fileURL"),
        "ezhost" => {
            let said = hand_in("https://api.e-z.host/files", &[("key", &key)], form(&[], "file", name, bytes)).await?;
            found(said.clone(), "imageUrl").or_else(|| found(said, "rawUrl"))
        }
        _ => Some(hand_in("https://litterbox.catbox.moe/resources/internals/api.php", &[], form(&[("reqtype", "fileupload"), ("time", &option("time"))], "fileToUpload", name, bytes)).await?),
    };
    url.filter(|url| url.starts_with("https://") && !url.contains(char::is_whitespace)).ok_or_else(|| "The file host gave no link".to_owned())
}

pub async fn upload(message: &Message) -> Done {
    let files: Vec<(String, String)> = message.attachments().into_iter().filter_map(|file| Some((file.filename()?, file.url()?))).collect();
    let mut links = Vec::new();
    ui::toast("Uploading…");
    for (name, url) in files {
        links.push(host_file(&name, &net::download(&url).await?).await?);
    }
    if links.is_empty() {
        return Err("There is no file in it".to_owned());
    }
    let links = links.join("\n");
    ui::copy(&links);
    if flag(ONLY, "insert") {
        ui::insert_composer(&links).map_err(|_| "The links are copied, but no chat is open to put them in")?;
    }
    ui::toast("Uploaded. The link is copied");
    Ok(())
}

/// A message's recording: its name and address.
pub fn recording(message: &Message) -> Option<(String, String)> {
    message.attachments().into_iter().find(|file| file.content_type().is_some_and(|kind| kind.starts_with("audio/"))).and_then(|file| Some((file.filename()?, file.url()?)))
}

pub async fn transcribe(message: &Message, at: u64) -> Done {
    let (url, key, model, language) = (option("endpoint"), option("key"), option("model"), option("language"));
    let local = ["http://127.0.0.1:", "http://localhost:"].iter().any(|start| url.starts_with(start));
    if !url.starts_with("https://") && !local {
        return Err("The speech service's address must start with https://".to_owned());
    }
    if key.is_empty() && !local {
        return Err("Write the speech service's key in VoiceMessageTranscriber's options first".to_owned());
    }
    let (name, file) = recording(message).ok_or("There is no recording in it")?;
    ui::toast("Listening…");
    let bytes = net::download(&file).await?;
    let mut fields = vec![("response_format", "json"), ("model", model.as_str())];
    if !language.is_empty() {
        fields.push(("language", &language));
    }
    let bearer = format!("Bearer {key}");
    let headers: &[(&str, &str)] = if key.is_empty() { &[] } else { &[("Authorization", &bearer)] };
    let said = hand_in(&url, headers, form(&fields, "file", &name, &bytes)).await?;
    let said = Value::parse(&said).and_then(|json| string(&json, "text")).ok_or("It heard no words")?;
    state::note(ONLY, at, Some(short(said.trim(), 1500)));
    Ok(())
}

// Windows.

pub fn card() -> Done {
    once(&format!("gpu:{}", option("card")), "Windows didn't take that choice")
}

pub fn clean() -> Done {
    once("clean-logs", "Discord's log folder wasn't found")
}
