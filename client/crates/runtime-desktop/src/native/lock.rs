//! Covers Discord's windows until the password is typed. It keeps someone at this computer from
//! reading along. It doesn't protect Discord's files.

use std::{
   sync::{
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
      SystemTime,
   },
};

use windows_sys::Win32::{
   Foundation::{
      FILETIME,
      HWND,
      LPARAM,
      LRESULT,
      RECT,
      WPARAM,
   },
   Graphics::Gdi::{
      BeginPaint,
      CreateFontW,
      CreateSolidBrush,
      DT_CENTER,
      DT_NOPREFIX,
      DT_WORDBREAK,
      DeleteObject,
      DrawTextW,
      EndPaint,
      FillRect,
      InvalidateRect,
      PAINTSTRUCT,
      SelectObject,
      SetBkMode,
      SetTextColor,
      TRANSPARENT,
   },
   System::Threading::{
      GetCurrentProcess,
      GetProcessTimes,
   },
   UI::{
      Input::KeyboardAndMouse::{
         EnableWindow,
         GetLastInputInfo,
         LASTINPUTINFO,
         SetFocus,
         VK_RETURN,
      },
      WindowsAndMessaging::{
         CreateWindowExW,
         DefWindowProcW,
         DestroyWindow,
         DispatchMessageW,
         ES_AUTOHSCROLL,
         ES_CENTER,
         ES_PASSWORD,
         GetClientRect,
         GetWindowRect,
         GetWindowTextW,
         IsIconic,
         IsWindow,
         MSG,
         PM_REMOVE,
         PeekMessageW,
         RegisterClassW,
         SWP_NOACTIVATE,
         SWP_NOZORDER,
         SWP_SHOWWINDOW,
         SetForegroundWindow,
         SetWindowPos,
         SetWindowTextW,
         TranslateMessage,
         WM_ACTIVATE,
         WM_CLOSE,
         WM_KEYDOWN,
         WM_PAINT,
         WNDCLASSW,
         WS_BORDER,
         WS_CHILD,
         WS_CLIPCHILDREN,
         WS_EX_TOOLWINDOW,
         WS_POPUP,
         WS_VISIBLE,
      },
   },
};

use super::{
   Hold,
   newest,
   windows::{
      in_front,
      ours,
      wide,
   },
};

#[derive(Clone, PartialEq)]
pub struct Lock {
   password: String,
   hint:     String,
   /// Minutes without a key or the mouse in Discord until it locks, 0 for never.
   minutes:  u64,
}

/// Never shows the password, as holds may end up in a log.
impl std::fmt::Debug for Lock {
   fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
      write!(to, "Lock after {} minutes", self.minutes)
   }
}

impl Lock {
   /// Reads `minutes:password`, with the hint on a line of its own.
   pub fn parse(text: &str) -> Option<Self> {
      let (minutes, rest) = text.split_once(':')?;
      let (password, hint) = rest.split_once('\n').unwrap_or((rest, ""));
      let fine = |text: &str, most| text.chars().count() <= most && !text.chars().any(char::is_control);
      (!password.is_empty() && fine(password, 100) && fine(hint, 200)).then(|| Self { password: password.to_owned(), hint: hint.to_owned(), minutes: minutes.parse::<u64>().unwrap_or(0).min(1440) })
   }
}

static RUNS: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);
/// What the cover says.
static SAYS: Mutex<String> = Mutex::new(String::new());

fn wanted() -> Option<Lock> {
   newest(|hold| if let Hold::Lock(lock) = hold { Some(lock.clone()) } else { None })
}

/// Locks now, if a password is set.
pub fn now() {
   ASKED.store(true, Ordering::Release);
}

/// Starts watching when something wants the lock. It ends by itself.
pub fn wake() {
   static FIRST: AtomicBool = AtomicBool::new(true);
   if wanted().is_none() {
      return;
   }
   // Only as Discord starts. Turning the plugin on later doesn't lock the person out.
   if FIRST.swap(false, Ordering::AcqRel) && young() {
      now();
   }
   if RUNS.swap(true, Ordering::AcqRel) {
      return;
   }
   let started = std::thread::Builder::new().name("legalcord-lock".into()).spawn(|| {
      watch();
      RUNS.store(false, Ordering::Release);
      wake();
   });
   if started.is_err() {
      RUNS.store(false, Ordering::Release);
   }
}

