//! Securecord's message format, version 2: AES-256-GCM under a PBKDF2-SHA256 key, so messages
//! read both ways with Illegalcord users who share the password.

use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::{Aead, Payload}};
use pbkdf2::pbkdf2_hmac;
use sha2::{Digest, Sha256};

use crate::reading::{base64, unbase64};

const START: &str = "🔒SECURE:";
const END: &str = ":ENDSECURE";
const ABOUT: &[u8] = b"Securecord:v2";
const OLD_ROUNDS: u32 = 200_000;
const MOST_ROUNDS: u32 = 600_000;
/// What Securecord itself uses for a new message.
pub const ROUNDS: u32 = 310_000;

pub fn sealed(text: &str) -> bool {
    text.starts_with(START) && text.ends_with(END)
}

/// A password stretched with one salt. Slow to make, quick to use.
#[derive(Clone)]
pub struct Key {
    salt: [u8; 32],
    rounds: u32,
    cipher: Aes256Gcm,
}

impl Key {
    pub fn stretch(password: &str, salt: [u8; 32], rounds: u32) -> Self {
        let mut key = [0u8; 32];
        pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, rounds, &mut key);
        Self { salt, rounds, cipher: Aes256Gcm::new(&key.into()) }
    }

    /// A key to lock with. Plugins get no secure random numbers, so its salt is a hash of the
    /// password and `once`, which must never repeat.
    pub fn new(password: &str, once: &[u64], rounds: u32) -> Result<Self, &'static str> {
        if password.chars().count() < 12 {
            return Err("The password needs at least 12 characters");
        }
        let salt = digest(&[b"salt", password.as_bytes()], once);
        Ok(Self::stretch(password, salt, rounds.clamp(100_000, MOST_ROUNDS)))
    }

    pub fn fits(&self, message: &Sealed) -> bool {
        self.salt == message.salt && self.rounds == message.rounds
    }

    /// `text` locked. `once` must differ for every message under this key, since it makes the
    /// nonce.
    pub fn seal(&self, text: &str, once: &[u64]) -> Result<String, &'static str> {
        let nonce = digest(&[b"nonce", &self.salt, text.as_bytes()], once);
        let locked = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce[..12]), Payload { msg: text.as_bytes(), aad: ABOUT })
            .map_err(|_| "The message couldn't be locked")?;
        let mut all = vec![2];
        all.extend(self.rounds.to_be_bytes());
        all.extend(self.salt);
        all.extend(&nonce[..12]);
        all.extend(locked);
        let sealed = format!("{START}{}{END}", base64(&all));
        if sealed.encode_utf16().count() > 2000 { Err("The message is too long to lock") } else { Ok(sealed) }
    }

    pub fn open(&self, message: &Sealed) -> Option<String> {
        let payload = Payload { msg: &message.locked, aad: message.about };
        String::from_utf8(self.cipher.decrypt(Nonce::from_slice(&message.nonce), payload).ok()?).ok()
    }
}

fn digest(parts: &[&[u8]], once: &[u64]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    for part in once {
        hash.update(part.to_le_bytes());
    }
    hash.finalize().into()
}

/// A locked message, taken apart.
pub struct Sealed {
    pub salt: [u8; 32],
    pub rounds: u32,
    nonce: [u8; 12],
    about: &'static [u8],
    locked: Vec<u8>,
}

impl Sealed {
    pub fn read(message: &str) -> Option<Self> {
        let bytes = unbase64(message.strip_prefix(START)?.strip_suffix(END)?.trim())?;
        let (version, rest) = bytes.split_first()?;
        let (rounds, about, rest) = match version {
            1 => (OLD_ROUNDS, &[][..], rest),
            2 => {
                let (rounds, rest) = rest.split_first_chunk()?;
                (u32::from_be_bytes(*rounds), ABOUT, rest)
            }
            _ => return None,
        };
        // A stranger's message must not keep the plugin busy for minutes.
        if !(1..=MOST_ROUNDS).contains(&rounds) {
            return None;
        }
        let (salt, rest) = rest.split_first_chunk()?;
        let (nonce, locked) = rest.split_first_chunk()?;
        Some(Self { salt: *salt, rounds, nonce: *nonce, about, locked: locked.to_vec() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "correct horse battery";

    #[test]
    fn locks_and_opens() {
        let key = Key::new(PASSWORD, &[7], 100_000).unwrap();
        let text = key.seal("hi there 🎉", &[1, 2]).unwrap();
        assert!(sealed(&text));
        let message = Sealed::read(&text).unwrap();
        assert!(key.fits(&message));
        assert_eq!(key.open(&message).as_deref(), Some("hi there 🎉"));
        assert_eq!(Key::stretch(PASSWORD, message.salt, message.rounds).open(&message).as_deref(), Some("hi there 🎉"));
        assert_eq!(Key::stretch("another password", message.salt, message.rounds).open(&message), None);
        assert_ne!(text, key.seal("hi there 🎉", &[1, 3]).unwrap());
        assert!(Key::new("short", &[1], 100_000).is_err());
        assert!(key.seal(&"x".repeat(1500), &[1]).is_err());
        assert!(Sealed::read("🔒SECURE:AAAA:ENDSECURE").is_none());
        // A changed byte is refused, not misread.
        let mut changed = Sealed::read(&text).unwrap();
        changed.locked[0] ^= 1;
        assert_eq!(key.open(&changed), None);
    }
}
