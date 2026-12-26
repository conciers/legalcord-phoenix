//! What each plugin listens to, hooks and adds. `build.rs` reads it too, to give a plugin only the
//! handlers it needs, and so only the permissions it needs.

use crate::catalog::F;

const RECENT: &[F] = &[
    F::BetterPlusReacts, F::SedEnhanced, F::AtSomeone, F::MessageBurst, F::SendTrail, F::MessageNotifier, F::ToastNotifications, F::AutoJumpToMessage, F::HopOn,
    F::MessagePeek, F::Ghosted, F::UnreadCountBadge, F::Streaks, F::QuickReply, F::ShowRolesInChat, F::ShowBadgesInChat, F::IRememberYou, F::BypassStatus, F::LastActive, F::Moyai, F::Animalese, F::XSOverlay,
    F::SidebarChat, F::IllegalcordDynamicIsland,
];
const VOICE: &[F] = &[
    F::VoiceJoinMessages, F::VcNarrator, F::ScreenShareAlert, F::VoiceChannelLog, F::VoiceStats, F::WaitForSlot, F::InstantScreenshare, F::StatusWhileActive,
    F::VoiceChatUtilities, F::IdleAutoRestart, F::ExitSounds, F::FollowVoiceUser,
    F::StaffDetector, F::DetectBlock, F::FakeMuteAndDeafen, F::RandomVoice, F::VoiceRejoin, F::VoiceButtons, F::IllegalcordDynamicIsland,
];
const TIES: &[F] = &[F::FriendshipRanks, F::TypingFriends, F::VoiceJoinMessages, F::RelationshipNotifier, F::CancelFriendRequest, F::Streaks];

/// Which plugins change servers, channels or what people are doing, and which of those have to
/// change what Discord already had.
pub const SHAPES: &[F] = &[F::CleanChannelName, F::ShowResourceChannels, F::OverrideForumDefaults, F::NoPushToTalk, F::HideModeratorTwoFactor, F::ServerBadges, F::HideServers, F::NoNitroUpsell, F::ShowSongName, F::DisableCameras];
/// Which hold something of Legalcord's own runtime while they are on.
pub const HOLDS: &[F] = &[F::StreamProofEnhanched, F::Title, F::RamOptimizer, F::KeyboardSounds, F::Snowfall, F::CursorBuddy, F::ClientIcon, F::PartyMode, F::Equissant, F::SecretRingToneEnabler, F::LimitlessScreenshare, F::MicLoopbackTester, F::SoundPad, F::DiscordLock];
pub const ANEW: &[F] = &[F::CleanChannelName, F::ShowResourceChannels, F::OverrideForumDefaults, F::NoPushToTalk, F::HideModeratorTwoFactor, F::ServerBadges];
const SERVERS: &[F] = &[F::CleanChannelName, F::ShowResourceChannels, F::OverrideForumDefaults, F::NoPushToTalk, F::HideModeratorTwoFactor, F::ServerBadges, F::HideServers];
const CHANNELS: &[F] = &[F::CleanChannelName, F::ShowResourceChannels, F::OverrideForumDefaults, F::NoPushToTalk];

/// Which events which features listen to.
pub const NEEDS: &[(&str, &[F])] = &[
    ("MESSAGE_CREATE", RECENT),
    ("MESSAGE_UPDATE", &[F::MessageBurst, F::SedEnhanced, F::SendTrail]),
    ("MESSAGE_DELETE", &[F::MessageBurst, F::SedEnhanced, F::SendTrail, F::BetterPlusReacts, F::QuickReply]),
    ("MESSAGE_ACK", &[F::UnreadCountBadge, F::OnePingPerDM]),
    ("MESSAGE_REACTION_ADD", &[F::ReactionTimestamps]),
    ("TYPING_START", &[F::TypingFriends]),
    ("READY", &[F::RelationshipNotifier, F::FriendshipRanks, F::TypingFriends, F::VoiceJoinMessages, F::CancelFriendRequest, F::Streaks, F::ForceOwnerCrown, F::ShowRolesInChat, F::KeepCurrentChannel, F::MessagePeek, F::Ghosted, F::CustomFolderIcons]),
    ("GUILD_CREATE", &[F::ForceOwnerCrown, F::ShowRolesInChat, F::RelationshipNotifier]),
    ("GUILD_DELETE", &[F::RelationshipNotifier]),
    ("CHANNEL_DELETE", &[F::RelationshipNotifier]),
    ("RELATIONSHIP_ADD", TIES),
    ("RELATIONSHIP_REMOVE", TIES),
    ("READY_SUPPLEMENTAL", VOICE),
    ("VOICE_STATE_UPDATE", VOICE),
    ("VOICE_STATE_UPDATE_BATCH", VOICE),
    ("PASSIVE_UPDATE_V2", VOICE),
    ("PRESENCE_UPDATE", &[F::CopyStatusUrls, F::BetterActivities]),
    ("GUILD_MEMBER_LIST_UPDATE", &[F::BetterActivities]),
    ("SESSIONS_REPLACE", &[F::AutoDNDWhilePlaying]),
    ("VOICE_SERVER_UPDATE", &[F::VoiceServerInfo]),
    ("CALL_CREATE", &[F::XSOverlay]),
    ("CALL_UPDATE", &[F::XSOverlay]),
    ("CALL_DELETE", &[F::XSOverlay]),
    ("STREAM_CREATE", &[F::WhosWatching]),
    ("STREAM_UPDATE", &[F::WhosWatching]),
];

