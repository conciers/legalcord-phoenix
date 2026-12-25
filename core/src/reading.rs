//! What can be read out of a message or an id.

/// Discord's epoch, 2015, in Unix milliseconds.
const EPOCH: u64 = 1_420_070_400_000;

/// When the thing with `id` was made, in Unix milliseconds.
pub const fn made(id: u64) -> u64 {
    (id >> 22) + EPOCH
}

/// `seconds` as `3d 4h`, `4h 5m`, `5m` or `12s`.
pub fn lasting(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (days, hours, minutes) {
        (0, 0, 0) => format!("{seconds}s"),
        (0, 0, minutes) => format!("{minutes}m"),
        (0, hours, minutes) => format!("{hours}h {minutes}m"),
        (days, hours, _) => format!("{days}d {hours}h"),
    }
}

/// `HH:MM` at `ms`, `offset` seconds east of UTC.
pub fn clock(ms: u64, offset: i64) -> String {
    let seconds = (i64::try_from(ms / 1000).unwrap_or(0) + offset).rem_euclid(86400);
    format!("{:02}:{:02}", seconds / 3600, seconds / 60 % 60)
}

/// `+2`, `-3:30` or `UTC+5:45` in seconds.
pub fn zone(text: &str) -> Option<i64> {
    let text = text.trim();
    let text = ["utc", "gmt"].iter().find_map(|name| text.get(..3).filter(|start| start.eq_ignore_ascii_case(name)).map(|_| &text[3..])).unwrap_or(text).trim();
    if text.is_empty() {
        return Some(0);
    }
    let sign = if text.starts_with('-') { -1 } else { 1 };
    let (hours, minutes) = text.trim_start_matches(['+', '-']).split_once(':').unwrap_or((text.trim_start_matches(['+', '-']), "0"));
    let (hours, minutes): (i64, i64) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours <= 14 && (0..60).contains(&minutes) && hours >= 0).then_some(sign * (hours * 3600 + minutes * 60))
}

/// Base64 in either alphabet, padded or not.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut held) = (0u32, 0);
    let text = text.trim_end_matches('=');
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        bits = bits << 6 | u32::from(value);
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held) as u8);
        }
    }
    (text.len() % 4 != 1).then_some(out)
}

pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let all = chunk.iter().fold(0u32, |all, byte| all << 8 | u32::from(*byte)) << (8 * (3 - chunk.len()));
        for at in 0..4 {
            out.push(if at <= chunk.len() { LETTERS[(all >> (18 - 6 * at) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// DecodeBase64: every word of `text` that is readable text in base64.
pub fn decoded(text: &str) -> Vec<String> {
    text.split(|c: char| c.is_whitespace() || "`\"'<>|".contains(c))
        .filter(|word| word.len() >= 8 && word.len() % 4 != 1)
        .filter_map(|word| String::from_utf8(unbase64(word)?).ok())
        .filter(|text| !text.is_empty() && text.chars().all(|c| !c.is_control() || c.is_whitespace()))
        .collect()
}

/// ToneIndicators: what each `/tag` in `text` means.
pub fn tones(text: &str) -> Vec<(&str, &'static str)> {
    text.split_whitespace()
        .filter_map(|word| {
            let word = word.trim_matches(|c: char| "().,!?;:|*_\"".contains(c));
            Some((word, tone(&word.strip_prefix('/')?.to_ascii_lowercase())?))
        })
        .collect()
}

fn tone(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "j" => "joking",
        "hj" => "half joking",
        "s" | "sarc" => "sarcastic",
        "gen" | "g" => "genuine",
        "genq" | "gq" => "genuine question",
        "srs" => "serious",
        "nsrs" => "not serious",
        "pos" | "pc" => "positive connotation",
        "neu" => "neutral connotation",
        "neg" | "nc" => "negative connotation",
        "p" => "platonic",
        "r" => "romantic",
        "a" => "alterous",
        "c" => "copypasta",
        "l" | "ly" => "lyrics",
        "lh" => "light-hearted",
        "nm" => "not mad",
        "lu" => "a little upset",
        "nbh" => "not directed at anybody here",
        "nay" => "not directed at you",
        "ay" => "directed at you",
        "nsb" => "not subtweeting",
        "x" | "sx" => "sexual intent",
        "nx" | "nsx" => "non-sexual intent",
        "rh" | "rt" => "rhetorical question",
        "t" => "teasing",
        "ij" => "inside joke",
        "m" => "metaphorically",
        "li" => "literally",
        "hyp" => "hyperbole",
        "ex" => "exaggeration",
        "f" => "fake",
        "q" => "quote",
        "th" => "threat",
        "cb" => "clickbait",
        "ref" => "reference",
        "nf" => "not forced",
        "nbr" => "not being rude",
        "ot" => "off-topic",
        "nj" | "naj" => "not a joke",
        _ => return None,
    })
}

/// UnitConverter: each measure in `text` in the other system.
pub fn units(text: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let before = text[..at].chars().next_back();
        if !bytes[at].is_ascii_digit() || before.is_some_and(|c| c.is_alphanumeric() || c == '.' || c == '#') {
            at += 1;
            continue;
        }
        let negative = before == Some('-') && !text[..at - 1].ends_with(char::is_alphanumeric);
        let Some((number, unit, end)) = measure(text, at) else {
            at += text[at..].find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(text.len() - at);
            continue;
        };
        let start = at - usize::from(negative);
        at = end;
        // Feet and inches read as one height.
        if unit == "'" || matches!(unit.as_str(), "ft" | "feet" | "foot") {
            let next = end + text[end..].len() - text[end..].trim_start_matches(' ').len();
            let inches = measure(text, next).filter(|(_, unit, _)| matches!(unit.as_str(), "\"" | "in" | "inch" | "inches"));
            let bare = (unit == "'" && inches.is_none()).then(|| digits(text, end)).flatten();
            if let Some((inches, stop)) = inches.map(|(inches, _, stop)| (inches, stop)).or(bare) {
                found.push((text[start..stop].to_owned(), format!("{:.2} m", number * 0.3048 + inches * 0.0254)));
                at = stop;
                continue;
            }
            if unit == "'" {
                continue;
            }
        }
        if let Some(other) = converted(if negative { -number } else { number }, &unit) {
            found.push((text[start..end].to_owned(), other));
        }
    }
    found
}

fn digits(text: &str, at: usize) -> Option<(f64, usize)> {
    let rest = text.get(at..)?;
    let len = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
    let number = rest[..len].trim_end_matches('.');
    Some((number.parse().ok()?, at + number.len()))
}

/// The number at `at`, its unit in lower case, and where they end.
fn measure(text: &str, at: usize) -> Option<(f64, String, usize)> {
    let (number, end) = digits(text, at)?;
    let rest = &text[end..];
    let gap = rest.len() - rest.trim_start_matches(' ').len();
    let unit = &rest[gap..];
    if gap > 1 {
        return None;
    }
    if unit.starts_with(['\'', '"']) {
        return (gap == 0).then(|| (number, unit[..1].to_owned(), end + 1));
    }
    let len = unit.find(|c: char| !(c.is_ascii_alphabetic() || c == '/' || c == '°')).unwrap_or(unit.len());
    let name = unit[..len].trim_end_matches('/').to_lowercase();
    if name.is_empty() || unit[len..].starts_with(|c: char| c.is_alphanumeric()) {
        return None;
    }
    let name = name.trim_start_matches('°').to_owned();
    Some((number, name, end + gap + len))
}

fn converted(n: f64, unit: &str) -> Option<String> {
    Some(match unit {
        "f" | "fahrenheit" => format!("{:.1} °C", (n - 32.0) * 5.0 / 9.0),
        "c" | "celsius" => format!("{:.1} °F", n * 9.0 / 5.0 + 32.0),
        "ft" | "feet" | "foot" => format!("{:.2} m", n * 0.3048),
        "in" | "inch" | "inches" => format!("{:.2} cm", n * 2.54),
        "lb" | "lbs" | "pound" | "pounds" => format!("{:.2} kg", n * 0.453_592_37),
        "oz" | "ounce" | "ounces" => format!("{:.1} g", n * 28.349_523),
        "mi" | "mile" | "miles" => format!("{:.2} km", n * 1.609_344),
        "mph" | "m/h" => format!("{:.1} km/h", n * 1.609_344),
        "cm" | "centimeter" | "centimeters" => format!("{:.2} in", n / 2.54),
        "m" | "meter" | "meters" | "metre" | "metres" => {
            let inches = (n / 0.0254).round();
            format!("{} ft {} in", (inches / 12.0).floor(), inches % 12.0)
        }
        "km" | "kms" | "kilometer" | "kilometers" | "kilometre" | "kilometres" => format!("{:.2} mi", n / 1.609_344),
        "g" | "gram" | "grams" => format!("{:.2} oz", n / 28.349_523),
        "kg" | "kgs" | "kilo" | "kilos" | "kilogram" | "kilograms" => format!("{:.1} lb", n / 0.453_592_37),
        "km/h" | "kmh" | "kph" | "kmph" => format!("{:.1} mph", n / 1.609_344),
        _ => return None,
    })
}

/// MessageColors: the colours written in `text`, as they are written and as `0xRRGGBB`.
pub fn colors(text: &str) -> Vec<(String, u32)> {
    let mut found: Vec<(String, u32)> = Vec::new();
    for (at, _) in text.match_indices('#') {
        if text[..at].ends_with(|c: char| c.is_alphanumeric() || c == '<' || c == '&' || c == '/') {
            continue;
        }
        let rest = &text[at + 1..];
        let len = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
        if rest[len..].starts_with(|c: char| c.is_alphanumeric() || c == '_') {
            continue;
        }
        if let Some(color) = hex(&rest[..len]) {
            found.push((text[at..=at + len].to_owned(), color));
        }
    }
    let lower = text.to_ascii_lowercase();
    for (at, _) in lower.match_indices("rgb") {
        let Some(open) = lower[at..].find('(').filter(|open| *open <= 4).map(|open| at + open) else { continue };
        let Some(close) = lower[open..].find(')').map(|close| open + close) else { continue };
        let parts: Vec<u32> = lower[open + 1..close].split([',', ' ']).filter(|part| !part.is_empty()).take(3).filter_map(|part| part.parse().ok().filter(|part| *part < 256)).collect();
        if let [r, g, b] = parts[..] {
            found.push((text[at..=close].to_owned(), r << 16 | g << 8 | b));
        }
    }
    found.dedup();
    found.truncate(8);
    found
}

/// `RRGGBB` or `RGB`.
pub fn hex(text: &str) -> Option<u32> {
    let text = text.trim().trim_start_matches('#');
    let value = u32::from_str_radix(text, 16).ok()?;
    match text.len() {
        6 => Some(value),
        3 => Some([8, 4, 0].iter().fold(0, |all, shift| all << 8 | (value >> shift & 15) * 17)),
        _ => None,
    }
}

/// MarkdownTables: the first table in `text`, its columns lined up.
pub fn table(text: &str) -> Option<String> {
    let cells = |line: &str| -> Vec<String> {
        line.trim().trim_start_matches('|').trim_end_matches('|').split('|').map(|cell| cell.trim().replace('`', "'")).collect()
    };
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|line| {
        line.contains('|') && line.contains('-') && line.trim().chars().all(|c| "|-: ".contains(c))
    })?;
    let head = lines.get(at.checked_sub(1)?).filter(|head| head.contains('|'))?;
    let mut rows = vec![cells(head)];
    rows.extend(lines[at + 1..].iter().take_while(|line| line.contains('|')).map(|line| cells(line)));
    let columns = rows[0].len();
    let widths: Vec<usize> = (0..columns).map(|at| rows.iter().filter_map(|row| row.get(at)).map(|cell| cell.chars().count()).max().unwrap_or(0)).collect();
    let mut out = String::new();
    for (at, row) in rows.iter().enumerate() {
        let line: Vec<String> = widths.iter().enumerate().map(|(at, width)| format!("{:<width$}", row.get(at).map_or("", String::as_str))).collect();
        out.push_str(line.join(" │ ").trim_end());
        out.push('\n');
        if at == 0 {
            out.push_str(&widths.iter().map(|width| "─".repeat(*width)).collect::<Vec<_>>().join("─┼─"));
            out.push('\n');
        }
    }
    Some(out)
}

/// The server, channel and message of each message link in `text`. Server 0 is a direct message.
pub fn message_links(text: &str) -> Vec<(u64, u64, u64)> {
    text.match_indices("/channels/")
        .filter(|(at, _)| ["discord.com", "discordapp.com"].iter().any(|host| text[..*at].ends_with(host)))
        .filter_map(|(at, start)| {
            let mut parts = text[at + start.len()..].split(|c: char| !(c.is_ascii_digit() || "@me".contains(c)));
            let guild = parts.next()?;
            let guild = if guild == "@me" { 0 } else { guild.parse().ok()? };
            Some((guild, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
        })
        .collect()
}

/// The codes of the invites in `text`.
pub fn invites(text: &str) -> Vec<&str> {
    ["discord.gg/", "discord.com/invite/", "discordapp.com/invite/"]
        .iter()
        .flat_map(|start| text.match_indices(start).map(|(at, start)| &text[at + start.len()..]))
        .map(|rest| &rest[..rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).unwrap_or(rest.len())])
        .filter(|code| (2..=64).contains(&code.len()))
        .collect()
}

/// Every web link in `text`.
pub fn urls(text: &str) -> Vec<&str> {
    ["https://", "http://"]
        .iter()
        .flat_map(|start| text.match_indices(start).map(|(at, _)| &text[at..]))
        .map(|rest| rest[..rest.find(|c: char| c.is_whitespace() || "<>|".contains(c)).unwrap_or(rest.len())].trim_end_matches(['.', ',', '!', '?', ')', ';', ':', '"', '\'', '*', '_']))
        .collect()
}

/// The host of `url`, in lower case, without `www.`, its login or its port.
pub fn host(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#', '\\']).next()?.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).trim_end_matches('.').to_owned();
    host.contains('.').then_some(host)
}

/// The custom emojis in `text`: whether each moves, its name, its id and how it is written.
pub fn emojis(text: &str) -> Vec<(bool, &str, u64, &str)> {
    let mut found = Vec::new();
    for (at, _) in text.match_indices('<') {
        let rest = &text[at..];
        let Some(end) = rest.find('>') else { continue };
        let inner = &rest[1..end];
        let (moves, inner) = inner.strip_prefix('a').filter(|inner| inner.starts_with(':')).map_or((false, inner), |inner| (true, inner));
        let Some((name, id)) = inner.strip_prefix(':').and_then(|inner| inner.split_once(':')) else { continue };
        if let Ok(id) = id.parse() {
            found.push((moves, name, id, &rest[..=end]));
        }
    }
    found
}

/// WhitelistedEmojis: `text` with every custom emoji not in `allowed` (names or ids) as `:name:`.
pub fn plain_emojis(text: &str, allowed: &[String]) -> Option<String> {
    let mut out = text.to_owned();
    for (_, name, id, whole) in emojis(text) {
        if !allowed.iter().any(|item| item.eq_ignore_ascii_case(name) || *item == id.to_string()) {
            out = out.replace(whole, &format!(":{name}:"));
        }
    }
    (out != text).then_some(out)
}

/// RichMagnetLinks: the names of the magnet links in `text`.
pub fn magnets(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter_map(|word| word.trim_matches(['<', '>']).strip_prefix("magnet:?"))
        .map(|query| {
            let name = query.split('&').find_map(|pair| pair.strip_prefix("dn="));
            name.map_or_else(|| "unnamed".to_owned(), |name| unescape(&name.replace('+', " ")))
        })
        .collect()
}

/// `%20` and the like decoded.
pub fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'%').then(|| text.get(at + 1..at + 3)).flatten().and_then(|code| u8::from_str_radix(code, 16).ok());
        out.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// FriendshipRanks: the rank of a friendship `days` old.
pub const fn rank(days: u64) -> (&'static str, &'static str) {
    match days {
        0..30 => ("🌱", "Sprout"),
        30..90 => ("🌸", "Blooming"),
        90..182 => ("🔥", "Burning"),
        182..365 => ("⚔️", "Fighter"),
        365..730 => ("⭐", "Star"),
        730..1826 => ("👑", "Royal"),
        _ => ("💎", "Besties"),
    }
}

/// ShowBadgesInChat: the badges in a user's `public_flags`.
pub fn badges(flags: u64) -> Vec<&'static str> {
    const BADGES: [(u32, &str); 13] = [
        (0, "Staff"), (1, "Partner"), (2, "HypeSquad Events"), (3, "Bug Hunter"), (6, "Bravery"), (7, "Brilliance"), (8, "Balance"),
        (9, "Early Supporter"), (14, "Bug Hunter Gold"), (16, "Verified Bot"), (17, "Early Bot Developer"), (18, "Moderator Alumni"), (22, "Active Developer"),
    ];
    BADGES.iter().filter(|(bit, _)| flags >> bit & 1 == 1).map(|(_, name)| *name).collect()
}

