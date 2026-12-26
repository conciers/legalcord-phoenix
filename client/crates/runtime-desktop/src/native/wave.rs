//! Sound that goes to a device by name: a WAV file of this computer, or the microphone. A virtual
//! cable that Discord listens to as its microphone gets both into a call.

use std::time::Duration;

use windows_sys::Win32::Media::Audio::{
   HWAVEIN,
   HWAVEOUT,
   WAVE_FORMAT_PCM,
   WAVEFORMATEX,
   WAVEHDR,
   WAVEOUTCAPSW,
   WHDR_DONE,
   waveInAddBuffer,
   waveInClose,
   waveInOpen,
   waveInPrepareHeader,
   waveInReset,
   waveInStart,
   waveInUnprepareHeader,
   waveOutClose,
   waveOutGetDevCapsW,
   waveOutGetNumDevs,
   waveOutOpen,
   waveOutPrepareHeader,
   waveOutReset,
   waveOutUnprepareHeader,
   waveOutWrite,
};

use super::{
   Hold,
   newest,
};

/// Windows' own choice of device.
const MAPPER: u32 = u32::MAX;
const HEADER: u32 = size_of::<WAVEHDR>() as u32;

/// Where sound goes, and how loud in percent.
#[derive(Clone, PartialEq, Debug)]
pub struct Way {
   pub volume: u8,
   /// Part of the device's name, or nothing for the one Windows uses.
   pub device: String,
}

impl Way {
   /// The device's number. None when it isn't connected.
   fn device(&self) -> Option<u32> {
      let wanted = self.device.to_lowercase();
      if wanted.is_empty() {
         return Some(MAPPER);
      }
      // SAFETY: fills in a structure of the size it is told.
      (0..unsafe { waveOutGetNumDevs() }).find(|&at| unsafe {
         let mut about: WAVEOUTCAPSW = std::mem::zeroed();
         let known = waveOutGetDevCapsW(at as usize, &raw mut about, size_of::<WAVEOUTCAPSW>() as u32) == 0;
         let name = about.szPname;
         let end = name.iter().position(|&letter| letter == 0).unwrap_or(name.len());
         known && String::from_utf16_lossy(&name[..end]).to_lowercase().contains(&wanted)
      })
   }
}

/// The format and the samples of a WAV file.
fn read(file: &[u8]) -> Option<(WAVEFORMATEX, &[u8])> {
   if file.get(..4)? != b"RIFF" || file.get(8..12)? != b"WAVE" {
      return None;
   }
   let (mut rest, mut format) = (&file[12..], None);
   loop {
      let size = u32::from_le_bytes(rest.get(4..8)?.try_into().ok()?) as usize;
      let body = &rest[8..rest.len().min(size.checked_add(8)?)];
      match &rest[..4] {
         b"fmt " => {
            let two = |at: usize| Some(u16::from_le_bytes(body.get(at..at + 2)?.try_into().ok()?));
            let four = |at: usize| Some(u32::from_le_bytes(body.get(at..at + 4)?.try_into().ok()?));
            let (channels, rate, bits) = (two(2)?, four(4)?, two(14)?);
            if two(0)? != 1 || !(1..=2).contains(&channels) || !matches!(bits, 8 | 16) || !(4000..=192_000).contains(&rate) {
               return None;
            }
            format = Some(plain(channels, rate, bits));
         },
         b"data" => return Some((format?, body)),
         _ => {},
      }
      rest = rest.get(8 + size + size % 2..)?;
   }
}

fn plain(channels: u16, rate: u32, bits: u16) -> WAVEFORMATEX {
   let step = channels * bits / 8;
   WAVEFORMATEX {
      wFormatTag:      WAVE_FORMAT_PCM as u16,
      nChannels:       channels,
      nSamplesPerSec:  rate,
      nAvgBytesPerSec: rate * u32::from(step),
      nBlockAlign:     step,
      wBitsPerSample:  bits,
      cbSize:          0,
   }
}