/// Which features change events before Discord sees them.
pub const REWRITES: &[(&str, &[F])] = &[
    ("MESSAGE_CREATE", &[F::DiscordHardened, F::ClientSideBlock, F::WhitelistedEmojis, F::StickerBlocker, F::ContentWarning, F::ILoveSpam, F::ReplyPingControl, F::SilenceUsers, F::OnePingPerDM, F::ImageLink, F::FixImagesQuality]),
    ("MESSAGE_UPDATE", &[F::DiscordHardened, F::ClientSideBlock, F::WhitelistedEmojis, F::StickerBlocker, F::ContentWarning, F::ILoveSpam, F::ImageLink, F::FixImagesQuality]),
    ("READY", &[F::CleanChannelName, F::ShowResourceChannels, F::OverrideForumDefaults, F::NoPushToTalk, F::HideModeratorTwoFactor, F::ServerBadges, F::HideServers, F::NoNitroUpsell]),
    ("GUILD_CREATE", SERVERS),
    ("GUILD_UPDATE", &[F::HideModeratorTwoFactor, F::ServerBadges]),
    ("CHANNEL_CREATE", CHANNELS),
    ("CHANNEL_UPDATE", CHANNELS),
    ("GUILD_ROLE_CREATE", &[F::NoPushToTalk]),
    ("GUILD_ROLE_UPDATE", &[F::NoPushToTalk]),
    ("USER_UPDATE", &[F::NoNitroUpsell]),
    ("PRESENCE_UPDATE", &[F::ShowSongName]),
    ("GUILD_MEMBER_LIST_UPDATE", &[F::ShowSongName]),
    ("VOICE_STATE_UPDATE", &[F::DisableCameras]),
];
/// Which plugins have a settings tab of their own, where the runtime has one for them.
pub const TABS: &[F] = &[F::SendTrail, F::ProfileSets, F::DiscordHardened, F::OSINTToolkit, F::MutualScanner, F::PresenceLab];
/// Which features change messages loaded from history.
pub const HISTORY: &[F] = &[F::ImageLink, F::FixImagesQuality, F::DiscordHardened, F::ClientSideBlock, F::WhitelistedEmojis, F::StickerBlocker, F::ContentWarning, F::ILoveSpam];
pub const PRESENCE: &[F] = &[F::IgnoreActivities, F::RPCEditor, F::CustomRPC, F::IdleAutoRestart, F::SteamStatusSync, F::NoRPC];
/// Which features change what the client says about its own place in a call.
pub const CALLS: &[F] = &[F::FakeMuteAndDeafen];
/// Which features need the clock.
pub const CLOCK: &[F] = &[
    F::ScheduledMessages, F::StatusCycler, F::ClanSwitcher, F::IdleAutoRestart, F::VoiceStats, F::KeepCurrentChannel, F::RecentDMSwitcher, F::ScamLinkDetector,
    F::CustomStatusTimeouts, F::MusicRichPresence, F::RichPresence,
    F::CleanChannelName, F::ShowResourceChannels, F::OverrideForumDefaults, F::NoPushToTalk, F::HideModeratorTwoFactor, F::ServerBadges, F::DraftNavigator, F::DiscordLock,
];

