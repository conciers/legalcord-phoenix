//! The Client diagnostics tab: what Discord and each plugin use of this
//! computer, and what works on this Discord build.

use std::{
   fmt::Write as _,
   sync::{
      Mutex,
      PoisonError,
   },
   time::Duration,
};

use phoenix_runtime::{
   PluginInfo,
   meter::{
      self,
      Use,
   },
};

use super::{
   super::{
      Action,
      BtnVariant,
      Builder,
      RawDiv,
      W_FULL,
      fraction,
      gpui_px,
   },
   buttons,
   job,
   section,
   stats,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
   Client,
   Impact,
   Health,
   Guide,
}

impl View {
   const ALL: [Self; 4] = [Self::Client, Self::Impact, Self::Health, Self::Guide];

   const fn name(self) -> &'static str {
      match self {
         Self::Client => "Client Diagnostics",
         Self::Impact => "Plugin monitor",
         Self::Health => "Client health",
         Self::Guide => "Guide",
      }
   }
}

static VIEW: Mutex<View> = Mutex::new(View::Client);

/// What Windows says this Discord process uses.
#[derive(Clone, Copy, Debug, Default)]
struct Process {
   memory:  u64,
   peak:    u64,
   cpu:     Duration,
   running: Duration,
   handles: u32,
}

#[cfg(windows)]
fn process() -> Option<Process> {
   #[repr(C)]
   #[derive(Default)]
   struct Memory {
      size:     u32,
      faults:   u32,
      peak_set: usize,
      set:      usize,
      /// Four pool quotas and two page file sizes.
      rest:     [usize; 6],
   }

   #[link(name = "kernel32")]
   unsafe extern "system" {
      fn GetCurrentProcess() -> isize;
      fn K32GetProcessMemoryInfo(process: isize, memory: *mut Memory, size: u32) -> i32;
      fn GetProcessTimes(
         process: isize,
         created: *mut u64,
         exited: *mut u64,
         kernel: *mut u64,
         user: *mut u64,
      ) -> i32;
      fn GetProcessHandleCount(process: isize, count: *mut u32) -> i32;
      fn GetSystemTimeAsFileTime(now: *mut u64);
   }

   let size = u32::try_from(size_of::<Memory>()).ok()?;
   let mut memory = Memory {
      size,
      ..Memory::default()
   };
   let (mut created, mut exited, mut kernel, mut user, mut now) = (0, 0, 0, 0, 0);
   let mut handles = 0;
   // SAFETY: this process's own pseudo handle is always valid, and every
   // pointer is to a live value of the size Windows writes.
   let read = unsafe {
      let this = GetCurrentProcess();
      GetSystemTimeAsFileTime(&raw mut now);
      GetProcessHandleCount(this, &raw mut handles);
      K32GetProcessMemoryInfo(this, &raw mut memory, size) != 0
         && GetProcessTimes(
            this,
            &raw mut created,
            &raw mut exited,
            &raw mut kernel,
            &raw mut user,
         ) != 0
   };
   // Windows counts in steps of 100 nanoseconds.
   let span = |steps: u64| Duration::from_nanos(steps.saturating_mul(100));
   read.then(|| Process {
      memory: memory.set as u64,
      peak: memory.peak_set as u64,
      cpu: span(kernel.saturating_add(user)),
      running: span(now.saturating_sub(created)),
      handles,
   })
}

#[cfg(not(windows))]
const fn process() -> Option<Process> {
   None
}

fn megabytes(bytes: u64) -> String {
   format!("{} MB", bytes >> 20)
}

fn span(time: Duration) -> String {
   let secs = time.as_secs();
   if secs >= 3600 {
      format!("{} h {} min", secs / 3600, secs / 60 % 60)
   } else if secs >= 60 {
      format!("{} min", secs / 60)
   } else {
      format!("{secs} s")
   }
}

fn millis(time: Duration) -> String {
   let ms = time.as_secs_f64() * 1000.0;
   if ms >= 100.0 {
      format!("{ms:.0} ms")
   } else {
      format!("{ms:.1} ms")
   }
}

/// What a plugin's share of a processor core amounts to.
fn impact(used: Use, running: Duration) -> &'static str {
   let share = used.cpu.as_secs_f64() / running.as_secs_f64().max(1.0);
   if share >= 0.02 || used.slow >= 50 {
      "High"
   } else if share >= 0.003 || used.slow >= 5 {
      "Medium"
   } else {
      "Low"
   }
}

