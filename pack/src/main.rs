//! `pack <folder> [names…]` builds each plugin and wraps it as the component Sunbird loads.
//! Without names it builds them all, `MoreCommands` with them, which holds the slash commands. `JOBS` is how many build at a time, 2 unless set.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

#[allow(dead_code)]
#[path = "../../features/src/catalog.rs"]
mod catalog;

/// The one plugin with a crate of its own.
const COMMANDS: &str = "MoreCommands";

fn build(name: &str, target: &Path, out: &Path) -> Result<usize, String> {
    let (package, module) = if name == COMMANDS { ("command-pack", "command_pack") } else { ("feature-pack", "feature_pack") };
    let done = Command::new("cargo")
        .args(["build", "-q", "--release", "--target", "wasm32-unknown-unknown", "-p", package])
        .env("PLUGIN", name)
        .env("CARGO_TARGET_DIR", target)
        .output()
        .map_err(|err| err.to_string())?;
    if !done.status.success() {
        return Err(String::from_utf8_lossy(&done.stderr).into_owned());
    }
    let module = fs::read(target.join(format!("wasm32-unknown-unknown/release/{module}.wasm"))).map_err(|err| err.to_string())?;
    wrap(&module, &out.join(format!("{name}.wasm")))
}

fn wrap(module: &[u8], to: &Path) -> Result<usize, String> {
    let component = wit_component::ComponentEncoder::default().module(module).and_then(|encoder| encoder.validate(true).encode()).map_err(|err| format!("{err:#}"))?;
    fs::write(to, &component).map_err(|err| err.to_string())?;
    Ok(component.len())
}

/// `--wrap <folder> <modules…>`: modules built elsewhere, named as Sunbird names its plugins.
fn wrap_all(out: &Path, modules: impl Iterator<Item = PathBuf>) -> ExitCode {
    fs::create_dir_all(out).expect("the folder can be made");
    let mut code = ExitCode::SUCCESS;
    for path in modules {
        let name = path.file_stem().unwrap_or_default().to_string_lossy().replace('_', "-");
        match fs::read(&path).map_err(|err| err.to_string()).and_then(|module| wrap(&module, &out.join(format!("{name}.wasm")))) {
            Ok(size) => println!("{name}: {} KB", size / 1024),
            Err(why) => {
                eprintln!("{name}: {why}");
                code = ExitCode::FAILURE;
            }
        }
    }
    code
}

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(out) = args.next().map(PathBuf::from) else {
        eprintln!("usage: pack <folder> [names…]");
        return ExitCode::FAILURE;
    };
    if out.as_os_str() == "--wrap" {
        let Some(out) = args.next() else { return ExitCode::FAILURE };
        return wrap_all(Path::new(&out), args.map(PathBuf::from));
    }
    let mut names: Vec<String> = args.collect();
    if names.is_empty() {
        names = catalog::LIST.iter().map(|plugin| plugin.key).chain([COMMANDS]).map(str::to_owned).collect();
    }
    let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    let jobs = env::var("JOBS").ok().and_then(|jobs| jobs.parse().ok()).unwrap_or(2);
    fs::create_dir_all(&out).expect("the folder can be made");
    let (next, failed) = (AtomicUsize::new(0), AtomicUsize::new(0));
    thread::scope(|scope| {
        for job in 0..jobs {
            // Each has its own folder, or Cargo would make them wait for each other.
            let target = target.join(format!("plugins-{job}"));
            let (names, out, next, failed) = (&names, &out, &next, &failed);
            scope.spawn(move || {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match build(name, &target, out) {
                        Ok(size) => println!("{name}: {} KB", size / 1024),
                        Err(why) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            eprintln!("{name}: {why}");
                        }
                    }
                }
            });
        }
    });
    if failed.into_inner() > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
