//! Discord's own windows, its memory, the media keys and links to other apps.

use std::{
   sync::{
      Condvar,
      Mutex,
      PoisonError,
      atomic::{
         AtomicBool,
         AtomicU8,
         AtomicU32,
         Ordering,
      },
   },
   time::{
      Duration,
      Instant,
   },
};

use windows_sys::Win32::{
   Foundation::{
      HWND,
      LPARAM,
      LRESULT,
      WPARAM,
   },
   Graphics::Dwm::{
      DWMWA_WINDOW_CORNER_PREFERENCE,
      DwmSetWindowAttribute,
   },
   System::Threading::{
      GetCurrentProcess,
      PROCESS_POWER_THROTTLING_CURRENT_VERSION,
      PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
      PROCESS_POWER_THROTTLING_STATE,
      ProcessPowerThrottling,
      SetProcessInformation,
      SetProcessWorkingSetSize,
   },
   UI::{
      Input::KeyboardAndMouse::{
         KEYEVENTF_EXTENDEDKEY,
         KEYEVENTF_KEYUP,
         VK_MEDIA_NEXT_TRACK,
         VK_MEDIA_PLAY_PAUSE,
         VK_MEDIA_PREV_TRACK,
         keybd_event,
      },
      Shell::ShellExecuteW,
      WindowsAndMessaging::{
         CallNextHookEx,
         EnumWindows,
         DestroyIcon,
         GetClassNameW,
         GetForegroundWindow,
         GetWindowTextW,
         GetWindowThreadProcessId,
         HHOOK,
         HICON,
         ICON_BIG,
         ICON_SMALL,
         IMAGE_ICON,
         IsWindowVisible,
         LR_LOADFROMFILE,
         LoadImageW,
         SendMessageTimeoutW,
         SMTO_ABORTIFHUNG,
         SW_SHOWNORMAL,
         SetWindowDisplayAffinity,
         SetWindowTextW,
         SetWindowsHookExW,
         UnhookWindowsHookEx,
         WDA_EXCLUDEFROMCAPTURE,
         WDA_NONE,
         WH_KEYBOARD,
         WH_MOUSE,
         WM_LBUTTONDOWN,
         WM_SETICON,
      },
   },
};

use super::{
   Hold,
   newest,
   sound,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Media {
   Previous,
   Play,
   Next,
}

impl Media {
   pub fn named(name: &str) -> Option<Self> {
      Some(match name {
         "previous" => Self::Previous,
         "play" => Self::Play,
         "next" => Self::Next,
         _ => return None,
      })
   }
}

/// Presses a media key, which Windows hands to the app that plays.
pub fn press(key: Media) {
   let key = match key {
      Media::Previous => VK_MEDIA_PREV_TRACK,
      Media::Play => VK_MEDIA_PLAY_PAUSE,
      Media::Next => VK_MEDIA_NEXT_TRACK,
   } as u8;
   // SAFETY: a valid virtual key, down and up again.
   unsafe {
      keybd_event(key, 0, KEYEVENTF_EXTENDEDKEY, 0);
      keybd_event(key, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
   }
}

pub(super) fn wide(text: &str) -> Vec<u16> {
   text.encode_utf16().chain([0]).collect()
}

/// Opens `link`, which `opens` let through, in the app that owns it.
pub fn open(link: &str) {
   let link = wide(link);
   let _ = std::thread::Builder::new()
      .name("legalcord-open".into())
      .spawn(move || {
         let verb = wide("open");
         // SAFETY: both strings end with a zero and live through the call.
         unsafe {
            ShellExecuteW(
               std::ptr::null_mut(),
               verb.as_ptr(),
               link.as_ptr(),
               std::ptr::null(),
               std::ptr::null(),
               SW_SHOWNORMAL,
            )
         };
      });
}

/// Starts `program`, found the way Windows' Run box finds it, and says whether
/// it is installed.
pub fn start(program: &str, with: &str) -> bool {
   let (verb, program, with) = (wide("open"), wide(program), wide(with));
   // SAFETY: strings that end with a zero and live through the call.
   let started = unsafe {
      ShellExecuteW(
         std::ptr::null_mut(),
         verb.as_ptr(),
         program.as_ptr(),
         with.as_ptr(),
         std::ptr::null(),
         SW_SHOWNORMAL,
      )
   };
   // Windows' own rule: up to 32 is an error.
   started as usize > 32
}

/// This process's visible windows that Discord drew.
pub(super) fn ours() -> Vec<HWND> {
   unsafe extern "system" fn each(window: HWND, list: LPARAM) -> i32 {
      let mut process = 0;
      let mut class = [0u16; 32];
      // SAFETY: a window EnumWindows passed, and the list `ours` passed.
      unsafe {
         GetWindowThreadProcessId(window, &raw mut process);
         if process == std::process::id() && IsWindowVisible(window) != 0 {
            let len = GetClassNameW(window, class.as_mut_ptr(), 32).max(0) as usize;
            if String::from_utf16_lossy(&class[..len.min(32)]) == "Zed::Window" {
               (*(list as *mut Vec<HWND>)).push(window);
            }
         }
      }
      1
   }
   let mut list: Vec<HWND> = Vec::new();
   // SAFETY: `each` writes to `list` only during this call.
   unsafe { EnumWindows(Some(each), (&raw mut list) as LPARAM) };
   list
}

/// Whether a window of this process is in front.
pub(super) fn in_front() -> bool {
   let mut process = 0;
   // SAFETY: a null window leaves `process` at 0.
   unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &raw mut process) };
   process == std::process::id()
}