/// The plugins that ran, the busiest first.
fn busiest() -> Vec<(String, Use)> {
   let mut all: Vec<_> = meter::snapshot().into_iter().collect();
   all.sort_by(|(a, left), (b, right)| right.cpu.cmp(&left.cpu).then_with(|| a.cmp(b)));
   all
}

fn report(plugins: &[PluginInfo]) -> String {
   let mut out = format!(
      "Legalcord {} on Discord {}\n",
      phoenix_runtime::update::VERSION,
      crate::discord_version::installed().unwrap_or_else(|| "unknown".to_owned())
   );
   if let Some(now) = process() {
      let _ = writeln!(
         out,
         "Memory {} (most {}), processor {}, running {}, {} handles",
         megabytes(now.memory),
         megabytes(now.peak),
         span(now.cpu),
         span(now.running),
         now.handles
      );
   }
   let on = plugins.iter().filter(|plugin| plugin.state.is_on()).count();
   let _ = writeln!(out, "{on} of {} plugins on\n", plugins.len());
   for (name, used) in busiest() {
      let _ = writeln!(
         out,
         "{name}: {}, {} runs, longest {}, {} slow",
         millis(used.cpu),
         used.calls,
         millis(used.longest),
         used.slow
      );
   }
   for patch in crate::health::snapshot().feature_failures() {
      let _ = writeln!(out, "off on this build: {}", patch.name);
   }
   out
}

/// One line of the table: a name and equally wide columns after it.
fn line(b: &Builder, cells: &[(String, [f32; 4])], weight: Option<f32>) -> RawDiv {
   let mut row = b.h_row(8.0, false);
   b.style_div(&mut row, |s| s.length(s.at.size[0], W_FULL));
   for (at, (text, color)) in cells.iter().enumerate() {
      let share = if at == 0 { 0.34 } else { 0.13 };
      if let Some(mut cell) = b.text_line_weighted(text, *color, 13.0, weight) {
         b.style_div(&mut cell, |s| {
            s.length(s.at.size[0], fraction(share));
            s.length(s.at.min_size[0], gpui_px(0.0));
            s.float(s.at.flex_shrink, 1.0);
         });
         row = b.push_div(row, cell);
      }
   }
   row
}

pub(in super::super) fn render_tab(
   b: &Builder,
   mut root: RawDiv,
   plugins: &[PluginInfo],
) -> RawDiv {
   let view = *VIEW.lock().unwrap_or_else(PoisonError::into_inner);
   root = section(
      b,
      root,
      "Client diagnostics",
      "What Discord and your plugins use of this computer. All of it stays here.",
   );
   let mut tabs = b.h_row(8.0, false);
   for (at, tab) in View::ALL.into_iter().enumerate() {
      let color = if tab == view {
         b.theme.accent
      } else {
         b.theme.muted
      };
      if let Some(chip) = b.chip(tab.name(), color, if tab == view { 0.18 } else { 0.08 }) {
         let show = Action::Do(std::sync::Arc::new(move || {
            *VIEW.lock().unwrap_or_else(PoisonError::into_inner) = View::ALL[at];
         }));
         tabs = b.push_div(tabs, b.clickable(chip, show));
      }
   }
   root = b.push_div(root, tabs);
   root = b.push_div(
      root,
      buttons(b, vec![
         (
            "legal-report",
            "Copy report",
            BtnVariant::Secondary,
            job(|| {
               match phoenix_ui_desktop::copy(&report(&phoenix_runtime::plugins())) {
                  Ok(()) => phoenix_ui_desktop::toast("Copied"),
                  Err(err) => phoenix_ui_desktop::toast(&format!("Couldn't copy: {err}")),
               }
            }),
         ),
         ("legal-measure", "Refresh", BtnVariant::Secondary, job(|| {})),
         ("legal-reset", "Reset", BtnVariant::Critical, job(meter::reset)),
      ]),
   );
   match view {
      View::Client => client(b, root, plugins),
      View::Impact => table(b, root),
      View::Health => health(b, root),
      View::Guide => guide(b, root),
   }
}

