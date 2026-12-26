//! Every feature, named after the Illegalcord plugin it stands in for, with its options.

pub enum Kind {
    Text(&'static str),
    Lines(&'static str),
    Secret,
    Number(f64),
    Switch(bool),
    Color(&'static str),
    Pick(&'static [(&'static str, &'static str)]),
}

pub struct Opt {
    pub key: &'static str,
    pub title: &'static str,
    pub kind: Kind,
}

pub struct Feature {
    pub id: F,
    pub key: &'static str,
    pub group: &'static str,
    pub about: &'static str,
    pub options: &'static [Opt],
}

const STEAM: &[(&str, &str)] = &[("online", "Online"), ("away", "Away"), ("invisible", "Invisible"), ("", "Leave it")];

const fn text(key: &'static str, title: &'static str, default: &'static str) -> Opt {
    Opt { key, title, kind: Kind::Text(default) }
}
const fn lines(key: &'static str, title: &'static str, default: &'static str) -> Opt {
    Opt { key, title, kind: Kind::Lines(default) }
}
const fn secret(key: &'static str, title: &'static str) -> Opt {
    Opt { key, title, kind: Kind::Secret }
}
const fn number(key: &'static str, title: &'static str, default: f64) -> Opt {
    Opt { key, title, kind: Kind::Number(default) }
}
const fn switch(key: &'static str, title: &'static str, default: bool) -> Opt {
    Opt { key, title, kind: Kind::Switch(default) }
}
const fn color(key: &'static str, title: &'static str, default: &'static str) -> Opt {
    Opt { key, title, kind: Kind::Color(default) }
}
const fn pick(key: &'static str, title: &'static str, options: &'static [(&'static str, &'static str)]) -> Opt {
    Opt { key, title, kind: Kind::Pick(options) }
}

const STATUSES: &[(&str, &str)] = &[("dnd", "Do Not Disturb"), ("idle", "Idle"), ("online", "Online"), ("invisible", "Invisible")];
const PEOPLE: &str = "People, by id";

macro_rules! features {
    ($($group:literal { $($name:ident $about:literal [$($option:expr),* $(,)?])* })*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u32)]
        pub enum F { $($($name,)*)* }

        pub const LIST: &[Feature] = &[$($(Feature {
            id: F::$name, key: stringify!($name), group: $group, about: $about, options: &[$($option),*],
        },)*)*];
    };
}

features! {
    "What you send" {
        BetterPlusReacts "+:emoji: reacts to the last message, ++:emoji: to the one before it, and so on" []
        SedEnhanced "s/find/replace/flags edits your last message. Flags: g all, i any case, r regular expression" [switch("regex", "Regular expressions unless r is given", false)]
        BetterTimeMention "@time 24m, @time -2 hours, @time 3pm and @time UTC 02:45 become timestamps" []
        UniversalMention "@ and a user id becomes a mention, whoever it is" []
        AtSomeone "@someone mentions a random person who talked in the channel" []
        OpSec "Corrects spelling and punctuation as you send" [
            switch("english", "English", true), switch("italian", "Italian", true), switch("slang", "Spell out slang", false),
            switch("capitals", "Capitalize sentences", true), switch("periods", "End lines with a period", false), lines("custom", "Your own, one word=replacement per line", "")]
        PolishWording "Fixes the grammar of what you send" [
            switch("apostrophes", "Add missing apostrophes", true), switch("expand", "Expand contractions", false), switch("capitals", "Capitalize sentences", false),
            switch("periods", "End lines with a period", false), text("skip", "Words never capitalized", "")]
        WriteUpperCase "Starts each sentence with a capital" [text("skip", "Words never capitalized", "http, https, ok")]
        Ingtoninator "Ends a random word of your message in ington" []
        TalkInReverse "Sends your messages backwards" []
        EmbeddedURLs "Sends TikTok, X and Instagram links as ones that show their video or post" []
        NormalizeMessageLinks "Sends Canary and PTB message links as normal ones" []
        Unindent "Removes the shared indentation of code blocks" []
        ZeroWidthSanitizer "Removes invisible characters from what you send" []
        MessageBurst "Joins messages sent right after each other into one, while nobody else talks" [number("seconds", "Within seconds", 3.0), switch("space", "Join with a space, not a new line", false)]
        SplitLargeMessages "Sends a message over the limit in parts" [number("limit", "Characters per part", 2000.0), number("delay", "Seconds between parts", 1.0)]
        StickerPaste "A picked sticker waits and goes out with your next message" []
        FixFileExtensions "Renames uploads to an ending Discord can show" []
        FavoriteEmojiFirst "Adds names of your own to the list that : opens" [lines("aliases", "One name=what to insert per line", "")]
        Securecord "Locks what you send with a password you share, readable by Securecord users in Illegalcord" [
            secret("password", "Shared password, 12 characters or more"), switch("sending", "Lock what I send", false)]
        ScheduledMessages "/schedule sends a message later, while Discord is running. /scheduled lists and cancels them" []
    }
    "Message menu" {
        RepeatMessages "Repeat in the message menu sends the same message again" []
        HideMessages "Takes a message out of your view until Discord restarts" []
        SilentDelete "Replaces your message before deleting it, so message loggers keep nothing" [text("placeholder", "Replace with", "** **")]
        SilentEdit "Sends your message anew instead of editing it, so it has no edited mark" []
        SendTrail "/trail lists what you sent since Discord started, to delete the ones you tick" []
        FindReply "Go to First Reply in the message menu jumps to the first answer to a message" []
        CopyEmojiMarkdown "Copies a message's custom emoji as text, from the message menu" []
        DecodeBase64 "Decode Base64 in the message menu shows the text under the message" []
        Quoter "Turns a message into a picture of the quote, to save or send" [switch("gray", "Black and white", true)]
        ExportMessages "Saves a message, or the last ones of the channel, to a file" []
        ExpressionManager "Clone Emoji To in the message menu adds an emoji to one of your servers" []
        DownloadAllAttachments "Saves all files of a message at once, voice messages too" []
        CopyFileContents "Copies what an attached text file says" []
        ZipPreview "Lists what is in an attached ZIP file without saving it" []
        BypassPinPrompt "Pins and unpins messages without asking you first" []
        GreetStickerPicker "Greets a new member with any of Discord's wave stickers" []
        RevealAllSpoilers "Reveals all spoilers in a message at once" []
        ShowMessageEmbeds "Shows previews for a message's links when it has none" []
        SongLink "Opens a music link on song.link, for every other music service" []
        ReplaceGoogleSearch "Searches the web for a message's text, with the search engine you choose" [pick("engine", "With", &[
            ("https://duckduckgo.com/?q=", "DuckDuckGo"), ("https://www.google.com/search?q=", "Google"), ("https://www.bing.com/search?q=", "Bing"),
            ("https://search.brave.com/search?q=", "Brave"), ("https://yandex.com/search/?text=", "Yandex")])]
        SecureBookmarks "Bookmark a message. /bookmarks opens the list, locked with a password you choose there" []
        WhoReacted "Lists everyone behind each reaction of a message" []
        ReactionTimestamps "Shows when people reacted to a message, since Discord started" []
        Husk "A button that reacts with one emoji" [text("emoji", "Emoji, or name:id for a custom one", "husk:1026532993923293184")]
        QuickReply "Ctrl+Up replies to an earlier message, Ctrl+Down to a later one, and Ctrl+Shift+Up edits your last" []
    }
    "Under and beside messages" {
        MessageLinkEmbeds "Shows the message a link points to" []
        BetterInvites "Shows a server's size and when its invite ends" []
        ToneIndicators "Explains tags like /srs and /j" []
        UnitConverter "Shows metric for imperial units and the other way around" []
        ImageFilename "Shows the file names of pictures and videos" []
        BetterPollDetails "Shows a poll's votes and shares before you vote" []
        MessageColors "A swatch for colors like #FF0042" []
        MarkdownTables "Lines up Markdown tables" []
        RichMagnetLinks "Names magnet links" []
        ReplyTimestamp "Shows when the message a reply answers was sent" []
        ScamLinkDetector "Warns about links on the Discord AntiScam list" [switch("toast", "Also show a popup", true)]
        UrlHighlighter "Tints messages with links that match" [lines("patterns", "Regular expressions, one per line", ""), color("tint", "Tint", "#faa61a")]
        PinIcon "Marks pinned messages" []
        ShowBadgesInChat "Names an author's badges beside their name" []
        ShowRolesInChat "Shows an author's highest role beside their name" []
        UserMessagesPronouns "Shows pronouns beside names, once you've opened the person's profile" []
        IrcColors "Puts a dot in each person's own color beside their name" []
        Timezones "Shows people's local time beside their name. Set it from their menu" []
        FriendshipRanks "Shows how long you have been friends" []
        ForceOwnerCrown "Puts a crown on the server's owner, in servers of any size" []
        Streaks "Counts the days in a row you and a friend both wrote" []
    }
    "What you see" {
        ClientSideBlock "Hide Messages in a person's menu removes what they write from your view" [text("ids", PEOPLE, "")]
        WhitelistedEmojis "Shows only the custom emojis you allow, others as their name" [text("allowed", "Names or ids", "")]
        StickerBlocker "Hides stickers you block from the message menu" [text("ids", "Blocked stickers, by id", "")]
        ContentWarning "Puts messages with words you choose behind a spoiler" [text("words", "Words, with commas between", "")]
        ILoveSpam "Never hides messages from likely spammers" []
        Ghosted "A ghost in your DM list by people you haven't answered" []
        MessagePeek "Shows the last message beside each person in your DM list" []
        UnreadCountBadge "Shows how many unread messages a channel has" []
        ChannelBadges "Marks what kind each channel is" []
        TypingFriends "Marks friends typing to you or in your servers" []
        CustomFolderIcons "Your own pictures on server folders" [lines("icons", "One folder name=https://picture per line", "")]
        ChannelTabs "Buttons above the chat for channels you pin from their menu" [text("ids", "Pinned channels, by id", "")]
    }
    "Notifications" {
        MessageNotifier "Popup when chosen people write anywhere. Toggle it in a person's menu" [text("ids", PEOPLE, "")]
        BypassStatus "Notifies you of chosen people, channels and servers even in Do Not Disturb" [text("ids", "Ids", "")]
        ToastNotifications "Popups for direct messages and mentions" [switch("dms", "Direct messages", true), switch("mentions", "Mentions", true)]
        RelationshipNotifier "Tells you when a friend removes you, or a server or group does" []
        ReplyPingControl "Decides whether replies ping you" [switch("always", "Always ping me", false), text("allow", "Always from, by id", ""), text("deny", "Never from, by id", "")]
        SilenceUsers "Chosen people can't ping you" [text("ids", PEOPLE, "")]
        OnePingPerDM "Only the first unread message of a DM makes a sound" []
        AutoJumpToMessage "Opens the channel of a message from chosen people" [text("ids", PEOPLE, "")]
        HopOn "Opens a link when a message in the open channel matches" [text("pattern", "Regular expression", "hop on (?:fortnite|fn)"), text("url", "Link", "https://www.fortnite.com")]
    }
    "Voice" {
        VoiceJoinMessages "Tells you when friends join a voice channel" [text("only", "Only these people, by id", "")]
        VcNarrator "Popups when people join, leave or move in your voice channel" []
        ScreenShareAlert "Tells you when someone in your channel shares their screen or turns on a camera" [switch("camera", "Cameras too", true)]
        VoiceChannelLog "Keeps a log of your voice channel. /voicelog opens it" []
        VoiceStats "Counts how long you've spent in calls with each person. See it in their menu" []
        WaitForSlot "Tells you when a full voice channel has room. Turn it on in the channel's menu" []
        InstantScreenshare "Shares your first screen as soon as you join a voice channel" [switch("sound", "Share sound", false)]
        SilentGroupCall "Calls start without ringing anyone" []
        VoiceChatUtilities "Mute, unmute or disconnect everyone in a voice channel you moderate" []
        CustomStreamPreview "Shows a picture of yours as your stream's preview" [text("image", "Link to a picture under 300 KB", "")]
        WhosWatching "Popup when someone starts watching your stream" []
        VoiceServerInfo "Names the voice server you connect to" []
    }
    "Status" {
        StatusCycler "Goes through custom statuses you write" [lines("phrases", "One per line, an emoji first if you like", ""), number("minutes", "Minutes each", 10.0), switch("random", "In random order", false)]
        StatusWhileActive "Sets a status while you are in voice" [pick("status", "Status", STATUSES)]
        AutoDNDWhilePlaying "Sets a status while a game runs" [pick("status", "Status", STATUSES)]
        StatusPresets "/status-save keeps your custom status under a name, and /status-use brings it back" []
        CustomStatusTimeouts "/status-for sets a custom status for any number of minutes" []
        ProfileSets "/profile-save keeps your name, bio, pronouns and colors, and /profile-use brings them back" []
        ClanSwitcher "Goes through the server tags you list, a new one every so often" [text("ids", "Servers, by id", ""), number("minutes", "Minutes each", 30.0)]
        IgnoreActivities "Keeps chosen games and apps off your status" [text("names", "Names, with commas between", "")]
        RPCEditor "Renames activities on your status" [lines("rules", "One old name=new name per line", "")]
        CustomRPC "Shows an activity of your own" [
            text("name", "Name", "Phoenix"), text("details", "First line", ""), text("state", "Second line", ""), text("app", "Application id", ""), text("image", "Its image's key", ""),
            pick("type", "Kind", &[("0", "Playing"), ("2", "Listening to"), ("3", "Watching"), ("5", "Competing in")])]
    }
    "People and servers" {
        CopyUserMention "Copies a person's mention from their menu" []
        CopyProfileColors "Copies the two colors of a person's profile from their menu" []
        CopyStatusUrls "Copies the link in a person's status from their menu" []
        LastActive "Go to Last Message in a menu jumps to a person's last message here, or your own in a channel" []
        ShowConnections "Lists a person's linked accounts, with links to open them" []
        BetterMutualServers "Lists the servers you share with a person, with their nickname, roles and join date" []
        BetterBlockedUsers "/blocked lists and searches the people you blocked" []
        SortFriends "/friend-requests lists requests by date" []
        ImplicitRelationships "/implicit-friends lists people Discord counts as close to you" []
        MutualGroupDMs "Lists the group chats you share with a person" []
        GitHubRepos "Lists the GitHub repositories of people who linked their account" []
        CancelFriendRequest "Takes back a friend request from the person's menu" []
        IRememberYou "/people lists everyone who wrote to you directly" []
        JumpTo "Go to Start in a channel's menu jumps to its first message" []
        FastDeleteChannels "Puts Delete Channel right in the channel's menu" []
        ShowHiddenChannels "Lists the names and topics of channels closed to you, in a server's menu" []
        ServerCloner "Copy Server in a server's menu makes a new server with the same roles and channels" []
        InviteDefaults "Sets your own limits for new invites, when you leave Discord's as they are" [
            number("hours", "Hours until it ends, 0 for never", 0.0), number("uses", "Uses, 0 for no limit", 0.0), switch("temporary", "Members leave when they go offline", false)]
        FolderNotificationSettings "/folder-mute mutes or unmutes a folder's servers" []
        DuplicateCategory "Copies a category with its channels and permissions" []
        ServerInfo "Shows a server's owner, members, boosts, dates and pictures, from its menu" []
        BoostCounts "Lists who boosts a server and how often" []
        InRole "Lists the members who have a role, from the server's menu" []
        GuildPickerDumper "Saves all of a server's emojis and stickers to a folder" []
        PauseInvitesForever "Pauses a server's invites until you resume them" []
    }
    "Look" {
        ClientTheme "Colors all of Discord from one color" [color("color", "Color", "#313338")]
        ThemeLibrary "/themes opens Equicord's theme library, whose colors apply here" [text("chosen", "Applied theme's number", "")]
        QuickThemeSwitcher "Ctrl+Shift+Y goes through the themes in your themes folder" []
        FontLoader "Uses fonts installed on your computer" [text("main", "Text", ""), text("mono", "Code", "")]
    }
    "Settings tabs" {
        DiscordHardened "Hides embeds you don't trust, warns about risky files and logs what it stopped, in a settings tab of its own" [
            switch("files", "Warn about files that can run a program", true), switch("embeds", "Hide embeds of sites that aren't listed below", false),
            switch("gifs", "Hide GIF embeds", false), switch("videos", "Hide video embeds", false),
            lines("domains", "Allowed sites, one per line", "discord.com\ndiscord.gg\nyoutube.com\nyoutu.be\ngithub.com\ntenor.com\ngiphy.com\nspotify.com\ntwitch.tv\nreddit.com\nx.com\nwikipedia.org")]
        OSINTToolkit "Looks up invites, server widgets, accounts, domains and Discord's status, in a settings tab of its own" []
        MutualScanner "Finds members of your servers who share a friend with you, in a settings tab of its own. Scanning can put your account at risk" [
            number("limit", "People looked at per scan, 50 at most", 20.0), number("seconds", "Seconds between people, 2 at least", 3.0)]
        PresenceLab "A sandbox for made-up sessions and notes that stay on your computer, in a settings tab of its own" [
            number("entry", "Seconds before a session starts", 5.0), number("jitter", "Give or take seconds", 3.0), number("dwell", "Minutes a session lasts", 10.0)]
    }
    "Sounds and windows" {
        StreamProofEnhanched "Keeps Discord's window out of screenshots, recordings and shared screens. Needs Legalcord" []
        Title "Puts your own words in Discord's window title. Needs Legalcord" [text("title", "Title", "Legalcord")]
        RamOptimizer "Gives memory back to Windows while Discord is in the background. Needs Legalcord" [number("seconds", "Seconds in the background first", 30.0)]
        KeyboardSounds "Plays a click for each key you press in Discord. Needs Legalcord" [number("volume", "Volume, 0 to 100", 35.0)]
        Moyai "Plays a boom when someone sends 🗿. Needs Legalcord" [number("volume", "Volume, 0 to 100", 50.0), switch("everywhere", "In every channel, not only the open one", false)]
        Animalese "Reads new messages out in blips, like the game's villagers. Needs Legalcord" [number("volume", "Volume, 0 to 100", 35.0), switch("everywhere", "In every channel, not only the open one", false)]
        Snowfall "Snow falls over Discord. Needs Legalcord" [number("flakes", "Flakes, 5 to 200", 60.0)]
        CursorBuddy "A small animal runs after your pointer. Needs Legalcord" [pick("buddy", "Animal", &[("cat", "Cat"), ("dog", "Dog"), ("ghost", "Ghost")])]
        MusicControls "Previous, play and next buttons above your name for the music on this computer. Needs Legalcord" [text("title", "Title", "Music")]
        SteamStatusSync "Sets Steam's status when yours changes. Needs Legalcord" [
            pick("online", "When you are online", STEAM), pick("idle", "When you are idle", &[("away", "Away"), ("online", "Online"), ("invisible", "Invisible"), ("", "Leave it")]),
            pick("dnd", "When you don't want to be disturbed", &[("busy", "Busy"), ("away", "Away"), ("invisible", "Invisible"), ("", "Leave it")]),
            pick("invisible", "When you are invisible", &[("invisible", "Invisible"), ("offline", "Offline"), ("", "Leave it")])]
        OpenInApp "Opens Spotify, Steam, Tidal and Epic links in their apps, from a message's menu. Needs Legalcord" []
        ExitSounds "Ctrl+Shift+E plays a soundboard sound in the call, then leaves it" [
            text("sound", "The sound's id", ""), text("server", "Its server's id, empty for Discord's own sounds", ""), number("seconds", "Seconds to wait before leaving", 1.0)]
    }
    "Finding things" {
        ServerSearch "Ctrl+Shift+S or /servers finds a server by name" []
        CommandPalette "Ctrl+Shift+P or /palette finds servers, channels and people, and mutes, deafens or leaves the call" []
        FriendTags "Your own tags for people, set from their menu and listed by /friend-tags" []
        FollowVoiceUser "Opens the call someone you follow joins, so you can join it too" [text("ids", "People to follow", "")]
    }
    "Other" {
        RecentDMSwitcher "Ctrl+Tab goes back to the direct message before" []
        KeepCurrentChannel "Opens the channel you were in when Discord starts" []
        IdleAutoRestart "Restarts Discord after you've been away, outside calls" [number("minutes", "Minutes away", 120.0)]
        GatewayLogger "Writes the names of Discord's events to Sunbird's log" []
    }
    "Calls and styles" {
        AutoModBypass "Sends your messages in another text style" [pick("style", "Style", &[
            ("fraktur", "Gothic"), ("zalgo", "Cursed"), ("squared", "Squared"), ("circled", "Circled"), ("boldItalic", "Bold italic"), ("custom1", "Custom 1"), ("custom2", "Custom 2"),
            ("custom3", "Custom 3"), ("fullWidth", "Full width"), ("strikethrough", "Strikethrough"), ("invisibleSeparator", "Invisible separator"), ("undetected", "Undetected")])]
        StaffDetector "Tells you when someone who can moderate the server is in your call" [text("ignore", "Never about these people, by id", "")]
        DetectBlock "Tells you when someone in your call seems to have blocked you, or checks from a person's menu. It asks Discord for each person's profile" []
        FakeMuteAndDeafen "Shows you as muted or deafened in calls while you still talk and hear. Starts with the next call or mute" [switch("mute", "Look muted", true), switch("deafen", "Look deafened", false)]
        RandomVoice "/random-voice opens a call that has people in it, for you to join" [text("servers", "Only these servers, by id", ""), number("people", "People in it, at least", 1.0)]
        VoiceRejoin "If Discord closes during a call, opens that call at the next start, for you to join" []
    }
    "Other apps and services" {
        MusicRichPresence "Shows the music you scrobble to Last.fm or ListenBrainz as your activity. Needs Legalcord" [
            pick("service", "Service", &[("lastfm", "Last.fm"), ("listenbrainz", "ListenBrainz"), ("own", "Your own ListenBrainz server")]),
            text("user", "User name", ""), secret("key", "Last.fm API key, free at last.fm/api"),
            text("site", "Your own server's address", ""), text("api", "Its API's address", ""),
            pick("name", "Activity name", &[("custom", "Your own words, below"), ("artist-first", "Artist - Song"), ("song-first", "Song - Artist"), ("artist", "Artist"), ("song", "Song"), ("album", "Album"), ("service", "The app it plays in")]),
            text("custom", "Your own words. {artist}, {album} and {title} are filled in", "some music"),
            pick("shown", "The member list shows", &[("name", "The activity name"), ("artist", "The artist"), ("track", "The song")]),
            switch("listening", "Say Listening to, not Playing", true), switch("cover", "Show the album cover", true), switch("logo", "Show the service's logo on it", true),
            switch("links", "Link the song, artist and album", true), switch("profile", "Button to your profile", false)]
        RichPresence "Shows what you play on stats.fm, Jellyfin, Plex, Navidrome, Audiobookshelf, Gensokyo Radio or osu! as your activity. Needs Legalcord" [
            pick("service", "Service", &[("statsfm", "stats.fm"), ("jellyfin", "Jellyfin"), ("plex", "Plex"), ("navidrome", "Navidrome"), ("audiobookshelf", "Audiobookshelf"), ("gensokyo", "Gensokyo Radio"), ("tosu", "osu!, through tosu")]),
            text("user", "User name, or for Jellyfin the user id", ""), text("server", "Your server's address. tosu's is known", ""),
            secret("secret", "Password for Navidrome and Audiobookshelf, API key for Jellyfin, token for Plex"),
            switch("cover", "Show covers", true), switch("servercover", "Also covers from your own server. Everyone can then see its address", false),
            switch("private", "Only say that you listen, watch or play", false)]
        TriviaAI "Has an AI answer a message, from its menu. The message goes to the AI service you choose" [
            secret("key", "Your AI service's key"), text("endpoint", "Its chat completions address", "https://openrouter.ai/api/v1/chat/completions"), text("model", "Model", "openrouter/auto"),
            lines("prompt", "What the AI is told first", "You answer trivia questions. Give only the answer, as short as you can, with no explanation."),
            pick("mode", "The answer goes", &[("box", "In the message box, for you to send"), ("reply", "Out at once, as a reply"), ("local", "Under the chat, for you only")]),
            number("tokens", "Longest answer, in tokens", 500.0), number("context", "Messages before it to send along, 50 at most", 0.0),
            switch("names", "Say who wrote each message", false), switch("images", "Send pictures along", false)]
        BadgeSelector "Gives anyone's profile any of Discord's badges, from their menu. Only you see them" []
        MoreStickers "Sticker packs from LINE's store, sent as pictures. /sticker-add adds one, /stickers shows them" []
        OpenInMpv "Plays a message's video in mpv, from its menu. Needs mpv and Legalcord" []
        PrivateSearchBrowser "/private-search opens a private search engine in your browser's private window. Needs Legalcord" [
            pick("engine", "Search engine", &[("qwant", "Qwant"), ("searloc", "Searloc"), ("araa", "Araa"), ("degoog", "degoog"), ("heexy", "Heexy")]),
            pick("browser", "Browser", &[("edge", "Edge"), ("firefox", "Firefox"), ("chrome", "Chrome"), ("brave", "Brave")])]
        XSOverlay "Shows messages and calls in VR, through XSOverlay. Needs Legalcord" [
            switch("dms", "Direct messages", true), switch("groups", "Group chats", true), switch("servers", "Mentions in servers", true), switch("calls", "Calls", true), switch("bots", "Bots too", false),
            number("seconds", "Seconds it stays", 3.0), number("opacity", "Opacity, 0 to 100", 100.0), number("volume", "Volume, 0 to 100", 20.0)]
        FileUpload "Uploads a message's files to a file host and copies the links, from its menu. Anyone with a link can open the file" [
            pick("service", "File host", &[("litterbox", "Litterbox, gone after a while"), ("catbox", "Catbox"), ("0x0", "0x0.st"), ("tmpfiles", "tmpfiles.org, gone after an hour"), ("zipline", "Your own Zipline server"), ("nest", "nest.rip"), ("ezhost", "E-Z Host")]),
            pick("time", "Litterbox keeps them for", &[("1h", "An hour"), ("12h", "12 hours"), ("24h", "A day"), ("72h", "Three days")]),
            text("server", "Your Zipline server's address", ""), secret("key", "Token or key, for Zipline, nest.rip and E-Z Host"),
            switch("insert", "Also put the links in the message box", false)]
        VoiceMessageTranscriber "Writes out a voice message under it, from its menu. The recording goes to the speech service you choose, which can be one on your computer" [
            text("endpoint", "The service's address", "https://api.openai.com/v1/audio/transcriptions"), secret("key", "Its key, if it needs one"), text("model", "Model", "whisper-1"),
            text("language", "Language, like en. Empty finds out by itself", "")]
    }
    "Small tools" {
        FlattenCopyServerInfo "Copies a server's name, icon, banner, owner or member count from its menu" []
        VoiceButtons "Message, server mute or server deafen a person from their menu" []
        NoRPC "Keeps every game and app off your status. Your custom status and Spotify stay" []
        GpuBinder "Has Windows run Discord on the graphics card you choose, from the next start. Needs Legalcord" [pick("card", "Graphics card", &[("default", "Let Windows decide"), ("high", "The fast one"), ("saving", "The power-saving one")])]
        ClientIcon "Gives Discord's window your own icon. Needs Legalcord" [text("file", "Path to an .ico file on this computer", "")]
        CleanChannelName "Takes emojis and decoration out of channel names. A channel's menu keeps its original name. Only you see it" [text("ignored", "Channels to leave alone, by id", ""), switch("real", "Show everything as it really is. Turn this on, open your servers once, then turn the plugin off", false)]
        ShowResourceChannels "Shows the channels a server hides behind its resources page in the channel list" [switch("real", "Show everything as it really is. Turn this on, open your servers once, then turn the plugin off", false)]
        OverrideForumDefaults "Opens every forum with the layout and order you choose. You can still change it for one forum" [
            pick("layout", "Layout", &[("1", "List"), ("2", "Gallery")]), pick("sort", "Sort by", &[("0", "Recently active"), ("1", "Date posted")]), switch("real", "Show everything as it really is. Turn this on, open your servers once, then turn the plugin off", false)]
        NoPushToTalk "Lets you talk by voice activity in channels that ask for push to talk" [switch("real", "Show everything as it really is. Turn this on, open your servers once, then turn the plugin off", false)]
        HideModeratorTwoFactor "1FA: hides the warning that moderators need two-factor authentication. The server still asks for it" [switch("real", "Show everything as it really is. Turn this on, open your servers once, then turn the plugin off", false)]
        ServerBadges "Gives servers you own a verified or partnered badge that only you see, from the server's menu" []
        HideServers "Hides a server from your list, from its menu. /hidden-servers shows them. You get nothing from it while it is hidden, and stay in it" []
        NoNitroUpsell "Discord takes you for a Nitro member, so it stops offering Nitro. It gives you nothing that Discord's servers check" []
        ShowSongName "Shows the song's name in place of the artist for people listening to Spotify" []
        DisableCameras "Shows nobody's camera in calls unless you ask for it" [switch("show", "Show cameras for now, from the next time someone turns theirs on", false)]
        ImageLink "Keeps the link of a picture visible when it is the whole message" []
        FixImagesQuality "Loads pictures in chat from the original file. Uses more data and can lag" []
        BetterActivities "Icons in the member list for everything someone is doing: games, music, videos, streams" []
        BetterForwards "Forwards a message as a copy, also where Discord doesn't let you, from its menu" [pick("preface", "Before each line", &[(">", ">"), ("-#", "-#")])]
        PartyMode "Confetti over the message box for every key you press. Without the original's shaking. Needs Legalcord" [pick("intensity", "How much", &[("1", "Normal"), ("2", "Better"), ("3", "Project X")])]
        Equissant "A little voice says croissant every so many clicks. Needs Legalcord" [number("amount", "Clicks until it speaks", 10.0)]
        SecretRingToneEnabler "Calls always ring with the tone Discord plays once in a thousand calls. Needs Legalcord" []
        LimitlessScreenshare "Lets you pick every resolution and frame rate Discord's own list has when you share your screen. No slider for others. Discord may still lower it" []
        MicLoopbackTester "You hear your own microphone for as long as this is on. Use headphones. Needs Legalcord" [number("volume", "Volume in percent", 100.0)]
        SoundPad "/soundpad plays your WAV files into a call, mixed with your microphone. Needs Legalcord and a virtual audio cable like VB-CABLE, which you choose as Discord's microphone" [
            text("device", "Part of the cable's name in Windows, like CABLE Input", ""), lines("sounds", "Your WAV files, one path per line", ""), number("volume", "Volume of the sounds in percent", 80.0),
            number("microphone", "Volume of your microphone in the cable in percent, 0 to leave it out", 100.0), switch("monitor", "Play them for you as well", true)]
        DiscordLock "Covers Discord until your password is typed: when it starts, after a while without you, with /lock, and in places you choose. Keeps people at your computer from reading along, and doesn't protect your files. Needs Legalcord" [
            secret("password", "Password. Nothing locks while this is empty"), text("hint", "Hint on the lock", ""), number("minutes", "Minutes without you until it locks, 0 for never", 5.0),
            text("guilds", "Servers to lock, by id", ""), text("channels", "Channels to lock, by id", ""), text("users", "People whose chat to lock, by id", "")]
        PictureInPicture "Plays a message's video in a small window on top of everything, from its menu. Needs mpv and Legalcord" []
        Dragify "Puts a person, channel or server invite into the message box, from its menu" [number("hours", "Hours an invite lasts, 0 for ever", 24.0)]
        BetterRoleDot "Copies the color of someone's highest role from their menu" []
        USRBG "Shows someone's banner from USRBG, from their menu" []
        SidebarChat "Opens a channel or chat in a small window over Discord, from its menu. New messages come in and Enter sends" []
        IllegalcordDynamicIsland "A small window with your call, your last ping, and buttons for the call and music. /island brings it back. Needs Legalcord for the music" [
            switch("voice", "Call buttons", true), switch("music", "Music buttons", true), switch("messages", "Show the last ping", true)]
        DraftNavigator "/drafts lists what you typed and didn't send, and opens its channel" []
        FrequentQuickSwitcher "/frequent lists the channels you use most" []
        DragFavoriteEmotes "/favorite-emojis changes the order of your favorite emojis" []
        IconViewer "/icons shows Discord's own icons and copies their names" []
        MessageFetchTimer "Shows over the chat how long its messages took to load" [switch("ms", "Always in milliseconds", true)]
        LoadingQuotes "Shows one of Vencord's quotes, or yours, when Discord starts" [switch("preset", "Vencord's quotes", true), lines("quotes", "Your own, one per line", "")]
        IllegalcordEasterEgg "Shows one of Illegalcord's jokes when Discord starts" [switch("preset", "Illegalcord's jokes", true), lines("quotes", "Your own, one per line", "")]
        IllegalcordTutorial "A short tour of Legalcord, once when you turn it on and with /tutorial" []
        SekaiStickers "/sekai draws a Project Sekai character with your words and sends it. /sekai-characters shows all 359" []
        DiscordCleaner "/clean-logs deletes Discord's log files older than a day. Needs Legalcord" [switch("start", "Also each time Discord starts", false)]
    }
}

impl F {
    pub fn from(tag: u32) -> Option<Self> {
        LIST.get(tag as usize).map(|feature| feature.id)
    }

    pub const fn key(self) -> &'static str {
        LIST[self as usize].key
    }
}
