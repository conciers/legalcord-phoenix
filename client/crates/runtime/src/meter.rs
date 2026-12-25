//! How much CPU time each wasm plugin has used since Discord started, for
//! Legalcord's Client diagnostics tab.

use std::{
   collections::BTreeMap,
   sync::{
      Mutex,
      MutexGuard,
      PoisonError,
   },
   time::Duration,
};

/// A step that takes this long can be felt as a stutter.
pub const SLOW: Duration = Duration::from_millis(8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Use {
   /// How often its code ran.
   pub calls:   u64,
   /// CPU time over all of them.
   pub cpu:     Duration,
   pub longest: Duration,
   /// Runs over [`SLOW`].
   pub slow:    u64,
}

static USES: Mutex<BTreeMap<String, Use>> = Mutex::new(BTreeMap::new());

fn uses() -> MutexGuard<'static, BTreeMap<String, Use>> {
   USES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Counts one run of `plugin`'s code.
pub(crate) fn add(plugin: &str, took: Duration) {
   let mut uses = uses();
   if !uses.contains_key(plugin) {
      uses.insert(plugin.to_owned(), Use::default());
   }
   if let Some(used) = uses.get_mut(plugin) {
      used.calls += 1;
      used.cpu += took;
      used.longest = used.longest.max(took);
      used.slow += u64::from(took >= SLOW);
   }
}

/// Every plugin whose code has run, by name.
#[must_use]
pub fn snapshot() -> BTreeMap<String, Use> {
   uses().clone()
}

/// Starts counting anew.
pub fn reset() {
   uses().clear();
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn adds_up_runs_and_counts_slow_ones() {
      add("meter-test", Duration::from_millis(2));
      add("meter-test", Duration::from_millis(20));
      let used = snapshot()["meter-test"];
      assert_eq!(used.calls, 2);
      assert_eq!(used.slow, 1);
      assert_eq!(used.cpu, Duration::from_millis(22));
      assert_eq!(used.longest, Duration::from_millis(20));
   }
}
