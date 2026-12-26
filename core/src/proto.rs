//! Edits to the `status` part of Discord's settings, a protobuf whose other fields must survive.

const STATUS: u64 = 11;

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Fixed(&'a [u8]),
}

fn number(bytes: &mut &[u8]) -> Option<u64> {
    let mut value = 0u64;
    for shift in (0..64).step_by(7) {
        let (byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= u64::from(byte & 127) << shift;
        if *byte < 128 {
            return Some(value);
        }
    }
    None
}

/// Every field of a message, or none when it doesn't read to its end.
fn fields(mut bytes: &[u8]) -> Option<Vec<(u64, Field<'_>)>> {
    let mut found = Vec::new();
    while !bytes.is_empty() {
        let key = number(&mut bytes)?;
        let mut take = |len: usize| {
            let (taken, rest) = bytes.split_at_checked(len)?;
            bytes = rest;
            Some(taken)
        };
        let field = match key & 7 {
            1 => Field::Fixed(take(8)?),
            5 => Field::Fixed(take(4)?),
            0 => Field::Number(number(&mut bytes)?),
            2 => {
                let len = usize::try_from(number(&mut bytes)?).ok()?;
                let (taken, rest) = bytes.split_at_checked(len)?;
                bytes = rest;
                Field::Bytes(taken)
            }
            _ => return None,
        };
        found.push((key >> 3, field));
    }
    Some(found)
}

fn put_number(out: &mut Vec<u8>, mut value: u64) {
    while value > 127 {
        out.push(value as u8 | 128);
        value >>= 7;
    }
    out.push(value as u8);
}

fn put(out: &mut Vec<u8>, number: u64, bytes: &[u8]) {
    put_number(out, number << 3 | 2);
    put_number(out, bytes.len() as u64);
    out.extend(bytes);
}

/// `message` with field `number` replaced by `bytes`, or removed.
fn replaced(message: &[u8], number: u64, bytes: Option<&[u8]>) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(message.len() + 32);
    for (at, field) in fields(message)? {
        if at == number {
            continue;
        }
        match field {
            Field::Number(value) => {
                put_number(&mut out, at << 3);
                put_number(&mut out, value);
            }
            Field::Bytes(bytes) => put(&mut out, at, bytes),
            Field::Fixed(bytes) => {
                put_number(&mut out, at << 3 | if bytes.len() == 8 { 1 } else { 5 });
                out.extend(bytes);
            }
        }
    }
    if let Some(bytes) = bytes {
        put(&mut out, number, bytes);
    }
    Some(out)
}

fn inner(message: &[u8], number: u64) -> Option<&[u8]> {
    fields(message)?.into_iter().rev().find_map(|(at, field)| match field {
        Field::Bytes(bytes) if at == number => Some(bytes),
        _ => None,
    })
}

/// A custom status, ending at `until` in Unix milliseconds, 0 for never.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Custom {
    pub text: String,
    pub emoji: String,
    pub until: u64,
}

/// `online`, `idle`, `dnd` or `invisible`, from the whole settings.
pub fn status(settings: &[u8]) -> Option<String> {
    let value = inner(inner(settings, STATUS)?, 1)?;
    String::from_utf8(inner(value, 1)?.to_vec()).ok()
}

/// The settings to send for a new status and nothing else changed. The rest of the `status` part
/// goes along, since Discord replaces the part as a whole.
pub fn with_status(settings: &[u8], to: &str) -> Option<Vec<u8>> {
    let mut value = Vec::new();
    put(&mut value, 1, to.as_bytes());
    part(settings, 1, Some(&value))
}

pub fn with_custom(settings: &[u8], custom: Option<&Custom>) -> Option<Vec<u8>> {
    let value = custom.map(|custom| {
        let mut out = Vec::new();
        put(&mut out, 1, custom.text.as_bytes());
        if !custom.emoji.is_empty() {
            put(&mut out, 3, custom.emoji.as_bytes());
        }
        if custom.until > 0 {
            put_number(&mut out, 4 << 3 | 1);
            out.extend(custom.until.to_le_bytes());
        }
        out
    });
    part(settings, 2, value.as_deref())
}