/// Whether this process is less than a minute old.
fn young() -> bool {
   const TO_1970: u64 = 11_644_473_600;
   // SAFETY: this process's own handle, and four times to write to.
   let made = unsafe {
      let mut times: [FILETIME; 4] = std::mem::zeroed();
      let [made, ended, kernel, user] = &mut times;
      if GetProcessTimes(GetCurrentProcess(), made, ended, kernel, user) == 0 {
         return false;
      }
      (u64::from(times[0].dwHighDateTime) << 32 | u64::from(times[0].dwLowDateTime)) / 10_000_000
   };
   let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_secs() + TO_1970);
   now.saturating_sub(made) < 60
}

/// When the last key or mouse move on this computer was, in Windows' milliseconds.
fn touched() -> u32 {
   let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
   // SAFETY: fills in a structure that says its size.
   unsafe { GetLastInputInfo(&raw mut last) };
   last.dwTime
}

fn watch() {
   let (mut used, mut input) = (Instant::now(), touched());
   while let Some(lock) = wanted() {
      let latest = touched();
      if latest != input && in_front() {
         used = Instant::now();
      }
      input = latest;
      let idle = lock.minutes > 0 && used.elapsed() >= Duration::from_secs(lock.minutes * 60);
      if (ASKED.load(Ordering::Acquire) || idle) && !ours().is_empty() {
         ASKED.store(false, Ordering::Release);
         cover();
         used = Instant::now();
      }
      std::thread::sleep(Duration::from_millis(400));
   }
}

unsafe extern "system" fn on(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
   match message {
      WM_CLOSE => return 0,
      WM_ACTIVATE if w & 0xffff != 0 => {
         let edit = EDIT.load(Ordering::Acquire);
         if !edit.is_null() {
            // SAFETY: the box, made by this same thread.
            unsafe { SetFocus(edit) };
         }
         return 0;
      },
      WM_PAINT => {
         let says = wide(&SAYS.lock().unwrap_or_else(PoisonError::into_inner));
         let face = wide("Segoe UI");
         // SAFETY: draws on this window between its begin and end, and lets go of what it made.
         unsafe {
            let mut paint: PAINTSTRUCT = std::mem::zeroed();
            let to = BeginPaint(window, &raw mut paint);
            let mut inside: RECT = std::mem::zeroed();
            GetClientRect(window, &raw mut inside);
            let dark = CreateSolidBrush(0x0022_1f1e);
            FillRect(to, &raw const inside, dark);
            DeleteObject(dark);
            let font = CreateFontW(-20, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, face.as_ptr());
            let before = SelectObject(to, font);
            SetBkMode(to, TRANSPARENT as i32);
            SetTextColor(to, 0x00f0_f0f0);
            inside.top = (inside.bottom / 2 - 120).max(0);
            DrawTextW(to, says.as_ptr(), -1, &raw mut inside, DT_CENTER | DT_NOPREFIX | DT_WORDBREAK);
            SelectObject(to, before);
            DeleteObject(font);
            EndPaint(window, &raw const paint);
         }
         return 0;
      },
      _ => {},
   }
   // SAFETY: hands on what Windows passed.
   unsafe { DefWindowProcW(window, message, w, l) }
}

/// The box for the password.
static EDIT: std::sync::atomic::AtomicPtr<core::ffi::c_void> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

fn say(text: String) {
   *SAYS.lock().unwrap_or_else(PoisonError::into_inner) = text;
}

