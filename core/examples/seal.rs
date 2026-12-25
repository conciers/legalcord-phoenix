//! `seal <password> <text>` locks a message, and `open <password> <message>` reads one.
use command_core::secure::{Key, ROUNDS, Sealed};
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [how, password, text] = &args[..] else { return };
    let out = if how == "seal" {
        Key::new(password, &[1], ROUNDS).unwrap().seal(text, &[1]).unwrap()
    } else {
        Sealed::read(text).and_then(|message| Key::stretch(password, message.salt, message.rounds).open(&message)).unwrap_or_else(|| "refused".to_owned())
    };
    println!("{out}");
}