/// Features that need the message box's hook.
pub const HOOKED: &[F] = &[
    F::BetterPlusReacts, F::SedEnhanced, F::BetterTimeMention, F::UniversalMention, F::AtSomeone, F::OpSec, F::PolishWording, F::WriteUpperCase,
    F::Ingtoninator, F::TalkInReverse, F::EmbeddedURLs, F::NormalizeMessageLinks, F::Unindent, F::ZeroWidthSanitizer, F::MessageBurst,
    F::SplitLargeMessages, F::Securecord, F::AutoModBypass,
];

/// Where each feature draws, as the SDK's `Decoration` names it.
pub const PLACES: &[(F, &str)] = &[
    (F::MessageLinkEmbeds, "message-content"),
    (F::BetterInvites, "message-content"),
    (F::ToneIndicators, "message-content"),
    (F::UnitConverter, "message-content"),
    (F::ImageFilename, "message-content"),
    (F::BetterPollDetails, "message-content"),
    (F::MessageColors, "message-content"),
    (F::RichMagnetLinks, "message-content"),
    (F::ReplyTimestamp, "message-content"),
    (F::ScamLinkDetector, "message-content"),
    (F::DiscordHardened, "message-content"),
    (F::DecodeBase64, "message-content"),
    (F::VoiceMessageTranscriber, "message-content"),
    (F::Securecord, "message-content"),
    (F::MarkdownTables, "message-content-markup"),
    (F::UrlHighlighter, "message-row"),
    (F::PinIcon, "message-mark"),
    (F::ShowBadgesInChat, "author-name"),
    (F::ShowRolesInChat, "author-name"),
    (F::UserMessagesPronouns, "author-name"),
    (F::IrcColors, "author-name"),
    (F::Timezones, "author-name"),
    (F::FriendshipRanks, "author-name"),
    (F::ForceOwnerCrown, "author-name"),
    (F::ForceOwnerCrown, "member-name"),
    (F::Streaks, "member-name"),
    (F::Ghosted, "member-name"),
    (F::MessagePeek, "member-name"),
    (F::TypingFriends, "member-name"),
    (F::BetterActivities, "member-name"),
    (F::UnreadCountBadge, "channel-end"),
    (F::ChannelBadges, "channel-end"),
];

pub struct Row {
    pub feature: F,
    pub label: &'static str,
    pub icon: &'static str,
    pub danger: bool,
    /// Rows of its submenu.
    pub children: &'static [&'static str],
}

const fn row(feature: F, label: &'static str, icon: &'static str) -> Row {
    Row { feature, label, icon, danger: false, children: &[] }
}

const fn danger(feature: F, label: &'static str) -> Row {
    Row { feature, label, icon: "Trash", danger: true, children: &[] }
}

const fn with_rows(feature: F, label: &'static str, icon: &'static str, children: &'static [&'static str]) -> Row {
    Row { feature, label, icon, danger: false, children }
}

pub const MESSAGE: &[Row] = &[
    row(F::RepeatMessages, "Repeat", "Reply"),
    row(F::HideMessages, "Hide Until Restart", "EyeSlash"),
    danger(F::SilentDelete, "Silent Delete"),
    row(F::SilentEdit, "Silent Edit", "Pencil"),
    row(F::FindReply, "Go to First Reply", "Reply"),
    row(F::CopyEmojiMarkdown, "Copy Emoji Markdown", "Copy"),
    row(F::DecodeBase64, "Decode Base64", "AngleBrackets"),
    with_rows(F::Quoter, "Quote as Image", "ImageSpoiler", &["Save", "Send Here"]),
    with_rows(F::ExportMessages, "Export to File", "Download", &["This Message", "The 100 Messages Up to Here"]),
    row(F::ExpressionManager, "Clone Emoji To…", "Copy"),
    row(F::DownloadAllAttachments, "Save Attachments", "Download"),
    row(F::CopyFileContents, "Copy File Contents", "Copy"),
    row(F::ZipPreview, "Show ZIP Contents", "MagnifyingGlass"),
    row(F::BypassPinPrompt, "Pin or Unpin Now", "Pin"),
    row(F::GreetStickerPicker, "Greet With…", "Gif"),
    row(F::RevealAllSpoilers, "Reveal All Spoilers", "ImageSpoiler"),
    row(F::ShowMessageEmbeds, "Show Embeds", "BrowserLink"),
    row(F::SongLink, "Open on song.link", "BrowserLink"),
    row(F::OpenInApp, "Open in Its App", "ScreenArrow"),
    row(F::ReplaceGoogleSearch, "Search the Web", "MagnifyingGlass"),
    row(F::SecureBookmarks, "Bookmark", "Pin"),
    row(F::WhoReacted, "Who Reacted", "MagnifyingGlass"),
    row(F::ReactionTimestamps, "Reaction Times", "MagnifyingGlass"),
    row(F::StickerBlocker, "Block Sticker", "EyeSlash"),
    row(F::TriviaAI, "Answer With AI", "MagnifyingGlass"),
    row(F::BetterForwards, "Forward as a Copy…", "Reply"),
    row(F::PictureInPicture, "Picture in Picture", "ScreenArrow"),
    row(F::OpenInMpv, "Play in mpv", "ScreenArrow"),
    row(F::FileUpload, "Upload to File Host", "BrowserLink"),
    row(F::VoiceMessageTranscriber, "Transcribe", "Pencil"),
];

