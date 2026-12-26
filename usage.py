"""Writes `usage.rs`: how each plugin is used, and where its buttons are. Most of it comes from the
table the plugins themselves are built from, `features/src/needs.rs`, so it says what they really do.

python usage.py <where usage.rs goes> <folder of Sunbird's own plugins>
"""
import os
import re
import sys

NEEDS = open("features/src/needs.rs", encoding="utf-8").read()
CATALOG = open("features/src/catalog.rs", encoding="utf-8").read()
FEATURES = re.findall(r'^        ([A-Z]\w+) "', CATALOG, re.M)


def block(name):
    return re.search(r"(?:pub )?const " + name + r"\b[^=]*= &\[(.*?)\n?\];", NEEDS, re.S).group(1)


def names(name):
    return re.findall(r"F::(\w+)", block(name))


use = {name: [] for name in FEATURES}

for part, where in (("MESSAGE", "a message"), ("USER", "a person"), ("CHANNEL", "a channel"), ("GUILD", "a server's icon")):
    for line in block(part).splitlines():
        row = re.match(r'\s*(?:row|danger|with_rows)\(F::(\w+), "([^"]+)"', line)
        if row:
            inside = re.search(r"&\[(.*?)\]", line)
            inside = ", ".join(re.findall(r'"([^"]+)"', inside.group(1))) if inside else ""
            use[row.group(1)].append(f"Right-click {where} and pick “{row.group(2)}”" + (f": {inside}." if inside else "."))

for name, command, about in re.findall(r'\(F::(\w+), \d+, "([^"]+)", "([^"]+)"', block("COMMANDS")):
    use[name].append(f"Type /{command} in the message box: {about[0].lower() + about[1:]}.")

SPECIAL = {
    "QuickReply": "Press Ctrl+Up to reply to an earlier message, Ctrl+Down for a later one, Ctrl+Shift+Up to edit your last.",
    "QuickThemeSwitcher": "Press Ctrl+Shift+Y to go to the next theme in your themes folder.",
    "RecentDMSwitcher": "Press Ctrl+Tab to go through your latest DMs.",
    "ExitSounds": "Press Ctrl+Shift+E to leave the call with your sound.",
    "ServerSearch": "Press Ctrl+Shift+S to search your servers.",
    "CommandPalette": "Press Ctrl+Shift+P to open it.",
    "SidebarChat": "Type at the bottom of the window and press Enter to send.",
    "BetterActivities": "The icons are beside names.",
    "MessageFetchTimer": "The time is at the top right, over the chat.",
    "SoundPad": "Install a virtual audio cable, write part of its name in the options, and choose the cable as microphone in Discord's voice settings.",
    "DiscordLock": "Set a password in the options first. If you forget it, end Discord in the Task Manager and turn the plugin off in its settings file.",
    "Husk": "Point at a message and press “React” in the bar that shows on it.",
    "ChannelTabs": "The tabs are buttons above the chat.",
    "MusicControls": "Its buttons are in the panel above your name, at the bottom left.",
    "StickerPaste": "Pick a sticker as always. It goes out with the next message you send.",
    "FavoriteEmojiFirst": "Write your names in the options, then type : in the message box.",
    "BetterPlusReacts": "Type +:emoji: as a message to react to the last one, ++:emoji: for the one before it.",
    "SedEnhanced": "Type s/old/new/ as a message to fix your last one.",
    "BetterTimeMention": "Type @time 3pm, @time 24m or @time -2 hours in a message.",
    "UniversalMention": "Type @ and a user's ID in a message.",
    "AtSomeone": "Type @someone in a message.",
    "Securecord": "Set the same password as your friend in the options. Messages with it show readable to both of you.",
    "ProfileSets": "Save and wear sets in its settings tab.",
    "SendTrail": "What you sent is listed in its settings tab.",
}
for name, text in SPECIAL.items():
    use[name].insert(0, text)

for name in names("TABS"):
    use[name].append("Its own tab is in Discord's settings, in the Legalcord group, while it is on.")

