# Legalcord for Discord Phoenix

Illegalcord's plugins for Discord Phoenix, Discord's native Rust client, and with them Equicord's
and Vencord's. 221 plugins, each with its own card, switch and settings, the settings tabs
Illegalcord has, and a window that installs it all.

Illegalcord carries 456 plugins, and not all can exist on Phoenix. [PLUGINS.md](PLUGINS.md) says
what became of each.

Phoenix has no JavaScript for those mods to hook into, so everything is rewritten in Rust.
Legalcord is a changed build of [Sunbird](https://github.com/sunbird-tools/sunbird), a mod loader
for Phoenix, and the plugins are WebAssembly that it runs. It has a launcher of its own, so Sunbird
doesn't have to be installed. Discord's own files stay as they are.

Client mods break Discord's Terms of Service, so an account that uses one can be banned. This is an
unofficial project, not made or supported by Discord, Sunbird, Illegalcord, Equicord or Vencord.

## Work on it

| Read | For |
| --- | --- |
| [docs/PORTING.md](docs/PORTING.md) | How to add or port a plugin, with an example |
| [docs/BUILDING.md](docs/BUILDING.md) | How to set up, build, test and publish |
| [AGENTS.md](AGENTS.md) | The guide for an AI. Claude Code reads it by itself |
| [PLUGINS.md](PLUGINS.md) | What is done, what isn't and why |

With an AI, open this folder and say: *"Read AGENTS.md, then port the next plugins from PLUGINS.md."*

## Use

Download `Legalcord.Installer.exe` from the
[latest release](https://github.com/conciers/legalcord-phoenix/releases/latest) and open it. It finds
Discord Phoenix by itself:

| Button             | What it does                                                         |
| ------------------ | -------------------------------------------------------------------- |
| Install            | Puts in Legalcord and every plugin that is missing or older          |
| Reinstall / Repair | Writes everything again                                              |
| Uninstall          | Takes it all out and points the shortcuts back                       |
| Start Discord      | Starts Discord with Legalcord, asking first when it has to close it  |

Later, start Discord as always. The installer points Discord's shortcuts, its taskbar pin, its start
with Windows and its links at Legalcord, and removing Legalcord points them back. If Sunbird is
installed, Legalcord takes its place and leaves its files alone.

Legalcord is made for one version of Discord at a time, now 2.0.101989. When Discord updates, wait for
a new release if something looks wrong.

Every plugin starts switched off. In Discord, open Settings and turn on what you want in Plugins,
under Legalcord Settings. A plugin that is off isn't loaded at all. The installer also carries 60 of
Sunbird's own plugins, off as well.

## Settings tabs

| Tab                 | What it has                                                                     |
| ------------------- | ------------------------------------------------------------------------------- |
| Legalcord           | Quick actions, the notification log, and switches for the client                |
| Plugins             | All plugins, each with the icon of the mod it comes from                        |
| Themes              | Your themes and icon packs, QuickCSS, and importing from a link or a file       |
| Updater             | Plugin updates. Legalcord itself has no update server, so it updates by hand     |
| Changelog           | What changed in Illegalcord, and which plugins are new here                     |
| Cloud               | Keeps your settings in step through a folder you pick, like one in OneDrive     |
| Backup & Restore    | Exports to one file, and imports it or one from Illegalcord, Equicord or Vencord |
| Client diagnostics  | Memory, processor time and what each plugin costs                               |
| Profile Sets        | Keeps your name, bio, pronouns and colors under names, without pictures         |
| DiscordHardened     | Hides embeds you don't trust and warns about risky files                        |
| Osint Fanboy club   | Looks up invites, widgets, accounts, domains and Discord's status               |
| Mutual Scanner      | Finds members of a server who share a friend with you, 50 at most at a time     |
| Presence Lab        | Made-up sessions and notes that never leave the computer                        |
| Send Trail          | What you sent since Discord started, to search or delete                        |
| Plugin Catalog      | Sunbird's own catalog                                                           |

The tabs from Profile Sets to Send Trail belong to a plugin each, and offer to turn it on.
Illegalcord's Osint tab also searches leaked data and people's addresses. That part is left out.
Scanning for mutual friends asks Discord for many profiles, which can get an account flagged.

The same program takes `install`, `repair`, `uninstall`, `start` and `status` as commands, and
`--discord <folder>` for a Discord Phoenix that isn't in its usual place.

The installer leaves RelationshipNotifier out, since Sunbird has its own `relationship-notifier`.

## Themes

Turn on ThemeLibrary and type `/themes` for the theme library Illegalcord uses. Phoenix has no web
page to style, so a theme brings its colors, not its layout, pictures or icons. Of the library's
125 themes, 97 set colors Sunbird can apply. The rest only move or decorate things, and say so when
you pick them.

## Limits

- StatusWhileActive and AutoDNDWhilePlaying leave the status they set when you turn them off while
  they hold it.
- UnreadCountBadge, SendTrail, ReactionTimestamps and VoiceChannelLog know only what happened since
  Discord started.
- StreamProofEnhanched, Title, Snowfall and the others that say "Needs Legalcord" do nothing when
  Discord is started with plain Sunbird.
- FollowVoiceUser opens the call. You press Join yourself.
- KeyboardSounds, Moyai and Animalese make their own sounds, not the ones Illegalcord has.
- InRole and LastActive see only the members and messages Discord has loaded.
- Scheduled messages go out only while Discord runs. One it missed by a while isn't sent late.
- CustomRPC, RPCEditor and IgnoreActivities take effect when Discord next sends your activity.
- A message that MessageBurst joins or SplitLargeMessages splits is no longer a reply.
- CleanChannelName, NoPushToTalk and the others that change servers or channels do it before Discord
  saves them. Turn on "Show everything as it really is" and open your servers once before you turn
  one of them off.
- A server that HideServers hides comes back when Discord starts again after you show it.
- DiscordLock keeps people at your computer from reading along. It doesn't protect Discord's files.
- PartyMode, DiscordLock, SoundPad, MicLoopbackTester, Equissant, SecretRingToneEnabler and
  PictureInPicture were tested only without a real Discord.
- Securecord sends nothing when it can't lock a message, and puts the text back in the message box.
  Its password sits in Sunbird's settings on this computer.
- ServerCloner copies roles, channels and permissions. Members, messages, emojis and bots stay.

## Commands

68 of them, all in the plugin MoreCommands.

- **Chance:** choose, rolldice, flipcoin, ask, randomnumber
- **Text:** mock, freaky, uwuify, morse, slap, transform, googlethat
- **Only you see:** wordcount, ping, echo, countdown, pack-commands
- **This client:** systeminfo, getuptime, gettime, pack-debug
- **Pictures:** randomanimal, nekos, anime-boys, gifroulette, petpet, imgtogif, friendcloud, savegifs, saveworkinggifs
- **Music:** track, album, artist, musiclink
- **Discord:** create-friend-invite, view-friend-invites, revoke-friend-invites, inrole, refresh, refresh-commands
- **Switches:** signature, spoiler, silent-typing
- **Your own:** tags create, tags list, tags delete
- **Faces:** anger, angry, blush, comfy, confused, crying, dissatisfaction, ending1, give, giving, happy, joy, laughing, lenny, loveee, lovegive, lovegiving, lovehappy, music, peace, sleeping, smug, stars, uwu

## Differences from Equicord

- Names have no spaces: `create friend invite` is `create-friend-invite`. `equicord-debug` and
  `equicord-plugins` are `pack-debug` and `pack-commands`, which lists this pack only.
- `refresh` and `refresh-commands` count the app commands Discord lists, but can't reload the
  client's own list.
- `inrole` covers only the members Discord has loaded, and answers in a message.
- `musiclink` sends the song's song.link page, since song.link closed its public API.
- `anime-boys` uses nekos.best, since the subreddits it used are gone.
- `systeminfo` can't see the processor, memory or screen.
- `silent-typing` has one switch for others' typing, and no chat bar button.
- `petpet` and `imgtogif` send the GIF right away.
- `album` and `artist` work from the first song that starts after Discord does.
- Replies, faces and artwork are this project's own.

## Build

See [docs/BUILDING.md](docs/BUILDING.md).

## License

The plugins and the installer are GPL-3.0-or-later, like Illegalcord and Equicord. Sunbird, and so
the changed build of it, is EUPL-1.2. Its source is in `client/`, and the installer puts a copy beside
the runtime. `tools/fiber` is from wasmtime, Apache-2.0 with the LLVM exception.

The window uses the Inter font, under the SIL Open Font License in `injector/assets/Inter-LICENSE.txt`.
Its layout, colors and logo come from Illegalcord's installer, GPL-3.0.