fn quieter(samples: &mut [u8], bits: u16, volume: u8) {
   let volume = i32::from(volume.min(100));
   if bits == 8 {
      for at in samples {
         *at = ((i32::from(*at) - 128) * volume / 100 + 128) as u8;
      }
   } else {
      for at in samples.chunks_exact_mut(2) {
         let new = i32::from(i16::from_le_bytes([at[0], at[1]])) * volume / 100;
         at.copy_from_slice(&(new as i16).to_le_bytes());
      }
   }
}

/// A device that plays, closed when dropped.
struct Out(HWAVEOUT);

impl Out {
   fn open(device: u32, format: &WAVEFORMATEX) -> Option<Self> {
      let mut handle: HWAVEOUT = std::ptr::null_mut();
      // SAFETY: writes the handle and reads the format, both live through the call.
      let opened = unsafe { waveOutOpen(&raw mut handle, device, format, 0, 0, 0) };
      (opened == 0).then_some(Self(handle))
   }
}

impl Drop for Out {
   fn drop(&mut self) {
      // SAFETY: opened in `open`. The reset hands all buffers back first.
      unsafe {
         waveOutReset(self.0);
         waveOutClose(self.0);
      }
   }
}

/// Plays the WAV file at `path`, and says whether it can. It stops when `until` says so.
pub fn play(path: &str, way: &Way) -> bool {
   const LARGEST: u64 = 50 << 20;
   let small = std::fs::metadata(path).is_ok_and(|about| about.is_file() && about.len() <= LARGEST);
   let Some(file) = small.then(|| std::fs::read(path).ok()).flatten() else { return false };
   let Some((format, samples)) = read(&file) else { return false };
   let Some(device) = way.device() else { return false };
   let mut samples = samples.to_vec();
   quieter(&mut samples, format.wBitsPerSample, way.volume);
   let mine = PLAYED.load(std::sync::atomic::Ordering::Relaxed);
   std::thread::Builder::new()
      .name("legalcord-wave".into())
      .spawn(move || {
         let Some(out) = Out::open(device, &format) else { return log::warn!("legalcord: that device takes no sound") };
         // SAFETY: the header and the samples outlive the device's use of them, as the reset
         // ends that before they are dropped.
         unsafe {
            let mut header: WAVEHDR = std::mem::zeroed();
            header.lpData = samples.as_mut_ptr();
            header.dwBufferLength = samples.len() as u32;
            let header = &raw mut header;
            if waveOutPrepareHeader(out.0, header, HEADER) == 0 && waveOutWrite(out.0, header, HEADER) == 0 {
               while (&raw const (*header).dwFlags).read_volatile() & WHDR_DONE == 0 && PLAYED.load(std::sync::atomic::Ordering::Relaxed) == mine {
                  std::thread::sleep(Duration::from_millis(50));
               }
            }
            waveOutReset(out.0);
            waveOutUnprepareHeader(out.0, header, HEADER);
         }
      })
      .is_ok()
}

