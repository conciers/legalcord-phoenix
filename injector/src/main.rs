//! Legalcord Installer: a window that puts Legalcord and its plugins into Discord Phoenix.
//!
//! With a command it does the same without a window.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod places;
mod window;

use std::{env, path::PathBuf, process::ExitCode};

use places::Places;

const HELP: &str = "\
Legalcord-Installer [command] [--discord <folder>]

Without a command it opens its window.

  install    Install or update Legalcord and its plugins
  repair     Write everything again
  uninstall  Remove them
  start      Start Discord with Legalcord, closing it first when it is open
  status     Show what is installed

--discord takes a Discord Phoenix folder other than %LOCALAPPDATA%\\DiscordPhoenix.";

fn run(args: impl Iterator<Item = String>) -> Result<String, String> {
    let (mut args, mut action, mut discord) = (args, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--discord" => discord = Some(PathBuf::from(args.next().ok_or("--discord needs a folder")?)),
            "-h" | "--help" | "help" => return Ok(HELP.to_owned()),
            _ if action.is_none() => action = Some(arg),
            _ => return Err(format!("Didn't expect {arg}\n\n{HELP}")),
        }
    }
    let places = Places::new(discord)?;
    match action.as_deref().unwrap_or("status") {
        "install" => places.install(false),
        "repair" => places.install(true),
        "uninstall" => places.uninstall(),
        "start" => places.launch(),
        "status" => Ok(places.status()),
        other => Err(format!("There is no {other} command\n\n{HELP}")),
    }
}

/// A windowed program has no console of its own, so it borrows the one it was started from.
fn borrow_console() {
    #[cfg(windows)]
    // SAFETY: it takes no pointers, and failing only means there is nowhere to print.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() -> ExitCode {
    if env::args().len() > 1 {
        borrow_console();
        return match run(env::args().skip(1)) {
            Ok(said) => {
                println!("{said}");
                ExitCode::SUCCESS
            }
            Err(why) => {
                eprintln!("{why}");
                ExitCode::FAILURE
            }
        };
    }
    match window::open() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(window::TITLE).set_description(format!("The window can't open: {why}")).show();
            ExitCode::FAILURE
        }
    }
}
