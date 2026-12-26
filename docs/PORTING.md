# Porting a plugin

This shows how a plugin gets from Illegalcord, Equicord or Vencord into Discord Phoenix. If you use an
AI, open this folder with it and say *"Read AGENTS.md, then port X"*. [AGENTS.md](../AGENTS.md) has the
same steps with the rules it should follow.

## Why code can't just be copied over

Those mods are JavaScript that patches Discord's web page. Phoenix is a Rust program with no page, no
React and no JavaScript to patch. So the *behaviour* gets ported, not the code: read what the plugin
does, then do it with what Phoenix offers.

A plugin here is a small WebAssembly file written in Rust. It can:

- hear Discord's events, and change or drop some before Discord sees them
- change your messages before they are sent, and change or stop other requests
- add rows to the menus of messages, people, channels and servers
- add slash commands, shortcuts, pages and notifications
- draw text or badges in set places, like under a message or next to a name
- read Discord's data, and ask Discord or a website for more
- ask the Legalcord client by name for a few things plugins can't do, like snow or a window icon

It can't move or restyle Discord's own interface, or reach the microphone, camera, stream or call itself.

## Pick one

[PLUGINS.md](../PLUGINS.md) has all 456 plugins and what became of each.
[illegalcord-plugins.txt](../illegalcord-plugins.txt) has the folder of each one's source, under
[Illegalcord's `src/`](https://github.com/ImHisako/Illegalcord/tree/main/src).

- **Partly** and **Not built** are the best places to start.
- **Not ported** gives the reason. Most of those change how Discord draws itself. They would need new
  hooks in `client/`, which is much harder than a plugin.
- **Declined** ones stay out. They spam, spy on people, take others' gifts or hand your account to a bot.

## Where things go

| File | What it holds |
| --- | --- |
| `features/src/catalog.rs` | Each plugin's name, description and options |
| `features/src/needs.rs` | What it hears, hooks and adds: menu rows, commands, events, places it draws |
| `features/src/menus.rs` | What menu rows do |
| `features/src/lib.rs` | What commands and shortcuts do, and jobs run later |
| `features/src/live.rs` | What happens on events |
| `features/src/send.rs` | Changes to your messages and requests |
| `features/src/marks.rs` | Text and badges drawn in Discord |
| `features/src/pages.rs`, `tabs.rs` | Pages, and settings tabs of a plugin's own |
| `features/src/state.rs`, `net.rs`, `web.rs` | Helpers: options, stored data, asking Discord, asking a website |
| `features/src/apps.rs`, `extra.rs`, `more.rs`, `calls.rs`, `looks.rs` | Larger plugins |
| `core/` | Plain logic without Discord, with ordinary unit tests |
| `plugin/` | MoreCommands, the plugin with the slash commands from those mods |
| `harness/` | The made-up Discord the tests run against |
| `client/` | The changed Sunbird: the settings tabs, and what plugins can ask for by name |

`features` is one crate that gets built once per plugin. `#[cfg(plugin = "Name")]` keeps each plugin's
code out of the others, and `needs.rs` gives each only the permissions it uses.

## Example: FlattenCopyServerInfo

In Equicord it adds a "Copy Server Info" menu to a server's icon. These are all the pieces.

**1. Say it exists**, in `catalog.rs`. The name must be the original's. `[]` means no options:

```rust
FlattenCopyServerInfo "Copies a server's name, icon, banner, owner or member count from its menu" []
```

With options it would look like `[switch("dms", "Direct messages", true), text("server", "Address", "")]`.
There are also `lines`, `secret`, `number`, `color` and `pick`.

**2. Say what it needs**, in `needs.rs`. This one adds a row with a submenu to a server's menu:

```rust
pub const GUILD: &[Row] = &[
    with_rows(F::FlattenCopyServerInfo, "Copy Server Info", "Copy",
        &["Name", "Icon Link", "Banner Link", "Owner's ID", "Member Count"]),
```

**3. Do the work**, in `menus.rs`. `child` is which row was pressed:

```rust
#[cfg(plugin = "FlattenCopyServerInfo")]
F::FlattenCopyServerInfo => {
    let json = net::read(&format!("/guilds/{guild}?with_counts=true")).await?;
    let copied = match child {
        Some(0) => word(&json, "name"),
        // …
    };
    ui::copy(&copied.ok_or("The server has none")?);
    ui::toast("Copied");
}
```

An `Err("…")` is shown to the person, so write it for them.

**4. Test it**, at the end of `harness/src/bin/features/cases.rs`. The made-up server is called Rustaceans:

```rust
run.only(&["FlattenCopyServerInfo"]).await?;
run.menu("FlattenCopyServerInfo", "guild", Some(0), GUILD).await?;
let copied = run.host().copied.clone();
run.check("FlattenCopyServerInfo", copied == ["Rustaceans"], &copied);
```

Raise the number of plugins in `each()` at the top of that file too.

**5. Build and test:**

```bash
bash scripts/plugins.sh FlattenCopyServerInfo
ONLY=last bash scripts/test-plugins.sh
```

**6. Write it down.** In `pluginlist.py`, take the plugin out of the list that said why it wasn't ported.
In `usage.py`, add a line if how to use it isn't clear from its menu row or command. Then:

```bash
PYTHONUTF8=1 python pluginlist.py illegalcord-plugins.txt
PYTHONUTF8=1 python usage.py client/crates/runtime-desktop/src/gpui/legal/usage.rs client/plugins
```

The second writes the "How to use" text the client shows, so people see it after the next client build.

**7. Try it in Discord**, as [BUILDING.md](BUILDING.md) says.

## Other shapes

| You want | Put it in `needs.rs` | Code | Look at |
| --- | --- | --- | --- |
| A row in a message's menu | `MESSAGE` | `menus.rs` | `DecodeBase64` |
| A row in a person's menu | `USER` | `menus.rs` | `CopyUserMention` |
| A slash command | `COMMANDS` | `lib.rs` | `ServerSearch` |
| To change your message | `HOOKED` | `send.rs` | `WriteUpperCase` |
| To react to an event | `NEEDS` | `live.rs` | `VoiceJoinMessages` |
| To change or drop an event | `REWRITES`, and `HISTORY` for old messages | `live.rs` | `ContentWarning` |
| To change a server, channel, role or presence before Discord has it | `SHAPES`, `REWRITES`, and `ANEW` for those already loaded | `shape.rs` | `NoPushToTalk` |
| A small window over Discord | nothing | `fresh.rs` | `SidebarChat` |
| To draw something | `PLACES` | `marks.rs` | `UnitConverter` |
| To change your status | `PRESENCE` | `live.rs` | `NoRPC` |
| To run every so often | `CLOCK` | `live.rs` | `StatusCycler` |
| To use a website | `WEB` | `apps.rs`, `web::fetch` | `FileUpload` |
| Something only the client can do | nothing | `extra.rs`, `HOLDS` if it lasts, and `client/…/native.rs` | `PartyMode` |

## Changing the client

The settings tabs are in `client/crates/runtime-desktop/src/gpui/`: `plugins.rs` is the Plugins tab,
`plugin_page.rs` a plugin's window, `themes.rs` the Themes tab and `legal/` the rest. `native.rs` lists
what a plugin can ask for as `legalcord:…`. Read `client/AGENTS.md` first. It is Sunbird's own guide,
and has what its authors learned about Phoenix.

## Sending your work back

Fork the repository, push a branch and open a pull request, or ask to be added as a collaborator.
