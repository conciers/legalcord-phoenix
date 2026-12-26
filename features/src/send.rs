//! What happens to a message on its way out.

use command_core::{reading, secure::{self, Key}, wording};

use crate::{
    catalog::F,
    net,
    state::{self, Verdict, Job, State, flag, later, number, on, text, with, words},
    sunbird::plugin::{
        discord::Method,
        discord_write::WriteMethod,
        entities::Body,
        host,
        regex::{Pattern, PatternFlags},
        types::Place,
        ui,
    },
};


/// The text as every enabled feature leaves it.
fn changed(sent: &str, place: Place) -> String {
    let mut out = sent.to_owned();
    let skip = |feature| words(feature, "skip");
    #[cfg(plugin = "ZeroWidthSanitizer")]
    {
        out = wording::visible(&out);
    }
    #[cfg(plugin = "Unindent")]
    {
        out = wording::unindent(&out);
    }
    #[cfg(plugin = "BetterTimeMention")]
    {
        out = wording::times(&out, state::seconds(), state::offset());
    }
    #[cfg(plugin = "UniversalMention")]
    {
        out = wording::mentions(&out);
    }
    #[cfg(plugin = "AtSomeone")]
    if out.contains("@someone") {
        let me = state::me();
        let mut people: Vec<u64> = with(|state| {
            let recent = place.channel.and_then(|channel| state.recent.get(&channel));
            recent.map(|list| list.iter().filter(|seen| !seen.bot && seen.author != me).map(|seen| seen.author).collect()).unwrap_or_default()
        });
        people.sort_unstable();
        people.dedup();
        if let Some(person) = state::rng().pick(&people) {
            out = out.replacen("@someone", &format!("<@{person}>"), 1);
        }
    }
    #[cfg(plugin = "NormalizeMessageLinks")]
    {
        out = wording::plain_links(&out);
    }
    #[cfg(plugin = "EmbeddedURLs")]
    {
        out = wording::embeddable(&out);
    }
    #[cfg(plugin = "OpSec")]
    {
        let of = |option| flag(F::OpSec, option);
        let how = wording::Correct { english: of("english"), italian: of("italian"), slang: of("slang"), capitals: of("capitals"), periods: of("periods") };
        out = wording::correct(&out, how, &text(F::OpSec, "custom"));
    }
    #[cfg(plugin = "PolishWording")]
    {
        let of = |option| flag(F::PolishWording, option);
        let how = wording::Polish { apostrophes: of("apostrophes"), expand: of("expand"), capitals: of("capitals"), periods: of("periods") };
        out = wording::polish(&out, how, &skip(F::PolishWording));
    }
    #[cfg(plugin = "WriteUpperCase")]
    {
        out = wording::upper_sentences(&out, &skip(F::WriteUpperCase));
    }
    #[cfg(plugin = "Ingtoninator")]
    {
        out = wording::ington(&out, state::rng().next() as usize);
    }
    #[cfg(plugin = "TalkInReverse")]
    {
        out = wording::reversed(&out);
    }
    #[cfg(plugin = "AutoModBypass")]
    {
        out = crate::calls::styled(&out, &text(F::AutoModBypass, "style"));
    }
    out
}

pub fn send(sent: &str, place: Place) -> Verdict {
    let Some(channel) = place.channel else { return Verdict::Keep };
    if sent.starts_with('/') || sent.trim().is_empty() {
        return Verdict::Keep;
    }
    #[cfg(plugin = "BetterPlusReacts")]
    if let Some((back, emoji)) = wording::reaction(sent)
    {
        later(Job::React { channel, back, emoji });
        return Verdict::Drop;
    }
    #[cfg(plugin = "SedEnhanced")]
    if let Some((find, with, flags)) = wording::sed(sent)
    {
        later(Job::Sed { place, find, with, flags });
        return Verdict::Drop;
    }
    let out = changed(sent, place);
    #[cfg(plugin = "SplitLargeMessages")]
    {
        let mut limit = (number(F::SplitLargeMessages, "limit") as usize).clamp(200, 4000);
        if locking() {
            limit = limit.min(1000);
        }
        if out.encode_utf16().count() > limit {
            later(Job::Parts { channel, parts: wording::split(&out, limit) });
            return Verdict::Drop;
        }
    }
    #[cfg(plugin = "MessageBurst")]
    if !locking() {
        let within = (number(F::MessageBurst, "seconds").clamp(0.0, 600.0) * 1000.0) as u64;
        let now = host::now();
        let last = with(|state| state.recent.get(&channel).and_then(|list| list.last().cloned()));
        if let Some(last) = last.filter(|last| last.author == state::me() && !last.files && now.saturating_sub(reading::made(last.id)) < within) {
            let glue = if flag(F::MessageBurst, "space") { " " } else { "\n" };
            let text = format!("{}{glue}{out}", last.text);
            if text.encode_utf16().count() <= 2000 {
                with(|state| {
                    if let Some(last) = state.recent.get_mut(&channel).and_then(|list| list.last_mut()) {
                        last.text.clone_from(&text);
                    }
                });
                later(Job::Merge { channel, id: last.id, text });
                return Verdict::Drop;
            }
        }
    }
    if locking() {
        return match lock(&out) {
            Ok(locked) => Verdict::Replace(locked),
            Err(why) => {
                ui::toast(&format!("Not sent: {why}"));
                give_back(sent);
                Verdict::Drop
            }
        };
    }
    if out == sent { Verdict::Keep } else { Verdict::Replace(out) }
}

