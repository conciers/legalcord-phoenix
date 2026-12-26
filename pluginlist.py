"""Writes PLUGINS.md: what became of each of Illegalcord's plugins.

python pluginlist.py <list of plugins> , one `V|E|I name|flags|lines|description` a line.
"""
import re
import sys

# Those whose source isn't in Sunbird's own repository, so the installer can't carry them.
CATALOG = "voice-message-button clip-upload fakenitro gif-provider-switcher mention-avatars permissions-viewer reviewdb role-color-everywhere show-all-message-buttons keyword-notify".split()
SUNBIRD = {}
for line in """
AlwaysExpandRoles always-expand-roles
AnonymiseFileNames anonymise-file-names
BetterFolders better-folders
BiggerStreamPreview bigger-stream-preview
BlurNSFW blur-nsfw
CallTimer call-timer
CharacterCounter character-counter
ClearURLs clear-urls
CopyUserURLs copy-user-urls
CustomIdle custom-idle
Dearrow dearrow
DisableCallIdle disable-call-idle
FakeNitro fakenitro
FakeProfileThemes fake-profile-themes
GameActivityToggle game-activity-toggle
GifPaste gif-paste
GifProviderSwitcher gif-provider-switcher
HideMedia hide-media
ImageZoom image-zoom
MemberCount member-count
MentionAvatars mention-avatars
MessageLatency message-latency
MessageLogger message-logger
MoreQuickReactions more-quick-reactions
NewGuildSettings new-guild-settings
NoBlockedMessages no-blocked-messages
NoF1 no-f1
NoPendingCount no-pending-count
NoProfileThemes no-profile-themes
NoReplyMention no-reply-mention
NotificationVolume notification-volume
PermissionsViewer permissions-viewer
PinDMs pin-dms
PlainFolderIcon better-folders
PlatformIndicators platform-indicators
PreviewMessage preview-message
QuickMention quick-mention
ReadAllNotificationsButton read-all
ReverseImageSearch reverse-image-search
ReviewDB reviewdb
RoleColorEverywhere role-color-everywhere
SendTimestamps send-timestamps
ServerListIndicators server-list-indicators
ShowAllMessageButtons show-all-message-buttons
ShowMeYourName show-me-your-name
ShowTimeoutDuration show-timeout-duration
SilentMessageToggle silent-message-toggle
SilentTyping silent-typing
TextReplace text-replace
Translate translate
TypingIndicator typing-indicator
UnsuppressEmbeds unsuppress-embeds
UserVoiceShow voice-indicator
ValidUser valid-user
VoiceChatDoubleClick double-click-voice-channel
ViewIcons view-icons
ViewRaw view-raw
BlockKeywords block-keywords
CustomSounds custom-sounds
CustomTimestamps custom-timestamps
FavoriteAnything favorite-anything
GlobalBadges global-badges
HideChatButtons hide-composer-buttons
IgnoreCalls ignore-calls
KeywordNotify keyword-notify
MessageTranslate translate
Questify questify
StreamingCodecDisabler stream-codec-selector
DisableAnimations no-animations
SpotifyCrack spotify-tweaks
VoiceMessages voice-message-button
ClipUpload clip-upload
""".split("\n"):
    if line:
        name, plugin = line.split()
        SUNBIRD[name] = f"Turn on `{plugin}`" + (", from the Plugin Catalog tab" if plugin in CATALOG else "")

COMMANDS = {
    "CustomCommands": "`/tags`",
    "PetPet": "`/petpet`",
    "MoreCommands": "`/echo`, `/mock`, `/uwuify` and more",
    "FriendInvites": "`/create-friend-invite` and two more",
    "FriendCodes": "`/create-friend-invite`",
    "SpotifyShareCommands": "`/track`, `/album`, `/artist`",
    "GoogleThat": "`/googlethat`",
    "Signature": "`/signature`",
    "SaveFavoriteGIFs": "`/savegifs`",
}