static WOKEN: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Has the keeper look at the holds now, starting it the first time.
pub fn wake() {
   static STARTED: AtomicBool = AtomicBool::new(false);
   *WOKEN.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
   WOKEN.1.notify_all();
   if !STARTED.swap(true, Ordering::Relaxed) {
      let _ = std::thread::Builder::new().name("legalcord-keeper".into()).spawn(keep);
   }
}

/// How loud a key is, read by the hook.
static LOUD: AtomicU8 = AtomicU8::new(0);
/// Keys that went down, which the confetti counts.
pub(super) static KEYS: AtomicU32 = AtomicU32::new(0);
/// How many clicks until the sound, and how many there were.
static EVERY: AtomicU32 = AtomicU32::new(0);
static CLICKS: AtomicU32 = AtomicU32::new(0);

/// What the keeper changed, to put back when no one holds it.
#[derive(Default)]
struct Kept {
   hidden:  bool,
   title:   Option<String>,
   away:    Option<Instant>,
   trimmed: bool,
   hook:    Option<(HHOOK, u32)>,
   clicks:  Option<(HHOOK, u32)>,
   square:  bool,
   awake:   bool,
   icon:    Option<Icons>,
}

/// An icon file in both sizes, and the windows that wear it with what they wore before.
struct Icons {
   file:  String,
   sizes: [HICON; 2],
   worn:  Vec<(HWND, [isize; 2])>,
}

impl Icons {
   fn load(file: String) -> Self {
      let path = wide(&file);
      // SAFETY: a string that ends with a zero and lives through the call.
      let sizes = [16, 48].map(|side| unsafe { LoadImageW(std::ptr::null_mut(), path.as_ptr(), IMAGE_ICON, side, side, LR_LOADFROMFILE) });
      if sizes.iter().any(|icon| icon.is_null()) {
         log::warn!("legalcord: that icon file can't be read");
      }
      Self { file, sizes, worn: Vec::new() }
   }

   fn wear(&mut self, windows: &[HWND]) {
      self.worn.retain(|(window, _)| windows.contains(window));
      if self.sizes.iter().any(|icon| icon.is_null()) {
         return;
      }
      for &window in windows {
         if !self.worn.iter().any(|(known, _)| *known == window) {
            let before = [set_icon(window, ICON_SMALL, self.sizes[0] as isize), set_icon(window, ICON_BIG, self.sizes[1] as isize)];
            self.worn.push((window, before));
         }
      }
   }