pub const USER: &[Row] = &[
    row(F::ClientSideBlock, "Hide or Show Messages", "EyeSlash"),
    row(F::MessageNotifier, "Notify Me of Messages, or Stop", "At"),
    row(F::SilenceUsers, "Silence or Unsilence Pings", "At"),
    row(F::AutoJumpToMessage, "Jump to Their Messages, or Stop", "ScreenArrow"),
    row(F::Timezones, "Set Local Time…", "Pencil"),
    row(F::VoiceStats, "Time in Voice", "MagnifyingGlass"),
    row(F::FollowVoiceUser, "Follow in Voice, or Stop", "ScreenArrow"),
    row(F::FriendTags, "Tags…", "Pencil"),
    row(F::Dragify, "Put in Message Box", "At"),
    row(F::BetterRoleDot, "Copy Role Color", "Copy"),
    row(F::USRBG, "Show USRBG Banner", "MagnifyingGlass"),
    row(F::CopyUserMention, "Copy Mention", "At"),
    row(F::CopyProfileColors, "Copy Profile Colors", "Copy"),
    row(F::CopyStatusUrls, "Copy Status Link", "BrowserLink"),
    row(F::LastActive, "Go to Last Message", "ScreenArrow"),
    row(F::ShowConnections, "Show Connections", "BrowserLink"),
    row(F::BetterMutualServers, "Shared Servers", "MagnifyingGlass"),
    row(F::MutualGroupDMs, "Shared Group Chats", "MagnifyingGlass"),
    row(F::GitHubRepos, "GitHub Repositories", "AngleBrackets"),
    row(F::DetectBlock, "Check for a Block", "MagnifyingGlass"),
    row(F::BadgeSelector, "Badges…", "Id"),
    with_rows(F::VoiceButtons, "Quick Actions", "Id", &["Message", "Server Mute", "Server Unmute", "Server Deafen", "Server Undeafen"]),
    danger(F::CancelFriendRequest, "Cancel Friend Request"),
];

pub const CHANNEL: &[Row] = &[
    row(F::ChannelTabs, "Pin or Unpin Tab", "Pin"),
    row(F::SidebarChat, "Open in a Small Window", "ScreenArrow"),
    row(F::Dragify, "Put in Message Box", "At"),
    row(F::CleanChannelName, "Keep Original Name, or Clean It", "Pencil"),
    row(F::JumpTo, "Go to Start", "ScreenArrow"),
    row(F::LastActive, "Go to My Last Message", "ScreenArrow"),
    row(F::WaitForSlot, "Tell Me When There's Room", "At"),
    with_rows(F::VoiceChatUtilities, "Everyone Here", "Id", &["Mute", "Unmute", "Deafen", "Undeafen", "Disconnect"]),
    row(F::DuplicateCategory, "Duplicate Category", "Copy"),
    danger(F::FastDeleteChannels, "Delete Channel"),
];

pub const GUILD: &[Row] = &[
    row(F::ServerInfo, "Server Info", "Id"),
    row(F::Dragify, "Put an Invite in Message Box", "At"),
    row(F::HideServers, "Hide Server", "EyeSlash"),
    with_rows(F::ServerBadges, "Server Badge", "Id", &["None", "Verified", "Partnered", "Both"]),
    row(F::BoostCounts, "Show Boosters", "MagnifyingGlass"),
    row(F::InRole, "Who Has a Role…", "MagnifyingGlass"),
    row(F::ShowHiddenChannels, "Hidden Channels", "EyeSlash"),
    row(F::ServerCloner, "Copy Server…", "Copy"),
    row(F::GuildPickerDumper, "Save Emojis and Stickers", "Download"),
    row(F::PauseInvitesForever, "Pause or Resume Invites", "Pencil"),
    with_rows(F::FlattenCopyServerInfo, "Copy Server Info", "Copy", &["Name", "Icon Link", "Banner Link", "Owner's ID", "Member Count"]),
];