fn part(settings: &[u8], number: u64, value: Option<&[u8]>) -> Option<Vec<u8>> {
    // Settings that don't read must not turn into settings that lose the custom status.
    fields(settings)?;
    let status = replaced(inner(settings, STATUS).unwrap_or_default(), number, value)?;
    let mut out = Vec::new();
    put(&mut out, STATUS, &status);
    Some(out)
}

/// The id and name of each server folder.
pub fn folders(settings: &[u8]) -> Vec<(u64, String)> {
    let list = inner(settings, 14).and_then(fields).unwrap_or_default();
    list.into_iter()
        .filter_map(|(at, field)| match field {
            Field::Bytes(folder) if at == 1 => {
                let id = fields(inner(folder, 2)?)?.into_iter().find_map(|(_, field)| match field {
                    Field::Number(id) => Some(id),
                    _ => None,
                })?;
                let name = inner(folder, 3).and_then(|name| inner(name, 1)).unwrap_or_default();
                Some((id, String::from_utf8_lossy(name).into_owned()))
            }
            _ => None,
        })
        .collect()
}

/// The servers in the folder called `name`, in any case.
pub fn folder_guilds(settings: &[u8], name: &str) -> Vec<u64> {
    let read = |bytes: &[u8]| bytes.try_into().map(u64::from_le_bytes).ok();
    let list = inner(settings, 14).and_then(fields).unwrap_or_default();
    let folder = list.into_iter().find_map(|(at, field)| match field {
        Field::Bytes(folder) if at == 1 => {
            let known = inner(folder, 3).and_then(|name| inner(name, 1))?;
            (String::from_utf8_lossy(known).to_lowercase() == name.to_lowercase()).then_some(folder)
        }
        _ => None,
    });
    let parts = folder.and_then(fields).unwrap_or_default().into_iter().filter(|(at, _)| *at == 1);
    parts
        .flat_map(|(_, field)| match field {
            Field::Bytes(packed) => packed.chunks_exact(8).filter_map(read).collect(),
            Field::Fixed(one) => read(one).into_iter().collect(),
            Field::Number(id) => vec![id],
        })
        .collect()
}

/// The servers and channels opened most, with how often, from the frecency settings.
pub fn frequent(settings: &[u8]) -> Vec<(u64, u64)> {
    let Some(entries) = inner(settings, 12).and_then(fields) else { return vec![] };
    let mut found: Vec<(u64, u64)> = entries.into_iter().filter_map(|(_, entry)| {
        let Field::Bytes(entry) = entry else { return None };
        let (mut id, mut uses) = (None, 0);
        for (at, field) in fields(entry)? {
            match field {
                Field::Fixed(bytes) if at == 1 => id = Some(u64::from_le_bytes(bytes.try_into().ok()?)),
                Field::Bytes(item) if at == 2 => {
                    uses = fields(item)?.into_iter().find_map(|(at, field)| if let (1, Field::Number(uses)) = (at, field) { Some(uses) } else { None }).unwrap_or(0);
                }
                _ => {}
            }
        }
        Some((id?, uses))
    }).collect();
    found.sort_by_key(|(_, uses)| std::cmp::Reverse(*uses));
    found
}

/// Your favorite emojis in order: a custom one's id, else the name.
pub fn favorites(settings: &[u8]) -> Vec<String> {
    let all = inner(settings, 5).and_then(fields).unwrap_or_default();
    all.into_iter().filter_map(|(at, field)| if let (1, Field::Bytes(name)) = (at, field) { String::from_utf8(name.to_vec()).ok() } else { None }).collect()
}