/// Goes up when all sounds should stop.
static PLAYED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn quiet() {
   PLAYED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

fn wanted() -> Option<Way> {
   newest(|hold| if let Hold::Microphone(way) = hold { Some(way.clone()) } else { None })
}

/// Starts sending the microphone when something wants it. It ends by itself.
pub fn wake() {
   use std::sync::atomic::{
      AtomicBool,
      Ordering,
   };
   static RUNS: AtomicBool = AtomicBool::new(false);
   if wanted().is_none() || RUNS.swap(true, Ordering::AcqRel) {
      return;
   }
   let started = std::thread::Builder::new().name("legalcord-microphone".into()).spawn(|| {
      while let Some(way) = wanted() {
         if !send(&way) {
            // The device is gone or in use. It may come back.
            std::thread::sleep(Duration::from_secs(2));
         }
      }
      RUNS.store(false, Ordering::Release);
      wake();
   });
   if started.is_err() {
      RUNS.store(false, Ordering::Release);
   }
}

/// Sends the microphone on until `way` isn't wanted anymore, a fiftieth of a second at a time.
fn send(way: &Way) -> bool {
   const RATE: u32 = 48_000;
   const PART: usize = RATE as usize / 50 * 2;
   const PARTS: usize = 6;
   let format = plain(1, RATE, 16);
   let Some(out) = way.device().and_then(|device| Out::open(device, &format)) else { return false };
   let mut from: HWAVEIN = std::ptr::null_mut();
   // SAFETY: writes the handle and reads the format, both live through the call.
   if unsafe { waveInOpen(&raw mut from, MAPPER, &raw const format, 0, 0, 0) } != 0 {
      return false;
   }
   let mut heard = vec![0u8; PART * PARTS];
   let mut said = vec![0u8; PART * PARTS];
   // SAFETY: all zeros is a header not yet in use.
   let mut ins: [WAVEHDR; PARTS] = unsafe { std::mem::zeroed() };
   // SAFETY: as above.
   let mut outs: [WAVEHDR; PARTS] = unsafe { std::mem::zeroed() };
   let (ins, outs) = ((&raw mut ins).cast::<WAVEHDR>(), (&raw mut outs).cast::<WAVEHDR>());
   // SAFETY: headers and buffers live until both devices were reset, which hands them back. Each
   // is only touched while its device is done with it.
   unsafe {
      for at in 0..PARTS {
         (*ins.add(at)).lpData = heard.as_mut_ptr().add(at * PART);
         (*ins.add(at)).dwBufferLength = PART as u32;
         waveInPrepareHeader(from, ins.add(at), HEADER);
         waveInAddBuffer(from, ins.add(at), HEADER);
         (*outs.add(at)).lpData = said.as_mut_ptr().add(at * PART);
         (*outs.add(at)).dwBufferLength = PART as u32;
         waveOutPrepareHeader(out.0, outs.add(at), HEADER);
         (*outs.add(at)).dwFlags |= WHDR_DONE;
      }
      let started = waveInStart(from) == 0;
      let mut at = 0;
      let mut silent = 0;
      while started && silent < 200 && wanted().as_ref() == Some(way) {
         let (heard, said) = (ins.add(at), outs.add(at));
         if (&raw const (*heard).dwFlags).read_volatile() & WHDR_DONE == 0 {
            std::thread::sleep(Duration::from_millis(5));
            silent += 1;
            continue;
         }
         silent = 0;
         let size = (*heard).dwBytesRecorded as usize;
         // A part the output isn't done with is left out, which keeps the delay short.
         if size > 0 && (&raw const (*said).dwFlags).read_volatile() & WHDR_DONE != 0 {
            let part = std::slice::from_raw_parts_mut((*said).lpData, size.min(PART));
            part.copy_from_slice(std::slice::from_raw_parts((*heard).lpData, part.len()));
            quieter(part, 16, way.volume);
            (*said).dwBufferLength = part.len() as u32;
            waveOutWrite(out.0, said, HEADER);
         }
         waveInAddBuffer(from, heard, HEADER);
         at = (at + 1) % PARTS;
      }
      waveInReset(from);
      waveOutReset(out.0);
      for at in 0..PARTS {
         waveInUnprepareHeader(from, ins.add(at), HEADER);
         waveOutUnprepareHeader(out.0, outs.add(at), HEADER);
      }
      waveInClose(from);
      started && silent < 200
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn files() {
      let file = super::super::sound::Sound::Key.wav(100);
      let (format, samples) = read(&file).unwrap();
      assert_eq!((format.nChannels, format.wBitsPerSample, samples.len()), (1, 16, file.len() - 44));
      assert!(read(&file[..40]).is_none());
      assert!(read(b"RIFF\0\0\0\0WAVEdata\xff\xff\xff\xff").is_none());
      assert!(read(b"ID3 and more bytes than that").is_none());
   }

   #[test]
   fn volumes() {
      let mut loud = [0xe8, 0x03, 0x18, 0xfc];
      quieter(&mut loud, 16, 50);
      assert_eq!(loud, [0xf4, 0x01, 0x0c, 0xfe]);
      let mut small = [128, 228, 28];
      quieter(&mut small, 8, 10);
      assert_eq!(small, [128, 138, 118]);
   }
}