/// Which plugins change or stop requests on their way to Discord.
pub const REQUESTS: &[F] = &[F::StickerPaste, F::FixFileExtensions, F::Securecord, F::SilentGroupCall, F::InviteDefaults, F::CustomStreamPreview, F::MessageFetchTimer];
/// Which plugins change profiles as they come.
pub const WORN: &[F] = &[F::BadgeSelector];
/// Which plugins read Discord's answers.
pub const ANSWERS: &[F] = &[F::RelationshipNotifier, F::UserMessagesPronouns, F::MessageFetchTimer];

/// Which plugins ask for the web. The first ones fetch from it, the next open or show its links, and
/// the last send on text that may hold a link, which Sunbird stops without the permission.
pub const WEB: &[F] = &[
    F::CopyFileContents, F::CustomStreamPreview, F::DownloadAllAttachments, F::ExpressionManager, F::GitHubRepos, F::GuildPickerDumper, F::Quoter, F::ScamLinkDetector, F::ServerCloner,
    F::ThemeLibrary, F::ZipPreview, F::OSINTToolkit, F::MusicRichPresence, F::RichPresence, F::TriviaAI, F::MoreStickers, F::XSOverlay, F::FileUpload, F::VoiceMessageTranscriber,
    F::CustomFolderIcons, F::CustomRPC, F::HopOn, F::ReplaceGoogleSearch, F::ShowConnections, F::SongLink,
    F::ContentWarning, F::DuplicateCategory, F::EmbeddedURLs, F::MessageBurst, F::ProfileSets, F::RepeatMessages, F::RevealAllSpoilers, F::ScheduledMessages, F::Securecord, F::SedEnhanced,
    F::BetterForwards, F::Dragify, F::SidebarChat, F::USRBG, F::SekaiStickers, F::ImageLink, F::DragFavoriteEmotes,
    F::ShowMessageEmbeds, F::SilentDelete, F::SilentEdit, F::SplitLargeMessages,
];

/// Which plugins have shortcuts, buttons or pages with something to press.
pub const PRESSED: &[F] = &[
    F::QuickReply, F::QuickThemeSwitcher, F::RecentDMSwitcher, F::ChannelTabs, F::ThemeLibrary, F::SilentEdit, F::ZipPreview, F::ReactionTimestamps, F::SecureBookmarks,
    F::Timezones, F::ShowConnections, F::MutualGroupDMs, F::GitHubRepos, F::ServerInfo, F::BoostCounts, F::InRole, F::ScheduledMessages, F::SendTrail, F::IRememberYou,
    F::VoiceChannelLog, F::WhoReacted, F::ShowHiddenChannels, F::BetterMutualServers, F::SortFriends, F::ImplicitRelationships, F::BetterBlockedUsers,
    F::ProfileSets, F::DiscordHardened, F::OSINTToolkit, F::MutualScanner, F::PresenceLab, F::ExitSounds, F::ServerSearch, F::CommandPalette, F::MusicControls, F::FriendTags,
    F::BadgeSelector, F::MoreStickers, F::SidebarChat, F::IllegalcordDynamicIsland, F::DraftNavigator, F::FrequentQuickSwitcher, F::DragFavoriteEmotes, F::HideServers, F::USRBG, F::IconViewer,
    F::IllegalcordTutorial, F::SekaiStickers, F::SoundPad,
];

/// Whether `feature` listens to any of `events`.
pub const fn listens(events: &[(&str, &[F])], feature: F) -> bool {
    let mut at = 0;
    while at < events.len() {
        if has(events[at].1, feature) {
            return true;
        }
        at += 1;
    }
    false
}

pub const fn has(features: &[F], feature: F) -> bool {
    let mut at = 0;
    while at < features.len() {
        if features[at] as u32 == feature as u32 {
            return true;
        }
        at += 1;
    }
    false
}

/// What a command's option takes.
pub enum Given {
    Text,
    /// Text that may be left out.
    Hint,
    Yes,
    Minutes,
}

