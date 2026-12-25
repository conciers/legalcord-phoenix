//! Text commands.

use unicode_normalization::UnicodeNormalization;

use crate::rng::Rng;

/// Alternates lower and upper case, counting letters only.
#[must_use]
pub fn mock(text: &str) -> String {
    let mut upper = true;
    text.chars()
        .flat_map(|c| {
            if c.is_alphabetic() {
                upper = !upper;
            }
            let cased: Vec<char> = if !c.is_alphabetic() {
                vec![c]
            } else if upper {
                c.to_uppercase().collect()
            } else {
                c.to_lowercase().collect()
            };
            cased
        })
        .collect()
}

/// Latin letters in Unicode's bold script.
#[must_use]
pub fn script(text: &str) -> String {
    text.chars()
        .map(|c| {
            let at = match c {
                'A'..='Z' => 0x1D4D0 + (c as u32 - 'A' as u32),
                'a'..='z' => 0x1D4EA + (c as u32 - 'a' as u32),
                _ => return c,
            };
            char::from_u32(at).unwrap_or(c)
        })
        .collect()
}

/// International Morse code.
const MORSE: &[(char, &str)] = &[
    ('a', ".-"), ('b', "-..."), ('c', "-.-."), ('d', "-.."), ('e', "."), ('f', "..-."),
    ('g', "--."), ('h', "...."), ('i', ".."), ('j', ".---"), ('k', "-.-"), ('l', ".-.."),
    ('m', "--"), ('n', "-."), ('o', "---"), ('p', ".--."), ('q', "--.-"), ('r', ".-."),
    ('s', "..."), ('t', "-"), ('u', "..-"), ('v', "...-"), ('w', ".--"), ('x', "-..-"),
    ('y', "-.--"), ('z', "--.."), ('0', "-----"), ('1', ".----"), ('2', "..---"),
    ('3', "...--"), ('4', "....-"), ('5', "....."), ('6', "-...."), ('7', "--..."),
    ('8', "---.."), ('9', "----."), ('.', ".-.-.-"), (',', "--..--"), ('?', "..--.."),
    ('!', "-.-.--"), ('/', "-..-."), ('@', ".--.-."), ('-', "-....-"), ('\'', ".----."),
];