/// Frecency settings that hold nothing but these favorites. Discord leaves the parts not in it alone.
pub fn only_favorites(emojis: &[String]) -> Vec<u8> {
    let (mut list, mut out) = (Vec::new(), Vec::new());
    emojis.iter().for_each(|emoji| put(&mut list, 1, emoji.as_bytes()));
    put(&mut out, 5, &list);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_folders_servers() {
        let (mut name, mut folder, mut folders, mut all) = (vec![], vec![], vec![], vec![]);
        put(&mut name, 1, b"Games");
        put(&mut folder, 1, &[5u64.to_le_bytes(), 6u64.to_le_bytes()].concat());
        put(&mut folder, 3, &name);
        put(&mut folders, 1, &folder);
        put(&mut all, 14, &folders);
        assert_eq!(folder_guilds(&all, "games"), [5, 6]);
        assert!(folder_guilds(&all, "work").is_empty());
    }

    fn sample() -> Vec<u8> {
        let (mut text, mut custom, mut status, mut all) = (vec![], vec![], vec![], vec![]);
        put(&mut text, 1, b"online");
        put(&mut custom, 1, b"hello");
        put(&mut status, 1, &text);
        put(&mut status, 2, &custom);
        put(&mut status, 3, &[8, 1]);
        put(&mut all, 1, &[8, 7]);
        put(&mut all, STATUS, &status);
        let (mut folder, mut name, mut list) = (vec![], vec![], vec![]);
        put(&mut folder, 1, &[1, 0, 0, 0, 0, 0, 0, 0]);
        put(&mut folder, 2, &[8, 200, 1]);
        put(&mut name, 1, b"Games");
        put(&mut folder, 3, &name);
        put(&mut list, 1, &folder);
        put(&mut all, 14, &list);
        all
    }

    #[test]
    fn a_new_status_keeps_the_rest() {
        let sent = with_status(&sample(), "dnd").unwrap();
        assert_eq!(status(&sent).as_deref(), Some("dnd"));
        let part = inner(&sent, STATUS).unwrap();
        assert_eq!(inner(inner(part, 2).unwrap(), 1), Some(&b"hello"[..]));
        assert_eq!(inner(part, 3), Some(&[8, 1][..]));
        assert_eq!(fields(&sent).unwrap().len(), 1);
    }

    #[test]
    fn a_custom_status_comes_and_goes() {
        let custom = Custom { text: "hi".to_owned(), emoji: "🎮".to_owned(), until: 5 };
        let sent = with_custom(&sample(), Some(&custom)).unwrap();
        assert_eq!(status(&sent).as_deref(), Some("online"));
        let part = inner(inner(&sent, STATUS).unwrap(), 2).unwrap();
        assert_eq!((inner(part, 1), inner(part, 3)), (Some(&b"hi"[..]), Some("🎮".as_bytes())));
        assert!(part.ends_with(&[33, 5, 0, 0, 0, 0, 0, 0, 0]));
        assert_eq!(inner(inner(&with_custom(&sample(), None).unwrap(), STATUS).unwrap(), 2), None);
    }

    #[test]
    fn broken_settings_change_nothing() {
        let mut broken = sample();
        broken.pop();
        assert_eq!(with_status(&broken, "dnd"), None);
        assert_eq!(folders(&sample()), [(200, "Games".to_owned())]);
    }

    #[test]
    fn frecency() {
        let emojis = ["123".to_owned(), "thumbsup".to_owned()];
        let mut all = super::only_favorites(&emojis);
        assert_eq!(super::favorites(&all), emojis);
        let mut entries = Vec::new();
        for (id, uses) in [(7u64, 2u8), (9, 5)] {
            let mut entry = vec![1 << 3 | 1];
            entry.extend(id.to_le_bytes());
            super::put(&mut entry, 2, &[1 << 3, uses]);
            super::put(&mut entries, 1, &entry);
        }
        super::put(&mut all, 12, &entries);
        assert_eq!(super::frequent(&all), [(9, 5), (7, 2)]);
    }
}
