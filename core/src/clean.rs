//! CleanChannelName's cleaning: styled letters made plain, emojis and decoration taken out.

const SMALL: &[(char, char)] = &[
    ('ᴀ', 'a'), ('ʙ', 'b'), ('ᴄ', 'c'), ('ᴅ', 'd'), ('ᴇ', 'e'), ('ꜰ', 'f'), ('ɢ', 'g'), ('ʜ', 'h'), ('ɪ', 'i'), ('ᴊ', 'j'), ('ᴋ', 'k'), ('ʟ', 'l'), ('ᴍ', 'm'),
    ('ɴ', 'n'), ('ᴏ', 'o'), ('ᴘ', 'p'), ('ǫ', 'q'), ('ʀ', 'r'), ('ꜱ', 's'), ('ᴛ', 't'), ('ᴜ', 'u'), ('ᴠ', 'v'), ('ᴡ', 'w'), ('ʏ', 'y'), ('ᴢ', 'z'),
];

/// The plain letter of a mathematical, full width, circled or small capital one.
fn plain(c: char) -> char {
    let letter = |at: u32| char::from_u32(if at < 26 { 65 + at } else { 71 + at }).unwrap_or(c);
    match u32::from(c) {
        at @ 0x1D400..=0x1D6A3 => letter((at - 0x1D400) % 52),
        at @ 0x1D7CE..=0x1D7FF => char::from_u32(48 + (at - 0x1D7CE) % 10).unwrap_or(c),
        at @ 0xFF01..=0xFF5E => char::from_u32(at - 0xFEE0).unwrap_or(c),
        at @ 0x24B6..=0x24E9 => letter(at - 0x24B6),
        _ => SMALL.iter().find(|(small, _)| *small == c).map_or(c, |(_, plain)| *plain),
    }
}

fn pictured(c: char) -> bool {
    matches!(u32::from(c), 0xA9 | 0xAE | 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2194..=0x21AA | 0x2300..=0x23FF | 0x25AA..=0x25FE | 0x2600..=0x27BF | 0x2B05..=0x2B55 | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x1F000..=0x1FAFF)
}

/// `name` without decoration, or as it is when nothing is left. Categories and voice channels keep spaces.
pub fn channel_name(name: &str, spaces: bool) -> String {
    let between = if spaces { ' ' } else { '-' };
    let ascii = |c: char| matches!(c, ' '..='~');
    let mut kept: Vec<char> = Vec::new();
    let mut letters = name.chars().map(plain).peekable();
    while let Some(c) = letters.next() {
        if pictured(c) {
            // What hugs an emoji goes with it: joiners, skin tones and bars.
            if kept.last().is_some_and(|last| !ascii(*last)) {
                kept.pop();
            }
            letters.next_if(|next| !ascii(*next) && !pictured(*next));
        } else {
            kept.push(c);
        }
    }
    let mut out = String::new();
    let mut letters = kept.into_iter().peekable();
    while let Some(c) = letters.next() {
        if c == '|' || !(ascii(c) || c.is_alphabetic()) {
            if out.ends_with('-') {
                out.pop();
            }
            letters.next_if_eq(&'-');
            out.push(between);
        } else if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    let clean = out.trim_matches(|c| c == '-' || c == ' ');
    if clean.is_empty() { name.to_owned() } else { clean.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::channel_name;

    #[test]
    fn names() {
        for (from, to) in [("💬│general", "general"), ("🎉-𝗇𝖾𝗐𝗌-🎉", "news"), ("ɢᴇɴᴇʀᴀʟ・ᴄʜᴀᴛ", "general-chat"), ("off-topic", "off-topic"), ("🔥🔥", "🔥🔥"), ("ｃｈａｔ", "chat"), ("日本語", "日本語")] {
            assert_eq!(channel_name(from, false), to, "{from}");
        }
        assert_eq!(channel_name("🔊┃Gaming Room", true), "Gaming Room");
    }
}
