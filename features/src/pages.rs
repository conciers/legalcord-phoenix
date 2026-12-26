//! Pages of rows, buttons and boxes to type in.

use std::collections::HashMap;

use crate::{
    state::{self, go, with},
    sunbird::plugin::types::Icon,
    sunbird::plugin::ui::{self, Align, Button, ButtonStyle, Component, Image, Input, InputStyle, Mounted, Node, Scroll, Space, Stack, Text, TextStyle, Toggle},
};

/// Tags of a page's parts start here.
pub const TAGS: u32 = 100_000;
/// Tags of a settings tab's parts start here, so that they and an open page's stay apart.
const TAB: u32 = 200_000;

/// What pressing, ticking or submitting a part does.
#[derive(Clone)]
pub enum Act {
    Go(Option<u64>, u64, Option<u64>),
    Copy(String),
    Open(String),
    Tick(u64),
    DeleteTicked,
    Cancel(u64),
    Theme(String),
    NoTheme,
    Unlock(Option<String>),
    Forget(usize),
    Lock,
    Zone(u64),
    Unblock(u64),
    Edit { channel: u64, id: u64 },
    ClearLog,
    /// Something in the plugin's settings tab, with what it is about.
    Tab(&'static str, String),
}

pub enum Item {
    Heading(String),
    Line(String),
    Row(String, Vec<(&'static str, Act)>),
    /// What it starts with, its hint, and whether it is one line.
    Type { initial: String, hint: &'static str, act: Act },
    Tick(String, Act),
    /// A switch that is on or off already.
    Switch(String, bool, Act),
    /// A row of buttons, the ones that destroy something in red.
    Buttons(Vec<(&'static str, bool, Act)>),
    /// A row of buttons of which one is chosen.
    Choices(Vec<(&'static str, bool, Act)>),
    /// A picture by address, with its size.
    Picture(String, u32, u32),
    /// Discord's own icons by name. Pressing one copies the name.
    Icons(Vec<&'static str>),
    /// Pictures by address, each with a button under it.
    Pictures(Vec<(String, &'static str, Act)>),
}

pub struct Page {
    _mounted: Mounted,
    _nodes: Vec<Node>,
    acts: HashMap<u32, Act>,
}

fn stack(gap: Space, wrap: bool) -> Stack {
    Stack { gap, align: if wrap { Align::Center } else { Align::Stretch }, wrap }
}

fn words(value: &str, style: TextStyle) -> Component {
    Component::Text(Text { value: value.to_owned(), style, color: None })
}

/// Shows `items` as a page, in place of the one before.
pub fn open(title: &str, items: Vec<Item>) {
    match build(TAGS, title, items) {
        Ok(page) => drop(with(|state| state.page.replace(page))),
        Err(why) => {
            state::warn(&format!("page {title}: {why:?}"));
            ui::toast("That page can't be shown here");
        }
    }
}

/// Shows `items` in `plugin`'s settings tab.
pub fn tab(plugin: &str, items: Vec<Item>) {
    match build(TAB, &format!("tab:{plugin}"), items) {
        Ok(page) => drop(with(|state| state.tab.replace(page))),
        Err(why) => state::warn(&format!("the tab: {why:?}")),
    }
}

fn build(first: u32, title: &str, items: Vec<Item>) -> Result<Page, ui::UiError> {
    // The root's own tag is told when the page closes.
    let root = Node::create(first, &Component::Scroll(Scroll { max_height: None, columns: 1 }))?;
    let mut nodes = Vec::new();
    let mut acts = HashMap::new();
    let mut next = first;
    let mut tag = |act: Act| {
        next += 1;
        acts.insert(next, act);
        next
    };
    for item in items {
        let chosen = matches!(item, Item::Choices(_));
        let node = match item {
            Item::Heading(text) => Node::create(0, &words(&text, TextStyle::Heading))?,
            Item::Line(text) => Node::create(0, &words(&text, TextStyle::Body))?,
            Item::Row(text, buttons) => {
                let row = Node::create(0, &Component::Row(stack(Space::Sm, true)))?;
                let label = Node::create(0, &words(&text, TextStyle::Body))?;
                row.insert(&label, None);
                nodes.push(label);
                for (label, act) in buttons {
                    let button = Button { label: label.to_owned(), icon: None, style: ButtonStyle::Secondary, active: false, disabled: false };
                    let button = Node::create(tag(act), &Component::Button(button))?;
                    row.insert(&button, None);
                    nodes.push(button);
                }
                row
            }
            Item::Type { initial, hint, act } => {
                Node::create(tag(act), &Component::Input(Input { initial, placeholder: hint.to_owned(), style: InputStyle::Plain, multiline: false }))?
            }
            Item::Tick(label, act) => Node::create(tag(act), &Component::Toggle(Toggle { label, on: false }))?,
            Item::Switch(label, on, act) => Node::create(tag(act), &Component::Toggle(Toggle { label, on }))?,
            Item::Buttons(buttons) | Item::Choices(buttons) => {
                let row = Node::create(0, &Component::Row(stack(Space::Sm, true)))?;
                for (label, set, act) in buttons {
                    let style = match (chosen, set) {
                        (true, true) => ButtonStyle::Primary,
                        (false, true) => ButtonStyle::Danger,
                        _ => ButtonStyle::Secondary,
                    };
                    let button = Button { label: label.to_owned(), icon: None, style, active: chosen && set, disabled: false };
                    let button = Node::create(tag(act), &Component::Button(button))?;
                    row.insert(&button, None);
                    nodes.push(button);
                }
                row
            }
            Item::Picture(url, width, height) => Node::create(0, &Component::Image(Image { url, width, height }))?,
            Item::Icons(names) => {
                let row = Node::create(0, &Component::Row(stack(Space::Sm, true)))?;
                for name in names {
                    let button = Button { label: name.to_owned(), icon: Some(Icon::Mana(name.to_owned())), style: ButtonStyle::Secondary, active: false, disabled: false };
                    let button = Node::create(tag(Act::Copy(name.to_owned())), &Component::Button(button))?;
                    row.insert(&button, None);
                    nodes.push(button);
                }
                row
            }
            Item::Pictures(pictures) => {
                let row = Node::create(0, &Component::Row(stack(Space::Md, true)))?;
                for (url, label, act) in pictures {
                    let column = Node::create(0, &Component::Column(stack(Space::Xs, false)))?;
                    let picture = Node::create(0, &Component::Image(Image { url, width: 96, height: 96 }))?;
                    let button = Button { label: label.to_owned(), icon: None, style: ButtonStyle::Secondary, active: false, disabled: false };
                    let button = Node::create(tag(act), &Component::Button(button))?;
                    column.insert(&picture, None);
                    column.insert(&button, None);
                    row.insert(&column, None);
                    nodes.extend([picture, button, column]);
                }
                row
            }
        };
        root.insert(&node, None);
        nodes.push(node);
    }
    let mounted = ui::open_page(title, &root)?;
    nodes.push(root);
    Ok(Page { _mounted: mounted, _nodes: nodes, acts })
}

pub fn close() {
    let old = with(|state| state.page.take());
    drop(old);
}

pub fn act(tag: u32) -> Option<Act> {
    with(|state| if tag > TAB { state.tab.as_ref() } else { state.page.as_ref() }?.acts.get(&tag).cloned())
}

/// The acts that only move or copy.
pub fn simple(act: &Act) -> bool {
    match act {
        Act::Go(guild, channel, message) => {
            close();
            go(*guild, *channel, *message);
        }
        Act::Copy(text) => {
            ui::copy(text);
            ui::toast("Copied");
        }
        Act::Open(url) => {
            if ui::open_url(url).is_err() {
                ui::toast("That link can't be opened");
            }
        }
        _ => return false,
    }
    true
}