/// Translates to Morse, or back when `text` already is Morse. None when
/// nothing in it translates.
#[must_use]
pub fn morse(text: &str) -> Option<String> {
    let text = text.trim();
    let coded = !text.is_empty() && text.chars().all(|c| matches!(c, '.' | '-' | '/' | ' '));
    let words: Vec<String> = if coded {
        text.split('/')
            .map(|word| {
                word.split_whitespace()
                    .filter_map(|code| MORSE.iter().find(|(_, m)| *m == code).map(|(c, _)| *c))
                    .collect()
            })
            .collect()
    } else {
        text.to_lowercase()
            .split_whitespace()
            .map(|word| {
                word.chars()
                    .filter_map(|c| MORSE.iter().find(|(l, _)| *l == c).map(|(_, m)| *m))
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    };
    let words: Vec<String> = words.into_iter().filter(|word| !word.is_empty()).collect();
    (!words.is_empty()).then(|| words.join(if coded { " " } else { " / " }))
}

const SIGN_OFFS: &[&str] = &["uwu", "owo", ">w<", ":3", "*wiggles*", "*happy noises*", "(>ω<)", "✨"];

/// Baby talk. Links, mentions and emoji codes stay as they are.
#[must_use]
pub fn uwuify(text: &str, rng: &mut Rng) -> String {
    let mut out = String::new();
    for piece in text.split_inclusive(char::is_whitespace) {
        let kept = piece.contains("://") || piece.starts_with(['<', ':', '`']);
        if kept {
            out.push_str(piece);
            continue;
        }
        let mut letters = piece.chars().peekable();
        while let Some(c) = letters.next() {
            match c {
                'l' | 'r' => out.push('w'),
                'L' | 'R' => out.push('W'),
                'n' | 'N' if letters.peek().is_some_and(|c| "aeou".contains(*c)) => {
                    out.push(c);
                    out.push('y');
                }
                _ => out.push(c),
            }
        }
    }
    if let Some(end) = rng.pick(SIGN_OFFS) {
        out.push(' ');
        out.push_str(end);
    }
    out
}

/// Discord's message limit, in characters.
pub const MESSAGE_LIMIT: usize = 2000;

/// `/transform`. An error says what to change.
pub fn transform(
    text: &str,
    case: &str,
    form: Option<&str>,
    reverse: bool,
    repeat: i64,
) -> Result<String, String> {
    let mut out = match case {
        "lower" => text.to_lowercase(),
        "upper" => text.to_uppercase(),
        _ => text.to_owned(),
    };
    out = match form {
        Some("NFC") => out.nfc().collect(),
        Some("NFD") => out.nfd().collect(),
        Some("NFKC") => out.nfkc().collect(),
        Some("NFKD") => out.nfkd().collect(),
        _ => out,
    };
    if reverse {
        out = out.chars().rev().collect();
    }
    let times = usize::try_from(repeat).ok().filter(|n| *n > 0).ok_or("Repeat it at least once")?;
    if out.chars().count().saturating_mul(times) > MESSAGE_LIMIT {
        return Err(format!("That is over Discord's {MESSAGE_LIMIT} characters"));
    }
    Ok(out.repeat(times))
}

/// The non-empty choices in a comma-separated list.
#[must_use]
pub fn choices(list: &str) -> Vec<&str> {
    list.split(',').map(str::trim).filter(|choice| !choice.is_empty()).collect()
}

/// `text` for a URL query.
#[must_use]
pub fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// `text` cut to `limit` characters, with an ellipsis when cut.
#[must_use]
pub fn clip(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    text.chars().take(limit.saturating_sub(1)).chain(['…']).collect()
}

/// MD5, which Subsonic servers want a password mixed with. Not for keeping anything safe.
#[must_use]
pub fn md5(bytes: &[u8]) -> String {
    const TURNS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];
    let mut all = bytes.to_vec();
    all.push(0x80);
    while all.len() % 64 != 56 {
        all.push(0);
    }
    all.extend((bytes.len() as u64).wrapping_mul(8).to_le_bytes());
    let mut state = [0x6745_2301_u32, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];
    for block in all.chunks_exact(64) {
        let word = |at: usize| u32::from_le_bytes([block[at * 4], block[at * 4 + 1], block[at * 4 + 2], block[at * 4 + 3]]);
        let [mut a, mut b, mut c, mut d] = state;
        for step in 0..64 {
            let (mixed, at) = match step / 16 {
                0 => ((b & c) | (!b & d), step),
                1 => ((d & b) | (!d & c), (5 * step + 1) % 16),
                2 => (b ^ c ^ d, (3 * step + 5) % 16),
                _ => (c ^ (b | !d), (7 * step) % 16),
            };
            let sine = (((step + 1) as f64).sin().abs() * 4_294_967_296.0) as u32;
            let sum = a.wrapping_add(mixed).wrapping_add(sine).wrapping_add(word(at));
            (a, d, c, b) = (d, c, b, b.wrapping_add(sum.rotate_left(TURNS[step / 16][step % 4])));
        }
        for (total, part) in state.iter_mut().zip([a, b, c, d]) {
            *total = total.wrapping_add(part);
        }
    }
    state.iter().flat_map(|part| part.to_le_bytes()).map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mocks_by_letter() {
        assert_eq!(mock("hello, world"), "hElLo, WoRlD");
    }

    #[test]
    fn scripts_letters_only() {
        assert_eq!(script("Az 1"), "\u{1D4D0}\u{1D503} 1");
    }

    #[test]
    fn morse_goes_both_ways() {
        let coded = morse("SOS we 2").unwrap();
        assert_eq!(coded, "... --- ... / .-- . / ..---");
        assert_eq!(morse(&coded).unwrap(), "sos we 2");
        assert_eq!(morse("日本"), None);
        assert!(MORSE.iter().all(|(c, m)| MORSE.iter().filter(|(d, n)| c == d || m == n).count() == 1));
    }

    #[test]
    fn uwuify_leaves_links_and_mentions() {
        let out = uwuify("really nice https://a.io/rl <@12>", &mut Rng::new(3));
        assert!(out.starts_with("weawwy nice https://a.io/rl <@12> "), "{out}");
        assert!(uwuify("no", &mut Rng::new(3)).starts_with("nyo "));
    }

    #[test]
    fn transforms_and_refuses_too_much() {
        assert_eq!(transform("aB", "upper", None, true, 2).unwrap(), "BABA");
        assert_eq!(transform("ﬁ", "same", Some("NFKC"), false, 1).unwrap(), "fi");
        assert!(transform("abc", "same", None, false, 0).is_err());
        assert!(transform("abc", "same", None, false, i64::MAX).is_err());
    }

    #[test]
    fn small_helpers() {
        assert_eq!(choices(" a, ,b,"), ["a", "b"]);
        assert_eq!(encode("a b&é"), "a%20b%26%C3%A9");
        assert_eq!(clip("abcdef", 4), "abc…");
    }
}

/// Seconds since 1970 of an ISO 8601 UTC time like `2026-01-02T03:04:05+00:00`.
#[must_use]
pub fn epoch(iso: &str) -> Option<i64> {
    let part = |from: usize, to: usize| iso.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let (hour, minute, second) = (part(11, 13)?, part(14, 16)?, part(17, 19)?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from a March-based year, so leap days come last.
    let (y, m) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    let days = 365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (153 * m + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod time_tests {
    #[test]
    fn reads_iso_times() {
        assert_eq!(super::epoch("1970-01-01T00:00:00+00:00"), Some(0));
        assert_eq!(super::epoch("2024-02-29T12:00:00.123000+00:00"), Some(1_709_208_000));
        assert_eq!(super::epoch("soon"), None);
    }

    #[test]
    fn md5_as_the_standard_has_it() {
        assert_eq!(super::md5(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(super::md5(b"message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(super::md5(&b"1234567890".repeat(8)), "57edf4a22be3c955ac49da2e2107b67a");
    }
}