/// Each command: its plugin, tag, name and description, and its options.
pub const COMMANDS: &[(F, u32, &str, &str, &[(&str, &str, Given)])] = &[
    (F::ScheduledMessages, 0, "schedule", "Send a message here later", &[("when", "Like 10m, 2 hours or 15:30", Given::Text), ("message", "What to send", Given::Text)]),
    (F::ScheduledMessages, 1, "scheduled", "Your scheduled messages", &[]),
    (F::SendTrail, 2, "trail", "What you sent since Discord started", &[]),
    (F::SecureBookmarks, 3, "bookmarks", "Your bookmarked messages", &[]),
    (F::IRememberYou, 4, "people", "Everyone who wrote to you directly", &[]),
    (F::VoiceChannelLog, 5, "voicelog", "Who came and went in your voice channels", &[]),
    (F::StatusPresets, 6, "status-save", "Keep a custom status under a name", &[("name", "Its name", Given::Text), ("status", "The status, an emoji first if you like", Given::Text)]),
    (F::StatusPresets, 7, "status-use", "Set a custom status you kept", &[("name", "Its name", Given::Text)]),
    (F::CustomStatusTimeouts, 8, "status-for", "Set a custom status for a while", &[("minutes", "How long", Given::Minutes), ("status", "The status, an emoji first if you like", Given::Text)]),
    (F::ThemeLibrary, 9, "themes", "Browse Equicord's theme library", &[]),
    (F::ProfileSets, 10, "profile-save", "Keep your name, bio, pronouns and colors", &[("name", "What to call them", Given::Text)]),
    (F::ProfileSets, 11, "profile-use", "Bring back a profile you kept", &[("name", "Its name", Given::Text)]),
    (F::BetterBlockedUsers, 12, "blocked", "The people you blocked", &[("search", "Part of a name, or an id", Given::Hint)]),
    (F::SortFriends, 13, "friend-requests", "Friend requests by date", &[]),
    (F::ImplicitRelationships, 14, "implicit-friends", "People Discord counts as close to you", &[]),
    (F::FolderNotificationSettings, 15, "folder-mute", "Mute or unmute every server in a folder", &[("folder", "The folder's name", Given::Text), ("muted", "Mute them, or unmute", Given::Yes)]),
    (F::ServerSearch, 16, "servers", "Find one of your servers", &[("search", "Part of its name", Given::Hint)]),
    (F::CommandPalette, 17, "palette", "Find a server, channel or person", &[("search", "Part of the name", Given::Hint)]),
    (F::FriendTags, 18, "friend-tags", "The people you tagged", &[("tag", "Part of a tag", Given::Hint)]),
    (F::RandomVoice, 19, "random-voice", "Open a call that has people in it", &[]),
    (F::MoreStickers, 20, "stickers", "Your sticker packs", &[]),
    (F::MoreStickers, 21, "sticker-add", "Add a sticker pack from LINE's store", &[("link", "Its link at store.line.me", Given::Text)]),
    (F::PrivateSearchBrowser, 22, "private-search", "Open a private search engine in a private window", &[]),
    (F::DiscordCleaner, 23, "clean-logs", "Delete Discord's log files older than a day", &[]),
    (F::HideServers, 24, "hidden-servers", "The servers you hide", &[]),
    (F::DraftNavigator, 25, "drafts", "What you typed and didn't send", &[("search", "Part of the words or the channel's name", Given::Hint)]),
    (F::FrequentQuickSwitcher, 26, "frequent", "The channels you use most", &[("search", "Part of a channel's name", Given::Hint)]),
    (F::DragFavoriteEmotes, 27, "favorite-emojis", "Change the order of your favorite emojis", &[]),
    (F::IconViewer, 28, "icons", "Discord's own icons", &[("search", "Part of an icon's name", Given::Hint)]),
    (F::IllegalcordTutorial, 29, "tutorial", "How to use Legalcord", &[]),
    (F::SekaiStickers, 30, "sekai", "Send a Sekai sticker with your own words", &[("character", "Like Airi 01. /sekai-characters shows them", Given::Text), ("text", "The words on it", Given::Hint)]),
    (F::SekaiStickers, 31, "sekai-characters", "The characters /sekai knows", &[("search", "Part of a name", Given::Hint)]),
    (F::SoundPad, 33, "soundpad", "Play one of your sound files", &[]),
    (F::DiscordLock, 34, "lock", "Lock Discord until your password is typed", &[]),
    (F::IllegalcordDynamicIsland, 32, "island", "Bring the island back after closing it", &[]),
];