fn client(b: &Builder, mut root: RawDiv, plugins: &[PluginInfo]) -> RawDiv {
   let now = process().unwrap_or_default();
   let text = b.theme.text;
   root = b.push_div(
      root,
      stats(b, &[
         ("Memory", megabytes(now.memory), text),
         ("Most memory", megabytes(now.peak), text),
         ("Processor time", span(now.cpu), text),
         ("Running for", span(now.running), text),
      ]),
   );
   let all = meter::snapshot();
   let cpu = all.values().map(|used| used.cpu).sum();
   let slow: u64 = all.values().map(|used| used.slow).sum();
   let on = plugins.iter().filter(|plugin| plugin.state.is_on()).count();
   root = b.push_div(
      root,
      stats(b, &[
         ("Plugins on", on.to_string(), b.theme.positive),
         ("Plugins' processor time", millis(cpu), text),
         (
            "Slow plugin runs",
            slow.to_string(),
            if slow > 0 { b.theme.danger } else { text },
         ),
         ("Handles", now.handles.to_string(), text),
      ]),
   );
   table(b, root)
}

fn table(b: &Builder, mut root: RawDiv) -> RawDiv {
   let running = process().map_or(Duration::from_hours(1), |now| now.running);
   root = section(
      b,
      root,
      "Plugins",
      "The busiest first, since Discord started or since Reset.",
   );
   let mut card = b.card(8.0, 14.0, 10.0, 0.24);
   let head = ["Plugin", "Impact", "CPU", "Runs", "Slow", "Longest"]
      .map(|name| (name.to_owned(), b.theme.muted));
   card = b.push_div(card, line(b, &head, Some(600.0)));
   let all = busiest();
   if all.is_empty() {
      card = b.push_div(card, b.text_block("Nothing yet", "No plugin has run."));
   }
   for (name, used) in all {
      let impact = impact(used, running);
      let color = match impact {
         "High" => b.theme.danger,
         "Medium" => b.theme.accent,
         _ => b.theme.positive,
      };
      let text = b.theme.text;
      let cells = [
         (name, text),
         (impact.to_owned(), color),
         (millis(used.cpu), text),
         (used.calls.to_string(), text),
         (used.slow.to_string(), text),
         (millis(used.longest), text),
      ];
      card = b.push_div(card, b.divider());
      card = b.push_div(card, line(b, &cells, None));
   }
   b.push_div(root, card)
}

fn health(b: &Builder, mut root: RawDiv) -> RawDiv {
   let health = crate::health::snapshot();
   let off = health.feature_failures();
   let broken: Vec<(String, String)> = phoenix_runtime::plugins()
      .iter()
      .filter_map(|plugin| Some((plugin.name.clone(), plugin.state.error()?.to_owned())))
      .collect();
   root = section(b, root, "Client health", "What doesn't work on this Discord build.");
   let mut card = b.card(8.0, 14.0, 10.0, 0.24);
   if off.is_empty() && broken.is_empty() {
      card = b.push_div(
         card,
         b.text_block("All good", "Everything fits this Discord build, and no plugin failed."),
      );
   }
   for patch in off {
      card = b.push_div(
         card,
         b.text_block(patch.name, "Off, since this Discord build changed what it needs."),
      );
   }
   for (name, err) in broken {
      card = b.push_div(
         card,
         b.text_block(&name, err.lines().next().unwrap_or_default()),
      );
   }
   b.push_div(root, card)
}

fn guide(b: &Builder, mut root: RawDiv) -> RawDiv {
   let mut card = b.card(12.0, 16.0, 10.0, 0.24);
   for (title, text) in [
      (
         "If Discord feels slow",
         "Open Plugin monitor. A plugin with High impact uses more than 2% of a processor core or \
          often runs longer than 8 ms. Turn it off, press Reset, and compare.",
      ),
      (
         "If Discord crashes",
         "Use Restart Without Plugins on the Legalcord tab. If that helps, turn plugins back on a few \
          at a time.",
      ),
      (
         "What is measured",
         "Only plugins made for Sunbird's plugin system (.wasm) are timed. Plugins in JavaScript and \
          Discord itself count toward the totals above the table.",
      ),
   ] {
      card = b.push_div(card, b.text_block(title, text));
   }
   root = b.push_div(root, card);
   root
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_this_process() {
      let now = process().unwrap();
      assert!(now.memory > 1 << 20 && now.peak >= now.memory);
      assert!(now.running < Duration::from_hours(24), "{now:?}");
      assert!(now.handles > 0);
   }

   #[test]
   fn ranks_impact_by_processor_share() {
      let used = |ms, slow| Use {
         calls: 1,
         cpu: Duration::from_millis(ms),
         longest: Duration::ZERO,
         slow,
      };
      let minute = Duration::from_mins(1);
      assert_eq!(impact(used(10, 0), minute), "Low");
      assert_eq!(impact(used(300, 0), minute), "Medium");
      assert_eq!(impact(used(2000, 0), minute), "High");
      assert_eq!(impact(used(1, 60), minute), "High");
   }
}
