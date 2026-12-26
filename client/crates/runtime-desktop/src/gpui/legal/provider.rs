//! Which mod a plugin comes from: Vencord, Equicord or Illegalcord, by the folder it has in
//! Illegalcord's source. Names are in lowercase with only letters and digits.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum Provider {
   Vencord,
   Equicord,
   Illegalcord,
   /// Sunbird's own, with nothing like it in the others.
   Sunbird,
}

impl Provider {
   pub(in super::super) const fn name(self) -> &'static str {
      match self {
         Self::Vencord => "Vencord",
         Self::Equicord => "Equicord",
         Self::Illegalcord => "Illegalcord",
         Self::Sunbird => "Sunbird",
      }
   }

   pub(in super::super) const fn tooltip(self) -> &'static str {
      match self {
         Self::Vencord => "Vencord Plugin",
         Self::Equicord => "Equicord Plugin",
         Self::Illegalcord => "Illegalcord Plugin",
         Self::Sunbird => "Sunbird Plugin",
      }
   }

   /// The picture Illegalcord shows for it.
   pub(in super::super) const fn picture(self) -> Option<&'static str> {
      match self {
         Self::Vencord => Some("https://equicord.org/assets/icons/vencord.png"),
         Self::Equicord => Some("https://avatars.githubusercontent.com/u/150590884?s=64&v=4"),
         Self::Illegalcord => Some("https://raw.githubusercontent.com/ImHisako/ImHisako/main/Images/Illegalcord.png"),
         Self::Sunbird => None,
      }
   }

   /// Where the plugin named `name` comes from.
   pub(in super::super) fn of(name: &str) -> Self {
      let key = key(name);
      LIST
         .binary_search_by_key(&key.as_str(), |&(name, _)| name)
         .map_or(Self::Sunbird, |at| LIST[at].1)
   }
}

/// `name` as the list has it.
pub(in super::super) fn key(name: &str) -> String {
   let key: String = name
      .chars()
      .filter(char::is_ascii_alphanumeric)
      .map(|c| c.to_ascii_lowercase())
      .collect();
   // Illegalcord calls this one "1FA".
   if key == "hidemoderatortwofactor" { "1fa".to_owned() } else { key }
}

use Provider::{Equicord as E, Illegalcord as I, Vencord as V};

