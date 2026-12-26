# Legalcord

This is a changed copy of Sunbird 0.8.8 (https://github.com/sunbird-tools/sunbird), changed in December 2026.
Sunbird's license, the EUPL-1.2, is in LICENSE and covers these changes too.

- The settings tabs and texts say Legalcord, and there are more tabs: `crates/runtime-desktop/src/gpui/legal*`.
- Plugin cards show the mod a plugin comes from.
- The runtime does more for plugins that ask by name: `crates/runtime-desktop/src/native*`. That takes in activities,
  which go over Discord's own local connection, mpv, XSOverlay and a browser's private window.
- "Enable All" works in the background, and leaves the plugins that act by themselves off.
- It counts what each plugin costs: `crates/runtime/src/meter.rs`.

Build: `cargo build --release -p phoenix-loader`

## 2026.12.26.0001

- Opening Discord a second time while the first start is still scanning waits for that one. It used to start a plain Discord, and the one with Legalcord then closed.
- Taken over to Sunbird 0.8.8, made for Discord 2.0.101989.
- A launcher of its own, `legalcord.exe`: `crates/inject`. It finds Discord Phoenix, starts it with Legalcord, and points its shortcuts, pins, links and start with Windows at itself. Sunbird isn't needed.
- The runtime does more for plugins that ask by name: `native/lock.rs` covers Discord until a password is typed, `native/wave.rs` plays WAV files and the microphone to a device, and there are confetti, a sound every few clicks, videos in a small window and the rare ringtone.

## 2026.12.23.0002

- The Plugins tab draws 20 cards at a time, with buttons to the next page. It drew every card again at each step of a scroll. The Themes tab reads its files every few seconds instead of at each step.
- Plugin cards have the name, icons and switch on one line and the description under them, as Illegalcord's do.
- A plugin's window says how to use it and where its buttons are: `gpui/legal/usage.rs`. Its star, website and source buttons, which were blank, show their icons. Reset asks first.
- The runtime does more for plugins that ask by name: the window's icon, the graphics card Windows starts Discord on, and deleting old log files.

## 2026.12.23.0001

- The Legalcord, Plugins, Themes and Updater tabs follow Illegalcord's order, wording and layout. Its icons, plugin tags, authors and folders are copied from its source (GPL-3.0-or-later) into `gpui/legal/icons.rs` and `gpui/legal/facts.rs`.
- Plugins can be starred, filtered by tag and reset to their defaults.
- New switches: square window corners, no background slowdown (both through Windows), Legalcord's own notifications, and adding themes from links.