# Covered in part, by which piece, and what is missing.
PARTLY = {
    'ConfigEditor': 'The Backup & Restore tab exports and imports all settings as a file you can edit',
    'ElementHighlighter': "The DevTools' Elements tab outlines what you point at",
    'CrashHandler': 'After Discord closes twice while starting, it starts once without plugins',
    'CrashHandlerEnhanced': 'After Discord closes twice while starting, it starts once without plugins',
    'GhostClient': '`StreamProofEnhanched`: hidden from screenshots and streams, not from the taskbar',
    'ShowHiddenThings': "Sunbird's `show-timeout-duration`: timeouts only",
    "MessageClickActions": "Sunbird's `taptap`: double click only",
    "EditUsers": "Sunbird's `edit-users`: names, not pictures",
    "SuperReactionTweaks": "Sunbird's `always-super`: the default, not the limit",
    "CustomUserColors": "`IrcColors`: a color per person, not one you pick",
    "Declutter": "Sunbird's `no-ads`, `no-profile-themes` and `hide-composer-buttons`",
    "MoreUserTags": "`ShowRolesInChat` and `ForceOwnerCrown`: no tag for webhooks",
    "MessageLoggerEnhanced": "Sunbird's `message-logger`: no ghost ping alerts",
    "IllegalMessageLogger": "Sunbird's `message-logger`",
    "CollapsibleUI": "Sunbird's `collapse-channels`: the channel list only",
    "GifCollections": "Sunbird's `gif-names`: named GIFs, not collections",
    "GifMaker": "`/petpet` and `/imgtogif`: no captions",
    "JumpToTop": "`JumpTo`: a menu row, not a button",
    "DirectFileDownload": "`DownloadAllAttachments`: a menu row",
    "VoiceDownload": "`DownloadAllAttachments`: a menu row",
    "ClickableRoles": "`InRole`: picks the role from the server's menu",
    "HomeTyping": "`TypingFriends`: beside the person, not on the home button",
    "NotificationTitle": "`ToastNotifications`: its own popups, not Discord's",
    "PingNotifications": "`ToastNotifications` and `MessageNotifier`",
    "MessageLinkTooltip": "`MessageLinkEmbeds`: under the message, not on hover",
    "BetterSessions": "Sunbird's `session-notifier`: tells of new ones, no names",
    "BetterGifAltText": "`ImageFilename`: attachments only",
    "Translate+": "Sunbird's `translate`: real languages only",
    "MiddleClickTweaks": "Sunbird's `middle-click-autoscroll`",
    "BetterRoleContext": "`InRole` lists roles; no colors or icons to copy",
    "ViewRaw": "",
    "ClientDiagnostics": "The Client diagnostics tab: no JavaScript heap, as Phoenix has none",
    "NewPluginsManager": "The Changelog tab marks the new plugins",
    "ShareClientConfig": "The Backup & Restore tab exports everything to one file",
    "IllegalcordAnnouncements": "The Changelog tab shows what changed in Illegalcord",
    "LarpCord": "Sunbird's `edit-users`: names only",
    "Hisako's Optimizations": "Sunbird's `no-animations`",
    "OpenOptimizer": "Sunbird's `no-animations`",
    "InvisibleChat": "`Securecord` locks messages, but doesn't hide that they are locked",
    "SecurecordOpossum": "`Securecord`: the plain version. The two can't read each other",
    "IGP": "`Securecord` locks messages with a password. No PGP keys",
    "PluginStars": "The star in each plugin's window, and Show Favorites in the filter",
    "UserpluginInstaller": "Install from a file or a link, at the top of the Plugins tab",
    "EquicordToolbox": "Quick Actions in the Legalcord tab",
    "Experiments": "The developer options in the Legalcord tab",
    "KeyboardNavigation": "`CommandPalette`: Ctrl+Shift+P",
    "FollowUser": "`FollowVoiceUser`",
    "ScreenRecorder": "Sunbird's `shortcut-screenshare` shares, but doesn't record",
}
del PARTLY["ViewRaw"], PARTLY["ScreenRecorder"]

NOT = {
    "It fixes or extends the web or Electron client, which Phoenix isn't": """


        PhilsPluginLibrary  SearchFix NoSystemBadge NoMiddleClickPaste  DiscordDevBanner BetterCommands MultiInstance""",
    "It serves the mod itself, and Legalcord has its own settings, updates and plugin list": """            """,
    "It changes how Discord draws or lays out its own interface, which Legalcord's plugins can't": """AccountPanelServerProfile AddAttachments AlwaysAnimate BetterGifPicker
        BetterSearch BetterSettings BetterUploadButton ColorSighted Decor DontRoundMyTimestamps FixCodeblockGap  FullSearchContext
        MutedServersActivityBadge NoMaskedUrlPaste NoMosaic NoOnboardingDelay NoServerEmojis NoTypingAnimation NoUnblockToJump  PermissionFreeWill
         ShikiCodeblocks  StreamerModeOn TypingTweaks UnlockedAvatarZoom  ValidReply AdvancedPermissions AlwaysExpandProfiles
        BannersEverywhere  BetterAudioPlayer BetterBackreading BetterBanReasons  BetterImageEditor  CleanerChannelGroups
           EquiTweaks   FullVCPFP
         UserPFP MediaPlaybackSpeed   NoRoleHeaders  RemixRevived            SongSpotlight StopAutoUnread TidalEmbeds UnlimitedAccounts VCPanelSettings
        VoiceMessagesInBackground WigglyText   FastGifPicker           ExpandedWidgets AlwaysTrust BetterYouTubeEmbeds FixSpotifyEmbeds""",
    "It needs the microphone, camera, stream or call itself, which Legalcord's plugins can't reach": """ VolumeBooster AltKrispSwitch BlockKrisp ClipsEnhancements
          NeverPausePreviews  ToggleVideoBind  BetterMicrophone
        BetterScreenshare StereoInstaller StereoScreenshareAudio WebRTCLeakPrevent ScreenRecorder""",
    "It plays sounds of its own, which Legalcord's plugins can't": "",
    "It needs files, programs or connections on your computer, which plugins can't reach": """AutoZipper  LoginWithQR         OrbolayBridge AnonLi CustomDNS FloeP2PService SecureZipper """,
    "It keeps your status in step with another service, and a plugin can only change a status Discord is already sending": """SoundcloudRPC YMusicSync
        PlatformSpoofer""",
    "It changes the web client's queue of messages to send, which Phoenix has nothing like that a plugin can reach": "DontLimitMe",
}
# There is nothing to port: Phoenix has it, or the thing they work on doesn't exist there.
NEEDLESS = {
    "It gives the web client what the desktop app has, or repairs the web client itself": """WebRichPresence DisableDeepLinks NoDevtoolsWarning WebContextMenus WebKeybinds WebPWA WebScreenShare WebScreenShareFixes EquibopStreamFixes WebpackTarball ConsoleJanitor ConsoleShortcuts ConsoleCleaner ReactErrorDecoder DevCompanion F8Break ThemeAttributes StartupTimings EquicordHelper""",
    "It marks or warns of other plugins in Illegalcord's own settings. Each card and description here says that": """NightcordPort LegalWarnings""",
}
DECLINED = {
    "It watches or profiles other people without their knowing": "Stalker Surveillance",
    "It spams people": "MassMention",
    "It hands your account to a self-bot": "GhostSelfbot|NitroSniper Nighty Ver",
    "It takes gifts meant for others": "NitroSniper",
}


