//! Snow, confetti and an animal that follows the pointer, drawn on a see-through window
//! that lies over Discord while it is in front. Clicks go through it.

use std::{
   sync::atomic::{
      AtomicBool,
      Ordering,
   },
   time::Duration,
};

use windows_sys::Win32::{
   Foundation::{
      HWND,
      LPARAM,
      LRESULT,
      POINT,
      RECT,
      WPARAM,
   },
   Graphics::Gdi::{
      CreateSolidBrush,
      DeleteObject,
      Ellipse,
      FillRect,
      GetDC,
      GetStockObject,
      HDC,
      NULL_PEN,
      ReleaseDC,
      SelectObject,
   },
   UI::WindowsAndMessaging::{
      CreateWindowExW,
      DefWindowProcW,
      DestroyWindow,
      DispatchMessageW,
      GetClientRect,
      GetCursorPos,
      HWND_TOPMOST,
      LWA_COLORKEY,
      MSG,
      PM_REMOVE,
      PeekMessageW,
      RegisterClassW,
      SW_HIDE,
      SWP_NOACTIVATE,
      SWP_SHOWWINDOW,
      SetLayeredWindowAttributes,
      SetWindowPos,
      ShowWindow,
      WNDCLASSW,
      WS_EX_LAYERED,
      WS_EX_NOACTIVATE,
      WS_EX_TOOLWINDOW,
      WS_EX_TRANSPARENT,
      WS_POPUP,
   },
};
use windows_sys::Win32::Graphics::Gdi::ClientToScreen;