#[rustfmt::skip]
const LIST: &[(&str, Provider)] = &[
   ("1fa", I), ("accountpanelserverprofile", V), ("addattachments", V), ("advancedpermissions", E),
   ("altkrispswitch", E), ("alwaysanimate", V), ("alwaysexpandprofiles", E), ("alwaysexpandroles", V),
   ("alwaystrust", V), ("animalese", E), ("anonli", I), ("anonymisefilenames", V), ("atsomeone", E),
   ("autodndwhileplaying", V), ("autojumptomessage", E), ("automodbypass", I), ("autozipper", E),
   ("badgeselector", I), ("bannerseverywhere", E), ("betteractivities", E), ("betteraudioplayer", E),
   ("betterbackreading", E), ("betterbanreasons", E), ("betterblockedusers", E), ("bettercommands", E),
   ("betterfolders", V), ("betterforwards", E), ("bettergifalttext", V), ("bettergifpicker", V),
   ("betterimageeditor", E), ("betterinvites", E), ("bettermicrophone", I), ("bettermutualservers", E),
   ("betterplusreacts", E), ("betterpolldetails", E), ("betterrolecontext", V), ("betterroledot", V),
   ("betterscreenshare", I), ("bettersearch", V), ("bettersessions", V), ("bettersettings", V),
   ("bettertimemention", E), ("betteruploadbutton", V), ("betteryoutubeembeds", V),
   ("biggerstreampreview", V), ("blockkeywords", E), ("blockkrisp", E), ("blurnsfw", V), ("boostcounts", I),
   ("bypasspinprompt", E), ("bypassstatus", E), ("calltimer", V), ("cancelfriendrequest", E),
   ("channelbadges", E), ("channeltabs", E), ("charactercounter", V), ("clanswitcher", I),
   ("cleanchannelname", E), ("cleanerchannelgroups", E), ("clearurls", V), ("clickableroles", E),
   ("clientdiagnostics", I), ("clienticon", I), ("clientsideblock", E), ("clienttheme", V),
   ("clipsenhancements", E), ("clipupload", E), ("collapsibleui", E), ("colorsighted", V),
   ("commandpalette", E), ("configeditor", I), ("consolecleaner", I), ("consolejanitor", V),
   ("consoleshortcuts", V), ("contentwarning", E), ("copyemojimarkdown", V), ("copyfilecontents", V),
   ("copyprofilecolors", E), ("copystatusurls", E), ("copyusermention", E), ("copyuserurls", V),
   ("crashhandler", V), ("crashhandlerenhanced", I), ("cursorbuddy", E), ("customcommands", V),
   ("customdns", I), ("customfoldericons", E), ("customidle", V), ("customrpc", V), ("customsounds", E),
   ("customstatustimeouts", E), ("customstreampreview", I), ("customtimestamps", E), ("customusercolors", E),
   ("dearrow", V), ("declutter", E), ("decodebase64", E), ("decor", V), ("detectblock", I),
   ("devcompanion", V), ("directfiledownload", V), ("disableanimations", I), ("disablecallidle", V),
   ("disablecameras", E), ("disabledeeplinks", V), ("discordcleaner", I), ("discorddevbanner", E),
   ("discordhardened", I), ("discordlock", I), ("dontlimitme", I), ("dontroundmytimestamps", V),
   ("doubleclickvoicechannel", V), ("downloadallattachments", E), ("draftnavigator", E),
   ("dragfavoriteemotes", E), ("dragify", E), ("duplicatecategory", E), ("editusers", V),
   ("elementhighlighter", E), ("embeddedurls", I), ("equibopstreamfixes", E), ("equicordhelper", E),
   ("equicordtoolbox", E), ("equissant", E), ("equitweaks", E), ("exitsounds", E), ("expandedwidgets", I),
   ("experiments", V), ("exportmessages", E), ("expressionmanager", V), ("f8break", V),
   ("fakemuteanddeafen", I), ("fakenitro", V), ("fakeprofilethemes", V), ("fastdeletechannels", E),
   ("fastgifpicker", I), ("favoriteanything", E), ("favoriteemojifirst", V), ("fileupload", E),
   ("findreply", E), ("fixcodeblockgap", V), ("fixfileextensions", E), ("fiximagesquality", V),
   ("fixspotifyembeds", V), ("flattencopyserverinfo", E), ("floep2pservice", I),
   ("foldernotificationsettings", E), ("followuser", I), ("followvoiceuser", E), ("fontloader", E),
   ("forceownercrown", V), ("frequentquickswitcher", E), ("friendcodes", E), ("friendinvites", V),
   ("friendshipranks", E), ("friendtags", E), ("fullsearchcontext", V), ("fullvcpfp", E),
   ("gameactivitytoggle", V), ("gatewaylogger", I), ("ghostclient", I), ("ghosted", E), ("ghostselfbot", I),
   ("gifcollections", E), ("gifmaker", E), ("gifpaste", V), ("gifproviderswitcher", V), ("githubrepos", E),
   ("globalbadges", E), ("googlethat", E), ("gpubinder", I), ("greetstickerpicker", V),
   ("guildpickerdumper", E), ("hidechatbuttons", E), ("hidecomposerbuttons", E), ("hidemedia", V),
   ("hidemessages", E), ("hideservers", E), ("hisakosoptimizations", I), ("hometyping", E), ("hopon", E),
   ("husk", E), ("iconviewer", E), ("idleautorestart", E), ("ignoreactivities", V), ("ignorecalls", E),
   ("igp", I), ("illegalcordannouncements", I), ("illegalcorddynamicisland", I), ("illegalcordeasteregg", I),
   ("illegalcordtutorial", I), ("illegalmessagelogger", I), ("ilovespam", V), ("imagefilename", V),
   ("imagelink", V), ("imagezoom", V), ("implicitrelationships", V), ("ingtoninator", E), ("inrole", E),
   ("instantscreenshare", E), ("invisiblechat", E), ("invitedefaults", E), ("irccolors", V),
   ("irememberyou", E), ("jumpto", E), ("jumptotop", V), ("keepcurrentchannel", V), ("keyboardnavigation", E),
   ("keyboardsounds", E), ("keywordnotify", E), ("larpcord", I), ("lastactive", E), ("legalwarnings", I),
   ("limitlessscreenshare", E), ("loadingquotes", V), ("loginwithqr", E), ("markdowntables", E),
   ("massmention", I), ("mediaplaybackspeed", E), ("membercount", V), ("mentionavatars", V),
   ("messageburst", E), ("messageclickactions", V), ("messagecolors", E), ("messagefetchtimer", E),
   ("messagelatency", V), ("messagelinkembeds", V), ("messagelinktooltip", E), ("messagelogger", V),
   ("messageloggerenhanced", E), ("messagenotifier", E), ("messagepeek", E), ("messagetranslate", E),
   ("micloopbacktester", E), ("middleclicktweaks", E), ("morecommands", E), ("morequickreactions", V),
   ("morestickers", E), ("moreusertags", E), ("moyai", E), ("multiinstance", I), ("musiccontrols", E),
   ("musicrichpresence", V), ("mutedserversactivitybadge", V), ("mutualgroupdms", V), ("mutualscanner", I),
   ("neverpausepreviews", E), ("newguildsettings", V), ("newpluginsmanager", E), ("nightcordport", I),
   ("nitrosniper", I), ("nitrosnipernightyver", I), ("noanimations", I), ("noblockedmessages", V),
   ("nodevtoolswarning", V), ("nof1", V), ("nomaskedurlpaste", V), ("nomiddleclickpaste", V), ("nomosaic", V),
   ("nonitroupsell", E), ("noonboardingdelay", V), ("nopendingcount", V), ("noprofilethemes", V),
   ("nopushtotalk", E), ("noreplymention", V), ("normalizemessagelinks", E), ("noroleheaders", E),
   ("norpc", E), ("noserveremojis", V), ("nosystembadge", V), ("notificationtitle", E),
   ("notificationvolume", V), ("notypinganimation", V), ("nounblocktojump", V), ("onepingperdm", V),
   ("openinapp", V), ("openinmpv", E), ("openoptimizer", I), ("opsec", I), ("orbolaybridge", E),
   ("osinttoolkit", I), ("overrideforumdefaults", V), ("partymode", E), ("pauseinvitesforever", V),
   ("permissionfreewill", V), ("permissionsviewer", V), ("petpet", V), ("philspluginlibrary", I),
   ("pictureinpicture", V), ("pindms", V), ("pingnotifications", E), ("pinicon", E), ("plainfoldericon", V),
   ("platformindicators", V), ("platformspoofer", I), ("pluginstars", I), ("polishwording", E),
   ("presencelab", I), ("previewmessage", V), ("privatesearchbrowser", I), ("profilesets", E),
   ("questify", E), ("quickmention", V), ("quickreply", V), ("quickthemeswitcher", E), ("quoter", E),
   ("ramoptimizer", I), ("randomvoice", E), ("reacterrordecoder", V), ("reactiontimestamps", E),
   ("readall", V), ("readallnotificationsbutton", V), ("recentdmswitcher", E), ("relationshipnotifier", V),
   ("remixrevived", E), ("repeatmessages", E), ("replacegooglesearch", V), ("replypingcontrol", E),
   ("replytimestamp", V), ("revealallspoilers", V), ("reverseimagesearch", V), ("reviewdb", V),
   ("richmagnetlinks", E), ("richpresence", E), ("rolecoloreverywhere", V), ("rpceditor", E),
   ("savefavoritegifs", E), ("scamlinkdetector", I), ("scheduledmessages", E), ("screenrecorder", E),
   ("screensharealert", I), ("searchfix", E), ("secretringtoneenabler", V), ("securebookmarks", I),
   ("securecord", I), ("securecordopossum", I), ("securezipper", I), ("sedenhanced", E), ("sekaistickers", E),
   ("sendtimestamps", V), ("sendtrail", I), ("serverbadges", I), ("servercloner", I), ("serverinfo", V),
   ("serverlistindicators", V), ("serversearch", E), ("shareclientconfig", I), ("shikicodeblocks", V),
   ("showallmessagebuttons", V), ("showbadgesinchat", E), ("showconnections", V), ("showhiddenchannels", V),
   ("showhiddenthings", V), ("showmessageembeds", E), ("showmeyourname", V), ("showresourcechannels", E),
   ("showrolesinchat", E), ("showsongname", E), ("showtimeoutduration", V), ("sidebarchat", E),
   ("signature", E), ("silenceusers", E), ("silentdelete", I), ("silentedit", I), ("silentgroupcall", I),
   ("silentmessagetoggle", V), ("silenttyping", V), ("snowfall", E), ("songlink", E), ("songspotlight", E),
   ("sortfriends", V), ("soundcloudrpc", I), ("soundpad", I), ("splitlargemessages", E), ("spotifycrack", V),
   ("spotifysharecommands", V), ("spotifytweaks", V), ("staffdetector", I), ("stalker", I),
   ("startuptimings", V), ("statuscycler", I), ("statuspresets", E), ("statuswhileactive", E),
   ("steamstatussync", E), ("stereoinstaller", I), ("stereoscreenshareaudio", I), ("stickerblocker", E),
   ("stickerpaste", V), ("stopautounread", E), ("streaks", E), ("streamcodecselector", E),
   ("streamermodeon", V), ("streamingcodecdisabler", E), ("streamproofenhanched", I),
   ("superreactiontweaks", V), ("surveillance", I), ("talkinreverse", E), ("textreplace", V),
   ("themeattributes", V), ("themelibrary", E), ("tidalembeds", E), ("timezones", E), ("title", E),
   ("toastnotifications", E), ("togglevideobind", E), ("toneindicators", E), ("translate", E),
   ("triviaai", E), ("typingfriends", I), ("typingindicator", V), ("typingtweaks", V), ("unindent", V),
   ("unitconverter", E), ("universalmention", E), ("unlimitedaccounts", E), ("unlockedavatarzoom", V),
   ("unreadcountbadge", E), ("unsuppressembeds", V), ("urlhighlighter", E), ("usermessagespronouns", V),
   ("userpfp", E), ("userplugininstaller", E), ("uservoiceshow", V), ("usrbg", V), ("validreply", V),
   ("validuser", V), ("vcnarrator", V), ("vcpanelsettings", E), ("viewicons", V), ("viewraw", V),
   ("voicebuttons", E), ("voicechannellog", E), ("voicechatdoubleclick", V), ("voicechatutilities", E),
   ("voicedownload", V), ("voiceindicator", V), ("voicejoinmessages", E), ("voicemessages", V),
   ("voicemessagesinbackground", E), ("voicemessagetranscriber", E), ("voicerejoin", E),
   ("voiceserverinfo", I), ("voicestats", E), ("volumebooster", V), ("waitforslot", E),
   ("webcontextmenus", V), ("webkeybinds", V), ("webpacktarball", E), ("webpwa", V), ("webrichpresence", V),
   ("webrtcleakprevent", I), ("webscreenshare", V), ("webscreensharefixes", V), ("whitelistedemojis", E),
   ("whoreacted", V), ("whoswatching", E), ("wigglytext", E), ("writeuppercase", E), ("xsoverlay", V),
   ("ymusicsync", I), ("zerowidthsanitizer", I), ("zippreview", E),
];

#[cfg(test)]
mod tests {
   use super::*;

   #[test]
   fn finds_plugins_however_they_are_written() {
      assert!(LIST.is_sorted_by_key(|&(name, _)| name));
      assert_eq!(Provider::of("BetterFolders"), Provider::Vencord);
      assert_eq!(Provider::of("better-folders"), Provider::Vencord);
      assert_eq!(Provider::of("SendTrail"), Provider::Illegalcord);
      assert_eq!(Provider::of("HideModeratorTwoFactor"), Provider::Illegalcord);
      assert_eq!(Provider::of("ProfileSets"), Provider::Equicord);
      assert_eq!(Provider::of("shader-background"), Provider::Sunbird);
   }
}
