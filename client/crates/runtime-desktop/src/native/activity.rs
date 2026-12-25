//! Activities a plugin shows, given to Discord the way a game gives them: over
//! the local connection Discord itself listens on. Discord then draws, checks
//! and sends them as it does any game's, pictures and buttons included.
//!
//! Only a connection this very process listens on is used, so another Discord
//! on the same computer never gets the activity.

use std::{
   collections::BTreeMap,
   fs::{
      File,
      OpenOptions,
   },
   io::{
      Read as _,
      Write as _,
   },
   os::windows::{
      fs::OpenOptionsExt as _,
      io::AsRawHandle as _,
   },
   sync::{
      Condvar,
      Mutex,
      PoisonError,
      atomic::{
         AtomicBool,
         Ordering,
      },
   },
   time::{
      Duration,
      Instant,
   },
};

use serde_json::{
   Value,
   json,
};
use windows_sys::Win32::System::Pipes::{
   GetNamedPipeServerProcessId,
   PeekNamedPipe,
};

use super::{
   Hold,
   holds,
};

/// What a plugin shows, under which application.
#[derive(Clone, PartialEq, Debug)]
pub struct Shown {
   app:      u64,
   activity: Value,
}

const MOST: usize = 6000;
const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
/// `SECURITY_IDENTIFICATION`: the other end may see who connects, not act as
/// them.
const IDENTIFY_ONLY: u32 = 0x0001_0000;

impl Shown {
   /// Reads `app:{activity}`.
   pub fn parse(text: &str) -> Option<Self> {
      let (app, activity) = text.split_once(':')?;
      let app = app.parse::<u64>().ok().filter(|app| *app > 0)?;
      let activity = (activity.len() <= MOST).then(|| serde_json::from_str::<Value>(activity).ok())??;
      activity.is_object().then_some(Self { app, activity })
   }
}

static WOKEN: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Has the teller look at the holds, starting it with the first activity.
pub fn wake() {
   static STARTED: AtomicBool = AtomicBool::new(false);
   if !STARTED.load(Ordering::Relaxed) && wanted().is_empty() {
      return;
   }
   *WOKEN.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
   WOKEN.1.notify_all();
   if !STARTED.swap(true, Ordering::Relaxed) {
      let _ = std::thread::Builder::new()
         .name("legalcord-activity".into())
         .spawn(tell);
   }
}

/// The newest activity of each application.
fn wanted() -> BTreeMap<u64, Value> {
   holds()
      .iter()
      .filter_map(|(_, hold)| match hold {
         Hold::Activity(shown) => Some((shown.app, shown.activity.clone())),
         _ => None,
      })
      .collect()
}

fn tell() {
   let mut lines: BTreeMap<u64, Line> = BTreeMap::new();
   loop {
      let wanted = wanted();
      // Closing a connection takes its activity away.
      lines.retain(|app, line| wanted.contains_key(app) && line.alive());
      for (app, activity) in &wanted {
         let line = match lines.entry(*app) {
            std::collections::btree_map::Entry::Occupied(line) => line.into_mut(),
            std::collections::btree_map::Entry::Vacant(place) => match Line::open(*app) {
               Some(line) => place.insert(line),
               None => continue,
            },
         };
         if line.told.as_ref() != Some(activity) && !line.show(activity) {
            lines.remove(app);
         }
      }
      let woken = WOKEN.0.lock().unwrap_or_else(PoisonError::into_inner);
      let mut woken = if wanted.is_empty() {
         WOKEN
            .1
            .wait_while(woken, |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner)
      } else {
         WOKEN
            .1
            .wait_timeout_while(woken, Duration::from_secs(5), |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner)
            .0
      };
      *woken = false;
      drop(woken);
      // A plugin that swaps one activity for another lets go of the old one in
      // the same moment.
      std::thread::sleep(Duration::from_millis(250));
   }
}

struct Line {
   pipe: File,
   told: Option<Value>,
}

impl Line {
   /// Connects to this Discord under `app`, or not while it doesn't listen yet.
   fn open(app: u64) -> Option<Self> {
      Self::open_on("discord-ipc-", app)
   }