use super::{
   Hold,
   newest,
   windows::{
      KEYS,
      in_front,
      ours,
      wide,
   },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Animal {
   Cat,
   Dog,
   Ghost,
}

impl Animal {
   pub fn named(name: &str) -> Option<Self> {
      Some(match name {
         "cat" => Self::Cat,
         "dog" => Self::Dog,
         "ghost" => Self::Ghost,
         _ => return None,
      })
   }
}

/// The color the window shows nothing for.
const CLEAR: u32 = 0x0001_0101;
const WHITE: u32 = 0x00ff_f8f0;
const STEP: Duration = Duration::from_millis(33);

static RUNS: AtomicBool = AtomicBool::new(false);

fn wanted() -> (Option<u32>, Option<Animal>, Option<u8>) {
   (
      newest(|hold| if let Hold::Snow(flakes) = hold { Some(*flakes) } else { None }),
      newest(|hold| if let Hold::Buddy(animal) = hold { Some(*animal) } else { None }),
      newest(|hold| if let Hold::Party(much) = hold { Some(*much) } else { None }),
   )
}

/// Starts the overlay when something wants it. It ends by itself.
pub fn wake() {
   if wanted() != (None, None, None) && !RUNS.swap(true, Ordering::AcqRel) {
      let run = std::thread::Builder::new().name("legalcord-overlay".into()).spawn(|| {
         run();
         RUNS.store(false, Ordering::Release);
         wake();
      });
      if run.is_err() {
         RUNS.store(false, Ordering::Release);
      }
   }
}

#[derive(Clone, Copy)]
struct Flake {
   x:    f32,
   y:    f32,
   fall: f32,
   size: i32,
}

/// A piece of confetti: where it is, how it moves, its size and color.
#[derive(Clone, Copy)]
struct Bit {
   x:     f32,
   y:     f32,
   dx:    f32,
   dy:    f32,
   size:  i32,
   color: usize,
}

const COLORS: [u32; 6] = [0x00f2_6558, 0x0087_f257, 0x005c_e7fe, 0x009e_45eb, 0x0045_42ed, 0x00ff_c04a];

/// Numbers that look random, which snow is fine with.
struct Dice(u32);

impl Dice {
   fn roll(&mut self, below: i32) -> f32 {
      self.0 ^= self.0 << 13;
      self.0 ^= self.0 >> 17;
      self.0 ^= self.0 << 5;
      (self.0 % below.max(1).cast_unsigned()) as f32
   }
}

unsafe extern "system" fn plain(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
   // SAFETY: hands on what Windows passed.
   unsafe { DefWindowProcW(window, message, w, l) }
}

fn run() {
   let class = wide("LegalcordOverlay");
   // SAFETY: the class name lives through both calls, and `plain` handles all
   // messages. A second registration of the same class fails and changes
   // nothing.
   let window = unsafe {
      let mut kind: WNDCLASSW = std::mem::zeroed();
      kind.lpfnWndProc = Some(plain);
      kind.lpszClassName = class.as_ptr();
      RegisterClassW(&raw const kind);
      CreateWindowExW(
         WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
         class.as_ptr(),
         class.as_ptr(),
         WS_POPUP,
         0,
         0,
         1,
         1,
         std::ptr::null_mut(),
         std::ptr::null_mut(),
         std::ptr::null_mut(),
         std::ptr::null(),
      )
   };
   if window.is_null() {
      return;
   }
   // SAFETY: the window just made, by the thread that owns it.
   unsafe { SetLayeredWindowAttributes(window, CLEAR, 0, LWA_COLORKEY) };
   let mut scene = Scene { place: None, flakes: Vec::new(), dice: Dice(0x9e37_79b9), animal: (0.0, 0.0), steps: 0, bits: Vec::new(), keys: KEYS.load(Ordering::Relaxed) };
   loop {
      let (snow, animal, party) = wanted();
      if (snow, animal, party) == (None, None, None) {
         break;
      }
      // SAFETY: this thread's own queue.
      unsafe {
         let mut message: MSG = std::mem::zeroed();
         while PeekMessageW(&raw mut message, window, 0, 0, PM_REMOVE) != 0 {
            DispatchMessageW(&raw const message);
         }
      }
      let place = in_front().then(under).flatten();
      let Some(place) = place else {
         if scene.place.take().is_some() {
            // SAFETY: this thread's window.
            unsafe { ShowWindow(window, SW_HIDE) };
         }
         std::thread::sleep(Duration::from_millis(250));
         continue;
      };
      scene.step(window, place, snow.unwrap_or(0), animal, party);
      std::thread::sleep(STEP);
   }
   // SAFETY: this thread's window.
   unsafe { DestroyWindow(window) };
}

/// Where the inside of Discord's window is on the screen: left, top, width and
/// height.
fn under() -> Option<(i32, i32, i32, i32)> {
   let window = ours().into_iter().next()?;
   // SAFETY: plain queries on a window of this process.
   unsafe {
      let mut inside: RECT = std::mem::zeroed();
      let mut corner = POINT { x: 0, y: 0 };
      (GetClientRect(window, &raw mut inside) != 0
         && ClientToScreen(window, &raw mut corner) != 0
         && inside.right > 100
         && inside.bottom > 100)
         .then_some((corner.x, corner.y, inside.right, inside.bottom))
   }
}

struct Scene {
   place:  Option<(i32, i32, i32, i32)>,
   flakes: Vec<Flake>,
   dice:   Dice,
   animal: (f32, f32),
   steps:  u32,
   bits:   Vec<Bit>,
   /// Keys the confetti was thrown for.
   keys:   u32,
}

impl Scene {
   fn step(&mut self, window: HWND, place: (i32, i32, i32, i32), snow: u32, animal: Option<Animal>, party: Option<u8>) {
      let (left, top, wide, high) = place;
      let moved = self.place != Some(place);
      if moved {
         // SAFETY: this thread's window. It stays above Discord without taking
         // the keyboard.
         unsafe {
            SetWindowPos(window, HWND_TOPMOST, left, top, wide, high, SWP_NOACTIVATE | SWP_SHOWWINDOW)
         };
         self.place = Some(place);
      }
      // SAFETY: let go below.
      let on = unsafe { GetDC(window) };
      if on.is_null() {
         return;
      }
      let clear = Paint::new(CLEAR);
      let white = Paint::new(WHITE);
      if moved {
         clear.fill(on, 0, 0, wide, high);
      }
      for flake in &self.flakes {
         clear.fill(on, flake.x as i32 - 1, flake.y as i32 - 1, flake.size + 2, flake.size + 2);
      }
      for bit in &self.bits {
         clear.fill(on, bit.x as i32 - 1, bit.y as i32 - 1, bit.size + 2, bit.size + 2);
      }
      self.celebrate(on, party, wide, high);
      let (x, y) = (self.animal.0 as i32, self.animal.1 as i32);
      clear.fill(on, x - 2, y - 2, 40, 40);

      self.flakes.truncate(snow as usize);
      while self.flakes.len() < snow as usize {
         let flake = Flake {
            x:    self.dice.roll(wide),
            y:    self.dice.roll(high),
            fall: 1.0 + self.dice.roll(25) / 10.0,
            size: 3 + self.dice.roll(5) as i32,
         };
         self.flakes.push(flake);
      }
      self.steps = self.steps.wrapping_add(1);
      let sway = (self.steps as f32 / 40.0).sin() * 0.6;
      for flake in &mut self.flakes {
         flake.y += flake.fall;
         flake.x += sway;
         if flake.y > high as f32 || flake.x > wide as f32 || flake.x < -8.0 {
            flake.y = if flake.y > high as f32 { -8.0 } else { flake.y };
            flake.x = self.dice.roll(wide);
         }
         white.dot(on, flake.x as i32, flake.y as i32, flake.size, flake.size);
      }
      if let Some(animal) = animal {
         let mut mouse = POINT { x: 0, y: 0 };
         // SAFETY: writes the point only.
         unsafe { GetCursorPos(&raw mut mouse) };
         self.follow((mouse.x - left) as f32, (mouse.y - top) as f32, wide, high);
         self.draw(on, animal);
      }
      // SAFETY: the DC taken above.
      unsafe { ReleaseDC(window, on) };
   }

   /// Throws confetti up from where the message box is, for each key since the last step.
   fn celebrate(&mut self, on: HDC, party: Option<u8>, wide: i32, high: i32) {
      let now = KEYS.load(Ordering::Relaxed);
      let pressed = now.wrapping_sub(self.keys).min(4);
      self.keys = now;
      if let Some(much) = party.filter(|_| pressed > 0 && self.bits.len() < 300) {
         let (count, size) = [(5, 8), (8, 7), (15, 12)][usize::from(much.clamp(1, 3) - 1)];
         let x = wide as f32 * 0.3 + self.dice.roll(wide / 2);
         for _ in 0..count * pressed {
            let bit = Bit {
               x,
               y: (high - 60) as f32,
               dx: self.dice.roll(120) / 10.0 - 6.0,
               dy: -6.0 - self.dice.roll(110) / 10.0,
               size: size / 2 + self.dice.roll(size) as i32,
               color: self.dice.roll(COLORS.len() as i32) as usize,
            };
            self.bits.push(bit);
         }
      }
      for bit in &mut self.bits {
         bit.x += bit.dx;
         bit.y += bit.dy;
         bit.dy += 0.7;
      }
      self.bits.retain(|bit| bit.y < high as f32);
      let paints = COLORS.map(Paint::new);
      for bit in &self.bits {
         paints[bit.color].fill(on, bit.x as i32, bit.y as i32, bit.size, bit.size);
      }
   }

   /// Runs towards the pointer and stops a little below it.
   fn follow(&mut self, x: f32, y: f32, wide: i32, high: i32) {
      let (dx, dy) = (x + 14.0 - self.animal.0, y + 18.0 - self.animal.1);
      let far = dx.hypot(dy);
      if far > 26.0 {
         let run = (far / 9.0).clamp(3.0, 14.0);
         self.animal.0 += dx / far * run;
         self.animal.1 += dy / far * run;
      }
      self.animal.0 = self.animal.0.clamp(0.0, (wide - 36).max(0) as f32);
      self.animal.1 = self.animal.1.clamp(0.0, (high - 36).max(0) as f32);
   }

   fn draw(&self, on: HDC, animal: Animal) {
      let (x, y) = (self.animal.0 as i32, self.animal.1 as i32);
      let hop = i32::from(self.steps / 5 % 2 == 0);
      let (body, dark) = match animal {
         Animal::Cat => (Paint::new(0x0045_a5f5), Paint::new(0x0020_2020)),
         Animal::Dog => (Paint::new(0x0055_80a8), Paint::new(0x0020_2020)),
         Animal::Ghost => (Paint::new(WHITE), Paint::new(0x0040_2020)),
      };
      if animal == Animal::Ghost {
         body.dot(on, x + 5, y + hop, 24, 26);
         for foot in 0..3 {
            body.dot(on, x + 5 + foot * 8, y + 20 + hop, 8, 10);
         }
      } else {
         body.dot(on, x + 7, y + 16, 24, 14);
         for foot in [9, 15, 22, 27] {
            body.dot(on, x + foot, y + 26 + (hop + foot) % 2, 5, 7);
         }
         body.dot(on, x + 28, y + 10 - hop, 5, 12);
         let ears = if animal == Animal::Cat { (0, 6, 8) } else { (-1, 9, 10) };
         body.dot(on, x + 2, y + ears.0 + hop, ears.1, ears.2);
         body.dot(on, x + 14, y + ears.0 + hop, ears.1, ears.2);
         body.dot(on, x + 2, y + 4 + hop, 19, 16);
      }
      dark.dot(on, x + 8, y + 10 + hop, 3, 4);
      dark.dot(on, x + 15, y + 10 + hop, 3, 4);
      dark.dot(on, x + 11, y + 14 + hop, 3, 3);
   }
}

/// A brush, let go when dropped.
struct Paint(windows_sys::Win32::Graphics::Gdi::HBRUSH);

impl Paint {
   fn new(color: u32) -> Self {
      // SAFETY: no preconditions.
      Self(unsafe { CreateSolidBrush(color) })
   }

   fn fill(&self, on: HDC, x: i32, y: i32, wide: i32, high: i32) {
      let area = RECT { left: x, top: y, right: x + wide, bottom: y + high };
      // SAFETY: a live DC and brush.
      unsafe { FillRect(on, &raw const area, self.0) };
   }

   fn dot(&self, on: HDC, x: i32, y: i32, wide: i32, high: i32) {
      // SAFETY: a live DC and brush, which the DC gets back its own for.
      unsafe {
         let pen = SelectObject(on, GetStockObject(NULL_PEN));
         let brush = SelectObject(on, self.0);
         Ellipse(on, x, y, x + wide, y + high);
         SelectObject(on, brush);
         SelectObject(on, pen);
      }
   }
}

impl Drop for Paint {
   fn drop(&mut self) {
      // SAFETY: made in `new`, and no DC holds it.
      unsafe { DeleteObject(self.0) };
   }
}