SHOWN = {
    "message-content": "under the message",
    "message-content-markup": "in the message itself",
    "message-row": "behind the message",
    "message-mark": "on the message, as a mark",
    "author-name": "beside names in the chat",
    "member-name": "beside names in the member list and your DMs",
    "channel-end": "at the end of the channel's row in the channel list",
}
places = {}
for name, place in re.findall(r'\(F::(\w+), "([^"]+)"\)', block("PLACES")):
    places.setdefault(name, []).append(SHOWN[place])
for name, where in places.items():
    if name not in ("DiscordHardened",):
        use[name].append(f"It shows {' and '.join(where)}.")

for name in names("HOOKED"):
    if name not in SPECIAL:
        use[name].append("Write and send as always. It changes the message on its way out.")

# What has to be filled in first, or only does something at some moment.
MOMENT = {
    "MusicRichPresence": "Write your Last.fm or ListenBrainz name in the options. It then shows on your status while you listen.",
    "RichPresence": "Write your media server's address and key in the options. It then shows on your status while you watch or listen.",
    "CustomRPC": "Write the activity in the options. It shows on your status.",
    "RPCEditor": "Write rules like Game=New name in the options.",
    "IgnoreActivities": "Write the games and apps to hide in the options.",
    "StatusCycler": "Write your statuses in the options.",
    "ClanSwitcher": "List the servers whose tags to wear in the options.",
    "HopOn": "Write the words to wait for in the options.",
    "BypassStatus": "List the people, channels and servers in the options.",
    "CustomStreamPreview": "Choose the picture in the options, before you share your screen.",
    "CustomFolderIcons": "Write each folder and its picture in the options.",
    "ClientTheme": "Pick the color in the options.",
    "FontLoader": "Write the font's name in the options.",
    "Title": "Write the title in the options.",
    "ClientIcon": "Write the path to an .ico file in the options.",
    "GpuBinder": "Choose the card in the options, then restart Discord. To undo it, choose “Let Windows decide” before you turn the plugin off.",
    "NoRPC": "There is no button. While it is on, others don't see what you play.",
    "FileUpload": "Choose the file host in the options. The link is copied when it is done.",
    "VoiceMessageTranscriber": "Write the speech service's key in the options first, or the address of one on your computer.",
    "TriviaAI": "Write the AI's address and key in the options first.",
    "WhitelistedEmojis": "List the emojis to keep in the options.",
    "ContentWarning": "Write the words in the options.",
    "InviteDefaults": "Set the limits in the options. They count for the next invite you make.",
}
for name, text in MOMENT.items():
    use[name].append(text)

