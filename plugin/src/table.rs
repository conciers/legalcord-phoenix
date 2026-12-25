//! Every command, as Discord lists it.

use crate::sunbird::plugin::commands::{
    Branch, Choice, ChoiceValue, CommandOption, CommandShape, OptionKind, Subcommand,
};

/// Whether a command answers at once or works in the background, since the
/// client gives up on a command after 10 seconds.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    Quick,
    Slow,
}

pub struct Spec {
    pub name: &'static str,
    pub about: &'static str,
    pub pace: Pace,
    pub shape: fn() -> CommandShape,
}

fn option(kind: OptionKind, name: &str, about: &str) -> CommandOption {
    CommandOption { name: name.to_owned(), description: about.to_owned(), kind, ..Default::default() }
}

fn needed(kind: OptionKind, name: &str, about: &str) -> CommandOption {
    CommandOption { required: true, ..option(kind, name, about) }
}

fn ranged(option: CommandOption, low: f64, high: f64) -> CommandOption {
    CommandOption { min_value: Some(low), max_value: Some(high), ..option }
}

fn among(option: CommandOption, choices: &[(&str, &str)]) -> CommandOption {
    let choices = choices
        .iter()
        .map(|(name, value)| Choice { name: (*name).to_owned(), value: ChoiceValue::Text((*value).to_owned()) })
        .collect();
    CommandOption { choices, ..option }
}

const fn options(list: Vec<CommandOption>) -> CommandShape {
    CommandShape::Options(list)
}

fn none() -> CommandShape {
    options(vec![])
}

fn message() -> CommandShape {
    options(vec![needed(OptionKind::Text, "message", "Your text")])
}

pub fn face() -> CommandShape {
    options(vec![option(OptionKind::Text, "message", "Text to put before the face")])
}

fn toggle() -> CommandShape {
    options(vec![option(OptionKind::Boolean, "value", "On or off, or leave out to switch")])
}

const fn quick(name: &'static str, about: &'static str, shape: fn() -> CommandShape) -> Spec {
    Spec { name, about, pace: Pace::Quick, shape }
}

const fn slow(name: &'static str, about: &'static str, shape: fn() -> CommandShape) -> Spec {
    Spec { name, about, pace: Pace::Slow, shape }
}

fn picture_options() -> Vec<CommandOption> {
    vec![
        option(OptionKind::Attachment, "image", "A picture from your computer"),
        option(OptionKind::Text, "url", "A link to a picture"),
        option(OptionKind::User, "user", "Someone's avatar"),
    ]
}