/// A window over `discord`, which takes no input meanwhile.
fn over(discord: HWND, class: &[u16], first: bool) -> Option<HWND> {
   // SAFETY: windows of this process, and strings that end with a zero.
   unsafe {
      let none = std::ptr::null_mut();
      let cover = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), WS_POPUP | WS_CLIPCHILDREN, 0, 0, 1, 1, discord, none, none, std::ptr::null());
      if cover.is_null() {
         return None;
      }
      if first {
         let edit = wide("EDIT");
         let style = WS_CHILD | WS_VISIBLE | WS_BORDER | (ES_PASSWORD | ES_CENTER | ES_AUTOHSCROLL) as u32;
         EDIT.store(CreateWindowExW(0, edit.as_ptr(), std::ptr::null(), style, 0, 0, 1, 1, cover, none, none, std::ptr::null()), Ordering::Release);
      }
      EnableWindow(discord, 0);
      Some(cover)
   }
}

/// Covers every window until the password is right or the lock isn't wanted anymore.
fn cover() {
   let class = wide("LegalcordLock");
   // SAFETY: the class name lives through the call. Registering it again changes nothing.
   unsafe {
      let mut kind: WNDCLASSW = std::mem::zeroed();
      kind.lpfnWndProc = Some(on);
      kind.lpszClassName = class.as_ptr();
      RegisterClassW(&raw const kind);
   }
   let mut covers: Vec<(HWND, HWND, Option<RECT>)> = Vec::new();
   let front = in_front();
   while let Some(lock) = wanted() {
      let hint = if lock.hint.is_empty() { String::new() } else { format!("\nHint: {}", lock.hint) };
      // SAFETY: checks whether both windows are still there.
      covers.retain(|(discord, cover, _)| unsafe { IsWindow(*discord) != 0 && IsWindow(*cover) != 0 });
      for discord in ours() {
         if !covers.iter().any(|(known, ..)| *known == discord) {
            let first = covers.is_empty();
            if first {
               say(format!("Discord is locked\nType your password and press Enter{hint}"));
            }
            let Some(cover) = over(discord, &class, first) else {
               log::warn!("legalcord: the lock can't cover Discord");
               return uncover(&covers);
            };
            covers.push((discord, cover, None));
            if first && front {
               place(covers.last_mut().expect("just added"), true);
               // SAFETY: this thread's window.
               unsafe { SetForegroundWindow(cover) };
            }
         }
      }
      for (at, cover) in covers.iter_mut().enumerate() {
         place(cover, at == 0);
      }
      let edit = EDIT.load(Ordering::Acquire);
      // SAFETY: this thread's own queue and windows.
      unsafe {
         let mut message: MSG = std::mem::zeroed();
         while PeekMessageW(&raw mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
            if message.message == WM_KEYDOWN && message.wParam == VK_RETURN as usize {
               let mut typed = [0u16; 256];
               let len = GetWindowTextW(edit, typed.as_mut_ptr(), 256).max(0) as usize;
               if String::from_utf16_lossy(&typed[..len.min(256)]) == lock.password {
                  return uncover(&covers);
               }
               SetWindowTextW(edit, [0u16].as_ptr());
               say(format!("Wrong password{hint}"));
               if let Some((_, cover, _)) = covers.first() {
                  InvalidateRect(*cover, std::ptr::null(), 1);
               }
               std::thread::sleep(Duration::from_millis(500));
               continue;
            }
            TranslateMessage(&raw const message);
            DispatchMessageW(&raw const message);
         }
      }
      std::thread::sleep(Duration::from_millis(30));
   }
   uncover(&covers);
}

/// Lays the cover over its window, wherever that went.
fn place((discord, cover, placed): &mut (HWND, HWND, Option<RECT>), first: bool) {
   // SAFETY: windows of this process.
   unsafe {
      let mut at: RECT = std::mem::zeroed();
      if IsIconic(*discord) != 0 || GetWindowRect(*discord, &raw mut at) == 0 {
         return;
      }
      if placed.is_some_and(|old| (old.left, old.top, old.right, old.bottom) == (at.left, at.top, at.right, at.bottom)) {
         return;
      }
      let (wide, high) = (at.right - at.left, at.bottom - at.top);
      SetWindowPos(*cover, std::ptr::null_mut(), at.left, at.top, wide, high, SWP_NOACTIVATE | SWP_NOZORDER | SWP_SHOWWINDOW);
      if first {
         SetWindowPos(EDIT.load(Ordering::Acquire), std::ptr::null_mut(), wide / 2 - 130, high / 2, 260, 28, SWP_NOACTIVATE | SWP_NOZORDER);
      }
      InvalidateRect(*cover, std::ptr::null(), 1);
      *placed = Some(at);
   }
}

