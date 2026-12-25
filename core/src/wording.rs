//! Changes to a message before it is sent. Word lists come from Illegalcord's OpSec plugin.

use std::ops::Range;

const WORDS: &str = include_str!("words.txt");

/// The parts of `text` no change may touch: code, links, mentions and custom emojis.
pub fn protected(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let end = if rest.starts_with("```") {
            rest[3..].find("```").map(|end| end + 6)
        } else if rest.starts_with('`') {
            rest[1..].find(['`', '\n']).filter(|end| rest[1 + end..].starts_with('`')).map(|end| end + 2)
        } else if ["https://", "http://", "www."].iter().any(|start| rest.starts_with(start)) {
            Some(rest.find(|c: char| c.is_whitespace() || c == '<' || c == '>').unwrap_or(rest.len()))
        } else if ["<@", "<#", "<:", "<a:", "<t:", "</", "<id:"].iter().any(|start| rest.starts_with(start)) {
            rest.find(['>', '\n', ' ']).filter(|end| rest[*end..].starts_with('>')).map(|end| end + 1)
        } else {
            ["@everyone", "@here"].iter().find(|name| rest.starts_with(**name)).map(|name| name.len())
        };
        match end {
            Some(end) => {
                found.push(at..at + end);
                at += end;
            }
            None => at += rest.chars().next().map_or(1, char::len_utf8),
        }
    }
    found
}