   fn undo(self) {
      for (window, [small, big]) in self.worn {
         set_icon(window, ICON_SMALL, small);
         set_icon(window, ICON_BIG, big);
      }
      for icon in self.sizes {
         if !icon.is_null() {
            // SAFETY: loaded by `load`, and no window wears it anymore.
            unsafe { DestroyIcon(icon) };
         }
      }
   }
}

/// Sets a window's icon and gives back the one before. A window that hangs is skipped.
fn set_icon(window: HWND, which: u32, icon: isize) -> isize {
   let mut before = 0;
   // SAFETY: a window of this process, and an icon that outlives its use.
   unsafe { SendMessageTimeoutW(window, WM_SETICON, which as usize, icon, SMTO_ABORTIFHUNG, 1000, &raw mut before) };
   before as isize
}

/// Square corners and full speed in the background, as the Legalcord tab was set.
fn prefer(windows: &[HWND], square: bool, awake: bool) {
   const DONT_ROUND: u32 = 1;
   let corners: u32 = if square { DONT_ROUND } else { 0 };
   for &window in windows {
      // SAFETY: a window of this process, and a value of the size it says.
      unsafe { DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&raw const corners).cast(), 4) };
   }
   let state = PROCESS_POWER_THROTTLING_STATE {
      Version:     PROCESS_POWER_THROTTLING_CURRENT_VERSION,
      // Controlled and not set is "never". Not controlled leaves it to Windows.
      ControlMask: if awake { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
      StateMask:   0,
   };
   // SAFETY: this process's own handle, and a value of the size it says.
   unsafe { SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&raw const state).cast(), size_of_val(&state) as u32) };
}

/// Brings Discord's windows in line with the holds, once a second while there
/// are any, as windows come and go and Discord sets its title again.
fn keep() {
   let mut kept = Kept::default();
   loop {
      let busy = kept.settle();
      let woken = WOKEN.0.lock().unwrap_or_else(PoisonError::into_inner);
      let mut woken = if busy {
         WOKEN
            .1
            .wait_timeout_while(woken, Duration::from_secs(1), |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner)
            .0
      } else {
         WOKEN
            .1
            .wait_while(woken, |woken| !*woken)
            .unwrap_or_else(PoisonError::into_inner)
      };
      *woken = false;
   }
}

impl Kept {
   /// Whether anything is held.
   fn settle(&mut self) -> bool {
      let proof = newest(|hold| matches!(hold, Hold::StreamProof).then_some(())).is_some();
      let title = newest(|hold| if let Hold::Title(title) = hold { Some(title.clone()) } else { None });
      let trim = newest(|hold| if let Hold::Trim(after) = hold { Some(*after) } else { None });
      let keys = newest(|hold| if let Hold::Keys(loud) = hold { Some(*loud) } else { None });
      let party = newest(|hold| matches!(hold, Hold::Party(_)).then_some(())).is_some();
      let clicks = newest(|hold| if let Hold::Clicks(every) = hold { Some(*every) } else { None });
      let windows = ours();

      let icon = newest(|hold| if let Hold::Icon(file) = hold { Some(file.clone()) } else { None });
      if self.icon.as_ref().map(|icons| &icons.file) != icon.as_ref() {
         if let Some(icons) = self.icon.take() {
            icons.undo();
         }
         self.icon = icon.map(Icons::load);
      }
      if let Some(icons) = &mut self.icon {
         icons.wear(&windows);
      }

      let own = crate::gpui::legal::store::load();
      if own.square || own.awake || self.square || self.awake {
         prefer(&windows, own.square, own.awake);
         (self.square, self.awake) = (own.square, own.awake);
      }
      if proof || self.hidden {
         for &window in &windows {
            let how = if proof { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
            // SAFETY: a window of this process.
            unsafe { SetWindowDisplayAffinity(window, how) };
         }
         self.hidden = proof;
      }
      if let Some(&window) = windows.last() {
         let shown = read_title(window);
         match (&title, &self.title) {
            (Some(title), _) if shown != *title => {
               self.title.get_or_insert(shown);
               write_title(window, title);
            },
            (None, Some(before)) => {
               write_title(window, before);
               self.title = None;
            },
            _ => {},
         }
      }
      if in_front() || trim.is_none() {
         self.away = None;
         self.trimmed = false;
      } else if let Some(after) = trim {
         let since = *self.away.get_or_insert_with(Instant::now);
         if !self.trimmed && since.elapsed() >= Duration::from_secs(after) {
            // SAFETY: this process's own handle. The two -1s ask Windows to
            // take back the pages no one uses, which come back when read.
            unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) };
            self.trimmed = true;
         }
      }
      LOUD.store(keys.unwrap_or(0), Ordering::Relaxed);
      EVERY.store(clicks.unwrap_or(0), Ordering::Relaxed);
      settle_hook(&mut self.hook, WH_KEYBOARD, on_key, (keys.is_some() || party).then(|| windows.last().copied()).flatten());
      settle_hook(&mut self.clicks, WH_MOUSE, on_mouse, clicks.and(windows.last().copied()));
      party || clicks.is_some() || own.square || self.icon.is_some() || proof || title.is_some() || trim.is_some() || keys.is_some()
   }

}