fn uncover(covers: &[(HWND, HWND, Option<RECT>)]) {
   EDIT.store(std::ptr::null_mut(), Ordering::Release);
   for (discord, cover, _) in covers {
      // SAFETY: windows of this process. Discord's takes input again before its cover goes, so
      // that Windows gives the keyboard back to it.
      unsafe {
         EnableWindow(*discord, 1);
         DestroyWindow(*cover);
      }
   }
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads() {
      let lock = Lock::parse("5:a:b\nmy cat").unwrap();
      assert_eq!((lock.password.as_str(), lock.hint.as_str(), lock.minutes), ("a:b", "my cat", 5));
      assert!(!format!("{lock:?}").contains("a:b"));
      assert_eq!(Lock::parse("5:"), None);
      assert_eq!(Lock::parse("0:x").unwrap().minutes, 0);
   }

   /// Shows a window, so it only runs when asked for: `--ignored covers`.
   #[test]
   #[ignore = "shows a window"]
   fn covers_and_opens() {
      use windows_sys::Win32::UI::{
         Input::KeyboardAndMouse::IsWindowEnabled,
         WindowsAndMessaging::{
            PostMessageW,
            WM_CHAR,
         },
      };
      let wait = |what: &str, done: &dyn Fn() -> bool| {
         let since = Instant::now();
         while !done() {
            assert!(since.elapsed() < Duration::from_secs(5), "{what}");
            std::thread::sleep(Duration::from_millis(20));
         }
      };
      // A window of the class Discord's have, on a thread that answers for it.
      std::thread::spawn(|| {
         unsafe extern "system" fn plain(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            // SAFETY: hands on what Windows passed.
            unsafe { DefWindowProcW(window, message, w, l) }
         }
         let class = wide("Zed::Window");
         // SAFETY: strings that live through the calls, and this thread's own window.
         unsafe {
            let mut kind: WNDCLASSW = std::mem::zeroed();
            kind.lpfnWndProc = Some(plain);
            kind.lpszClassName = class.as_ptr();
            RegisterClassW(&raw const kind);
            let none = std::ptr::null_mut();
            CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_POPUP | WS_VISIBLE, 50, 50, 400, 300, none, none, none, std::ptr::null());
            let mut message: MSG = std::mem::zeroed();
            loop {
               while PeekMessageW(&raw mut message, none, 0, 0, PM_REMOVE) != 0 {
                  DispatchMessageW(&raw const message);
               }
               std::thread::sleep(Duration::from_millis(5));
            }
         }
      });
      wait("a window", &|| !ours().is_empty());
      let discord = ours()[0] as usize;
      // SAFETY: the window above.
      let enabled = || unsafe { IsWindowEnabled(discord as HWND) != 0 };
      let edit = || EDIT.load(Ordering::Acquire) as usize;
      let type_in = |text: &str| {
         for letter in text.encode_utf16() {
            // SAFETY: the lock's box.
            unsafe { PostMessageW(edit() as HWND, WM_CHAR, usize::from(letter), 0) };
         }
         // SAFETY: as above.
         unsafe { PostMessageW(edit() as HWND, WM_KEYDOWN, usize::from(VK_RETURN), 0) };
      };
      super::super::holds().push((1, Hold::Lock(Lock::parse("0:cr\u{e4}b 1\nsea").unwrap())));
      ASKED.store(false, Ordering::Release);
      wake();
      now();
      wait("a lock", &|| !enabled() && edit() != 0);
      type_in("wrong");
      std::thread::sleep(Duration::from_millis(900));
      assert!(!enabled() && SAYS.lock().unwrap().starts_with("Wrong password"));
      type_in("cr\u{e4}b 1");
      wait("opens", &|| enabled() && edit() == 0);
      // Turning the plugin off opens it as well.
      now();
      wait("a second lock", &|| !enabled() && edit() != 0);
      super::super::holds().clear();
      wait("opens without a hold", &|| enabled() && edit() == 0);
   }
}
