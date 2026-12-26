//! Builds the one plugin that `PLUGIN` names, with only the handlers it needs.

#[allow(dead_code)]
#[path = "src/catalog.rs"]
mod catalog;
#[allow(dead_code)]
#[path = "src/needs.rs"]
mod needs;

use std::{env, fs, path::Path};

use catalog::{F, LIST};
use needs::has;

fn main() {
    println!("cargo:rerun-if-env-changed=PLUGIN");
    println!("cargo:rerun-if-changed=src");
    let name = env::var("PLUGIN").unwrap_or_else(|_| LIST[0].key.to_owned());
    let plugin = LIST.iter().find(|plugin| plugin.key == name).unwrap_or_else(|| panic!("there is no plugin {name}"));
    let id = plugin.id;
    let every: Vec<String> = LIST.iter().map(|plugin| format!("{:?}", plugin.key)).collect();
    println!("cargo:rustc-check-cfg=cfg(plugin, values({}))", every.join(", "));
    println!("cargo:rustc-check-cfg=cfg(hears, values(any()))");
    println!("cargo:rustc-check-cfg=cfg(clock)");
    println!("cargo:rustc-cfg=plugin={name:?}");
    println!("cargo:rustc-check-cfg=cfg(web)");
    if has(needs::WEB, id) {
        println!("cargo:rustc-cfg=web");
    }
    println!("cargo:rustc-check-cfg=cfg(shapes)");
    if has(needs::SHAPES, id) {
        println!("cargo:rustc-cfg=shapes");
    }
    println!("cargo:rustc-check-cfg=cfg(holds)");
    if has(needs::HOLDS, id) {
        println!("cargo:rustc-cfg=holds");
    }
    println!("cargo:rustc-check-cfg=cfg(anew)");
    if has(needs::ANEW, id) {
        println!("cargo:rustc-cfg=anew");
    }
    println!("cargo:rustc-check-cfg=cfg(tab)");
    if has(needs::TABS, id) {
        println!("cargo:rustc-cfg=tab");
    }
    if has(needs::CLOCK, id) {
        println!("cargo:rustc-cfg=clock");
    }
    for (event, all) in needs::NEEDS {
        if has(all, id) {
            println!("cargo:rustc-cfg=hears={event:?}");
        }
    }
    let row = |rows: &[needs::Row]| rows.iter().any(|row| row.feature == id);
    let wanted = |part: &str| match part {
        "pressed" => has(needs::PRESSED, id),
        "tab" => has(needs::TABS, id),
        "options" => !plugin.options.is_empty(),
        "gateway" => id == F::GatewayLogger || needs::listens(needs::NEEDS, id),
        "rewrite" => needs::listens(needs::REWRITES, id),
        "gateway_send" => has(needs::PRESENCE, id) || has(needs::CALLS, id),
        "send" => has(needs::HOOKED, id),
        "sticker" => id == F::StickerPaste,
        "requests" => has(needs::REQUESTS, id),
        "answers" => has(needs::ANSWERS, id),
        "history" => has(needs::HISTORY, id) || has(needs::WORN, id),
        "render" => needs::PLACES.iter().any(|(feature, _)| *feature == id),
        "message" => id == F::Husk || row(needs::MESSAGE),
        "menu" => row(needs::USER) || row(needs::CHANNEL) || row(needs::GUILD),
        "command" => needs::COMMANDS.iter().any(|(feature, ..)| *feature == id),
        "" => true,
        other => panic!("what is {other}?"),
    };
    let template = include_str!("src/plugin.in").replace("{web}", if has(needs::WEB, id) { "http, " } else { "" }).replace("{about}", &plugin.about.escape_debug().to_string());
    let mut out = String::new();
    let mut keep = true;
    for line in template.lines() {
        if let Some(part) = line.trim().strip_prefix("//@") {
            keep = wanted(part.trim());
        } else if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    let dir = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&dir).join("plugin.rs"), out).unwrap();
    fs::write(Path::new(&dir).join("only.rs"), format!("pub const ONLY: F = F::{name};\n")).unwrap();
}