/// Hooks the keyboard or mouse of the thread that owns `window`, or lets it go.
fn settle_hook(held: &mut Option<(HHOOK, u32)>, kind: i32, with: unsafe extern "system" fn(i32, WPARAM, LPARAM) -> LRESULT, window: Option<HWND>) {
   {
      // SAFETY: a window of this process.
      let thread = window.map_or(0, |window| unsafe { GetWindowThreadProcessId(window, std::ptr::null_mut()) });
      if held.is_some_and(|(_, on)| on == thread) {
         return;
      }
      if let Some((hook, _)) = held.take() {
         // SAFETY: a hook set below and not yet let go.
         unsafe { UnhookWindowsHookEx(hook) };
      }
      if thread != 0 {
         // SAFETY: `with` stays loaded, as this module is never unloaded, and
         // a thread of this process needs no module.
         let hook = unsafe { SetWindowsHookExW(kind, Some(with), std::ptr::null_mut(), thread) };
         if hook.is_null() {
            log::warn!("legalcord: nothing for keys or clicks, Windows refused the hook");
         }
         *held = Some((hook, thread));
      }
   }
}

/// Plays a click as a key goes down. Which key it was is not looked at.
unsafe extern "system" fn on_key(code: i32, key: WPARAM, state: LPARAM) -> LRESULT {
   const DOWN_BEFORE_OR_UP: isize = 0xc000_0000;
   if code == 0 && state & DOWN_BEFORE_OR_UP == 0 {
      KEYS.fetch_add(1, Ordering::Relaxed);
      let loud = LOUD.load(Ordering::Relaxed);
      if loud > 0 {
         sound::play(sound::Sound::Key, loud);
      }
   }
   // SAFETY: hands on what Windows passed.
   unsafe { CallNextHookEx(std::ptr::null_mut(), code, key, state) }
}

/// Counts clicks. Where they were is not looked at.
unsafe extern "system" fn on_mouse(code: i32, what: WPARAM, state: LPARAM) -> LRESULT {
   let every = EVERY.load(Ordering::Relaxed);
   if code == 0 && what == WM_LBUTTONDOWN as usize && every > 0 && (CLICKS.fetch_add(1, Ordering::Relaxed) + 1).is_multiple_of(every) {
      sound::play(sound::Sound::Speak("croissant".into()), 60);
   }
   // SAFETY: hands on what Windows passed.
   unsafe { CallNextHookEx(std::ptr::null_mut(), code, what, state) }
}

fn read_title(window: HWND) -> String {
   let mut text = [0u16; 256];
   // SAFETY: the buffer's own length.
   let len = unsafe { GetWindowTextW(window, text.as_mut_ptr(), 256) }.max(0) as usize;
   String::from_utf16_lossy(&text[..len.min(256)])
}

fn write_title(window: HWND, title: &str) {
   let title = wide(title);
   // SAFETY: a string that ends with a zero. This thread isn't the window's, so
   // the call waits for it, and holds no lock meanwhile.
   unsafe { SetWindowTextW(window, title.as_ptr()) };
}