/// `text` with `change` applied to everything outside its protected parts.
fn outside(text: &str, mut change: impl FnMut(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for part in protected(text) {
        out.push_str(&change(&text[at..part.start]));
        out.push_str(&text[part.clone()]);
        at = part.end;
    }
    out.push_str(&change(&text[at..]));
    out
}

/// `text` with its protected parts swapped for single private characters while `change` runs, so
/// a change can see the whole sentence.
fn around(text: &str, change: impl FnOnce(String) -> String) -> String {
    let kept = protected(text);
    let mut masked = String::with_capacity(text.len());
    let mut at = 0;
    for part in &kept {
        masked.push_str(&text[at..part.start]);
        masked.push('\u{E000}');
        at = part.end;
    }
    masked.push_str(&text[at..]);
    if masked.matches('\u{E000}').count() != kept.len() {
        return text.to_owned();
    }
    let changed = change(masked);
    if changed.matches('\u{E000}').count() != kept.len() {
        return text.to_owned();
    }
    let mut parts = kept.into_iter();
    let mut out = String::with_capacity(changed.len());
    for c in changed.chars() {
        match (c, c == '\u{E000}') {
            (_, true) => out.push_str(parts.next().map_or("", |part| &text[part])),
            (c, false) => out.push(c),
        }
    }
    out
}

fn list(name: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let heading = format!("[{name}]");
    WORDS
        .lines()
        .skip_while(move |line| *line != heading)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
}

/// `with` in the case `word` was written in.
fn cased(word: &str, with: &str) -> String {
    let mut letters = word.chars().filter(|c| c.is_alphabetic());
    let first_upper = word.chars().next().is_some_and(char::is_uppercase);
    if word.chars().filter(|c| c.is_alphabetic()).count() > 1 && letters.all(char::is_uppercase) {
        return with.to_uppercase();
    }
    if first_upper { capital(with) } else { with.to_owned() }
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

fn in_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Swaps whole words of `text`, in any case.
fn swap<'a>(text: &str, rules: impl Iterator<Item = (&'a str, &'a str)>) -> String {
    let mut text = text.to_owned();
    for (from, to) in rules {
        let mut out = String::with_capacity(text.len());
        let mut last = None;
        let mut at = 0;
        while at < text.len() {
            let rest = &text[at..];
            let mut matched = 0;
            let mut left = rest.chars();
            let whole = from.chars().all(|want| {
                left.next().is_some_and(|c| {
                    matched += c.len_utf8();
                    c == want || c.to_lowercase().eq(want.to_lowercase())
                })
            });
            if whole && !last.is_some_and(in_word) && !left.next().is_some_and(in_word) {
                out.push_str(&cased(&rest[..matched], to));
                last = rest[..matched].chars().last();
                at += matched;
            } else if let Some(c) = rest.chars().next() {
                out.push(c);
                last = Some(c);
                at += c.len_utf8();
            }
        }
        text = out;
    }
    text
}

/// Upper-cases the first letter of each sentence whose first word isn't in `skip`.
fn sentences(text: &str, skip: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut starting = true;
    let mut ended = false;
    for (at, c) in text.char_indices() {
        if starting && c.is_alphanumeric() {
            let word = text[at..].split(|c: char| !(in_word(c) || c == '\'')).next().unwrap_or_default().to_lowercase();
            if skip.contains(&word) { out.push(c) } else { out.extend(c.to_uppercase()) }
            starting = false;
        } else {
            starting |= c == '\n' || (ended && c.is_whitespace());
            starting &= c != '\u{E000}';
            out.push(c);
        }
        ended = matches!(c, '.' | '!' | '?') || (ended && matches!(c, '"' | '\'' | ')' | ']'));
    }
    out
}

fn periods(text: &str) -> String {
    let done = |line: &str| {
        let line = line.trim_end();
        if line.ends_with(char::is_alphanumeric) { format!("{line}.") } else { line.to_owned() }
    };
    text.split('\n').map(done).collect::<Vec<_>>().join("\n")
}

/// WriteUpperCase.
pub fn upper_sentences(text: &str, skip: &[String]) -> String {
    around(text, |text| sentences(&text, skip))
}

#[derive(Clone, Copy, Default)]
pub struct Polish {
    pub apostrophes: bool,
    pub expand: bool,
    pub capitals: bool,
    pub periods: bool,
}

/// What each contraction stands for. "won't" and "can't" are the irregular ones.
fn expanded(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    Some(match lower.as_str() {
        "won't" => "will not".to_owned(),
        "can't" => "cannot".to_owned(),
        "i'm" => "I am".to_owned(),
        "let's" => "let us".to_owned(),
        "y'all" => "you all".to_owned(),
        _ => {
            let (stem, end) = lower.split_at_checked(lower.find('\'')?)?;
            let stem = if stem == "i" { "I" } else { stem };
            match end {
                "'t" => format!("{} not", stem.strip_suffix('n')?),
                "'ll" => format!("{stem} will"),
                "'re" => format!("{stem} are"),
                "'ve" => format!("{stem} have"),
                "'d" => format!("{stem} would"),
                "'s" if ["that", "what", "there", "how", "where", "when", "who", "why", "he", "she", "it", "here"].contains(&stem) => {
                    format!("{stem} is")
                }
                _ => return None,
            }
        }
    })
}

/// PolishWording.
pub fn polish(text: &str, how: Polish, skip: &[String]) -> String {
    around(text, |mut text| {
        if how.apostrophes || how.expand {
            text = swap(&text, list("contractions").filter(|(from, _)| !["wed", "lets"].contains(from)));
        }
        if how.expand {
            text = text
                .split_inclusive(|c: char| !(in_word(c) || c == '\''))
                .map(|piece| {
                    let word = piece.trim_end_matches(|c: char| !(in_word(c) || c == '\''));
                    expanded(word).map_or_else(|| piece.to_owned(), |full| cased(word, &full) + &piece[word.len()..])
                })
                .collect();
        }
        if how.capitals {
            text = sentences(&swap(&text, [("i", "I")].into_iter()), skip);
        }
        if how.periods { periods(&text) } else { text }
    })
}

#[derive(Clone, Copy, Default)]
pub struct Correct {
    pub english: bool,
    pub italian: bool,
    pub slang: bool,
    pub capitals: bool,
    pub periods: bool,
}

fn italian(text: &str) -> bool {
    const COMMON: [&str; 22] = [
        "ciao", "grazie", "prego", "perché", "perche", "come", "dove", "quando", "questo", "questa", "sono", "sei",
        "abbiamo", "avete", "hanno", "non", "che", "gli", "della", "nella", "cosa", "anche",
    ];
    let lower = text.to_lowercase();
    // "come" is English as well, so one shared word isn't enough.
    lower.contains(['à', 'è', 'é', 'ì', 'ò', 'ù'])
        || lower.split(|c: char| !in_word(c)).filter(|word| COMMON.contains(word) && *word != "come").count() > 0
}

/// Runs of spaces and of `!`, `?` and `,` cut to one, and none before punctuation.
fn tidy(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.trim().chars() {
        let last = out.chars().next_back();
        match c {
            ' ' | '\t' if last.is_none_or(|last| last == ' ' || last == '\n') => {}
            '!' | '?' | ',' if last == Some(c) => {}
            '.' if out.ends_with("...") => {}
            '\n' | '!' | '?' | ',' => {
                out.truncate(out.trim_end_matches(' ').len());
                out.push(c);
            }
            '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// OpSec's autocorrect. `custom` holds `word=replacement` lines.
pub fn correct(text: &str, how: Correct, custom: &str) -> String {
    if text.trim().is_empty() || text.trim_start().starts_with('/') {
        return text.to_owned();
    }
    around(text, |text| {
        let foreign = how.italian && italian(&text);
        let mut text = tidy(&text);
        if foreign {
            text = swap(&text, list("italian"));
        } else if how.english {
            text = swap(&text, list("contractions").filter(|(from, _)| !["wed", "lets"].contains(from)));
            text = swap(&text, list("spelling"));
            if how.slang {
                text = swap(&text, list("slang"));
            }
        }
        text = swap(&text, custom.lines().filter_map(|line| line.split_once('=')).map(|(from, to)| (from.trim(), to.trim())).filter(|(from, _)| !from.is_empty()));
        if how.capitals {
            text = sentences(&if foreign { text } else { swap(&text, [("i", "I")].into_iter()) }, &[]);
        }
        if how.periods { periods(&text) } else { text }
    })
}

/// Ingtoninator: ends one word of `text`, the `pick`th that can take it, in "ington".
pub fn ington(text: &str, pick: usize) -> String {
    let kept = protected(text);
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        match (c.is_alphabetic() && !kept.iter().any(|part| part.contains(&at)), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                let word = &text[from..at];
                let last = word.chars().next_back().map(|c| c.to_ascii_lowercase());
                if !word.eq_ignore_ascii_case("i") && !last.is_some_and(|last| "aeouy".contains(last)) {
                    words.push(from..at);
                }
                start = None;
            }
            _ => {}
        }
    }
    if words.is_empty() {
        return text.to_owned();
    }
    let word = words.swap_remove(pick % words.len());
    let upper = text[word.clone()].to_uppercase();
    let ending = ["INGTON", "INGTO", "INGT", "ING", "IN", "I"].iter().find(|end| upper.ends_with(**end)).map_or("INGTON", |end| &"INGTON"[end.len()..]);
    let ending = if text[word.clone()] == upper { ending.to_owned() } else { ending.to_lowercase() };
    format!("{}{ending}{}", &text[..word.end], &text[word.end..])
}

/// TalkInReverse.
pub fn reversed(text: &str) -> String {
    text.chars().rev().collect()
}

/// EmbeddedURLs: links to sites that don't embed, by mirrors that do.
pub fn embeddable(text: &str) -> String {
    const MIRRORS: [(&str, &str); 6] = [
        ("https://www.tiktok.com/", "https://www.tnktok.com/"),
        ("https://vt.tiktok.com/", "https://www.tnktok.com/"),
        ("https://x.com/", "https://www.fxtwitter.com/"),
        ("https://twitter.com/", "https://www.fxtwitter.com/"),
        ("https://www.twitter.com/", "https://www.fxtwitter.com/"),
        ("https://www.instagram.com/", "https://www.kkinstagram.com/"),
    ];
    links(text, |link| MIRRORS.iter().find_map(|(from, to)| Some(format!("{to}{}", link.strip_prefix(from)?))))
}

/// NormalizeMessageLinks: canary and PTB message links as plain ones.
pub fn plain_links(text: &str) -> String {
    links(text, |link| {
        ["https://canary.discord.com/", "https://ptb.discord.com/", "https://canary.discordapp.com/", "https://ptb.discordapp.com/"]
            .iter()
            .find_map(|from| Some(format!("https://discord.com/{}", link.strip_prefix(from)?)))
            .filter(|link| link.contains("/channels/"))
    })
}

fn links(text: &str, change: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for part in protected(text) {
        if let Some(link) = text[part.clone()].starts_with("http").then(|| change(&text[part.clone()])).flatten() {
            out.push_str(&text[at..part.start]);
            out.push_str(&link);
            at = part.end;
        }
    }
    out.push_str(&text[at..]);
    out
}

/// Unindent: code blocks without the indentation all their lines share.
pub fn unindent(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (at, part) in text.split("```").enumerate() {
        if at > 0 {
            out.push_str("```");
        }
        let closed = text.matches("```").count() > at;
        let Some((first, body)) = (at % 2 == 1 && closed).then(|| part.split_once('\n')).flatten() else {
            out.push_str(part);
            continue;
        };
        let body = body.replace('\t', "    ");
        let shared = body.lines().filter(|line| !line.trim().is_empty()).map(|line| line.len() - line.trim_start_matches(' ').len()).min().unwrap_or(0);
        out.push_str(first);
        for line in body.split('\n') {
            out.push('\n');
            out.push_str(line.get(shared..).unwrap_or_default());
        }
    }
    out
}

/// ZeroWidthSanitizer: `text` without characters that can't be seen. Joined emojis keep theirs.
pub fn visible(text: &str) -> String {
    let all: Vec<char> = text.chars().collect();
    let joins = |c: Option<&char>| c.is_some_and(|c| *c as u32 >= 0x2190 && !hidden(*c));
    all.iter()
        .enumerate()
        .filter(|(at, c)| !hidden(**c) || (**c == '\u{200D}' && *at > 0 && joins(all.get(at - 1)) && joins(all.get(at + 1))))
        .map(|(_, c)| c)
        .collect()
}

fn hidden(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{206A}'..='\u{206F}' | '\u{FEFF}' | '\u{AD}')
}

/// SplitLargeMessages: `text` in pieces of at most `limit` characters, cut at line ends, else at
/// spaces, else anywhere. A code block cut in two is closed and opened again.
pub fn split(text: &str, limit: usize) -> Vec<String> {
    let room = limit.saturating_sub(12).max(1);
    let mut pieces = Vec::new();
    let mut rest = text.to_owned();
    while rest.chars().count() > limit {
        let end = rest.char_indices().nth(room).map_or(rest.len(), |(at, _)| at);
        let head = &rest[..end];
        let cut = head.rfind('\n').or_else(|| head.rfind(' ')).filter(|cut| *cut > 0).unwrap_or(end);
        let (piece, after) = rest.split_at(cut);
        let mut piece = piece.to_owned();
        let mut after = after.strip_prefix(['\n', ' ']).unwrap_or(after).to_owned();
        if piece.matches("```").count() % 2 == 1 {
            piece.push_str("\n```");
            after.insert_str(0, "```\n");
        }
        pieces.push(piece);
        // Reopening a block may never make the rest grow for good.
        if after.len() >= rest.len() {
            pieces.push(after);
            return pieces;
        }
        rest = after;
    }
    if !rest.trim().is_empty() {
        pieces.push(rest);
    }
    pieces
}

/// How many seconds `text`, like `1h 30m` or `2 days`, is, and the length it takes.
fn duration(text: &str) -> Option<(i64, usize)> {
    let mut total = 0.0;
    let mut end = 0;
    loop {
        let rest = &text[end..];
        let lead = rest.len() - rest.trim_start_matches(' ').len();
        let number = &rest[lead..];
        let digits = number.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(number.len());
        let Ok(count) = number[..digits].parse::<f64>() else { break };
        let unit = number[digits..].trim_start_matches(' ');
        let gap = number[digits..].len() - unit.len();
        let letters = unit.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(unit.len());
        let seconds = match unit[..letters].to_ascii_lowercase().as_str() {
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            "d" | "day" | "days" => 86400.0,
            "w" | "wk" | "wks" | "week" | "weeks" => 604_800.0,
            _ => break,
        };
        total += count * seconds;
        end += lead + digits + gap + letters;
    }
    (end > 0 && total < 1e10).then_some((total as i64, end))
}

/// BetterTimeMention: `@time 24m`, `@time -2 hours` and `@time UTC 02:45` as timestamps.
/// `offset` is the local time's distance from UTC in seconds.
pub fn times(text: &str, now: i64, offset: i64) -> String {
    outside(text, |text| {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("@time ") {
            out.push_str(&rest[..at]);
            let query = &rest[at + 6..];
            match time(query, now, offset) {
                Some((stamp, taken)) => {
                    out.push_str(&stamp);
                    rest = &query[taken..];
                }
                None => {
                    out.push_str("@time ");
                    rest = query;
                }
            }
        }
        out + rest
    })
}

fn time(query: &str, now: i64, offset: i64) -> Option<(String, usize)> {
    let sign = query.starts_with(['+', '-']) as usize;
    if let Some((seconds, taken)) = duration(&query[sign..]) {
        let when = if query.starts_with('-') { now - seconds } else { now + seconds };
        return Some((format!("<t:{when}:R>"), taken + sign));
    }
    let mut end = 0;
    let mut zone = offset;
    let lower = query.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("utc").or_else(|| lower.strip_prefix("gmt")) {
        end = 3;
        zone = 0;
        if rest.starts_with(['+', '-']) {
            let digits = rest[1..].find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len() - 1);
            let hours: i64 = rest[1..=digits].parse().ok().filter(|hours| *hours <= 14)?;
            zone = hours * 3600 * if rest.starts_with('-') { -1 } else { 1 };
            end += 1 + digits;
        }
        end += lower[end..].len() - lower[end..].trim_start().len();
    }
    let clock = &lower[end..];
    let digits = clock.find(|c: char| !c.is_ascii_digit()).unwrap_or(clock.len());
    let mut hour: i64 = clock[..digits].parse().ok().filter(|_| digits <= 2)?;
    end += digits;
    let mut minute = 0;
    let colon = lower[end..].starts_with(':');
    if colon {
        minute = lower.get(end + 1..end + 3)?.parse().ok()?;
        end += 3;
    }
    let after = lower[end..].trim_start();
    let half = ["am", "pm"].iter().find(|half| after.starts_with(**half) && !after[2..].starts_with(in_word));
    if let Some(half) = half {
        (1..=12).contains(&hour).then_some(())?;
        hour = hour % 12 + if *half == "pm" { 12 } else { 0 };
        end = lower.len() - after.len() + 2;
    } else if !colon {
        return None;
    }
    if hour > 23 || minute > 59 || lower[end..].starts_with(in_word) {
        return None;
    }
    let midnight = (now + zone).div_euclid(86400) * 86400 - zone;
    let when = midnight + hour * 3600 + minute * 60;
    Some((format!("<t:{}:t>", if when < now { when + 86400 } else { when }), end))
}

/// `@123456789012345678`, a bare id, as a mention.
pub fn mentions(text: &str) -> String {
    outside(text, |text| {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find('@') {
            out.push_str(&rest[..at]);
            let id = &rest[at + 1..];
            let digits = id.find(|c: char| !c.is_ascii_digit()).unwrap_or(id.len());
            if (17..=20).contains(&digits) {
                out.push_str(&format!("<@{}>", &id[..digits]));
                rest = &id[digits..];
            } else {
                out.push('@');
                rest = id;
            }
        }
        out + rest
    })
}

/// `+++:name:` or `+😀`: which message back from the newest to react to, 1 for the newest, and
/// the emoji as Discord's API takes it.
pub fn reaction(text: &str) -> Option<(usize, String)> {
    let text = text.trim();
    let emoji = text.trim_start_matches('+');
    let back = text.len() - emoji.len();
    if back == 0 || emoji.is_empty() || emoji.contains(char::is_whitespace) {
        return None;
    }
    if let Some(custom) = emoji.strip_prefix("<a:").or_else(|| emoji.strip_prefix("<:")) {
        let (name, id) = custom.strip_suffix('>')?.split_once(':')?;
        return id.bytes().all(|b| b.is_ascii_digit()).then(|| (back, format!("{name}:{id}")));
    }
    let plain = emoji.chars().count() <= 8 && emoji.chars().all(|c| c as u32 >= 0x2000 || c == '\u{A9}' || c == '\u{AE}');
    plain.then(|| (back, emoji.to_owned()))
}

/// SedEnhanced: `s/find/replace/flags` with any of `/|$#@!` between.
pub fn sed(text: &str) -> Option<(String, String, String)> {
    let rest = text.strip_prefix('s')?;
    let mark = rest.chars().next().filter(|c| "/|$#@!".contains(*c))?;
    let mut parts = vec![String::new()];
    let mut escaped = false;
    for c in rest[mark.len_utf8()..].chars() {
        if c == mark && !escaped && parts.len() < 3 {
            parts.push(String::new());
        } else if let Some(part) = parts.last_mut() {
            if c == mark && escaped {
                part.pop();
            }
            part.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    let flags = if parts.len() == 3 { parts.pop()? } else { String::new() };
    let with = parts.pop()?;
    let find = parts.pop().filter(|find| !find.is_empty())?;
    flags.chars().all(|c| "rgmisuy".contains(c)).then_some((find, with, flags))
}

/// FixFileExtensions: `name` with an ending Discord can show.
pub fn extension(name: &str) -> Option<String> {
    const SHOWN: [(&str, &[&str]); 7] = [
        ("ogg", &["ogv", "oga", "ogx", "ogm", "spx", "aac", "wma"]),
        ("jpg", &["jpe", "jif", "jfi", "pjpeg", "pjp", "bmp", "tiff", "tif"]),
        ("svg", &["svgz", "ai", "eps"]),
        ("mp4", &["m4v", "m4r", "m4p", "avi", "mkv", "wmv", "flv", "3gp"]),
        ("m4a", &["m4b", "aiff"]),
        ("mov", &["movie", "qt", "asf", "rm", "rmvb"]),
        ("png", &["ico", "cur"]),
    ];
    let (stem, end) = name.rsplit_once('.')?;
    let end = end.to_ascii_lowercase();
    SHOWN.iter().find(|(_, others)| others.contains(&end.as_str())).map(|(shown, _)| format!("{stem}.{shown}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_code_and_mentions_stay_whole() {
        let text = "teh `teh` https://x.y/teh <@12> dont ```teh```";
        let how = Correct { english: true, ..Default::default() };
        assert_eq!(correct(text, how, ""), "the `teh` https://x.y/teh <@12> don't ```teh```");
    }

    #[test]
    fn corrects_like_opsec() {
        let how = Correct { english: true, italian: true, slang: true, capitals: true, periods: true };
        assert_eq!(correct("idk  why i recieve it !!", how, ""), "I don't know why I receive it!");
        assert_eq!(correct("DONT", how, ""), "DON'T.");
        assert_eq!(correct("ciao perche nn vieni", how, ""), "Ciao perché non vieni.");
        assert_eq!(correct("come here now", how, ""), "Come here now.");
        assert_eq!(correct("foo bar", Correct::default(), "foo=baz"), "baz bar");
        assert_eq!(correct("/shrug teh", how, ""), "/shrug teh");
    }

    #[test]
    fn polishes() {
        let how = Polish { expand: true, capitals: true, periods: true, ..Default::default() };
        assert_eq!(polish("i cant go. it's late", how, &[]), "I cannot go. It is late.");
        assert_eq!(polish("youll see https://a.b/c", Polish { apostrophes: true, ..Default::default() }, &[]), "you'll see https://a.b/c");
        assert_eq!(polish("dog's bone", how, &[]), "Dog's bone.");
        assert_eq!(upper_sentences("hi there. ok bye! \"yes\" no", &["ok".to_owned()]), "Hi there. ok bye! \"Yes\" no");
        assert_eq!(upper_sentences("https://a.b ok", &[]), "https://a.b ok");
    }

    #[test]
    fn ingtons() {
        assert_eq!(ington("walking", 0), "walkington");
        assert_eq!(ington("CAT", 0), "CATINGTON");
        assert_eq!(ington("I a https://cat.dog", 3), "I a https://cat.dog");
    }

    #[test]
    fn links_change() {
        assert_eq!(embeddable("see https://x.com/a/status/1?s=2 ok"), "see https://www.fxtwitter.com/a/status/1?s=2 ok");
        assert_eq!(embeddable("https://x.company.com/a"), "https://x.company.com/a");
        assert_eq!(plain_links("https://canary.discord.com/channels/1/2/3"), "https://discord.com/channels/1/2/3");
        assert_eq!(plain_links("https://canary.discord.com/app"), "https://canary.discord.com/app");
    }

    #[test]
    fn unindents_blocks_only() {
        assert_eq!(unindent("  a\n```rs\n    fn a() {\n\n        b\n    }\n```"), "  a\n```rs\nfn a() {\n\n    b\n}\n```");
        assert_eq!(unindent("```\n  open"), "```\n  open");
    }

    #[test]
    fn hidden_characters_go_but_emojis_stay() {
        assert_eq!(visible("a\u{200B}b\u{200D}c"), "abc");
        assert_eq!(visible("👩\u{200D}💻"), "👩\u{200D}💻");
    }

    #[test]
    fn splits_within_the_limit() {
        let long = "word ".repeat(1000);
        let pieces = split(&long, 2000);
        assert!(pieces.len() == 3 && pieces.iter().all(|piece| piece.chars().count() <= 2000));
        let code = format!("```\n{}\n```", "line\n".repeat(700));
        let pieces = split(&code, 2000);
        assert!(pieces.iter().all(|piece| piece.matches("```").count() == 2 && piece.chars().count() <= 2000), "{pieces:?}");
        assert_eq!(split(&"é".repeat(4100), 2000).iter().map(|piece| piece.chars().count()).sum::<usize>(), 4100);
        assert_eq!(split("short", 2000), ["short"]);
    }

    #[test]
    fn reads_times() {
        // 2026-01-01 12:00 UTC
        let now = 1_767_268_800;
        assert_eq!(times("in @time 1h 30m ok", now, 0), format!("in <t:{}:R> ok", now + 5400));
        assert_eq!(times("@time -2 days", now, 0), format!("<t:{}:R>", now - 172_800));
        assert_eq!(times("@time UTC 02:45", now, 7200), format!("<t:{}:t>", now + 53_100));
        assert_eq!(times("@time 3pm", now, 3600), format!("<t:{}:t>", now + 7200));
        assert_eq!(times("@time flies 5", now, 0), "@time flies 5");
        assert_eq!(times("@time 25:00", now, 0), "@time 25:00");
    }

    #[test]
    fn reads_short_forms() {
        assert_eq!(reaction("++<:a:123>"), Some((2, "a:123".to_owned())));
        assert_eq!(reaction("+😀"), Some((1, "😀".to_owned())));
        assert_eq!(reaction("+1"), None);
        assert_eq!(sed("s/a\\/b/c/g"), Some(("a/b".to_owned(), "c".to_owned(), "g".to_owned())));
        assert_eq!(sed("s|a|b"), Some(("a".to_owned(), "b".to_owned(), String::new())));
        assert_eq!(sed("so/what"), None);
        assert_eq!(mentions("hi @123456789012345678 a@b"), "hi <@123456789012345678> a@b");
        assert_eq!(extension("a.b.MKV").as_deref(), Some("a.b.mp4"));
    }
}
