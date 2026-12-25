//! The Changelog tab: what this build brought, and Illegalcord's latest
//! commits on request.

use std::sync::{
   Mutex,
   PoisonError,
};

use phoenix_runtime::PluginInfo;
use serde_json::Value;

use super::{
   super::{
      BtnSize,
      BtnVariant,
      Builder,
      RawDiv,
      gpui_px,
      plugins::{
         card_text,
         frame,
         grid,
      },
   },
   job,
   section,
};

const COMMITS: &str = "https://api.github.com/repos/ImHisako/Illegalcord/commits?per_page=20";

#[derive(Clone)]
enum Fetched {
   No,
   Loading,
   Failed(String),
   Got(Vec<Commit>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Commit {
   title:  String,
   author: String,
   day:    String,
}

static FETCHED: Mutex<Fetched> = Mutex::new(Fetched::No);

fn set(now: Fetched) {
   *FETCHED.lock().unwrap_or_else(PoisonError::into_inner) = now;
   crate::settings::refresh();
}

fn fetch() {
   set(Fetched::Loading);
   let agent = vec![("User-Agent".to_owned(), "Legalcord".to_owned())];
   let got = phoenix_runtime::fetch::get_with(COMMITS, agent)
      .map_err(|err| err.to_string())
      .and_then(|bytes| read(&bytes).ok_or_else(|| "GitHub's answer can't be read".to_owned()));
   set(got.map_or_else(Fetched::Failed, Fetched::Got));
}

/// The commits in GitHub's answer.
fn read(bytes: &[u8]) -> Option<Vec<Commit>> {
   let all: Value = serde_json::from_slice(bytes).ok()?;
   Some(
      all.as_array()?
         .iter()
         .filter_map(|one| {
            let commit = one.get("commit")?;
            let author = commit.get("author")?;
            Some(Commit {
               title:  commit.get("message")?.as_str()?.lines().next()?.to_owned(),
               author: author.get("name")?.as_str()?.to_owned(),
               day:    author.get("date")?.as_str()?.get(..10)?.to_owned(),
            })
         })
         .collect(),
   )
}

pub(in super::super) fn render_tab(
   b: &Builder,
   mut root: RawDiv,
   plugins: &[PluginInfo],
) -> RawDiv {
   root = section(
      b,
      root,
      "Changelog",
      "What is new in Legalcord, and in the project most of its plugins began in.",
   );
   let now = FETCHED
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .clone();
   let mut card = b.card(10.0, 16.0, 10.0, 0.24);
   let (about, label) = match &now {
      Fetched::No => ("Ask GitHub for Illegalcord's latest changes.".to_owned(), "Fetch Changes"),
      Fetched::Loading => ("Asking GitHub...".to_owned(), "Working..."),
      Fetched::Failed(err) => (format!("That didn't work: {err}"), "Try Again"),
      Fetched::Got(all) => (format!("{} recent changes", all.len()), "Fetch Again"),
   };
   card = b.push_div(
      card,
      b.action_row(
         "legal-fetch-changes",
         "Repository: ImHisako/Illegalcord",
         &about,
         label,
         BtnVariant::Primary,
         BtnSize::Medium,
         job(fetch),
      ),
   );
   if let Fetched::Got(all) = &now {
      for commit in all {
         card = b.push_div(card, b.divider());
         card = b.push_div(
            card,
            b.text_block(&commit.title, &format!("{} · {}", commit.author, commit.day)),
         );
      }
   }
   root = b.push_div(root, card);

   // Those of the latest version. Every one of them on this page made it slow.
   let cards = plugins
      .iter()
      .filter(|plugin| super::super::plugins::is_new(&plugin.name))
      .map(|plugin| {
         let mut tags = b.h_row(6.0, false);
         if let Some(tag) = b.chip("NEW", b.theme.positive, 0.16) {
            tags = b.push_div(tags, tag);
         }
         let mut side = b.raw_div();
         b.style_div(&mut side, |s| s.length(s.at.size[0], gpui_px(24.0)));
         if let Some(mut icon) = super::super::plugins::source_icon(b, &plugin.name, "new") {
            b.push_any(&mut side, &mut icon);
         }
         frame(
            b,
            card_text(
               b,
               &plugin.name,
               plugin.header.description.as_deref().unwrap_or_default(),
               Some(tags),
            ),
            side,
         )
      })
      .collect();
   b.push_div(root, grid(b, "New Plugins", cards, "No plugins are installed.", None))
}

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn reads_githubs_commits() {
      let bytes = br#"[{"commit":{"message":"Fix it\n\nmore","author":{"name":"A","date":"2026-12-20T10:00:00Z"}}},{"sha":"x"}]"#;
      assert_eq!(read(bytes), Some(vec![Commit {
         title:  "Fix it".to_owned(),
         author: "A".to_owned(),
         day:    "2026-12-20".to_owned(),
      }]));
      assert_eq!(read(b"{}"), None);
   }
}