   fn open_on(name: &str, app: u64) -> Option<Self> {
      let pipe = (0..10).find_map(|slot| {
         let pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(IDENTIFY_ONLY)
            .open(format!(r"\\.\pipe\{name}{slot}"))
            .ok()?;
         let mut server = 0;
         // SAFETY: an open pipe, and a number to write to.
         let known = unsafe { GetNamedPipeServerProcessId(pipe.as_raw_handle().cast(), &raw mut server) } != 0;
         (known && server == std::process::id()).then_some(pipe)
      })?;
      let mut line = Self { pipe, told: None };
      let hello = json!({ "v": 1, "client_id": app.to_string() });
      line.send(HANDSHAKE, &hello)?;
      let answer = line.answer(|answer| answer["evt"] == "READY" || answer["evt"] == "ERROR")?;
      if answer["evt"] != "READY" {
         log::warn!("legalcord: Discord takes no activity of application {app}");
         return None;
      }
      Some(line)
   }

   /// Whether the connection still stands, which stays unanswered otherwise.
   fn alive(&mut self) -> bool {
      loop {
         match self.waiting() {
            None => return false,
            Some(0) => return true,
            Some(_) => {
               let Some((op, body)) = self.read() else {
                  return false;
               };
               match op {
                  CLOSE => return false,
                  PING if self.send_bytes(PONG, &body).is_none() => return false,
                  _ => {},
               }
            },
         }
      }
   }

   /// Shows `activity`, without its newer fields where this build refuses them.
   fn show(&mut self, activity: &Value) -> bool {
      let sent = self.set(activity).and_then(|taken| {
         if taken {
            return Some(true);
         }
         self.set(&plain(activity))
      });
      match sent {
         Some(taken) => {
            if !taken {
               log::warn!("legalcord: Discord refused an activity");
            }
            // One it refuses is not sent again and again.
            self.told = Some(activity.clone());
            true
         },
         None => false,
      }
   }

   fn set(&mut self, activity: &Value) -> Option<bool> {
      static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
      let nonce = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
      let ask = json!({
         "cmd": "SET_ACTIVITY",
         "args": { "pid": std::process::id(), "activity": activity },
         "nonce": nonce,
      });
      self.send(FRAME, &ask)?;
      let answer = self.answer(|answer| answer["nonce"] == *nonce)?;
      Some(answer["evt"] != "ERROR")
   }

   fn send(&mut self, op: u32, body: &Value) -> Option<()> {
      self.send_bytes(op, body.to_string().as_bytes())
   }

   fn send_bytes(&mut self, op: u32, body: &[u8]) -> Option<()> {
      let mut frame = Vec::with_capacity(body.len() + 8);
      frame.extend(op.to_le_bytes());
      frame.extend(u32::try_from(body.len()).ok()?.to_le_bytes());
      frame.extend(body);
      self.pipe.write_all(&frame).ok()
   }

   /// The first message `right` takes, waiting up to five seconds for it.
   fn answer(&mut self, right: impl Fn(&Value) -> bool) -> Option<Value> {
      let until = Instant::now() + Duration::from_secs(5);
      while Instant::now() < until {
         if self.waiting()? < 8 {
            std::thread::sleep(Duration::from_millis(20));
            continue;
         }
         let (op, body) = self.read()?;
         match op {
            CLOSE => return None,
            PING => self.send_bytes(PONG, &body)?,
            _ => {
               if let Ok(answer) = serde_json::from_slice::<Value>(&body)
                  && right(&answer)
               {
                  return Some(answer);
               }
            },
         }
      }
      None
   }