OWN = {
    "always-super": ["Press its button in the message box to turn it on or off. The button is for Nitro accounts only."],
    "bigger-stream-preview": ["Right-click a person who streams and pick “View Stream Preview”."],
    "collapse-channels": ["Press its button at the top of the chat, or the shortcut in its options."],
    "copy-user-urls": ["Right-click a person and pick “Copy User URL”.", "Right-click a message and pick “Copy author URL”."],
    "edit-users": ["Right-click a person and pick “Edit Name”.", "Or type /editname in the message box."],
    "emoji-spam": ["Right-click a message and pick “Add Reaction Series”."],
    "favorite-anything": ["Press the star on a picture or video, as on a GIF."],
    "game-activity-toggle": ["Press its button beside Mute, at the bottom left."],
    "gif-names": ["Right-click a message with a GIF and pick “Name This GIF”.", "Then type :name: in a message."],
    "gif-paste": ["Pick a GIF in the GIF picker. It goes in the message box."],
    "gif-shuffle": ["Open the GIF picker and press “Send a random favorite GIF”."],
    "hide-media": ["Right-click a message and pick “Hide media”. Press the hidden media to show it."],
    "ignore-calls": ["Right-click a person or DM and pick its row, or choose who in the options."],
    "image-zoom": ["Open a picture and hold the left mouse button on it. Scroll to zoom."],
    "message-tags": ["Type /tags in the message box to make a tag, then /its-name to send it."],
    "pin-dms": ["Right-click a DM and pick “Pin DMs”."],
    "preview-message": ["Write a message and press “Preview message” in the message box."],
    "quick-delete": ["Delete a message as always. It doesn't ask first."],
    "quick-mention": ["Right-click a message and pick “Quick Mention”."],
    "read-all": ["Press “Read All” under Home, in the server list."],
    "reverse-image-search": ["Right-click a message with a picture and pick “Reverse image search”."],
    "send-timestamps": ["Type a time in backticks in a message, like `13:37`."],
    "server-list-indicators": ["The counts are under Home, in the server list."],
    "shortcut-screenshare": ["Set the shortcuts in its options. They work in any window."],
    "silent-typing": ["Press its button in the message box to turn it on or off."],
    "spoiler-mode": ["Press its button in the message box to turn it on or off."],
    "taptap": ["Double-click a message to reply, or your own to edit it."],
    "translate": ["Right-click a message and pick “Translate”."],
    "unsuppress-embeds": ["Right-click a message and pick “Toggle embed suppression”."],
    "view-icons": ["Open someone's picture large. Copy and Save are there."],
    "view-raw": ["Right-click a message and pick “View raw”."],
    "character-counter": ["The count is in the message box."],
    "member-count": ["Point at a server's icon in the server list."],
    "message-latency": ["The clock shows beside the message's time."],
    "show-me-your-name": ["It shows beside names in the chat."],
    "show-timeout-duration": ["It shows beside names in the chat."],
    "typing-indicator": ["It shows at the end of the channel's row in the channel list."],
    "voice-indicator": ["It shows beside names."],
    "call-timer": ["The time is in the panel at the bottom left while you are in a call."],
    "text-replace": ["Write the rules in the options. They count for each message you send."],
    "block-keywords": ["Write the words in the options."],
    "desktop-themes": ["Put .theme.css files in the themes folder and turn them on in the Themes tab."],
    "font-changer": ["Choose the font in the options."],
}


def key(name):
    key = "".join(c for c in name.lower() if c.isalnum() and c.isascii())
    return {"hidemoderatortwofactor": "1fa"}.get(key, key)


for name, text in {
    "FakeMuteAndDeafen": "There is no button. Choose in the options how you look, then join a call, or mute and unmute once.",
    "GatewayLogger": "There is no button. The names go to Legalcord's log.",
}.items():
    use[name] = [text]

BY_ITSELF = "There is no button. It works by itself while it is on."
rows = {key(name): lines or [BY_ITSELF] for name, lines in use.items()}
own = sys.argv[2]
for name in OWN:
    assert os.path.isdir(os.path.join(own, name)), name
for name in sorted(os.listdir(own)):
    if not name.startswith(".") and os.path.isdir(os.path.join(own, name)):
        rows.setdefault(key(name), OWN.get(name, [BY_ITSELF]))

out = ['//! How each plugin is used and where its buttons are. Written by `usage.py` from the table the\n//! plugins are built from, so it isn\'t edited by hand.\n\n/// How to use the plugin called `name`, a line each.\npub(in super::super) fn of(name: &str) -> Option<&\'static str> {\n   let key = super::provider::key(name);\n   LIST\n      .binary_search_by_key(&key.as_str(), |&(name, _)| name)\n      .ok()\n      .map(|at| LIST[at].1)\n}\n\n#[rustfmt::skip]\nconst LIST: &[(&str, &str)] = &[\n']
for name, lines in sorted(rows.items()):
    text = "\\n".join(line.replace("\\", "\\\\").replace('"', '\\"') for line in lines)
    out.append(f'   ("{name}", "{text}"),\n')
out.append("];\n\n#[test]\nfn finds_its_plugins() {\n   assert!(LIST.is_sorted_by(|a, b| a.0 < b.0));\n   assert!(of(\"FileUpload\").is_some_and(|text| text.contains(\"Upload to File Host\")));\n   assert!(of(\"pin-dms\").is_some());\n}\n")
open(sys.argv[1], "w", encoding="utf-8", newline="").write("".join(out))
print(len(rows), "plugins;", sum(lines == [BY_ITSELF] for lines in rows.values()), "work by themselves:")
print(" ".join(name for name, lines in sorted(rows.items()) if lines == [BY_ITSELF]))