/// ZipPreview: the names and sizes in a ZIP file's list, or none when it isn't one.
pub fn zip(bytes: &[u8]) -> Option<Vec<(String, u32)>> {
    let short = |at: usize| Some(usize::from(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?)));
    let long = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    let end = bytes.windows(4).rposition(|four| four == b"PK\x05\x06")?;
    let mut at = long(end + 16)? as usize;
    let mut files = Vec::new();
    for _ in 0..short(end + 10)? {
        if bytes.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let name = short(at + 28)?;
        files.push((String::from_utf8_lossy(bytes.get(at + 46..at + 46 + name)?).into_owned(), long(at + 24)?));
        at += 46 + name + short(at + 30)? + short(at + 32)?;
    }
    Some(files)
}

/// `1.4 MB`.
pub fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KB", bytes as f64 / 1024.0),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// The numbers in `text`, which holds ids between anything else.
pub fn ids(text: &str) -> Vec<u64> {
    text.split(|c: char| !c.is_ascii_digit()).filter(|id| id.len() >= 15).filter_map(|id| id.parse().ok()).collect()
}

/// Streaks: how many days in a row, up to `today` or the day before, are in `days`.
pub fn streak(days: &[u32], today: u32) -> u32 {
    let mut day = if days.contains(&today) { today } else { today.saturating_sub(1) };
    let mut count = 0;
    while days.contains(&day) {
        count += 1;
        day = day.saturating_sub(1);
    }
    count
}