   /// How many bytes wait to be read, or none once the other end is gone.
   fn waiting(&self) -> Option<u32> {
      let mut waiting = 0;
      // SAFETY: an open pipe, no buffer, and a number to write to.
      let stands = unsafe {
         PeekNamedPipe(
            self.pipe.as_raw_handle().cast(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &raw mut waiting,
            std::ptr::null_mut(),
         )
      };
      (stands != 0).then_some(waiting)
   }

   fn read(&mut self) -> Option<(u32, Vec<u8>)> {
      let mut head = [0; 8];
      self.pipe.read_exact(&mut head).ok()?;
      let number = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
      let len = number(4) as usize;
      if len > 1 << 20 {
         return None;
      }
      let mut body = vec![0; len];
      self.pipe.read_exact(&mut body).ok()?;
      Some((number(0), body))
   }
}

/// `activity` with only the fields every Discord takes from a game.
fn plain(activity: &Value) -> Value {
   let mut plain = activity.clone();
   if let Some(fields) = plain.as_object_mut() {
      fields.retain(|key, _| ["details", "state", "timestamps", "assets", "buttons", "type"].contains(&key.as_str()));
      if let Some(assets) = fields.get_mut("assets").and_then(Value::as_object_mut) {
         assets.retain(|key, _| ["large_image", "large_text", "small_image", "small_text"].contains(&key.as_str()));
      }
   }
   plain
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_activities() {
      let shown = Shown::parse(r#"12:{"details":"a: b"}"#).unwrap();
      assert_eq!((shown.app, shown.activity["details"].as_str()), (12, Some("a: b")));
      assert_eq!(Shown::parse("0:{}"), None);
      assert_eq!(Shown::parse("12:[]"), None);
      assert_eq!(Shown::parse("12:{"), None);
      assert_eq!(Shown::parse(&format!("12:{{\"details\":\"{}\"}}", "a".repeat(MOST))), None);
   }

   #[test]
   fn leaves_newer_fields_out() {
      let all = json!({ "name": "x", "details": "d", "details_url": "u", "assets": { "large_image": "i", "large_url": "u" } });
      assert_eq!(plain(&all), json!({ "details": "d", "assets": { "large_image": "i" } }));
   }

   unsafe extern "system" {
      fn CreateNamedPipeW(
         name: *const u16,
         access: u32,
         mode: u32,
         most: u32,
         out: u32,
         into: u32,
         wait: u32,
         security: *const std::ffi::c_void,
      ) -> std::os::windows::io::RawHandle;
   }

   /// Plays Discord's part, on a pipe under this test's own name.
   #[test]
   fn tells_discord() {
      use std::os::windows::io::FromRawHandle as _;
      let name = format!("legalcord-test-{}-", std::process::id());
      let wide: Vec<u16> = format!(r"\\.\pipe\{name}3").encode_utf16().chain([0]).collect();
      // SAFETY: a name that ends with a zero, both ways, bytes, one instance.
      let end = unsafe { CreateNamedPipeW(wide.as_ptr(), 3, 0, 1, 65536, 65536, 0, std::ptr::null()) };
      assert_ne!(end as isize, -1);
      // SAFETY: the handle made just now, which nothing else owns.
      let server = Line { pipe: unsafe { File::from_raw_handle(end) }, told: None };
      let (hang_up, stay) = std::sync::mpsc::channel::<()>();
      let discord = std::thread::spawn(move || {
         let mut server = server;
         let mut seen = Vec::new();
         let until = Instant::now() + Duration::from_secs(10);
         while seen.len() < 4 && Instant::now() < until {
            if server.waiting().is_none_or(|waiting| waiting < 8) {
               std::thread::sleep(Duration::from_millis(5));
               continue;
            }
            let (op, body) = server.read().unwrap();
            let ask: Value = serde_json::from_slice(&body).unwrap();
            match op {
               HANDSHAKE => {
                  server.send(PING, &json!({ "still": "there" })).unwrap();
                  server.send(FRAME, &json!({ "cmd": "DISPATCH", "evt": "READY", "nonce": null })).unwrap();
               },
               FRAME => {
                  let evt = if ask["args"]["activity"]["name"].is_null() { Value::Null } else { json!("ERROR") };
                  server.send(FRAME, &json!({ "cmd": "SET_ACTIVITY", "evt": evt, "nonce": ask["nonce"] })).unwrap();
               },
               _ => {},
            }
            seen.push((op, ask));
         }
         let _ = stay.recv_timeout(Duration::from_secs(10));
         seen
      });
      let mut line = Line::open_on(&name, 12).expect("a line");
      assert!(line.show(&json!({ "name": "Crabs", "details": "Song" })));
      assert!(line.alive());
      drop(hang_up);
      let seen = discord.join().unwrap();
      assert_eq!(seen[0], (HANDSHAKE, json!({ "v": 1, "client_id": "12" })));
      assert_eq!(seen[1], (PONG, json!({ "still": "there" })));
      assert_eq!(seen[2].1["args"]["activity"]["name"], "Crabs");
      assert_eq!(seen[2].1["args"]["pid"], std::process::id());
      // Refused with its name, it goes again without.
      assert_eq!(seen[3].1["args"]["activity"], json!({ "details": "Song" }));
      assert!(!line.alive());
   }

   #[test]
   fn keeps_away_from_other_programs() {
      assert!(Line::open_on("legalcord-no-such-pipe-", 12).is_none());
   }
}