/// Puts words that couldn't be sent back into the message box.
fn give_back(text: &str) {
    if ui::insert_composer(text).is_err() {
        ui::copy(text);
        ui::toast("Your message is in the clipboard");
    }
}

// Securecord.

pub fn locking() -> bool {
    is!(Securecord) && flag(F::Securecord, "sending")
}

/// `text` locked, or why it can't be. It must not go out then.
fn lock(text: &str) -> Result<String, String> {
    if secure::sealed(text) {
        return Ok(text.to_owned());
    }
    let (key, count) = with(|state| {
        state.next += 1;
        (state.key.clone(), state.next)
    });
    let key = key.ok_or("the password is still being prepared, or has fewer than 12 characters")?;
    Ok(key.seal(text, &[host::now(), count, state::me()])?)
}

/// Stretches the password, which takes too long to do while a message waits.
pub fn prepare() {
    let password = text(F::Securecord, "password");
    with(|state| {
        state.key = None;
        state.keys.clear();
    });
    if !is!(Securecord) || password.is_empty() {
        return;
    }
    match Key::new(&password, &[host::now(), state::me()], secure::ROUNDS) {
        Ok(key) => with(|state: &mut State| state.key = Some(key)),
        Err(why) => ui::toast(why),
    }
}

// Requests.

/// What a request that posts or edits a message, or asks for a place to upload to, goes out as.
pub fn request(method: Method, path: &str, body: &Body) -> Verdict {
    let path = path.split('?').next().unwrap_or(path);
    #[cfg(plugin = "MessageFetchTimer")]
    {
        with(|state| state.fetching = Some(crate::sunbird::plugin::host::now()));
        return Verdict::Keep;
    }
    if path.ends_with("/call/ring") {
        return if is!(SilentGroupCall) && matches!(method, Method::Post) { Verdict::Drop } else { Verdict::Keep };
    }
    if path.ends_with("/attachments") {
        #[cfg(plugin = "FixFileExtensions")]
        {
            for upload in body.uploads() {
                if let Some(name) = upload.filename().and_then(|name| wording::extension(&name)) {
                    let _ = upload.set_filename(&name);
                }
            }
        }
        return Verdict::Keep;
    }
    let Some(json) = body.json() else { return Verdict::Keep };
    if path.ends_with("/invites") {
        return if is!(InviteDefaults) && matches!(method, Method::Post) && crate::more::invite(&json) { Verdict::Replace(json.to_text()) } else { Verdict::Keep };
    }
    if path.ends_with("/preview") {
        let picture = with(|state| state.preview.clone()).filter(|_| is!(CustomStreamPreview));
        return match picture {
            Some(picture) if json.set("thumbnail", &state::quoted(&picture)) => Verdict::Replace(json.to_text()),
            _ => Verdict::Keep,
        };
    }
    let mut edited = false;
    if matches!(method, Method::Post) {
        if let Some(sticker) = with(|state| state.sticker.take()) {
            edited |= json.set("sticker_ids", &format!("[\"{sticker}\"]"));
        }
        #[cfg(plugin = "FixFileExtensions")]
        {
            for file in state::list(&json, "attachments") {
                if let Some(name) = state::word(&file, "filename").and_then(|name| wording::extension(&name)) {
                    edited |= file.set("filename", &state::quoted(&name));
                }
            }
        }
    }
    if locking()
        && let Some(content) = state::word(&json, "content")
    {
        match lock(&content) {
            Ok(locked) => edited |= json.set("content", &state::quoted(&locked)),
            Err(why) => {
                ui::toast(&format!("Not sent: {why}"));
                return Verdict::Drop;
            }
        }
    }
    if edited { Verdict::Replace(json.to_text()) } else { Verdict::Keep }
}

// What takes its time.

/// Sends `text`, locked when messages are.
pub async fn say(channel: u64, text: &str) -> Result<(), String> {
    if locking() { net::post_message(channel, &lock(text)?).await } else { net::post_message(channel, text).await }
}

