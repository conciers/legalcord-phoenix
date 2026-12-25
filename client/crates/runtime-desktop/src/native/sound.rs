//! Short sounds made here, so no sound file ships with it.

use std::sync::{
   OnceLock,
   mpsc::{
      Sender,
      channel,
   },
};

use windows_sys::Win32::Media::Audio::{
   PlaySoundW,
   SND_MEMORY,
   SND_NODEFAULT,
   SND_SYNC,
};

const RATE: u32 = 22_050;

#[derive(Clone, PartialEq, Debug)]
pub enum Sound {
   /// A key's click.
   Key,
   /// A low boom.
   Boom,
   /// A blip per letter.
   Speak(String),
}

impl Sound {
   pub fn named(name: &str) -> Option<Self> {
      Some(match name.split_once(':').unwrap_or((name, "")) {
         ("key", _) => Self::Key,
         ("boom", _) => Self::Boom,
         ("speak", words) => Self::Speak(words.chars().take(60).collect()),
         _ => return None,
      })
   }

   fn samples(&self) -> Vec<f32> {
      let make = |ms: u32, at: &dyn Fn(f32) -> f32| {
         (0..RATE * ms / 1000)
            .map(|n| at(n as f32 / RATE as f32))
            .collect::<Vec<_>>()
      };
      let wave = |t: f32, hertz: f32| (t * hertz * std::f32::consts::TAU).sin();
      match self {
         Self::Key => {
            make(28, &|t| {
               (wave(t, 2300.0) * 0.5 + wave(t, 3710.0) * 0.3 + wave(t, 410.0) * 0.5)
                  * (-t * 190.0).exp()
            })
         },
         Self::Boom => {
            make(1100, &|t| {
               let body = wave(t, 58.0) + wave(t, 87.0) * 0.4 + wave(t, 116.0) * 0.25;
               let hit = wave(t, 190.0) * (-t * 30.0).exp();
               (body * (-t * 4.0).exp() + hit).clamp(-1.0, 1.0) * 0.8
            })
         },
         Self::Speak(words) => {
            words
               .chars()
               .flat_map(|letter| {
                  let place = letter.to_ascii_lowercase() as u32;
                  if letter.is_alphanumeric() {
                     let hertz = 320.0 + (place * 37 % 26) as f32 * 14.0;
                     make(62, &|t| {
                        let rise = (t * 400.0).min(1.0);
                        (wave(t, hertz) + wave(t, hertz * 2.0) * 0.35) * 0.5 * rise * (-t * 32.0).exp()
                     })
                  } else {
                     make(45, &|_| 0.0)
                  }
               })
               .collect()
         },
      }
   }

   /// A WAV file of it, 16 bits, one channel.
   pub(super) fn wav(&self, volume: u8) -> Vec<u8> {
      let loud = f32::from(volume.min(100)) / 100.0;
      let data: Vec<u8> = self
         .samples()
         .into_iter()
         .flat_map(|at| ((at.clamp(-1.0, 1.0) * loud * 30_000.0) as i16).to_le_bytes())
         .collect();
      let size = data.len() as u32;
      let mut file = Vec::with_capacity(data.len() + 44);
      file.extend(b"RIFF");
      file.extend((36 + size).to_le_bytes());
      file.extend(b"WAVEfmt ");
      file.extend(16u32.to_le_bytes());
      file.extend(1u16.to_le_bytes());
      file.extend(1u16.to_le_bytes());
      file.extend(RATE.to_le_bytes());
      file.extend((RATE * 2).to_le_bytes());
      file.extend(2u16.to_le_bytes());
      file.extend(16u16.to_le_bytes());
      file.extend(b"data");
      file.extend(size.to_le_bytes());
      file.extend(data);
      file
   }
}

/// Plays `sound` on a thread of its own, after what plays. Of those that wait,
/// only the newest is kept, so fast typing doesn't pile up.
pub fn play(sound: Sound, volume: u8) {
   static PLAYER: OnceLock<Sender<(Sound, u8)>> = OnceLock::new();
   let player = PLAYER.get_or_init(|| {
      let (tell, told) = channel::<(Sound, u8)>();
      let _ = std::thread::Builder::new()
         .name("legalcord-sound".into())
         .spawn(move || {
            while let Ok(mut next) = told.recv() {
               while let Ok(newer) = told.try_recv() {
                  next = newer;
               }
               let file = next.0.wav(next.1);
               // SAFETY: `file` is a whole WAV file, and SND_SYNC is done with
               // it when the call returns.
               unsafe {
                  PlaySoundW(
                     file.as_ptr().cast(),
                     std::ptr::null_mut(),
                     SND_MEMORY | SND_SYNC | SND_NODEFAULT,
                  )
               };
            }
         });
      tell
   });
   let _ = player.send((sound, volume));
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn files() {
      for sound in [Sound::Key, Sound::Boom, Sound::Speak("Hi 2!".into())] {
         let file = sound.wav(50);
         let size = u32::from_le_bytes(file[40..44].try_into().unwrap()) as usize;
         assert_eq!(size, file.len() - 44, "{sound:?}");
         assert_eq!(&file[36..40], b"data");
         let peak = |file: &[u8]| {
            file[44..]
               .chunks(2)
               .map(|at| i16::from_le_bytes([at[0], at[1]]).unsigned_abs())
               .max()
         };
         assert!(peak(&file) > Some(2000) && peak(&file) <= Some(15_000), "{sound:?}");
         assert_eq!(peak(&sound.wav(0)), Some(0));
      }
   }
}
