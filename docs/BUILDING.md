# Building

Everything here was built on Windows 11 without Visual Studio, with Rust's GNU toolchain. The scripts
run in Git Bash, which comes with Git for Windows. Building with the MSVC toolchain has not been tried.

## 1. What you need

| For | You need |
| --- | --- |
| Plugins, their tests and the installer | [Git for Windows](https://git-scm.com), [Rust](https://rustup.rs), Python 3 |
| The client in `client/` as well | [Zig 0.17.1](https://ziglang.org/download/), unpacked anywhere |

Most plugins need only the first row.

## 2. Set it up once

```bash
git clone https://github.com/conciers/legalcord-phoenix
cd legalcord-phoenix
bash scripts/setup.sh
```

Then download `legalcord-dist.zip` from the [latest release](https://github.com/conciers/legalcord-phoenix/releases/latest)
and unpack it so that you have:

```
dist/phoenix.dll       the built client
dist/source.tar.gz     its source, which the licence says must go along with it
dist/plugins/*.wasm    every plugin, built
dist/sunbird/*.wasm    60 of Sunbird's own plugins, set to start off
```

`dist/` isn't in git, since these are large and get built.

## 3. Commands

| Command | What it does |
| --- | --- |
| `bash scripts/plugins.sh FileUpload` | Builds that plugin into `dist/plugins`. Without a name, all of them |
| `ONLY=apps bash scripts/test-plugins.sh` | The newest plugins' tests, against a made-up Discord |
| `bash scripts/test-plugins.sh` | Every plugin's tests. Run it before you push |
| `bash scripts/installer.sh check`, `test` or `build` | The installer. `build` makes `dist/Legalcord Installer.exe` |
| `bash scripts/client.sh check`, `test` or `build` | The client. `build` replaces `dist/phoenix.dll` and `dist/source.tar.gz` |

For the client, say where Zig is first, and give the build a version:

```bash
export ZIG_EXE=C:/tools/zig-x86_64-windows-0.17.1/zig.exe
LEGALCORD_VERSION=2027.01.05.0001-legalcord bash scripts/client.sh build
```

Settings, all optional: `J` is how many jobs Cargo runs, `JOBS` how many plugins build at once,
`LEGALCORD_BUILD` a folder on another drive for the build files, which take several GB.

The first build of anything is slow, since every library is built too. Later ones are much quicker.
On a computer with 8 GB of memory, don't run two builds at once.

## 4. Try it in Discord

1. Build the plugin, then `bash scripts/installer.sh build`.
2. Open `dist/Legalcord Installer.exe` and press Install. It restarts Discord, which ends a call.
3. In Discord: Settings, Plugins under Legalcord Settings, and turn your plugin on.

Sunbird isn't needed: `legalcord.exe`, built by `bash scripts/client.sh launcher`, does the injecting and
is packed into the installer. Build it once before the installer.

## Why there are helper tools

| Folder | Why |
| --- | --- |
| `tools/dlltool` | Rust's GNU toolchain calls `dlltool`, which only a full MinGW has. This does the part Rust needs |
| `tools/zigcc` | Lets the client's C code build with Zig. One program, copied as `zigcc`, `zigcxx` and `zigar` |
| `tools/extralibs` | Import libraries that Rust's own MinGW leaves out |
| `tools/fiber` | A piece of wasmtime with one function in Rust instead of C, so the tests need no C compiler |

`scripts/env.sh` links with `rust-lld`, because the GNU toolchain's own linker mixes up import tables.

## Sunbird's own plugins

`dist/sunbird` comes ready-made in the release. To remake it, copy `client/plugins`, add
`enabled: false,` to each `#[sunbird_sdk::plugin(…)]`, build the ones listed in `dist/sunbird` for
`wasm32-unknown-unknown`, then run `pack --wrap <folder> <modules…>`.

## Publishing a new version

1. Change `client/CHANGES-LEGALCORD.md` if you changed the client.
2. Run the tests, build the installer, and commit.
3. Make a GitHub release with `dist/Legalcord Installer.exe`, and `legalcord-dist.zip` holding
   `phoenix.dll`, `legalcord.exe`, `source.tar.gz`, `plugins/` and `sunbird/`.