/// The name and the sticker numbers of a pack's page in LINE's store.
#[must_use]
pub fn line_pack(page: &str) -> Option<(String, Vec<u64>)> {
    let (_, after) = page.split_once("sticker-name-title")?;
    let name = after.split_once('>')?.1.split_once('<')?.0.trim();
    let name = name.replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    let mut stickers = Vec::new();
    for part in page.split("stickershop/v1/sticker/").skip(1) {
        let number = part.split('/').next().and_then(|number| number.parse().ok());
        if let Some(number) = number.filter(|number| !stickers.contains(number)) {
            stickers.push(number);
        }
    }
    (!name.is_empty() && !stickers.is_empty()).then_some((name, stickers))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_zones() {
        assert_eq!(made(175_928_847_299_117_063), 1_462_015_105_796);
        assert_eq!(["12", "300", "3700", "100000"].map(|s| lasting(s.parse().unwrap())), ["12s", "5m", "1h 1m", "1d 3h"]);
        assert_eq!(clock(1_767_268_800_000, 5 * 3600 + 1800), "17:30");
        assert_eq!([zone("UTC+5:45"), zone("-3"), zone("gmt"), zone("Paris"), zone("+20")], [Some(20_700), Some(-10_800), Some(0), None, None]);
    }

    #[test]
    fn base64_both_ways() {
        for text in ["", "a", "ab", "abc", "Hello, wörld"] {
            assert_eq!(unbase64(&base64(text.as_bytes())).as_deref(), Some(text.as_bytes()));
        }
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(decoded("look: SGVsbG8gd29ybGQ= ok something"), ["Hello world"]);
        assert!(decoded("just some ordinary words").is_empty());
    }

    #[test]
    fn units_convert() {
        let read = |text| units(text).into_iter().map(|(_, to)| to).collect::<Vec<_>>();
        assert_eq!(read("it's 72°F and 10 km away"), ["22.2 °C", "6.21 mi"]);
        assert_eq!(read("I'm 5'11\" or 5 ft 11 in, 180 lbs"), ["1.80 m", "1.80 m", "81.65 kg"]);
        assert_eq!(read("-40c at 1.83 m"), ["-40.0 °F", "6 ft 0 in"]);
        assert!(read("5 people in 2024, 3 more, h264, #5c").is_empty(), "{:?}", units("5 people in 2024, 3 more, h264, #5c"));
    }

    #[test]
    fn colors_and_tones() {
        assert_eq!(colors("use #FF0042, #39f or rgb(1, 2, 3)"), [("#FF0042".to_owned(), 0xFF0042), ("#39f".to_owned(), 0x3399FF), ("rgb(1, 2, 3)".to_owned(), 0x010203)]);
        assert!(colors("<#123456> #12345 a#fff #general").is_empty());
        assert_eq!(tones("ok /srs (/J) and/or /nope"), [("/srs", "serious"), ("/J", "joking")]);
    }

    #[test]
    fn tables_line_up() {
        assert_eq!(table("hi\n| a | long |\n|---|:-:|\n| bbb | c |\nbye").unwrap(), "a   │ long\n────┼─────\nbbb │ c\n");
        assert_eq!(table("|a|b|\n|-|-|\n|1|2|").unwrap(), "a │ b\n──┼──\n1 │ 2\n");
        assert_eq!(table("a | b"), None);
        assert_eq!(table("|--|"), None);
    }

    #[test]
    fn finds_links() {
        assert_eq!(message_links("https://canary.discord.com/channels/1/2/3?x https://discord.com/channels/@me/4/5 https://evil.com/channels/1/2/3"), [(1, 2, 3), (0, 4, 5)]);
        assert_eq!(invites("discord.gg/abc-1, https://discord.com/invite/xyz)"), ["abc-1", "xyz"]);
        assert_eq!(urls("(https://a.b/c). <http://d.e>"), ["https://a.b/c", "http://d.e"]);
        assert_eq!(host("https://user@WWW.Evil.com:80/x").as_deref(), Some("evil.com"));
        assert_eq!(emojis("<a:hi:12> <:no:x> <@1>"), [(true, "hi", 12, "<a:hi:12>")]);
        assert_eq!(plain_emojis("<:a:1><:b:2>", &["a".to_owned()]).as_deref(), Some("<:a:1>:b:"));
        assert_eq!(magnets("magnet:?xt=urn:1&dn=Big+Buck%20Bunny"), ["Big Buck Bunny"]);
        assert_eq!(ids("<@123456789012345678>, 42"), [123_456_789_012_345_678]);
    }

    #[test]
    fn reads_a_zip() {
        // One stored file, "a.txt" holding "hi".
        let mut file = b"PK\x03\x04\x0a\0\0\0\0\0\0\0\0\0\0\0\0\0\x02\0\0\0\x02\0\0\0\x05\0\0\0a.txthi".to_vec();
        let start = file.len() as u32;
        file.extend(b"PK\x01\x02\x14\0\x0a\0\0\0\0\0\0\0\0\0\0\0\0\0\x02\0\0\0\x02\0\0\0\x05\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0a.txt");
        let len = file.len() as u32 - start;
        file.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
        file.extend(len.to_le_bytes());
        file.extend(start.to_le_bytes());
        file.extend([0, 0]);
        assert_eq!(zip(&file), Some(vec![("a.txt".to_owned(), 2)]));
        assert_eq!(zip(b"not a zip"), None);
        assert_eq!(zip(&file[..file.len() - 12]), None);
    }

    #[test]
    fn counts_streaks() {
        assert_eq!([streak(&[7, 8, 9], 9), streak(&[7, 8, 9], 10), streak(&[7, 9], 11), streak(&[], 3)], [3, 3, 0, 0]);
        assert_eq!(rank(400).1, "Star");
        assert_eq!(badges(1 << 22 | 1 << 6), ["Bravery", "Active Developer"]);
    }

    #[test]
    fn line_packs() {
        let page = r#"<p class="x" data-test="sticker-name-title">Cats &amp; Dogs</p><li data-preview='{"staticUrl":"https://stickershop.line-scdn.net/stickershop/v1/product/7/main.png"}'>
            <li data-preview='{"staticUrl":"https://stickershop.line-scdn.net/stickershop/v1/sticker/11/android/sticker.png","fallbackStaticUrl":"https://stickershop.line-scdn.net/stickershop/v1/sticker/11/android/sticker.png"}'>
            <li data-preview='{"staticUrl":"https://stickershop.line-scdn.net/stickershop/v1/sticker/12/android/sticker.png"}'>"#;
        assert_eq!(line_pack(page), Some(("Cats & Dogs".to_owned(), vec![11, 12])));
        assert_eq!(line_pack("<html>Not sold here</html>"), None);
    }
}