pub const SPECS: &[Spec] = &[
    // Chance
    quick("choose", "Pick one of several choices at random", || {
        options(vec![needed(OptionKind::Text, "choices", "Choices, separated by commas")])
    }),
    quick("rolldice", "Roll a die", || {
        let sides = option(OptionKind::Integer, "sides", "How many sides it has, 6 by default");
        options(vec![ranged(sides, 2.0, 1_000_000.0)])
    }),
    quick("flipcoin", "Flip a coin", none),
    quick("ask", "Get an answer to a yes or no question", message),
    quick("randomnumber", "Pick a number between two others", || {
        options(vec![
            needed(OptionKind::Integer, "min", "The lowest it can be"),
            needed(OptionKind::Integer, "max", "The highest it can be"),
        ])
    }),
    // Text
    quick("mock", "wRiTe LiKe ThIs", message),
    quick("freaky", "Write in curly bold letters", message),
    quick("uwuify", "Write in baby talk", message),
    quick("morse", "Translate to Morse code, or back", message),
    quick("slap", "Slap someone with a fish", || {
        options(vec![needed(OptionKind::Text, "victim", "Who or what gets it")])
    }),
    quick("transform", "Change the case, order or form of text", || {
        options(vec![
            needed(OptionKind::Text, "text", "Your text"),
            among(needed(OptionKind::Text, "case", "What to do with the letters"), &[
                ("lower case", "lower"),
                ("UPPER CASE", "upper"),
                ("keep as is", "same"),
            ]),
            ranged(option(OptionKind::Integer, "repeat", "How many times to write it"), 1.0, 2000.0),
            option(OptionKind::Boolean, "reverse", "Write it backwards"),
            among(option(OptionKind::Text, "normalize", "Unicode normal form"), &[
                ("NFC", "NFC"),
                ("NFD", "NFD"),
                ("NFKC", "NFKC"),
                ("NFKD", "NFKD"),
            ]),
        ])
    }),
    quick("googlethat", "Send a web search link", || {
        options(vec![needed(OptionKind::Text, "input", "What to search for")])
    }),
    // Only you see these
    quick("wordcount", "Count the words in a text", message),
    quick("ping", "Check that commands answer", none),
    quick("echo", "Show yourself a message", message),
    slow("countdown", "Count down to zero", || {
        options(vec![ranged(needed(OptionKind::Integer, "number", "Where to start, up to 10"), 1.0, 10.0)])
    }),
    // About this client
    quick("systeminfo", "Send what this client runs on", none),
    quick("getuptime", "Send how long Discord has been open", none),
    quick("gettime", "Send the current time", none),
    quick("pack-debug", "Send versions, for bug reports", none),
    quick("pack-commands", "Show every command in this pack", none),
    // Pictures
    slow("randomanimal", "Send a random cat or dog", || {
        let animal = needed(OptionKind::Text, "animal", "Which one");
        options(vec![among(animal, &[("cat", "cat"), ("dog", "dog")])])
    }),
    slow("nekos", "Send a random neko picture", none),
    slow("anime-boys", "Send a random anime boy picture", || {
        options(vec![option(OptionKind::Boolean, "cat", "Only cat boys")])
    }),
    slow("gifroulette", "Send one of your favorite GIFs at random", none),
    slow("petpet", "Make a petting GIF from a picture", || {
        let mut list = picture_options();
        list.push(ranged(option(OptionKind::Integer, "delay", "Milliseconds per frame, 50 by default"), 20.0, 1000.0));
        list.push(ranged(option(OptionKind::Integer, "resolution", "Size in pixels, 128 by default"), 16.0, 512.0));
        list.push(option(OptionKind::Boolean, "no-server-pfp", "Use the person's main avatar"));
        options(list)
    }),
    slow("imgtogif", "Turn a picture into a GIF", || {
        options(vec![
            needed(OptionKind::Attachment, "image", "A picture from your computer"),
            ranged(option(OptionKind::Integer, "width", "Width in pixels"), 1.0, 512.0),
            ranged(option(OptionKind::Integer, "height", "Height in pixels"), 1.0, 512.0),
        ])
    }),
    slow("friendcloud", "Draw the people you talk to most", || {
        options(vec![
            ranged(option(OptionKind::Integer, "count", "How many people, 20 by default"), 1.0, 40.0),
            option(OptionKind::Boolean, "send", "Send it here instead of saving it"),
        ])
    }),
    slow("savegifs", "Save your favorite GIF links to a file", none),
    slow("saveworkinggifs", "Save only the favorite GIF links that still work", none),
    // Music
    slow("track", "Share the song you're playing on Spotify", face),
    slow("album", "Share the album you're playing on Spotify", face),
    slow("artist", "Share the artist you're playing on Spotify", face),
    slow("musiclink", "Find a song on other music services", || {
        options(vec![needed(OptionKind::Text, "url", "A link to the song")])
    }),
    // Discord
    slow("create-friend-invite", "Make a friend invite link", none),
    slow("view-friend-invites", "List your friend invite links", none),
    slow("revoke-friend-invites", "Turn off all your friend invite links", none),
    slow("inrole", "See who has a role", || {
        options(vec![needed(OptionKind::Role, "role", "The role")])
    }),
    slow("refresh", "Ask Discord again which app commands work here", || {
        options(vec![option(OptionKind::User, "user", "Also ask about this bot")])
    }),
    slow("refresh-commands", "Ask Discord again which app commands work here", none),
    // Switches
    quick("signature", "Add your signature to messages", toggle),
    quick("spoiler", "Mark files you send as spoilers", toggle),
    slow("silent-typing", "Hide that you're typing", || {
        options(vec![
            among(option(OptionKind::Text, "toggle", "Where to switch it"), &[
                ("Everywhere", "global"),
                ("This channel", "channel"),
                ("This server", "guild"),
            ]),
            option(OptionKind::Boolean, "default-hidden", "Hide it everywhere you haven't switched"),
            option(OptionKind::Boolean, "hide-others", "Also hide that others are typing"),
        ])
    }),
    quick("tags", "Make your own commands", || {
        let name = || CommandOption { max_length: Some(32), ..needed(OptionKind::Text, "name", "The command's name") };
        let branch = |name: &str, about: &str, options| {
            Branch::Subcommand(Subcommand { name: name.to_owned(), description: about.to_owned(), options })
        };
        CommandShape::Subcommands(vec![
            branch("create", "Make or replace a command", vec![
                name(),
                needed(OptionKind::Text, "message", "What it sends. {{who}} or {{who=you}} asks for a value"),
            ]),
            branch("list", "See your commands", vec![]),
            branch("delete", "Remove a command", vec![name()]),
        ])
    }),
];
