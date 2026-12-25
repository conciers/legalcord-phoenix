// Runs `zig cc`, `zig c++` or `zig ar`, by this program's own name, with the target Zig spells its own way.
use std::{env, path::Path, process::{Command, exit}};
fn main() {
    let me = env::current_exe().unwrap();
    let tool = match me.file_stem().unwrap().to_str().unwrap() { "zigar" => "ar", "zigcxx" => "c++", _ => "cc" };
    let zig = env::var("ZIG_EXE").unwrap_or_else(|_| "zig".into());
    let mut run = Command::new(Path::new(&zig));
    run.arg(tool);
    if tool != "ar" { run.args(["-target", "x86_64-windows-gnu", "-fno-sanitize=undefined"]); }
    let mut args = env::args_os().skip(1).peekable();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy();
        if text.starts_with("--target=") { continue; }
        if text == "-target" { args.next(); continue; }
        run.arg(arg);
    }
    exit(run.status().map(|s| s.code().unwrap_or(1)).unwrap_or_else(|e| { eprintln!("zigcc: {e}"); 1 }));
}