def names(text):
    return text.split("|") if "|" in text else text.split()


NOTES = {name: ("Not ported" if "didn't" not in why else "Not built", why) for why, all in NOT.items() for name in names(all)}
NOTES |= {name: ("Not needed", why) for why, all in NEEDLESS.items() for name in names(all)}
NOTES |= {name: ("Declined", why) for why, all in DECLINED.items() for name in names(all)}
NOTES |= {name: ("Sunbird", note) for name, note in SUNBIRD.items()}
NOTES |= {name: ("Commands", note) for name, note in COMMANDS.items()}
NOTES |= {name: ("Partly", note) for name, note in PARTLY.items()}
FEATURES = {
    name.lower(): re.sub(r'\\(.)', r"\1", about)
    for name, about in re.findall(r'^        ([A-Z][A-Za-z0-9]+) "((?:[^"\\]|\\.)+)"', open("features/src/catalog.rs", encoding="utf-8").read(), re.M)
}

rows = {}
for line in open(sys.argv[1], encoding="utf-8"):
    if "|" not in line:
        continue
    name = line.split("|")[0][2:]
    # A name in Rust can't start with a digit.
    key = {"1FA": "hidemoderatortwofactor"}.get(name) or name.lower().replace("-", "")
    if key in FEATURES:
        rows[name] = ("Plugin", FEATURES.pop(key))
    else:
        rows[name] = NOTES.pop(name, None)
missing = [name for name, row in rows.items() if row is None]
unknown = [name for name in NOTES if name not in rows]
if missing or unknown or FEATURES:
    print("no status:", missing, "\nnot a plugin, or built after all:", unknown, "\nfeatures without a plugin:", list(FEATURES))
    sys.exit(1)

counts = {}
for status, _ in rows.values():
    counts[status] = counts.get(status, 0) + 1
MEANS = {
    "Plugin": "Rebuilt here, as a plugin of its own",
    "Commands": "Rebuilt here, as slash commands in the plugin MoreCommands",
    "Sunbird": "One of Sunbird's own plugins does this already",
    "Partly": "Something here or in Sunbird does part of it",
    "Not needed": "There is nothing to port, as Phoenix is a desktop app without a web page inside",
    "Not ported": "Phoenix or Sunbird gives a plugin no way to do it that I found",
    "Not built": "Could be done in part, but isn't",
    "Declined": "Left out on purpose",
}
out = ["# Illegalcord's plugins on Phoenix", "", f"Illegalcord carries {len(rows)} plugins: Vencord's, Equicord's and its own.", "", "| Status | Plugins | Meaning |", "| --- | --- | --- |"]
out += [f"| {status} | {counts[status]} | {means} |" for status, means in MEANS.items() if status in counts]
for status in MEANS:
    if status not in counts:
        continue
    out += ["", f"## {status}", "", "| Plugin | Notes |", "| --- | --- |"]
    out += [f"| {name} | {note.replace('|', chr(92) + '|')} |" for name, (known, note) in sorted(rows.items(), key=lambda row: row[0].lower()) if known == status]
open("PLUGINS.md", "w", encoding="utf-8", newline="\n").write("\n".join(out) + "\n")
print(counts)