/// Changes message `id` to `text`, locked when messages are.
pub async fn amend(channel: u64, id: u64, text: &str) -> Result<(), String> {
    let text = if locking() { lock(text)? } else { text.to_owned() };
    let body = format!("{{\"content\":{}}}", state::quoted(&text));
    net::write(WriteMethod::Patch, format!("/channels/{channel}/messages/{id}"), Some(body)).await?;
    Ok(())
}

pub async fn react(channel: u64, back: usize, emoji: &str) -> Result<(), String> {
    let known = with(|state| state.recent.get(&channel).and_then(|list| list.iter().rev().nth(back - 1)).map(|seen| seen.id));
    let id = match known {
        Some(id) => id,
        None => {
            let list = net::read(&format!("/channels/{channel}/messages?limit={}", back.min(100))).await?;
            list.items().get(back - 1).and_then(|message| state::id(message, "id")).ok_or("There is no such message")?
        }
    };
    react_to(channel, id, emoji).await
}

pub async fn react_to(channel: u64, id: u64, emoji: &str) -> Result<(), String> {
    let emoji = command_core::text::encode(emoji);
    net::write(WriteMethod::Put, format!("/channels/{channel}/messages/{id}/reactions/{emoji}/@me"), None).await?;
    Ok(())
}

/// The user's newest message in `channel`.
async fn newest(channel: u64) -> Result<(u64, String), String> {
    let me = state::me();
    let known = with(|state| state.recent.get(&channel).and_then(|list| list.iter().rev().find(|seen| seen.author == me)).map(|seen| (seen.id, seen.text.clone())));
    if let Some(known) = known {
        return Ok(known);
    }
    let list = net::read(&format!("/channels/{channel}/messages?limit=50")).await?;
    let mine = list.items().into_iter().find(|message| message.get("author").and_then(|author| state::id(&author, "id")) == Some(me));
    let mine = mine.ok_or("None of your messages here are recent enough")?;
    Ok((state::id(&mine, "id").ok_or("Discord's answer can't be read")?, state::word(&mine, "content").unwrap_or_default()))
}

pub async fn sed(place: Place, find: &str, with: &str, flags: &str) -> Result<(), String> {
    let channel = place.channel.ok_or("No channel is open")?;
    let (id, old) = newest(channel).await?;
    let every = flags.contains('g');
    let regular = flags.contains('r') || flag(F::SedEnhanced, "regex");
    let new = if regular || flags.contains('i') {
        let mut how = PatternFlags::UNICODE;
        how.set(PatternFlags::GLOBAL, every);
        how.set(PatternFlags::IGNORE_CASE, flags.contains('i'));
        let find = if regular { find.to_owned() } else { escaped(find) };
        let with = if regular { with.to_owned() } else { with.replace('$', "$$") };
        Pattern::parse(&find, how)?.replace(&old, &with)
    } else if every {
        old.replace(find, with)
    } else {
        old.replacen(find, with, 1)
    };
    if new == old {
        return Err("Your last message doesn't have that".to_owned());
    }
    if new.trim().is_empty() {
        return Err("That would leave the message empty".to_owned());
    }
    amend(channel, id, &new).await
}

/// `text` as a pattern that matches it alone.
pub fn escaped(text: &str) -> String {
    text.chars().flat_map(|c| [if "\\^$.|?*+()[]{}/".contains(c) { Some('\\') } else { None }, Some(c)]).flatten().collect()
}

pub async fn parts(channel: u64, parts: &[String]) {
    let wait = (number(F::SplitLargeMessages, "delay").clamp(0.5, 30.0) * 1000.0) as u32;
    for (at, part) in parts.iter().enumerate() {
        if at > 0 {
            host::sleep(wait).await;
        }
        if let Err(why) = say(channel, part).await {
            ui::toast(&format!("Part {} wasn't sent: {why}", at + 1));
            give_back(&parts[at..].join("\n"));
            return;
        }
    }
}

pub async fn merge(channel: u64, id: u64, text: &str) {
    if let Err(why) = amend(channel, id, text).await {
        ui::toast(&format!("The messages weren't joined: {why}"));
        give_back(text);
    }
}

/// Reads the locked message `id` and puts its text under it.
pub async fn open(id: u64, content: &str) {
    let password = text(F::Securecord, "password");
    let Some(message) = secure::Sealed::read(content).filter(|_| !password.is_empty()) else {
        return state::note(F::Securecord, id, None);
    };
    let known = with(|state| state.key.iter().chain(&state.keys).find(|key| key.fits(&message)).cloned());
    let key = known.unwrap_or_else(|| {
        let key = Key::stretch(&password, message.salt, message.rounds);
        with(|state| {
            state.keys.insert(0, key.clone());
            state.keys.truncate(64);
        });
        key
    });
    let opened = key.open(&message);
    state::note(F::Securecord, id, Some(opened.map_or_else(|| "🔒 Locked with another password".to_owned(), |text| format!("🔓 {text}"))));
}
