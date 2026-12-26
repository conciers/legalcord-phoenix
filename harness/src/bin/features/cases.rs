/// Every plugin started by itself: no warnings, and something to do.
async fn each(run: &mut Run) -> Result<()> {
    let names = run.names.clone();
    run.check("221 plugins", names.len() == 221, names.len());
    for name in names {
        run.only(&[&name]).await?;
        let hooks = run.host().live.len();
        let logs = std::mem::take(&mut run.host().logs);
        let logs: Vec<String> = logs.into_iter().filter(|line| !line.starts_with("info")).collect();
        run.check(&format!("start {name}"), logs.is_empty(), logs);
        // The clock, looks and settings tabs need no hook of their own.
        let bare = ["OSINTToolkit", "MutualScanner", "PresenceLab", "ScheduledMessages", "StatusCycler", "ClanSwitcher", "KeepCurrentChannel", "FavoriteEmojiFirst", "FontLoader", "CustomFolderIcons", "MusicRichPresence", "RichPresence", "GpuBinder", "ClientIcon", "LoadingQuotes", "IllegalcordEasterEgg", "SoundPad", "DiscordLock"].contains(&name.as_str());
        run.check(&format!("start {name}: hooks"), hooks > 0 || bare, hooks);
        let file = std::fs::read(run.folder.join(format!("{name}.wasm")))?;
        let says = |part: &str| file.windows(part.len()).any(|bytes| bytes == part.as_bytes());
        run.check(&format!("start {name}: off until chosen"), says("\"enabled\":false") && says("\"author\":\"phoenix-commands\""), ());
    }
    run.seen.clear();
    Ok(())
}

async fn sending(run: &mut Run) -> Result<()> {
    let mine = |ago: u64, words: &str| message(born(NOW - ago), ME, words, json!({}));
    run.only(&["UniversalMention"]).await?;
    run.sends("UniversalMention", "hi @200200000000000001", "hi <@200200000000000001>").await?;
    run.only(&["BetterTimeMention"]).await?;
    let sent = run.sent("in @time 10m").await?;
    run.check("BetterTimeMention", sent.as_ref().is_some_and(|sent| sent.starts_with(&format!("in <t:{}", (NOW + run.store.data().clock + 600_000) / 10_000))), &sent);
    run.only(&["OpSec"]).await?;
    run.sends("OpSec", "i recieve teh mail", "I receive the mail").await?;
    run.only(&["PolishWording"]).await?;
    run.sends("PolishWording", "dont go", "don't go").await?;
    run.only(&["WriteUpperCase"]).await?;
    run.sends("WriteUpperCase", "one. two", "One. Two").await?;
    run.only(&["TalkInReverse"]).await?;
    run.sends("TalkInReverse", "abc", "cba").await?;
    run.only(&["Ingtoninator"]).await?;
    let sent = run.sent("cat").await?;
    run.check("Ingtoninator", sent.as_ref().is_some_and(|sent| sent.ends_with("ington")), sent);
    run.only(&["EmbeddedURLs"]).await?;
    let sent = run.sent("https://x.com/a/status/1").await?;
    run.check("EmbeddedURLs", sent.as_ref().is_some_and(|sent| sent != "https://x.com/a/status/1" && sent.ends_with("/a/status/1")), sent);
    run.only(&["NormalizeMessageLinks"]).await?;
    run.sends("NormalizeMessageLinks", "https://canary.discord.com/channels/1/2/3", "https://discord.com/channels/1/2/3").await?;
    run.only(&["Unindent"]).await?;
    run.sends("Unindent", "```\n    a\n      b\n```", "```\na\n  b\n```").await?;
    run.only(&["ZeroWidthSanitizer"]).await?;
    run.sends("ZeroWidthSanitizer", "a\u{200b}b", "ab").await?;
    run.sends("ZeroWidthSanitizer: slash commands stay", "/a\u{200b}b", "/a\u{200b}b").await?;

    run.only(&["AtSomeone"]).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 9000), ANN, "hello", json!({}))).await?;
    run.emit("MESSAGE_CREATE", mine(8000, "hello")).await?;
    run.sends("AtSomeone", "hey @someone", &format!("hey <@{ANN}>")).await?;

    run.only(&["BetterPlusReacts"]).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 7000), ANN, "react", json!({}))).await?;
    let sent = run.sent("+😀").await?;
    let path = format!("/channels/{CHANNEL}/messages/{}/reactions/%F0%9F%98%80/@me", born(NOW - 7000));
    let good = sent.is_none() && run.wrote("put", &path, "");
    let writes = run.host().writes.clone();
    run.check("BetterPlusReacts", good, writes);

    run.only(&["SedEnhanced"]).await?;
    run.emit("MESSAGE_CREATE", mine(6000, "teh teh cat")).await?;
    let path = format!("/channels/{CHANNEL}/messages/{}", born(NOW - 6000));
    for (words, want) in [("s/teh/the", "the teh cat"), ("s/teh/the/g", "the the cat"), ("s/t(e)h/$1/gr", "e e cat"), ("s/TEH/$1/i", "$1 teh cat")] {
        run.wipe();
        run.sent(words).await?;
        let good = run.wrote("patch", &path, &json!(want).to_string());
        let detail = (run.host().writes.clone(), run.host().shown.clone());
        run.check(&format!("SedEnhanced: {words}"), good, detail);
    }
    run.wipe();
    run.sent("s/nothing/x").await?;
    let good = run.host().writes.is_empty() && run.shown("doesn't have that");
    run.check("SedEnhanced: no match", good, ());

    run.only(&["MessageBurst"]).await?;
    let now = NOW + run.host().clock;
    run.emit("MESSAGE_CREATE", message(born(now - 500), ME, "one", json!({}))).await?;
    let sent = run.sent("two").await?;
    let path = format!("/channels/{CHANNEL}/messages/{}", born(now - 500));
    let good = sent.is_none() && run.wrote("patch", &path, "\"one\\u000atwo\"");
    let writes = run.host().writes.clone();
    run.check("MessageBurst", good, writes);
    run.host().refusing = true;
    run.sent("three").await?;
    let kept = run.host().composer.contains("three");
    run.check("MessageBurst: a refused edit gives the words back", kept, ());
    run.host().refusing = false;
    run.emit("MESSAGE_CREATE", message(born(now - 400), ANN, "me too", json!({}))).await?;
    run.sends("MessageBurst: not across others", "four", "four").await?;

    run.only(&["SplitLargeMessages"]).await?;
    run.sends("SplitLargeMessages: short stays", "short", "short").await?;
    let long = "word ".repeat(900);
    let sent = run.sent(&long).await?;
    let posts: Vec<usize> = run.host().writes.iter().map(|write| serde_json::from_str::<Json>(&write.2).unwrap()["content"].as_str().unwrap().len()).collect();
    run.check("SplitLargeMessages", sent.is_none() && posts.len() == 3 && posts.iter().all(|len| *len <= 2000), posts);
    run.wipe();
    run.host().refusing = true;
    run.sent(&long).await?;
    let kept = run.host().composer.len() > 4000;
    run.check("SplitLargeMessages: a refused part gives the words back", kept, ());
    run.host().refusing = false;

    run.only(&["StickerPaste"]).await?;
    let here = place(CHANNEL);
    let taken = run.call("messages-handler", "on-sticker-pick", &[Val::U32(0), Val::U64(77), here], true).await?;
    let messages = format!("/channels/{CHANNEL}/messages");
    let out = run.request("post", &messages, json!({"content": "hi"})).await?;
    run.check("StickerPaste", taken == Val::Bool(true) && out.as_ref().is_some_and(|out| out["sticker_ids"] == json!(["77"])), &out);
    let out = run.request("post", &messages, json!({"content": "hi"})).await?;
    run.check("StickerPaste: once", out == Some(json!({"content": "hi"})), &out);

    run.only(&["FixFileExtensions"]).await?;
    let out = run.request("post", &format!("/channels/{CHANNEL}/attachments"), json!({"files": [{"filename": "a.jpe"}, {"filename": "b.png"}]})).await?;
    run.check("FixFileExtensions", out.as_ref().is_some_and(|out| out["files"][0]["filename"] == "a.jpg" && out["files"][1]["filename"] == "b.png"), &out);

    run.only(&["FavoriteEmojiFirst"]).await?;
    run.set("FavoriteEmojiFirst_aliases", typed("shrugface=¯\\_(ツ)_/¯\nbroken")).await?;
    let names: Vec<String> = run.host().live.values().filter(|what| what.starts_with("names")).cloned().collect();
    run.check("FavoriteEmojiFirst", names.len() == 1 && names[0].contains("shrugface") && !names[0].contains("broken"), names);

    // Nothing may go out readable while locking is on.
    run.only(&["Securecord"]).await?;
    run.set("Securecord_password", typed("too short")).await?;
    run.set("Securecord_sending", variant("switch", Some(Val::Bool(true)))).await?;
    let sent = run.sent("secret words").await?;
    let kept = run.host().composer.clone();
    run.check("Securecord: a bad password sends nothing", sent.is_none() && kept.contains("secret words"), (sent, kept));
    let out = run.request("post", &messages, json!({"content": "secret words"})).await?;
    run.check("Securecord: nor does a request", out.is_none(), out);
    run.set("Securecord_password", typed("correct horse battery")).await?;
    run.host().composer.clear();
    let sent = run.sent("secret words").await?.unwrap_or_default();
    run.check("Securecord: locked", sent.starts_with("🔒SECURE:") && sent.ends_with(":ENDSECURE") && !sent.contains("secret"), &sent);
    let again = run.sent("secret words").await?.unwrap_or_default();
    run.check("Securecord: never the same twice", again != sent, ());
    let out = run.request("post", &messages, json!({"content": sent})).await?;
    run.check("Securecord: locked once", out == Some(json!({"content": sent})), &out);
    let edit = run.request("patch", &format!("{messages}/1"), json!({"content": "secret edit"})).await?;
    run.check("Securecord: edits lock too", edit.as_ref().is_some_and(|edit| edit["content"].as_str().unwrap().starts_with("🔒SECURE:")), &edit);
    let read = run.under("Securecord", message(born(NOW - 77), ANN, &sent, json!({}))).await?;
    run.check("Securecord", read.as_deref() == Some("🔓 secret words"), read);
    run.set("Securecord_password", typed("a different password")).await?;
    let read = run.under("Securecord", message(born(NOW - 78), ANN, &sent, json!({}))).await?;
    run.check("Securecord: another password", read.as_ref().is_some_and(|read| read.contains("another password")), read);
    run.set("Securecord_sending", variant("switch", Some(Val::Bool(false)))).await?;
    run.sends("Securecord: off", "plain", "plain").await?;

    run.only(&["ScheduledMessages"]).await?;
    let told = run.command("schedule", &[("when", typed("1m")), ("message", typed("good \"morning\""))]).await?;
    run.check("ScheduledMessages: told", told.contains("Goes out <t:"), &told);
    let none = run.command("schedule", &[("when", typed("whenever")), ("message", typed("x"))]).await?;
    run.check("ScheduledMessages: bad time", none.contains("Write the time"), &none);
    run.command("scheduled", &[]).await?;
    let page = run.page();
    run.check("ScheduledMessages: listed", page.contains("good \"morning\"") && page.contains("Cancel"), &page);
    let early = run.host().writes.len();
    run.host().clock += 61_000;
    run.settle(2).await?;
    let writes = run.host().writes.clone();
    run.check("ScheduledMessages", early == 0 && writes.len() == 1 && writes[0].1 == messages && writes[0].2.contains("good \\\"morning\\\""), &writes);
    run.settle(2).await?;
    let count = run.host().writes.len();
    run.check("ScheduledMessages: once", count == 1, count);
    run.command("schedule", &[("when", typed("1m")), ("message", typed("late"))]).await?;
    run.host().clock += 3_600_000;
    run.settle(2).await?;
    let good = run.host().writes.len() == 1 && run.shown("Scheduled message not sent");
    run.check("ScheduledMessages: a missed one isn't sent late", good, ());
    run.command("schedule", &[("when", typed("5m")), ("message", typed("never"))]).await?;
    run.command("scheduled", &[]).await?;
    run.click("Cancel").await?;
    let kept = run.host().storage[&format!("scheduled_{ME}")].clone();
    run.check("ScheduledMessages: cancelled", kept == "[]", kept);
    Ok(())
}

async fn arriving(run: &mut Run) -> Result<()> {
    let from = |ago: u64, who: u64, words: &str, more: Json| message(born(NOW - ago), who, words, more);
    run.only(&["ClientSideBlock"]).await?;
    run.menu("ClientSideBlock", "user", None, BOB).await?;
    let kept = (run.rewritten("MESSAGE_CREATE", from(50, BOB, "x", json!({}))).await?, run.rewritten("MESSAGE_CREATE", from(51, ANN, "x", json!({}))).await?);
    run.check("ClientSideBlock", kept.0.is_none() && kept.1.is_some(), kept);
    let (body, _) = run.json("body", json!([from(52, BOB, "x", json!({})), from(53, ANN, "stays", json!({}))]))?;
    let page = run.call("discord-write-handler", "on-response", &[Val::U32(6), request("get", "/channels/1/messages"), Val::U16(200), body], true).await?;
    let page = if let Val::Option(Some(page)) = page { string(field(&page, "body")) } else { String::new() };
    run.check("ClientSideBlock: history", page.contains("stays") && !page.contains(&BOB.to_string()), page);
    run.menu("ClientSideBlock", "user", None, BOB).await?;

    run.only(&["WhitelistedEmojis"]).await?;
    run.set("WhitelistedEmojis_allowed", typed("cat")).await?;
    let new = run.rewritten("MESSAGE_CREATE", from(60, ANN, "<:cat:1> <a:dog:2>", json!({}))).await?.unwrap();
    run.check("WhitelistedEmojis", new["content"] == "<:cat:1> :dog:", &new);
    run.only(&["ContentWarning"]).await?;
    run.set("ContentWarning_words", typed("spider, Snake")).await?;
    let new = run.rewritten("MESSAGE_UPDATE", from(61, ANN, "A SNAKE!", json!({}))).await?.unwrap();
    run.check("ContentWarning", new["content"] == "||A SNAKE!||", &new);
    run.only(&["StickerBlocker"]).await?;
    let sticky = json!({"sticker_items": [{"id": "300300300300300300", "name": "ugh"}, {"id": "300300300300300301", "name": "ok"}]});
    run.press("StickerBlocker", None, from(62, ANN, "", json!({"sticker_items": [{"id": "300300300300300300", "name": "ugh"}]}))).await?;
    let new = run.rewritten("MESSAGE_CREATE", from(62, ANN, "", sticky)).await?.unwrap();
    run.check("StickerBlocker", new["sticker_items"] == json!([{"id": "300300300300300301", "name": "ok"}]), &new);
    run.only(&["ILoveSpam"]).await?;
    let mut spam = from(63, ANN, "buy", json!({}));
    spam["author"]["public_flags"] = json!((1 << 20) + 64);
    let new = run.rewritten("MESSAGE_CREATE", spam).await?.unwrap();
    run.check("ILoveSpam", new["author"]["public_flags"] == json!(64), &new);

    let me = json!([{"id": ME.to_string()}, {"id": BOB.to_string()}]);
    let reply = |mentions: Json| json!({"mentions": mentions, "referenced_message": {"id": "1", "author": person(ME, "Me")}});
    run.only(&["ReplyPingControl"]).await?;
    run.set("ReplyPingControl_deny", typed(&ANN.to_string())).await?;
    let new = run.rewritten("MESSAGE_CREATE", from(64, ANN, "re", reply(me.clone()))).await?.unwrap();
    run.check("ReplyPingControl", new["mentions"] == json!([{"id": BOB.to_string()}]), &new["mentions"]);
    run.set("ReplyPingControl_allow", typed(&BOB.to_string())).await?;
    let new = run.rewritten("MESSAGE_CREATE", from(65, BOB, "re", reply(json!([])))).await?.unwrap();
    run.check("ReplyPingControl: allowed", new["mentions"][0]["id"] == ME.to_string(), &new["mentions"]);
    run.only(&["SilenceUsers"]).await?;
    run.menu("SilenceUsers", "user", None, ANN).await?;
    let new = run.rewritten("MESSAGE_CREATE", from(66, ANN, "@all", json!({"mentions": me, "mention_everyone": true, "mention_roles": ["1"]}))).await?.unwrap();
    run.check("SilenceUsers", new["mention_everyone"] == json!(false) && new["mention_roles"] == json!([]) && new["flags"] == json!(4096), &new);
    run.menu("SilenceUsers", "user", None, ANN).await?;
    run.only(&["OnePingPerDM"]).await?;
    let direct = |ago: u64| {
        let mut json = message(born(NOW - ago), ANN, "hey", json!({"channel_id": DM.to_string()}));
        json.as_object_mut().unwrap().remove("guild_id");
        json
    };
    let first = run.rewritten("MESSAGE_CREATE", direct(70)).await?.unwrap();
    let second = run.rewritten("MESSAGE_CREATE", direct(69)).await?.unwrap();
    run.emit("MESSAGE_ACK", json!({"channel_id": DM.to_string()})).await?;
    let third = run.rewritten("MESSAGE_CREATE", direct(68)).await?.unwrap();
    run.check("OnePingPerDM", [&first, &second, &third].map(|json| json["flags"].as_u64()) == [Some(0), Some(4096), Some(0)], (first, second, third));

    // Away from the channel the message comes in.
    let far = |words: &str, more: Json| {
        let mut json = message(born(NOW - 40), ANN, words, more);
        json["channel_id"] = json!("555000000000000009");
        json
    };
    run.only(&["MessageNotifier"]).await?;
    run.menu("MessageNotifier", "user", None, ANN).await?;
    run.emit("MESSAGE_CREATE", far("psst", json!({}))).await?;
    let good = run.shown("Ann | psst");
    run.check("MessageNotifier", good, ());
    run.menu("MessageNotifier", "user", None, ANN).await?;
    run.only(&["ToastNotifications"]).await?;
    run.emit("MESSAGE_CREATE", far("quiet", json!({}))).await?;
    run.emit("MESSAGE_CREATE", far("loud", json!({"mentions": [{"id": ME.to_string()}]}))).await?;
    run.emit("MESSAGE_CREATE", direct(39)).await?;
    let shown = run.host().shown.clone();
    run.check("ToastNotifications", shown == ["Ann | loud", "Ann | hey"], shown);
    run.only(&["BypassStatus"]).await?;
    run.set("BypassStatus_ids", typed(&ANN.to_string())).await?;
    run.emit("MESSAGE_CREATE", far("online", json!({}))).await?;
    run.host().status = "dnd".to_owned();
    run.emit("MESSAGE_CREATE", far("urgent", json!({}))).await?;
    run.host().status = "online".to_owned();
    let shown = run.host().shown.clone();
    run.check("BypassStatus", shown == ["Ann | urgent"], shown);
    run.only(&["AutoJumpToMessage"]).await?;
    run.menu("AutoJumpToMessage", "user", None, ANN).await?;
    run.emit("MESSAGE_CREATE", far("look", json!({}))).await?;
    let opened = run.host().opened.clone();
    run.check("AutoJumpToMessage", opened == [format!("discord://-/channels/{GUILD}/555000000000000009/{}", born(NOW - 40))], opened);
    run.host().composer = "half a thought".to_owned();
    run.emit("MESSAGE_CREATE", far("look", json!({}))).await?;
    let count = run.host().opened.len();
    run.check("AutoJumpToMessage: not while writing", count == 1, count);
    run.menu("AutoJumpToMessage", "user", None, ANN).await?;
    run.only(&["HopOn"]).await?;
    for words in ["nothing", "Hop on Fortnite", "hop on fn"] {
        run.host().clock += 61_000 * u64::from(words == "Hop on Fortnite");
        run.emit("MESSAGE_CREATE", from(38, ANN, words, json!({}))).await?;
    }
    let opened = run.host().opened.clone();
    run.check("HopOn", opened == ["https://www.fortnite.com"], opened);

    let ready = |friends: Json, guilds: Json| json!({"relationships": friends, "guilds": guilds, "users": []});
    let ann = json!({"id": ANN.to_string(), "type": 1, "user": person(ANN, "Ann"), "since": "2025-01-15T00:00:00+00:00"});
    let bob = json!({"id": BOB.to_string(), "type": 1, "user": person(BOB, "Bob")});
    let crabs = json!({"id": GUILD.to_string(), "properties": {"name": "Rustaceans", "owner_id": ANN.to_string()}, "roles": []});
    let other = json!({"id": "777000000000000002", "properties": {"name": "Gophers", "owner_id": "1"}, "roles": []});
    run.only(&["RelationshipNotifier"]).await?;
    run.host().storage.retain(|key, _| !key.starts_with("friends") && !key.starts_with("servers"));
    run.emit("READY", ready(json!([ann, bob]), json!([crabs, other]))).await?;
    run.check("RelationshipNotifier: first start is silent", run.store.data().shown.is_empty(), &run.store.data().shown.clone());
    run.emit("RELATIONSHIP_REMOVE", json!({"id": BOB.to_string(), "type": 1})).await?;
    let good = run.shown("Bob is no longer your friend");
    run.check("RelationshipNotifier", good, ());
    let (body, _) = run.json("body", json!({}))?;
    run.call("discord-handler", "on-response", &[Val::U32(5), request("delete", &format!("/users/@me/relationships/{ANN}")), Val::U16(204), body], false).await?;
    run.emit("RELATIONSHIP_REMOVE", json!({"id": ANN.to_string(), "type": 1})).await?;
    let good = !run.shown("Ann is no longer");
    run.check("RelationshipNotifier: own removals are silent", good, ());
    run.emit("GUILD_DELETE", json!({"id": "777000000000000002", "unavailable": true})).await?;
    let silent = !run.shown("Gophers");
    run.emit("GUILD_DELETE", json!({"id": "777000000000000002"})).await?;
    let good = silent && run.shown("no longer in the server Gophers");
    run.check("RelationshipNotifier: servers", good, ());
    run.emit("READY", ready(json!([ann]), json!([crabs]))).await?;
    run.wipe();
    run.emit("READY", ready(json!([]), json!([crabs]))).await?;
    let good = run.shown("Friends gone while you were away | Ann");
    run.check("RelationshipNotifier: while away", good, ());
    Ok(())
}

async fn marks(run: &mut Run) -> Result<()> {
    let said = |ago: u64, words: &str| message(born(NOW - ago), ANN, words, json!({}));
    for (feature, words, want) in [
        ("ToneIndicators", "ok /srs", "/srs: serious"),
        ("UnitConverter", "it's 72°F", "22.2 °C"),
        ("MessageColors", "use #ff0042", "⬤ #ff0042"),
        ("MarkdownTables", "|a|b|\n|-|-|\n|1|2|", "a │ b"),
        ("RichMagnetLinks", "magnet:?dn=Big+Buck", "🧲 Big Buck"),
        ("UrlHighlighter", "https://special.example/x", "tint"),
        ("BetterInvites", "discord.gg/crabs discord.gg/gone", "Rustaceans: 1200 members, 300 online"),
        ("ScamLinkDetector", "http://login.evil-nitro.example/gift", "login.evil-nitro.example is on the Discord AntiScam list"),
        ("PinIcon", "pinned", "📌"),
        ("ReplyTimestamp", "re", "ago"),
        ("MessageLinkEmbeds", "https://discord.com/channels/777000000000000001/555000000000000001/1", "Ann in general: linked words"),
    ] {
        run.only(&[feature]).await?;
        run.show(json!({"id": "1", "author": person(ANN, "Ann"), "content": "linked words", "attachments": []}));
        if feature == "UrlHighlighter" {
            run.set("UrlHighlighter_patterns", typed("special\\.example")).await?;
        }
        if feature == "ScamLinkDetector" {
            run.settle(3).await?;
        }
        let mut json = said(200, words);
        if feature == "PinIcon" {
            json["pinned"] = json!(true);
        }
        if feature == "ReplyTimestamp" {
            json["message_reference"] = json!({"message_id": born(NOW - 7_200_000).to_string()});
        }
        let drawn = run.under(feature, json).await?;
        run.check(feature, drawn.as_ref().is_some_and(|drawn| drawn.contains(want)), &drawn);
        let plain = run.under(feature, said(201, "just words")).await?;
        run.check(&format!("{feature}: quiet otherwise"), plain.is_none(), &plain);
    }

    run.only(&["ShowBadgesInChat"]).await?;
    let mut json = said(202, "hi");
    json["author"]["public_flags"] = json!(1 << 22);
    run.emit("MESSAGE_CREATE", json).await?;
    let drawn = run.drawn("ShowBadgesInChat", ANN).await?;
    run.check("ShowBadgesInChat", drawn.as_deref() == Some(" Active Developer"), drawn);
    run.only(&["ShowRolesInChat"]).await?;
    let drawn = run.drawn("ShowRolesInChat", BOB).await?;
    run.check("ShowRolesInChat", drawn.as_deref() == Some(" Admin"), drawn);
    run.only(&["ForceOwnerCrown"]).await?;
    let drawn = (run.drawn("ForceOwnerCrown", ANN).await?, run.drawn("ForceOwnerCrown", BOB).await?);
    run.check("ForceOwnerCrown", drawn == (Some(" 👑".to_owned()), None), drawn);
    run.only(&["IrcColors"]).await?;
    let drawn = run.drawn("IrcColors", ANN).await?;
    run.check("IrcColors", drawn.as_deref() == Some(" ●"), drawn);
    run.only(&["FriendshipRanks"]).await?;
    run.emit("RELATIONSHIP_ADD", json!({"id": ANN.to_string(), "type": 1, "user": person(ANN, "Ann"), "since": "2025-01-15T00:00:00+00:00"})).await?;
    let drawn = (run.drawn("FriendshipRanks", ANN).await?, run.drawn("FriendshipRanks", BOB).await?);
    run.check("FriendshipRanks", drawn == (Some(" 👑 Royal".to_owned()), None), drawn);
    run.only(&["UserMessagesPronouns"]).await?;
    let (body, _) = run.json("body", discord("/users/1/profile").1)?;
    run.call("discord-handler", "on-response", &[Val::U32(7), request("get", "/users/1/profile"), Val::U16(200), body], false).await?;
    let drawn = run.drawn("UserMessagesPronouns", ANN).await?;
    run.check("UserMessagesPronouns", drawn.as_deref() == Some(" she/they"), drawn);
    run.only(&["Timezones"]).await?;
    run.menu("Timezones", "user", None, ANN).await?;
    run.submit("+99").await?;
    let good = run.shown("Write it like");
    run.check("Timezones: a bad one is refused", good, ());
    run.submit("+5:30").await?;
    let drawn = run.drawn("Timezones", ANN).await?;
    run.check("Timezones", drawn.as_ref().is_some_and(|drawn| drawn.starts_with(" 🕒 ")), drawn);

    let direct = |ms: u64, who: u64| {
        let mut json = message(born(ms), who, "see you", json!({"channel_id": DM.to_string()}));
        json.as_object_mut().unwrap().remove("guild_id");
        json
    };
    run.only(&["MessagePeek"]).await?;
    run.host().channel = DM;
    run.emit("MESSAGE_CREATE", direct(NOW + run.store.data().clock, ME)).await?;
    let drawn = run.drawn("MessagePeek", ANN).await?;
    run.check("MessagePeek", drawn.as_deref() == Some(" You: see you"), drawn);
    run.host().channel = CHANNEL;
    let drawn = run.drawn("MessagePeek", ANN).await?;
    run.check("MessagePeek: not among members", drawn.is_none(), drawn);
    run.only(&["Streaks"]).await?;
    run.host().channel = DM;
    for day in 0..3 {
        let now = NOW + run.host().clock;
        run.emit("MESSAGE_CREATE", direct(now, ANN)).await?;
        run.emit("MESSAGE_CREATE", direct(now, ME)).await?;
        if day < 2 {
            run.host().clock += 86_400_000;
        }
    }
    let drawn = run.drawn("Streaks", ANN).await?;
    run.check("Streaks", drawn.as_deref() == Some(" 🔥 3"), drawn);
    run.host().channel = CHANNEL;
    run.only(&["Streaks"]).await?;
    let drawn = run.drawn("Streaks", ANN).await?;
    run.check("Streaks: kept", drawn.as_deref() == Some(" 🔥 3"), drawn);

    run.only(&["TypingFriends"]).await?;
    run.emit("RELATIONSHIP_ADD", json!({"id": ANN.to_string(), "type": 1, "user": person(ANN, "Ann")})).await?;
    run.emit("TYPING_START", json!({"user_id": ANN.to_string(), "channel_id": DM.to_string()})).await?;
    // The mark's own timer has run by now in the stand-in, so type again without it.
    let root = run.host().roots.len();
    run.host().roots.push(json!({"user_id": ANN.to_string()}));
    let payload = hand(&mut run.store.as_context_mut(), "payload", Object::Payload { root, event: "TYPING_START".to_owned() })?.0;
    run.call("gateway-handler", "on-event", &[Val::U32(0), payload], false).await?;
    let index = run.index("TypingFriends");
    let tag = run.host().decorators.values().find(|(tag, _)| tag % 1000 == index).unwrap().0;
    let drawn = run.call("ui-handler", "render", &[Val::U32(tag), Val::U64(ANN)], true).await?;
    run.settle(1).await?;
    let after = run.drawn("TypingFriends", ANN).await?;
    run.check("TypingFriends", matches!(drawn, Val::Option(Some(_))) && after.is_none(), (drawn, after));

    run.only(&["UnreadCountBadge"]).await?;
    let far = 555_000_000_000_000_009;
    for ago in [30, 29] {
        let mut json = said(ago, "news");
        json["channel_id"] = json!(far.to_string());
        run.emit("MESSAGE_CREATE", json).await?;
    }
    let drawn = run.drawn("UnreadCountBadge", far).await?;
    run.emit("MESSAGE_ACK", json!({"channel_id": far.to_string()})).await?;
    let after = run.drawn("UnreadCountBadge", far).await?;
    run.check("UnreadCountBadge", drawn.as_deref() == Some(" 2") && after.is_none(), (drawn, after));
    run.only(&["ChannelBadges"]).await?;
    let drawn = run.drawn("ChannelBadges", CHANNEL).await?;
    run.check("ChannelBadges", drawn.as_deref() == Some(" Forum · NSFW"), drawn);
    Ok(())
}

async fn menus(run: &mut Run) -> Result<()> {
    let at = born(NOW - 90_000);
    let of = |who: u64, words: &str, more: Json| message(at, who, words, more);
    let path = format!("/channels/{CHANNEL}/messages/{at}");
    let messages = format!("/channels/{CHANNEL}/messages");

    run.only(&["RepeatMessages"]).await?;
    run.press("RepeatMessages", None, of(ANN, "again", json!({}))).await?;
    let good = run.wrote("post", &messages, "\"again\"");
    run.check("RepeatMessages", good, ());
    run.host().refusing = true;
    run.press("RepeatMessages", None, of(ANN, "again", json!({}))).await?;
    run.host().refusing = false;
    let good = run.shown("doesn't allow");
    run.check("RepeatMessages: a refusal is told", good, ());
    run.only(&["HideMessages"]).await?;
    run.press("HideMessages", None, of(ANN, "x", json!({}))).await?;
    let hidden = run.host().enqueued.clone();
    run.check("HideMessages", hidden.len() == 1 && hidden[0].0 == "MESSAGE_DELETE" && hidden[0].1.contains(&at.to_string()) && run.store.data().writes.is_empty(), hidden);
    run.only(&["SilentDelete"]).await?;
    let theirs = run.press("SilentDelete", None, of(ANN, "x", json!({}))).await?;
    run.press("SilentDelete", None, of(ME, "x", json!({}))).await?;
    let writes = run.host().writes.clone();
    run.check("SilentDelete", !theirs && writes.len() == 2 && writes[0].0 == "patch" && writes[1] == ("delete".to_owned(), path.clone(), String::new()), writes);
    run.only(&["SilentEdit"]).await?;
    run.press("SilentEdit", None, of(ME, "old", json!({}))).await?;
    let page = run.page();
    run.submit("new").await?;
    let writes = run.host().writes.clone();
    run.check("SilentEdit", page.contains("[old]") && writes.len() == 2 && writes[0].2.contains("\"new\"") && writes[1].0 == "delete", (page, writes));
    run.only(&["FindReply"]).await?;
    run.press("FindReply", None, of(ANN, "x", json!({}))).await?;
    let opened = run.host().opened.clone();
    run.check("FindReply", opened == [format!("discord://-/channels/{GUILD}/{CHANNEL}/{}", born(NOW - 2000))], opened);
    run.only(&["CopyEmojiMarkdown"]).await?;
    let none = run.press("CopyEmojiMarkdown", None, of(ANN, "x", json!({}))).await?;
    run.press("CopyEmojiMarkdown", None, of(ANN, "a <:cat:1> b", json!({}))).await?;
    let copied = run.host().copied.clone();
    run.check("CopyEmojiMarkdown", !none && copied == ["<:cat:1>"], copied);
    run.only(&["DecodeBase64"]).await?;
    run.press("DecodeBase64", None, of(ANN, "SGVsbG8gd29ybGQ=", json!({}))).await?;
    let drawn = run.under("DecodeBase64", of(ANN, "SGVsbG8gd29ybGQ=", json!({}))).await?;
    run.check("DecodeBase64", drawn.as_deref() == Some("Hello world"), drawn);
    run.only(&["Quoter"]).await?;
    run.press("Quoter", Some(0), of(ANN, "Words worth keeping", json!({}))).await?;
    let file = run.host().files.last().cloned();
    run.check("Quoter", file.as_ref().is_some_and(|file| file.0 == "quote.png" && file.1.starts_with(b"\x89PNG")), file.map(|file| file.0));
    run.press("Quoter", Some(1), of(ANN, "Words worth keeping", json!({}))).await?;
    let good = run.wrote("post", &messages, "uploaded_filename");
    run.check("Quoter: sent", good, ());
    run.only(&["ExportMessages"]).await?;
    run.press("ExportMessages", Some(1), of(ANN, "x", json!({}))).await?;
    let file = run.host().files.last().map(|file| String::from_utf8_lossy(&file.1).into_owned()).unwrap_or_default();
    run.check("ExportMessages", file.lines().count() == 3 && file.starts_with("[2027-01-15T08:00:00+00:00] Bob: older"), file);
    run.only(&["ExpressionManager"]).await?;
    run.host().choice = Some(0);
    run.press("ExpressionManager", None, of(ANN, "<a:dance:32>", json!({}))).await?;
    let good = run.wrote("post", &format!("/guilds/{GUILD}/emojis"), "\"name\":\"dance\",\"image\":\"data:image/gif;base64,");
    run.check("ExpressionManager", good, ());
    let files = json!({"attachments": [
        {"filename": "notes.txt", "content_type": "text/plain; charset=utf-8", "url": "https://files.example/notes.txt"},
        {"filename": "pack.zip", "content_type": "application/zip", "url": "https://files.example/pack.zip"},
        {"filename": "../bad.png", "content_type": "image/png", "url": "https://files.example/bad.png"},
    ]});
    run.only(&["DownloadAllAttachments"]).await?;
    run.press("DownloadAllAttachments", None, of(ANN, "", files.clone())).await?;
    let saved: Vec<(String, usize)> = run.host().files.iter().map(|file| (file.0.clone(), file.1.len())).collect();
    run.check("DownloadAllAttachments", saved.len() == 3 && saved[0] == ("notes.txt".to_owned(), 9) && saved[2].0 == "3-file" && saved[2].1 > 0, saved);
    run.only(&["CopyFileContents"]).await?;
    run.press("CopyFileContents", None, of(ANN, "", files.clone())).await?;
    let copied = run.host().copied.clone();
    run.check("CopyFileContents", copied == ["the notes"], copied);
    run.only(&["ZipPreview"]).await?;
    run.press("ZipPreview", None, of(ANN, "", files)).await?;
    let page = run.page();
    run.check("ZipPreview", page.contains("a.txt  ·  2 B"), page);
    run.only(&["BypassPinPrompt"]).await?;
    run.press("BypassPinPrompt", None, of(ANN, "x", json!({}))).await?;
    run.press("BypassPinPrompt", None, of(ANN, "x", json!({"pinned": true}))).await?;
    let pins = format!("/channels/{CHANNEL}/pins/{at}");
    let good = run.wrote("put", &pins, "") && run.wrote("delete", &pins, "");
    run.check("BypassPinPrompt", good, ());
    run.only(&["GreetStickerPicker"]).await?;
    run.host().choice = Some(1);
    run.press("GreetStickerPicker", None, of(ANN, "x", json!({}))).await?;
    let good = run.wrote("post", &format!("/channels/{CHANNEL}/greet"), "\"sticker_ids\":[\"12\"]");
    run.check("GreetStickerPicker", good, ());
    run.only(&["RevealAllSpoilers"]).await?;
    run.press("RevealAllSpoilers", None, of(ANN, "a ||b|| c", json!({"attachments": [{"filename": "SPOILER_x.png", "flags": 32}]}))).await?;
    let new: Json = serde_json::from_str(&run.host().enqueued[0].1)?;
    run.check("RevealAllSpoilers", new["content"] == "a b c" && new["attachments"] == json!([{"filename": "x.png", "flags": 0}]), new);
    run.only(&["ShowMessageEmbeds"]).await?;
    run.press("ShowMessageEmbeds", None, of(ANN, "https://a.example/", json!({}))).await?;
    let new = run.host().enqueued.first().map(|new| new.1.clone()).unwrap_or_default();
    run.check("ShowMessageEmbeds", new.contains("A page"), new);
    run.only(&["ReplaceGoogleSearch"]).await?;
    run.press("ReplaceGoogleSearch", None, of(ANN, "crabs & more", json!({}))).await?;
    let opened = run.host().opened.clone();
    run.check("ReplaceGoogleSearch", opened == ["https://duckduckgo.com/?q=crabs%20%26%20more"], &opened);
    run.only(&["SongLink"]).await?;
    let none = run.press("SongLink", None, of(ANN, "https://a.example/", json!({}))).await?;
    run.press("SongLink", None, of(ANN, "https://open.spotify.com/track/1?si=2", json!({}))).await?;
    let opened = run.host().opened.clone();
    run.check("SongLink", !none && opened[0] == "https://song.link/https://open.spotify.com/track/1?si=2", &opened);

    run.only(&["SecureBookmarks"]).await?;
    run.press("SecureBookmarks", None, of(ANN, "keep this", json!({}))).await?;
    run.submit("short").await?;
    let good = run.shown("at least 12") && !run.host().storage.contains_key("bookmarks");
    run.check("SecureBookmarks: a short password is refused", good, ());
    run.submit("correct horse battery").await?;
    let (page, kept) = (run.page(), run.host().storage["bookmarks"].clone());
    run.check("SecureBookmarks", page.contains("Ann: keep this") && !kept.contains("keep"), (page, kept));
    run.click("Lock").await?;
    run.command("bookmarks", &[]).await?;
    let locked = !run.page().contains("keep this");
    run.submit("the wrong password").await?;
    let refused = run.shown("That isn't the password");
    run.submit("correct horse battery").await?;
    let page = run.page();
    run.check("SecureBookmarks: locked and opened", locked && refused && page.contains("keep this"), page);
    run.click("Remove").await?;
    let kept = run.host().storage["bookmarks"].clone();
    run.check("SecureBookmarks: removed", kept == "[]", kept);

    run.only(&["ReactionTimestamps"]).await?;
    let none = run.press("ReactionTimestamps", None, of(ANN, "x", json!({}))).await?;
    run.emit("MESSAGE_REACTION_ADD", json!({"message_id": at.to_string(), "user_id": BOB.to_string(), "emoji": {"name": "🦀"}, "member": {"user": person(BOB, "Bob")}})).await?;
    run.press("ReactionTimestamps", None, of(ANN, "x", json!({}))).await?;
    let page = run.page();
    run.check("ReactionTimestamps", !none && page.contains("🦀  Bob"), page);
    run.only(&["Husk"]).await?;
    run.press("Husk", None, of(ANN, "x", json!({}))).await?;
    let good = run.wrote("put", &format!("{path}/reactions/husk%3A1026532993923293184/@me"), "");
    let writes = run.host().writes.clone();
    run.check("Husk", good, writes);
    run.only(&["SendTrail"]).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 5), ME, "regret", json!({}))).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 4), ME, "fine", json!({}))).await?;
    run.command("trail", &[]).await?;
    run.click("general: regret").await?;
    run.host().choice = Some(1);
    run.click("Delete Ticked").await?;
    let spared = run.host().writes.is_empty();
    run.command("trail", &[]).await?;
    run.click("general: regret").await?;
    run.host().choice = Some(0);
    run.click("Delete Ticked").await?;
    let writes = run.host().writes.clone();
    run.check("SendTrail", spared && writes.len() == 1 && writes[0].0 == "delete" && writes[0].1.ends_with(&born(NOW - 5).to_string()), writes);
    run.only(&["QuickReply"]).await?;
    for (tag, times) in [(40_001, 2), (40_002, 1), (40_003, 1)] {
        for _ in 0..times {
            run.event(tag, variant("press", None)).await?;
        }
    }
    let gestures = run.host().gestures.clone();
    run.check("QuickReply", gestures.len() == 4 && gestures[0] == gestures[2] && gestures[0] != gestures[1] && gestures[3].starts_with("edit"), gestures);

    // People.
    run.only(&["CopyUserMention"]).await?;
    run.menu("CopyUserMention", "user", None, ANN).await?;
    let copied = run.host().copied.clone();
    run.check("CopyUserMention", copied == [format!("<@{ANN}>")], &copied);
    run.only(&["CopyProfileColors"]).await?;
    run.menu("CopyProfileColors", "user", None, ANN).await?;
    let copied = run.host().copied.clone();
    run.check("CopyProfileColors", copied == ["#112233 #445566"], &copied);
    run.only(&["CopyStatusUrls"]).await?;
    let none = run.menu("CopyStatusUrls", "user", None, ANN).await?;
    run.emit("PRESENCE_UPDATE", json!({"user": {"id": ANN.to_string()}, "activities": [{"type": 4, "state": "see https://ann.example/ now"}]})).await?;
    run.menu("CopyStatusUrls", "user", None, ANN).await?;
    let copied = run.host().copied.clone();
    run.check("CopyStatusUrls", !none && copied == ["https://ann.example/"], copied);
    run.only(&["LastActive"]).await?;
    run.menu("LastActive", "user", None, BOB).await?;
    run.menu("LastActive", "channel", None, CHANNEL).await?;
    let opened = run.host().opened.clone();
    run.check("LastActive", opened.len() == 2 && opened[0] != opened[1], opened);
    run.only(&["ShowConnections"]).await?;
    run.menu("ShowConnections", "user", None, ANN).await?;
    let page = run.page();
    run.click("Open").await?;
    let opened = run.host().opened.clone();
    run.check("ShowConnections", page.contains("github: ann-codes ✓") && page.contains("xbox: annbox") && opened == ["https://github.com/ann-codes"], (page, opened));
    run.only(&["MutualGroupDMs"]).await?;
    run.menu("MutualGroupDMs", "user", None, ANN).await?;
    let page = run.page();
    run.check("MutualGroupDMs", page.contains("Ann, Bob"), page);
    run.only(&["GitHubRepos"]).await?;
    run.menu("GitHubRepos", "user", None, ANN).await?;
    let page = run.page();
    run.check("GitHubRepos", page.contains("crab ★7: A crab"), page);
    run.only(&["CancelFriendRequest"]).await?;
    let none = run.menu("CancelFriendRequest", "user", None, ANN).await?;
    run.emit("RELATIONSHIP_ADD", json!({"id": BOB.to_string(), "type": 4, "user": person(BOB, "Bob")})).await?;
    run.menu("CancelFriendRequest", "user", None, BOB).await?;
    let good = run.wrote("delete", &format!("/users/@me/relationships/{BOB}"), "");
    run.check("CancelFriendRequest", !none && good, none);
    run.only(&["IRememberYou"]).await?;
    let mut json = message(born(NOW), ANN, "hi", json!({"channel_id": DM.to_string()}));
    json.as_object_mut().unwrap().remove("guild_id");
    run.emit("MESSAGE_CREATE", json).await?;
    run.command("people", &[]).await?;
    let page = run.page();
    run.check("IRememberYou", page.contains("Ann, "), page);

    // Channels and servers.
    run.only(&["JumpTo"]).await?;
    run.menu("JumpTo", "channel", None, CHANNEL).await?;
    let opened = run.host().opened.clone();
    run.check("JumpTo", opened == [format!("discord://-/channels/{GUILD}/{CHANNEL}/{CHANNEL}")], opened);
    run.only(&["DuplicateCategory"]).await?;
    run.host().choice = Some(1);
    run.menu("DuplicateCategory", "channel", None, 50).await?;
    let spared = run.host().writes.is_empty();
    run.host().choice = Some(0);
    run.menu("DuplicateCategory", "channel", None, 50).await?;
    let writes = run.host().writes.clone();
    let good = writes.len() == 3 && !writes[0].2.contains("parent_id") && writes[1].2.contains("\"parent_id\":\"999\"") && writes[2].2.contains("permission_overwrites") && !writes[2].2.contains("topic");
    run.check("DuplicateCategory", spared && good, writes);
    run.only(&["ServerInfo"]).await?;
    run.menu("ServerInfo", "guild", None, GUILD).await?;
    let page = run.page();
    run.check("ServerInfo", ["Rustaceans", "Owner: Ann", "1200 members, 300 online", "3 boosts, level 1", "Icon"].iter().all(|part| page.contains(part)), page);
    run.only(&["BoostCounts"]).await?;
    run.menu("BoostCounts", "guild", None, GUILD).await?;
    let page = run.page();
    run.check("BoostCounts", page.contains("3 boosts from 2 people") && page.contains("Ann: 2"), page);
    run.only(&["InRole"]).await?;
    run.host().choice = Some(1);
    run.menu("InRole", "guild", None, GUILD).await?;
    let (page, asked) = (run.page(), run.host().asked.clone());
    run.check("InRole", page.contains("Ann") && asked == ["A bot|Admin|Guest"], (page, asked));
    run.only(&["GuildPickerDumper"]).await?;
    run.menu("GuildPickerDumper", "guild", None, GUILD).await?;
    run.settle(2).await?;
    let saved: Vec<String> = run.host().files.iter().map(|file| file.0.clone()).collect();
    run.check("GuildPickerDumper", saved == ["cat-31.png", "dance-32.gif", "Hi  there-41.png"], saved);
    run.only(&["PauseInvitesForever"]).await?;
    run.menu("PauseInvitesForever", "guild", None, GUILD).await?;
    let good = run.wrote("patch", &format!("/guilds/{GUILD}"), "[\"COMMUNITY\",\"INVITES_DISABLED\"]");
    run.check("PauseInvitesForever", good, ());
    Ok(())
}

async fn voice(run: &mut Run) -> Result<()> {
    let still = json!({});
    // Bob is in Lounge from the start, which is not news.
    let lounge = json!({"guilds": [{"id": GUILD.to_string(), "voice_states": [{"user_id": BOB.to_string(), "channel_id": VOICE.to_string()}]}]});
    run.only(&["VoiceJoinMessages"]).await?;
    run.emit("READY_SUPPLEMENTAL", lounge.clone()).await?;
    let quiet = run.host().shown.is_empty();
    run.check("VoiceJoinMessages: the first list is silent", quiet, ());
    run.emit("RELATIONSHIP_ADD", json!({"id": ANN.to_string(), "type": 1, "user": person(ANN, "Ann")})).await?;
    run.voice(ANN, Some(VOICE), still.clone()).await?;
    let good = run.shown("Ann joined Lounge");
    run.check("VoiceJoinMessages", good, ());
    for name in ["ScreenShareAlert", "VcNarrator", "VoiceChannelLog"] {
        run.only(&[name]).await?;
        run.emit("READY_SUPPLEMENTAL", lounge.clone()).await?;
        run.voice(ME, Some(VOICE), still.clone()).await?;
        run.voice(ANN, Some(VOICE), json!({"self_stream": true})).await?;
        run.voice(ANN, None, still.clone()).await?;
        let shown = run.host().shown.clone();
        match name {
            "ScreenShareAlert" => run.check(name, shown == ["Voice | Ann is sharing their screen"], shown),
            "VcNarrator" => run.check(name, shown == ["Ann joined", "Ann left"], shown),
            _ => {
                run.command("voicelog", &[]).await?;
                let page = run.page();
                run.check(name, shown.is_empty() && page.contains("Ann is sharing their screen") && page.contains("Ann left"), (shown, page));
            }
        }
    }

    run.only(&["VoiceStats"]).await?;
    run.emit("READY_SUPPLEMENTAL", lounge.clone()).await?;
    run.voice(ME, Some(VOICE), still.clone()).await?;
    run.settle(1).await?;
    run.host().clock += 61_000;
    run.settle(1).await?;
    run.host().clock += 61_000;
    run.settle(1).await?;
    run.menu("VoiceStats", "user", None, BOB).await?;
    let shown = run.host().shown.clone();
    run.check("VoiceStats", shown.iter().any(|line| line.contains("m in voice with Bob")), shown);
    run.only(&["WaitForSlot"]).await?;
    run.emit("READY_SUPPLEMENTAL", lounge).await?;
    run.voice(ANN, Some(VOICE), still.clone()).await?;
    run.menu("WaitForSlot", "channel", None, VOICE).await?;
    run.voice(BOB, None, still.clone()).await?;
    let good = run.shown("You'll be told when there's room") && run.shown("There's room | You can join Lounge now");
    let shown = run.host().shown.clone();
    run.check("WaitForSlot", good, shown);
    run.only(&["InstantScreenshare"]).await?;
    run.voice(ME, None, still.clone()).await?;
    run.voice(ME, Some(VOICE), still.clone()).await?;
    let shared = run.host().shared.clone();
    run.check("InstantScreenshare", shared.len() == 1 && shared[0].contains("screen:1") && shared[0].contains("Bool(false)"), shared);
    run.only(&["SilentGroupCall"]).await?;
    let out = run.request("post", &format!("/channels/{DM}/call/ring"), json!({"recipients": null})).await?;
    run.check("SilentGroupCall", out.is_none(), out);
    run.only(&["VoiceChatUtilities"]).await?;
    run.voice(ANN, Some(VOICE), still.clone()).await?;
    run.voice(BOB, Some(VOICE), still.clone()).await?;
    run.host().choice = Some(1);
    run.menu("VoiceChatUtilities", "channel", Some(4), VOICE).await?;
    let spared = run.host().writes.is_empty();
    run.host().choice = Some(0);
    run.menu("VoiceChatUtilities", "channel", Some(0), VOICE).await?;
    let writes = run.host().writes.clone();
    run.check("VoiceChatUtilities", spared && writes.len() == 2 && writes.iter().all(|write| write.2 == "{\"mute\":true}" && !write.1.contains(&ME.to_string())), writes);
    run.only(&["WhosWatching"]).await?;
    let key = format!("guild:{GUILD}:{VOICE}:{ME}");
    run.emit("STREAM_CREATE", json!({"stream_key": key, "viewer_ids": []})).await?;
    run.emit("STREAM_UPDATE", json!({"stream_key": key, "viewer_ids": [ANN.to_string()]})).await?;
    run.emit("STREAM_UPDATE", json!({"stream_key": key, "viewer_ids": [ANN.to_string()]})).await?;
    let shown = run.host().shown.clone();
    run.check("WhosWatching", shown == ["Ann is watching your stream"], shown);
    run.only(&["VoiceServerInfo"]).await?;
    run.emit("VOICE_SERVER_UPDATE", json!({"token": "hidden", "endpoint": "us-east1.discord.media:443"})).await?;
    let shown = run.host().shown.clone();
    run.check("VoiceServerInfo", shown == ["Voice server: us-east1.discord.media"], shown);
    Ok(())
}

/// The part of a settings write that says the status, and its custom text.
fn put_status(run: &mut Run) -> Vec<String> {
    run.host().writes.iter().filter(|write| write.1 == "/users/@me/settings-proto/1").map(|write| {
        let body: Json = serde_json::from_str(&write.2).unwrap();
        let text = body["settings"].as_str().unwrap();
        let mut bits = 0u32;
        let mut held = 0;
        let mut out = Vec::new();
        for byte in text.bytes().filter(|byte| *byte != b'=') {
            let value = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/".iter().position(|known| *known == byte).unwrap() as u32;
            bits = bits << 6 | value;
            held += 6;
            if held >= 8 {
                held -= 8;
                out.push((bits >> held) as u8);
            }
        }
        String::from_utf8_lossy(&out).into_owned()
    }).collect()
}

async fn rest(run: &mut Run) -> Result<()> {
    let still = json!({});
    run.only(&["StatusWhileActive"]).await?;
    run.voice(ME, None, still.clone()).await?;
    run.voice(ME, Some(VOICE), still.clone()).await?;
    run.host().status = "dnd".to_owned();
    run.voice(ME, None, still.clone()).await?;
    run.host().status = "online".to_owned();
    let sent = put_status(run);
    run.check("StatusWhileActive", sent.len() == 2 && sent[0].contains("dnd") && sent[0].contains("old words") && sent[1].contains("online"), sent);
    run.only(&["AutoDNDWhilePlaying"]).await?;
    run.emit("SESSIONS_REPLACE", json!([{"activities": [{"type": 0, "name": "Game"}]}])).await?;
    run.host().status = "idle".to_owned();
    run.emit("SESSIONS_REPLACE", json!([{"activities": []}])).await?;
    run.host().status = "online".to_owned();
    let sent = put_status(run);
    run.check("AutoDNDWhilePlaying", sent.len() == 1 && sent[0].contains("dnd"), sent);
    run.only(&["StatusCycler"]).await?;
    run.set("StatusCycler_phrases", typed("🦀 crabs\nplain words")).await?;
    run.wipe();
    for _ in 0..3 {
        run.host().clock += 700_000;
        run.settle(1).await?;
    }
    let sent = put_status(run);
    run.check("StatusCycler", sent.len() >= 2 && sent[0].contains("crabs") && sent[0].contains("🦀") && sent[1].contains("plain words") && sent.iter().all(|sent| sent.contains("online")), sent);
    run.only(&["StatusPresets"]).await?;
    run.command("status-save", &[("name", typed("Work")), ("status", typed("💼 busy"))]).await?;
    let missing = run.command("status-use", &[("name", typed("play"))]).await?;
    run.command("status-use", &[("name", typed("work"))]).await?;
    let sent = put_status(run);
    run.check("StatusPresets", missing.contains("You have: work") && sent.len() == 1 && sent[0].contains("busy"), (missing, sent));
    run.only(&["CustomStatusTimeouts"]).await?;
    let told = run.command("status-for", &[("minutes", variant("integer", Some(Val::S64(30)))), ("status", typed("lunch"))]).await?;
    let sent = put_status(run);
    run.check("CustomStatusTimeouts", told.contains("<t:") && sent.len() == 1 && sent[0].contains("lunch"), (told, sent));
    run.only(&["ClanSwitcher"]).await?;
    run.set("ClanSwitcher_ids", typed("777000000000000001, 777000000000000002")).await?;
    for _ in 0..3 {
        run.host().clock += 1_900_000;
        run.settle(1).await?;
    }
    let writes: Vec<String> = run.host().writes.iter().filter(|write| write.1 == "/users/@me/clan").map(|write| write.2.clone()).collect();
    run.check("ClanSwitcher", writes.len() >= 2 && writes[0].contains("000001") && writes[1].contains("000002"), writes);

    let frame = json!({"status": "online", "since": 0, "afk": false, "activities": [{"name": "Secret Game", "type": 0}, {"name": "Visual Studio Code", "type": 0}]});
    run.only(&["IgnoreActivities"]).await?;
    run.set("IgnoreActivities_names", typed("secret game")).await?;
    let new = presence(run, &frame).await?;
    run.check("IgnoreActivities", new["activities"] == json!([{"name": "Visual Studio Code", "type": 0}]) && new["status"] == "online", &new);
    run.only(&["RPCEditor"]).await?;
    run.set("RPCEditor_rules", typed("visual studio code=Typing \"things\"")).await?;
    let new = presence(run, &frame).await?;
    run.check("RPCEditor", new["activities"][1]["name"] == "Typing \"things\"", &new);
    run.only(&["CustomRPC"]).await?;
    for (key, value) in [("details", "Line one"), ("app", "123"), ("image", "logo"), ("type", "3")] {
        run.set(&format!("CustomRPC_{key}"), typed(value)).await?;
    }
    let new = presence(run, &frame).await?;
    run.check("CustomRPC", new["activities"][2] == json!({"name": "Phoenix", "type": 3, "details": "Line one", "application_id": "123", "assets": {"large_image": "logo"}}), &new);
    run.only(&["IdleAutoRestart"]).await?;
    presence(run, &json!({"since": NOW + run.store.data().clock, "activities": []})).await?;
    run.settle(1).await?;
    let early = run.host().restarts;
    run.host().clock += 7_300_000;
    run.settle(1).await?;
    let late = run.host().restarts;
    run.settle(2).await?;
    let after = run.host().restarts;
    run.check("IdleAutoRestart", (early, late, after) == (0, 1, 1), (early, late, after));

    run.only(&["ClientTheme"]).await?;
    run.set("ClientTheme_color", typed("#224466")).await?;
    let looks = run.host().looks.clone();
    run.check("ClientTheme", looks.last().is_some_and(|look| look.contains("--bg-primary: #224466")), looks);
    run.only(&["FontLoader"]).await?;
    run.set("FontLoader_main", typed("Comic Sans MS")).await?;
    let looks = run.host().looks.clone();
    run.check("FontLoader", looks == ["set-fonts Comic Sans MS|"], looks);
    run.only(&["QuickThemeSwitcher"]).await?;
    for _ in 0..3 {
        run.event(40_004, variant("press", None)).await?;
    }
    let looks = run.host().looks.clone();
    run.check("QuickThemeSwitcher", looks == ["apply-theme a.css", "apply-theme b.css", "apply-theme a.css"], looks);
    run.only(&["ThemeLibrary"]).await?;
    run.command("themes", &[]).await?;
    let page = run.page();
    run.check("ThemeLibrary: listed", page.contains("Direct by maker") && page.contains("Imported by maker") && !page.contains("Bit by"), &page);
    // The newest button belongs to the last theme, which sets no colors.
    run.click("Apply").await?;
    let good = run.shown("Layout Only sets no colors") && run.host().looks.is_empty();
    run.check("ThemeLibrary: nothing to apply", good, ());
    let tags: Vec<u32> = run.host().nodes.values().filter(|(_, words)| words == "Apply").map(|(tag, _)| *tag).collect();
    run.event(tags[1], variant("press", None)).await?;
    let look = run.host().looks.last().cloned().unwrap_or_default();
    run.check("ThemeLibrary", ["--bg-secondary: #202122", "--text-normal: #fefefe", "--accent-color: #ff0000"].iter().all(|part| look.contains(part)) && !look.contains("00ff00"), look);
    run.only(&["ThemeLibrary"]).await?;
    let good = run.host().live.values().any(|look| look.contains("#202122"));
    run.check("ThemeLibrary: comes back", good, ());

    run.only(&["CustomFolderIcons"]).await?;
    run.set("CustomFolderIcons_icons", typed("games=https://pictures.example/a.png\nnone=https://pictures.example/b.png")).await?;
    let icons: Vec<String> = run.host().live.values().filter(|what| what.starts_with("folder")).cloned().collect();
    run.check("CustomFolderIcons", icons == ["folder 77 https://pictures.example/a.png"], icons);
    run.only(&["ChannelTabs"]).await?;
    run.menu("ChannelTabs", "channel", None, CHANNEL).await?;
    run.click("general").await?;
    let opened = run.host().opened.clone();
    run.check("ChannelTabs", opened == [format!("discord://-/channels/{GUILD}/{CHANNEL}")], opened);
    run.menu("ChannelTabs", "channel", None, CHANNEL).await?;
    run.only(&["RecentDMSwitcher"]).await?;
    run.host().channel = DM;
    run.settle(1).await?;
    run.host().channel = CHANNEL;
    run.settle(1).await?;
    run.event(40_005, variant("press", None)).await?;
    let opened = run.host().opened.clone();
    run.check("RecentDMSwitcher", opened == [format!("discord://-/channels/@me/{DM}")], opened);
    run.only(&["KeepCurrentChannel"]).await?;
    run.host().channel = VOICE;
    run.settle(2).await?;
    let kept = run.host().storage.get("last_place").cloned();
    run.check("KeepCurrentChannel", kept.as_ref().is_some_and(|kept| kept.contains(&VOICE.to_string())), kept);
    run.host().channel = CHANNEL;
    run.only(&["GatewayLogger"]).await?;
    run.emit("GUILD_CREATE", json!({"id": "5", "roles": []})).await?;
    let logs = run.host().logs.clone();
    run.check("GatewayLogger", logs.iter().any(|line| line == "info: GUILD_CREATE"), logs);
    run.only(&[]).await?;
    let logs: Vec<String> = run.host().logs.iter().filter(|line| !line.starts_with("info")).cloned().collect();
    run.check("no warnings", logs.is_empty(), logs);
    Ok(())
}

/// The features of `more.rs`.
async fn more(run: &mut Run) -> Result<()> {
    let at = born(NOW - 90_000);
    let of = |more: Json| message(at, ANN, "x", more);
    run.only(&["WhoReacted"]).await?;
    let none = run.press("WhoReacted", None, of(json!({}))).await?;
    run.press("WhoReacted", None, of(json!({"reactions": [{"count": 2, "emoji": {"id": null, "name": "🦀"}}, {"count": 1, "emoji": {"id": "31", "name": "cat"}}]}))).await?;
    let (page, fetched) = (run.page(), run.host().fetched.clone());
    run.check("WhoReacted", !none && page.contains("🦀  2") && page.contains("Bob") && fetched[0].contains("/reactions/%F0%9F%A6%80?") && fetched[1].contains("/reactions/cat%3A31?"), (page, fetched));
    run.only(&["ImageFilename"]).await?;
    let drawn = run.under("ImageFilename", of(json!({"attachments": [{"filename": "cat.png", "content_type": "image/png"}, {"filename": "a.txt", "content_type": "text/plain"}]}))).await?;
    run.check("ImageFilename", drawn.as_deref() == Some("cat.png"), drawn);
    run.only(&["BetterPollDetails"]).await?;
    let answers = json!([{"answer_id": 1, "poll_media": {"text": "Red"}}, {"answer_id": 2, "poll_media": {"text": "Blue"}}]);
    let drawn = run.under("BetterPollDetails", of(json!({"poll": {"answers": answers, "results": {"answer_counts": [{"id": 1, "count": 2}, {"id": 2, "count": 1}]}}}))).await?;
    run.check("BetterPollDetails", drawn.as_deref() == Some("Red: 2 (67%), Blue: 1 (33%) · 3 votes"), drawn);
    let drawn = run.under("BetterPollDetails", of(json!({"id": "77", "poll": {"answers": answers}}))).await?;
    run.check("BetterPollDetails: no votes", drawn.as_deref() == Some("Red: 0 (0%), Blue: 0 (0%) · 0 votes"), drawn);

    run.only(&["FastDeleteChannels"]).await?;
    run.host().choice = Some(1);
    run.menu("FastDeleteChannels", "channel", None, CHANNEL).await?;
    let spared = run.host().writes.is_empty();
    run.host().choice = Some(0);
    run.menu("FastDeleteChannels", "channel", None, CHANNEL).await?;
    let good = spared && run.wrote("delete", &format!("/channels/{CHANNEL}"), "") && run.host().writes.len() == 1;
    run.check("FastDeleteChannels", good, spared);
    run.only(&["ShowHiddenChannels"]).await?;
    run.menu("ShowHiddenChannels", "guild", None, GUILD).await?;
    let page = run.page();
    run.check("ShowHiddenChannels", page.contains("#secret") && page.contains("(Admin)") && page.contains("plans") && page.contains("2 people or roles") && !page.contains("general"), page);
    run.only(&["ServerCloner"]).await?;
    run.host().choice = Some(1);
    run.menu("ServerCloner", "guild", None, GUILD).await?;
    let spared = run.host().writes.is_empty();
    run.host().choice = Some(0);
    run.menu("ServerCloner", "guild", None, GUILD).await?;
    let writes = run.host().writes.clone();
    let body: Json = writes.first().map_or(Json::Null, |write| serde_json::from_str(&write.2).unwrap());
    let secret = &body["channels"][4];
    let good = writes.len() == 1 && writes[0].1 == "/guilds" && body["roles"][0]["id"] == GUILD.to_string() && body["roles"].as_array().unwrap().len() == 3
        && body["channels"][0]["type"] == 4 && secret["name"] == "secret" && secret["type"] == 0 && secret["permission_overwrites"].as_array().unwrap().len() == 2
        && body["icon"].as_str().unwrap().starts_with("data:image/png;base64,");
    run.check("ServerCloner", spared && good, body);

    run.only(&["InviteDefaults"]).await?;
    run.set("InviteDefaults_hours", variant("number", Some(Val::Float64(12.0)))).await?;
    run.set("InviteDefaults_uses", variant("number", Some(Val::Float64(5.0)))).await?;
    let path = format!("/channels/{CHANNEL}/invites");
    let plain = run.request("post", &path, json!({"max_age": 604_800, "max_uses": 0, "temporary": false})).await?;
    let own = run.request("post", &path, json!({"max_age": 1800, "max_uses": 1})).await?;
    run.check("InviteDefaults", plain == Some(json!({"max_age": 43_200, "max_uses": 5, "temporary": false})) && own == Some(json!({"max_age": 1800, "max_uses": 1})), (plain, own));
    run.only(&["CustomStreamPreview"]).await?;
    let path = "/streams/guild:1:2:3/preview";
    let before = run.request("post", path, json!({"thumbnail": "real"})).await?;
    run.set("CustomStreamPreview_image", typed("https://files.example/me.png")).await?;
    let after = run.request("post", path, json!({"thumbnail": "real"})).await?;
    run.check("CustomStreamPreview", before == Some(json!({"thumbnail": "real"})) && after.as_ref().is_some_and(|after| after["thumbnail"].as_str().unwrap().starts_with("data:image/png;base64,")), before);

    run.only(&["FolderNotificationSettings"]).await?;
    let told = run.command("folder-mute", &[("folder", typed("games")), ("muted", variant("boolean", Some(Val::Bool(true))))]).await?;
    let writes = run.host().writes.clone();
    run.check("FolderNotificationSettings", told == "Muted 1 servers." && writes.len() == 1 && writes[0].1 == "/users/@me/guilds/settings" && writes[0].2 == "{\"guilds\":{\"1\":{\"muted\":true}}}", (told, writes));
    let told = run.command("folder-mute", &[("folder", typed("work")), ("muted", variant("boolean", Some(Val::Bool(true))))]).await?;
    run.check("FolderNotificationSettings: no such folder", told.contains("You have: Games"), told);
    run.only(&["ProfileSets"]).await?;
    run.command("profile-save", &[("name", typed("Work"))]).await?;
    let told = run.command("profile-use", &[("name", typed("work"))]).await?;
    let writes = run.host().writes.clone();
    let good = writes.len() == 2 && writes[0].1 == "/users/@me" && writes[0].2 == "{\"global_name\":\"Ann\"}" && writes[1].1 == "/users/@me/profile" && writes[1].2.contains("hi \\\"there\\\"") && !writes[1].2.contains("accent");
    run.check("ProfileSets", good && told.contains("changed"), writes);

    run.only(&["BetterMutualServers"]).await?;
    run.menu("BetterMutualServers", "user", None, ANN).await?;
    let page = run.page();
    run.click("Open").await?;
    let opened = run.host().opened.clone();
    run.check("BetterMutualServers", page.contains("Rustaceans as Annie, 2 roles, joined ") && opened == [format!("discord://-/channels/{GUILD}")], (page, opened));
    run.only(&["BetterBlockedUsers"]).await?;
    run.command("blocked", &[("search", typed("nobody"))]).await?;
    let none = run.page().contains("0 blocked");
    run.command("blocked", &[]).await?;
    let page = run.page();
    run.click("Unblock").await?;
    let good = none && page.contains("1 blocked") && page.contains("Bob") && run.wrote("delete", &format!("/users/@me/relationships/{BOB}"), "");
    run.check("BetterBlockedUsers", good, page);
    run.only(&["SortFriends"]).await?;
    run.command("friend-requests", &[]).await?;
    let page = run.page();
    run.check("SortFriends", page.contains("From Bob, ") && !page.contains("Ann"), page);
    run.only(&["ImplicitRelationships"]).await?;
    run.command("implicit-friends", &[]).await?;
    let page = run.page();
    run.check("ImplicitRelationships", page.contains("Ann") && !page.contains("Bob"), page);

    run.only(&["Ghosted"]).await?;
    run.host().channel = DM;
    let direct = |ago: u64, who: u64| {
        let mut json = message(born(NOW - ago), who, "?", json!({"channel_id": DM.to_string()}));
        json.as_object_mut().unwrap().remove("guild_id");
        json
    };
    run.emit("MESSAGE_CREATE", direct(3, ANN)).await?;
    let waiting = run.drawn("Ghosted", ANN).await?;
    run.emit("MESSAGE_CREATE", direct(2, ME)).await?;
    let answered = run.drawn("Ghosted", ANN).await?;
    run.host().channel = CHANNEL;
    run.check("Ghosted", waiting.as_deref() == Some(" 👻") && answered.is_none(), (waiting, answered));
    Ok(())
}

/// The settings tabs, which only Legalcord's runtime asks for.
async fn tabs(run: &mut Run) -> Result<()> {
    let title = |run: &mut Run, name: &str| run.host().pages.last() == Some(&format!("tab:{name}"));

    run.only(&["SendTrail"]).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 5000), ME, "regret", json!({}))).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 4000), ME, "see https://a.example/", json!({}))).await?;
    let page = run.tab().await?;
    let good = title(run, "SendTrail") && page.contains("2 sent") && page.contains("regret");
    run.check("SendTrail: tab", good, &page);
    run.click("Links").await?;
    let page = run.page();
    run.check("SendTrail: filter", page.contains("1 shown") && !page.contains("regret"), &page);
    run.click("Everything").await?;
    run.submit("regr").await?;
    run.click("Select Shown").await?;
    let page = run.page();
    run.check("SendTrail: select", page.contains("1 shown") && page.contains("1 selected"), &page);
    run.host().choice = Some(1);
    run.click("Purge All").await?;
    let spared = run.host().writes.is_empty();
    run.host().choice = Some(0);
    run.click("Delete Selected").await?;
    let writes = run.host().writes.clone();
    run.check("SendTrail: delete", spared && writes.len() == 1 && writes[0].1.ends_with(&born(NOW - 5000).to_string()), &writes);
    let page = run.page();
    run.check("SendTrail: after", page.contains("1 sent") && page.contains("0 selected"), &page);

    run.only(&["ProfileSets"]).await?;
    run.host().choice = Some(0);
    run.tab().await?;
    run.fill(0, "Work").await?;
    let page = run.page();
    let good = title(run, "ProfileSets") && page.contains("work: Ann");
    run.check("ProfileSets: save", good, &page);
    run.click("Export All").await?;
    let copied = run.host().copied.pop().unwrap_or_default();
    run.fill(1, &copied.replace("\"work\"", "\"play\"").replace("\"bio\"", "\"token\":1,\"bio\"")).await?;
    run.click("Export All").await?;
    let copied = run.host().copied.pop().unwrap_or_default();
    run.check("ProfileSets: import", copied.contains("\"play\"") && copied.contains("\"work\"") && !copied.contains("token"), &copied);
    run.fill(1, "nonsense").await?;
    let told = run.shown("isn't an exported");
    let seen = run.host().shown.clone();
    run.check("ProfileSets: bad import", told, &seen);
    run.host().writes.clear();
    run.click("Use").await?;
    let good = run.wrote("patch", "/users/@me/profile", "she/they");
    let seen = run.host().writes.clone();
    run.check("ProfileSets: use", good, &seen);

    run.only(&["DiscordHardened"]).await?;
    let embeds = json!({"embeds": [
        {"type": "link", "url": "https://tracker.example/a"}, {"type": "video", "url": "https://www.youtube.com/watch?v=1", "video": {"url": "https://www.youtube.com/embed/1"}},
        {"type": "gifv", "url": "https://tenor.com/view/1", "video": {"url": "https://media.tenor.com/1.mp4"}}, {"type": "rich", "title": "a bot's"}, {"type": "link", "url": "https://notyoutube.com/"}]});
    let count = |json: &Option<Json>| json.as_ref().and_then(|json| json["embeds"].as_array()).map_or(99, Vec::len);
    let left = run.rewritten("MESSAGE_CREATE", message(born(NOW - 60), ANN, "links", embeds.clone())).await?;
    run.check("DiscordHardened: off by itself", count(&left) == 5, &left);
    run.tab().await?;
    run.click("Block Unknown Embeds").await?;
    let left = run.rewritten("MESSAGE_CREATE", message(born(NOW - 61), ANN, "links", embeds.clone())).await?;
    run.check("DiscordHardened: unknown", count(&left) == 3, &left);
    run.click("Block GIF Embeds").await?;
    run.click("Block Video Embeds").await?;
    let left = run.rewritten("MESSAGE_CREATE", message(born(NOW - 62), ANN, "links", embeds.clone())).await?;
    run.check("DiscordHardened: all", count(&left) == 1, &left);
    run.submit("https://tracker.example/x").await?;
    let page = run.page();
    run.check("DiscordHardened: allow", page.contains("tracker.example"), &page);
    let left = run.rewritten("MESSAGE_CREATE", message(born(NOW - 63), ANN, "links", embeds)).await?;
    run.check("DiscordHardened: allowed", count(&left) == 2, &left);
    run.click("Security and logs").await?;
    let page = run.page();
    run.check("DiscordHardened: log", page.contains("Hid an embed from tracker.example"), &page);
    let file = |name: &str| json!({"attachments": [{"id": "1", "filename": name, "size": 1, "url": "https://files.example/x", "proxy_url": "https://files.example/x"}]});
    for (at, (name, warns)) in [("cat.png", None), ("setup.exe", Some("can run a program")), ("cat.png.scr", Some("dressed up")), ("cat\u{202e}gnp.exe", Some("hides"))].into_iter().enumerate() {
        let under = run.under("DiscordHardened", message(born(NOW - 70 - at as u64), ANN, "", file(name))).await?;
        run.check("DiscordHardened: files", warns.map_or(under.is_none(), |warns| under.as_ref().is_some_and(|under| under.contains(warns))), (name, &under));
    }

    run.only(&["OSINTToolkit"]).await?;
    run.tab().await?;
    for (kind, words, want) in [
        ("Invite", "https://discord.gg/crab", "1200 members, 300 online"), ("Invite", "gone", "Discord answered 404"), ("Invite", "a/../b", "isn't an invite"),
        ("Server Widget", "900", "Public voice channels: Lounge"), ("User", &format!("<@{ANN}>"), "Account made"), ("User", "Ann", "which is a number"),
        ("Domain", "https://www.example.com/x", "Registered: 1995-08-14"), ("Domain", "no/thing", "Write a domain"),
    ] {
        run.click(kind).await?;
        run.submit(words).await?;
        let page = run.page();
        run.check("OSINTToolkit", page.contains(want), (kind, words, &page));
    }
    run.click("Discord Status").await?;
    run.click("Check").await?;
    let page = run.page();
    run.check("OSINTToolkit: status", page.contains("API: operational"), &page);

    run.only(&["MutualScanner"]).await?;
    run.tab().await?;
    run.click("Scan Chosen Servers").await?;
    let told = run.shown("Switch on a server");
    let seen = run.host().shown.clone();
    run.check("MutualScanner: none chosen", told, &seen);
    run.click("Rustaceans").await?;
    run.click("Scan Chosen Servers").await?;
    run.settle(2).await?;
    let page = run.page();
    run.check("MutualScanner", page.contains("Cat, friends with Ann") && page.contains("Looked at 1 people") && page.contains("Found (1 of 1"), &page);
    run.click("Scan Chosen Servers").await?;
    run.settle(2).await?;
    let page = run.page();
    run.check("MutualScanner: once each", page.contains("Looked at 0 people"), &page);
    let writes = run.host().writes.clone();
    run.check("MutualScanner: only reads", writes.is_empty(), &writes);
    run.click("Forget Results").await?;
    let page = run.page();
    run.check("MutualScanner: forget", page.contains("Found (0 of 0"), &page);

    run.only(&["PresenceLab"]).await?;
    run.tab().await?;
    run.fill(0, "Night shift").await?;
    run.fill(1, "looked quiet").await?;
    let page = run.page();
    run.check("PresenceLab", page.contains("Night shift: ") && page.contains("looked quiet") && page.contains("1 notes"), &page);
    run.click("Stop").await?;
    let page = run.page();
    run.check("PresenceLab: stop", page.contains("Night shift: ended"), &page);
    run.click("Clear Everything").await?;
    let page = run.page();
    run.check("PresenceLab: clear", !page.contains("Night shift") && page.contains("0 notes"), &page);
    let sent = run.host().writes.len() + run.host().fetched.len();
    run.check("PresenceLab: sends nothing", sent == 0, sent);
    Ok(())
}

/// What needs Legalcord's runtime, and what finds places and people.
async fn native(run: &mut Run) -> Result<()> {
    for (name, want) in [
        ("StreamProofEnhanched", "stream-proof"), ("Title", "title:Legalcord"), ("RamOptimizer", "trim-memory:30"), ("KeyboardSounds", "key-sounds:35"),
        ("Snowfall", "snow:60"), ("CursorBuddy", "buddy:cat"),
    ] {
        run.only(&[name]).await?;
        let holds: Vec<String> = run.host().live.values().filter(|hook| hook.starts_with("hold ")).cloned().collect();
        run.check(name, holds == [format!("hold legalcord:{want}")], &holds);
    }
    run.only(&["Title"]).await?;
    run.set("Title_title", typed("My \u{1F980}: chat")).await?;
    let holds: Vec<String> = run.host().live.values().cloned().collect();
    run.check("Title: changed", holds == ["hold legalcord:title:My \u{1F980}: chat"], &holds);
    run.set("Title_title", typed(" ")).await?;
    let holds: Vec<String> = run.host().live.values().cloned().collect();
    run.check("Title: empty", holds.is_empty(), &holds);
    run.set("Title_title", typed("Legalcord")).await?;
    // Sunbird's own runtime says no, and the plugin says why.
    run.host().plain = true;
    run.only(&["Snowfall"]).await?;
    run.set("Snowfall_flakes", Val::Variant("number".to_owned(), Some(Box::new(Val::Float64(9.0))))).await?;
    let told = run.shown("Discord is started with Legalcord");
    run.host().plain = false;
    run.host().logs.clear();
    run.check("Snowfall: plain Sunbird", told, ());

    run.only(&["Moyai"]).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 50), ANN, "no", json!({}))).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 49), ME, "\u{1F5FF}", json!({}))).await?;
    let quiet = run.host().taken.is_empty();
    run.emit("MESSAGE_CREATE", message(born(NOW - 48), ANN, "\u{1F5FF}\u{1F5FF}", json!({}))).await?;
    let taken = run.host().taken.clone();
    run.check("Moyai", quiet && taken == ["legalcord:play:50:boom"], &taken);
    run.only(&["Animalese"]).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 47), ANN, "Hi: there\n", json!({}))).await?;
    let taken = run.host().taken.clone();
    run.check("Animalese", taken == ["legalcord:play:35:speak:Hi: there"], &taken);

    run.only(&["MusicControls"]).await?;
    let panel = run.host().live.values().any(|hook| hook == "panel");
    for tag in [40_008, 40_009, 40_010] {
        run.event(tag, variant("press", None)).await?;
    }
    let taken = run.host().taken.clone();
    run.check("MusicControls", panel && taken == ["legalcord:media:previous", "legalcord:media:play", "legalcord:media:next"], &taken);
    run.only(&["SteamStatusSync"]).await?;
    for status in ["online", "idle", "idle", "dnd"] {
        presence(run, &json!({"since": 0, "activities": [], "status": status, "afk": false})).await?;
    }
    let taken = run.host().taken.clone();
    run.check("SteamStatusSync", taken == ["online", "away", "busy"].map(|status| format!("legalcord:open:steam://friends/status/{status}")), &taken);

    run.only(&["OpenInApp"]).await?;
    for (at, (words, want)) in [
        ("hear https://open.spotify.com/intl-de/track/4uLU6hMCjMI75M1A2tKUQC?si=1", Some("spotify:track:4uLU6hMCjMI75M1A2tKUQC")),
        ("<https://store.steampowered.com/app/620/Portal_2/>", Some("steam://openurl/https://store.steampowered.com/app/620/Portal_2")),
        ("https://tidal.com/browse/album/123", Some("tidal://album/123")),
        ("https://store.epicgames.com/en-US/p/fortnite", Some("com.epicgames.launcher://store/p/fortnite")),
        ("https://open.spotify.com/user/ann", None), ("https://notspotify.com/track/1", None), ("https://store.steampowered.com/..\\x", None),
    ].into_iter().enumerate() {
        run.host().taken.clear();
        let shows = run.press("OpenInApp", None, message(born(NOW - 100 - at as u64), ANN, words, json!({}))).await?;
        let taken = run.host().taken.clone();
        run.check("OpenInApp", shows == want.is_some() && taken == want.map(|want| format!("legalcord:open:{want}")).into_iter().collect::<Vec<_>>(), (words, shows, &taken));
    }

    run.only(&["ExitSounds"]).await?;
    run.event(40_006, variant("press", None)).await?;
    let outside = run.shown("aren't in a call");
    run.voice(ME, Some(VOICE), json!({})).await?;
    run.set("ExitSounds_sound", typed("77")).await?;
    run.set("ExitSounds_server", typed(&GUILD.to_string())).await?;
    run.event(40_006, variant("press", None)).await?;
    let good = run.wrote("post", &format!("/channels/{VOICE}/send-soundboard-sound"), "\"sound_id\":\"77\"");
    let taken = run.host().taken.clone();
    run.check("ExitSounds", outside && good && taken.len() == 1 && taken[0].contains("leave"), &taken);

    run.only(&["ServerSearch"]).await?;
    run.event(40_007, variant("press", None)).await?;
    let page = run.page();
    run.check("ServerSearch", page.contains("Rustaceans") && !page.contains("general"), &page);
    run.click("Open").await?;
    let opened = run.host().opened.clone();
    run.check("ServerSearch: open", opened == [format!("discord://-/channels/{GUILD}")], &opened);
    run.only(&["CommandPalette"]).await?;
    run.command("palette", &[("search", variant("text", Some(text("a"))))]).await?;
    let page = run.page();
    run.check("CommandPalette", ["Rustaceans", "general · Rustaceans", "Ann", "Mute"].iter().all(|part| page.contains(part)), &page);
    run.click("Deafen").await?;
    let taken = run.host().taken.clone();
    run.check("CommandPalette: voice", taken.len() == 1 && taken[0].contains("deafen"), &taken);
    run.submit("gen").await?;
    let page = run.page();
    run.check("CommandPalette: search again", page.contains("[gen]"), &page);

    run.only(&["FriendTags"]).await?;
    run.menu("FriendTags", "user", None, ANN).await?;
    run.submit("work,  old  friend ,").await?;
    run.command("friend-tags", &[]).await?;
    let page = run.page();
    run.check("FriendTags", page.contains("Ann: work, old friend"), &page);
    run.command("friend-tags", &[("tag", variant("text", Some(text("chess"))))]).await?;
    let page = run.page();
    run.check("FriendTags: none", page.contains("Nobody has such a tag"), &page);

    run.only(&["FollowVoiceUser"]).await?;
    run.settle(3).await?;
    run.voice(ANN, Some(VOICE), json!({})).await?;
    let before = run.host().opened.clone();
    run.voice(ANN, None, json!({})).await?;
    run.menu("FollowVoiceUser", "user", None, ANN).await?;
    run.voice(ANN, Some(VOICE), json!({})).await?;
    run.voice(BOB, Some(VOICE), json!({})).await?;
    let opened = run.host().opened.clone();
    run.check("FollowVoiceUser", before.is_empty() && opened == [format!("discord://-/channels/{GUILD}/{VOICE}")], (&before, &opened));
    Ok(())
}

async fn calls(run: &mut Run) -> Result<()> {
    run.only(&["AutoModBypass"]).await?;
    run.sends("AutoModBypass", "ab <@1> https://a.b/c <:cat:31>d", "\u{1D51E}\u{1D51F} <@1> https://a.b/c <:cat:31>\u{1D521}").await?;
    run.set("AutoModBypass_style", typed("fullWidth")).await?;
    run.sends("AutoModBypass: another style", "Hi!", "\u{FF28}\u{FF49}!").await?;
    run.set("AutoModBypass_style", typed("fraktur")).await?;

    let still = json!({});
    for (name, want) in [("StaffDetector", ["Staff in your call | Ann can", "Staff in your call | Bob can"].as_slice()), ("DetectBlock", &["Blocked | Bob is in your call"])] {
        run.only(&[name]).await?;
        run.emit("READY_SUPPLEMENTAL", json!({"guilds": [{"id": GUILD.to_string(), "voice_states": [{"user_id": BOB.to_string(), "channel_id": VOICE.to_string()}]}]})).await?;
        let quiet = run.host().shown.is_empty();
        run.voice(ME, Some(VOICE), still.clone()).await?;
        run.settle(1).await?;
        run.voice(ANN, Some(VOICE), still.clone()).await?;
        run.voice(CAT, Some(VOICE), still.clone()).await?;
        run.settle(1).await?;
        let shown = run.host().shown.clone();
        let told = want.iter().all(|want| shown.iter().any(|line| line.starts_with(want)));
        // Cat's made-up profile has nothing in it either, so only staff is told apart for them.
        run.check(name, quiet && told && (name == "DetectBlock" || shown.len() == want.len()) && !(name == "DetectBlock" && shown.iter().any(|line| line.contains("Ann"))), &shown);
    }
    run.only(&["DetectBlock"]).await?;
    run.menu("DetectBlock", "user", None, BOB).await?;
    run.menu("DetectBlock", "user", None, ANN).await?;
    let good = run.shown("Bob seems to have blocked you") && run.shown("Ann hasn't blocked you");
    run.check("DetectBlock: from the menu", good, ());

    run.only(&["FakeMuteAndDeafen"]).await?;
    let frame = json!({"guild_id": GUILD.to_string(), "channel_id": VOICE.to_string(), "self_mute": false, "self_deaf": false, "self_video": false});
    let out = sent_voice(run, &frame).await?;
    run.check("FakeMuteAndDeafen: muted", out["self_mute"] == true && out["self_deaf"] == false && out["channel_id"] == frame["channel_id"], &out);
    run.set("FakeMuteAndDeafen_deafen", Val::Variant("switch".to_owned(), Some(Box::new(Val::Bool(true))))).await?;
    let out = sent_voice(run, &frame).await?;
    run.check("FakeMuteAndDeafen: deafened", out["self_mute"] == true && out["self_deaf"] == true, &out);
    let gone = json!({"guild_id": null, "channel_id": null, "self_mute": false, "self_deaf": false});
    let out = sent_voice(run, &gone).await?;
    run.check("FakeMuteAndDeafen: leaving", out == gone, &out);

    run.only(&["RandomVoice"]).await?;
    let none = run.command("random-voice", &[]).await?;
    run.voice(ANN, Some(VOICE), still.clone()).await?;
    run.command("random-voice", &[]).await?;
    let opened = run.host().shown.clone();
    run.check("RandomVoice", none.contains("No call") && opened.iter().any(|line| line.contains("Press Join")), (none, &opened));

    run.only(&["VoiceRejoin"]).await?;
    run.voice(ME, Some(VOICE), still.clone()).await?;
    run.only(&["RandomVoice"]).await?;
    run.only(&["VoiceRejoin"]).await?;
    // Starting it wipes what it showed, so it starts once more in sight.
    run.call("lifecycle", "init", &[], true).await?;
    run.settle(2).await?;
    let back = run.shown("You were in this call");
    run.voice(ME, Some(VOICE), still.clone()).await?;
    run.voice(ME, None, still).await?;
    run.only(&["RandomVoice"]).await?;
    run.only(&["VoiceRejoin"]).await?;
    // Starting it wipes what it showed, so it starts once more in sight.
    run.call("lifecycle", "init", &[], true).await?;
    run.settle(2).await?;
    let quiet = !run.shown("You were in this call");
    run.check("VoiceRejoin", back && quiet, (back, quiet));
    Ok(())
}

/// The voice state that goes out for `frame`.
async fn sent_voice(run: &mut Run, frame: &Json) -> Result<Json> {
    let verdict = run.call("gateway-send-handler", "on-send", &[Val::U32(0), Val::U32(4), text(frame.to_string())], true).await?;
    Ok(if let Val::Variant(_, Some(new)) = verdict { serde_json::from_str(&string(&new)).unwrap() } else { frame.clone() })
}

/// The presence that goes out for `frame`.
async fn presence(run: &mut Run, frame: &Json) -> Result<Json> {
    let verdict = run.call("gateway-send-handler", "on-send", &[Val::U32(0), Val::U32(3), text(frame.to_string())], true).await?;
    Ok(if let Val::Variant(_, Some(new)) = verdict { serde_json::from_str(&string(&new)).unwrap() } else { frame.clone() })
}

/// The newest activity asked of Legalcord: its application, and what it says.
fn shows(run: &mut Run) -> Option<(String, Json)> {
    let ask = run.host().taken.iter().rev().find_map(|ask| ask.strip_prefix("legalcord:activity:").map(str::to_owned))?;
    let (app, activity) = ask.split_once(':')?;
    Some((app.to_owned(), serde_json::from_str(activity).expect("an activity that is JSON")))
}

fn holding(run: &mut Run) -> usize {
    run.host().live.values().filter(|hook| hook.starts_with("hold legalcord:activity:")).count()
}

fn yes(on: bool) -> Val {
    Val::Variant("switch".to_owned(), Some(Box::new(Val::Bool(on))))
}

/// What works with other apps and services.
async fn apps(run: &mut Run) -> Result<()> {
    run.only(&["MusicRichPresence"]).await?;
    run.host().song = "Crab Rave".to_owned();
    run.set("MusicRichPresence_user", typed("ann")).await?;
    let told = run.shown("needs an API key") && run.host().fetched.is_empty();
    run.check("MusicRichPresence: no key", told, ());
    run.set("MusicRichPresence_key", typed("bad")).await?;
    let told = run.shown("Last.fm says: Invalid API key");
    let held = holding(run);
    run.check("MusicRichPresence: bad key", told && held == 0, ());
    run.set("MusicRichPresence_key", typed("k1")).await?;
    let (app, now) = shows(run).unwrap_or_default();
    let good = app == "1108588077900898414" && now["type"] == 2 && now["name"] == "some music" && now["details"] == "Crab Rave" && now["state"] == "Noisestorm" && now["assets"]["large_text"] == "Crab & Co"
        && now["assets"]["large_image"] == "https://lastfm.example/large.png" && now["assets"]["small_image"] == "lastfm-small" && now["state_url"] == "https://www.last.fm/music/Noisestorm" && now["status_display_type"] == 0 && now["buttons"].is_null();
    let held = holding(run);
    run.check("MusicRichPresence", good && held == 1, (&app, &now));
    // The same song isn't told again.
    run.wipe();
    run.settle(5).await?;
    let (asked, taken) = (run.host().fetched.len(), run.host().taken.clone());
    let held = holding(run);
    run.check("MusicRichPresence: once", asked >= 1 && taken.is_empty() && held == 1, (asked, &taken));
    run.set("MusicRichPresence_name", typed("artist-first")).await?;
    run.set("MusicRichPresence_shown", typed("track")).await?;
    run.set("MusicRichPresence_profile", yes(true)).await?;
    run.set("MusicRichPresence_cover", yes(false)).await?;
    let (_, now) = shows(run).unwrap_or_default();
    let good = now["name"] == "Noisestorm - Crab Rave" && now["status_display_type"] == 2 && now["buttons"] == json!([{"label": "Last.fm Profile", "url": "https://www.last.fm/user/ann"}]) && now["assets"]["large_image"] == "lastfm-large" && now["assets"]["small_image"].is_null();
    let held = holding(run);
    run.check("MusicRichPresence: options", good && held == 1, &now);
    run.host().song.clear();
    run.settle(5).await?;
    let held = holding(run);
    run.check("MusicRichPresence: silence", held == 0, ());
    run.host().song = "X".to_owned();
    run.set("MusicRichPresence_cover", yes(true)).await?;
    run.set("MusicRichPresence_service", typed("listenbrainz")).await?;
    let (_, now) = shows(run).unwrap_or_default();
    let good = now["details"].as_str().is_some_and(|title| title.starts_with('X') && title.chars().count() > 1) && now["assets"]["large_image"] == "https://covers.example/1.jpg" && now["details_url"] == "https://listenbrainz.org/track/rec-1";
    run.check("MusicRichPresence: ListenBrainz", good, &now);
    run.host().plain = true;
    run.set("MusicRichPresence_name", typed("service")).await?;
    let told = run.shown("needs Discord started with Legalcord");
    run.host().plain = false;
    run.check("MusicRichPresence: plain Sunbird", told, ());

    run.only(&["RichPresence"]).await?;
    run.host().song = "Crab Rave".to_owned();
    run.set("RichPresence_user", typed("ann")).await?;
    let (app, now) = shows(run).unwrap_or_default();
    run.check("RichPresence: stats.fm", app == "1325126169179197500" && now["details"] == "Crab Rave" && now["assets"]["large_image"] == "https://sfm.example/a.png" && now["buttons"][0]["url"] == "https://stats.fm/track/77", &now);
    run.set("RichPresence_secret", typed("s3cret")).await?;
    for (service, server, user, app, details, state) in [
        ("jellyfin", "https://jelly.example/", "u1", "1381368130164625469", "Crabs", "S01E02 - Pilot"),
        ("plex", "https://plex.example", "Ann", "1571314810077843628", "Crab Film", "(2020)"),
        ("navidrome", "navi.example", "ann", "1470554657506984069", "Shell", "The Crabs"),
        ("audiobookshelf", "https://abs.example", "ann", "1381423044907503636", "Moby Crab", "Sea Tales \u{2022} H. Shell"),
        ("gensokyo", "", "ann", "1253772057926303804", "Bad Crab", "ZUN"),
        ("tosu", "", "ann", "367827983903490050", "Camellia - Crab [Hard]", "+HD | 98.76% | 321x | 88pp"),
    ] {
        run.set("RichPresence_server", typed(server)).await?;
        run.set("RichPresence_user", typed(user)).await?;
        run.wipe();
        run.set("RichPresence_service", typed(service)).await?;
        let (shown, now) = shows(run).unwrap_or_default();
        let public = !run.host().taken.iter().any(|ask| ask.contains("s3cret") || (!server.is_empty() && ask.contains(server.trim_start_matches("https://").trim_end_matches('/'))));
        let held = holding(run);
        run.check(&format!("RichPresence: {service}"), shown == app && now["details"] == details && now["state"] == state && public && held == 1, (&shown, &now));
        let asks = run.host().asks.join("\n");
        run.check(&format!("RichPresence: {service}, the way in"), match service {
            "jellyfin" => asks.contains("Authorization: MediaBrowser Token=\"s3cret\""),
            "plex" => asks.contains("X-Plex-Token: s3cret"),
            "navidrome" => !asks.contains("s3cret") && asks.contains("&t="),
            "audiobookshelf" => asks.contains("Authorization: Bearer abs-token"),
            _ => !asks.contains("s3cret"),
        }, &asks);
    }
    run.set("RichPresence_server", typed("https://jelly.example")).await?;
    run.set("RichPresence_user", typed("u1")).await?;
    run.set("RichPresence_service", typed("jellyfin")).await?;
    run.set("RichPresence_servercover", yes(true)).await?;
    let (_, now) = shows(run).unwrap_or_default();
    let length = now["timestamps"]["end"].as_u64().zip(now["timestamps"]["start"].as_u64()).map(|(end, start)| end - start);
    run.check("RichPresence: cover", now["assets"]["large_image"] == "https://jelly.example/Items/8/Images/Primary" && length == Some(1_200_000), &now);
    run.set("RichPresence_private", yes(true)).await?;
    let (_, now) = shows(run).unwrap_or_default();
    run.check("RichPresence: private", now["details"] == "Watching something" && now["state"].is_null() && !now.to_string().contains("Crabs"), &now);
    run.set("RichPresence_server", typed("http://navi.example")).await?;
    run.set("RichPresence_service", typed("navidrome")).await?;
    run.settle(5).await?;
    let told = run.shown("must start with https://");
    let held = holding(run);
    run.check("RichPresence: safe address", told && held == 0, ());

    run.only(&["TriviaAI"]).await?;
    let question = message(born(NOW - 90), ANN, "What is the capital of \"France\"?", json!({"attachments": [{"id": "1", "filename": "a.png", "content_type": "image/png", "url": "https://cdn.discordapp.com/a.png"}]}));
    run.press("TriviaAI", None, question.clone()).await?;
    let told = run.shown("options first") && run.host().fetched.is_empty();
    run.check("TriviaAI: no key", told, ());
    run.set("TriviaAI_key", typed("ai-key")).await?;
    run.set("TriviaAI_endpoint", typed("http://ai.example/v1/chat/completions")).await?;
    run.press("TriviaAI", None, question.clone()).await?;
    let told = run.shown("must start with https://") && run.host().fetched.is_empty();
    run.check("TriviaAI: safe address", told, ());
    run.set("TriviaAI_endpoint", typed("https://ai.example/v1/chat/completions")).await?;
    run.press("TriviaAI", None, question.clone()).await?;
    let ask = run.host().asks.last().cloned().unwrap_or_default();
    let body: Json = serde_json::from_str(ask.lines().last().unwrap_or_default()).unwrap_or_default();
    let quiet = run.host().writes.is_empty() && run.host().composer == "Paris";
    run.check("TriviaAI", quiet && ask.contains("Authorization: Bearer ai-key") && body["messages"][1] == json!({"role": "user", "content": "What is the capital of \"France\"?"}) && body["messages"][0]["role"] == "system", &ask);
    run.set("TriviaAI_mode", typed("reply")).await?;
    run.set("TriviaAI_images", yes(true)).await?;
    run.set("TriviaAI_names", yes(true)).await?;
    run.press("TriviaAI", None, question.clone()).await?;
    let body: Json = run.host().asks.last().and_then(|ask| serde_json::from_str(ask.lines().last()?).ok()).unwrap_or_default();
    let sent = run.wrote("post", &format!("/channels/{CHANNEL}/messages"), "\"content\":\"Paris\"");
    run.check("TriviaAI: reply, with pictures", sent && body["messages"][1]["content"][0]["text"] == "Ann: What is the capital of \"France\"?" && body["messages"][1]["content"][1]["image_url"]["url"] == "https://cdn.discordapp.com/a.png", &body);
    run.set("TriviaAI_endpoint", typed("https://ai.example/broken")).await?;
    run.press("TriviaAI", None, question).await?;
    let told = run.shown("The AI gave no answer: Slow down");
    run.check("TriviaAI: refused", told, ());

    run.only(&["BadgeSelector"]).await?;
    let hooked = run.asked("intercept-responses");
    let profile = json!({"user": {"id": ANN.to_string()}, "badges": [{"id": "early_supporter", "description": "Early Supporter", "icon": "real"}], "bio": "hi"});
    let same = worn(run, &profile).await?;
    run.menu("BadgeSelector", "user", None, ANN).await?;
    run.click("Discord Staff").await?;
    run.click("Early Supporter").await?;
    let both = worn(run, &profile).await?.unwrap_or_default();
    run.click("Hide the badges they really have").await?;
    let made = worn(run, &profile).await?.unwrap_or_default();
    let ids = |json: &Json| json["badges"].as_array().into_iter().flatten().map(|badge| (badge["id"].clone(), badge["icon"].clone())).collect::<Vec<_>>();
    let staff = (json!("staff"), json!("5e74e9b61934fc1f67c65515d1f7e60d"));
    let good = same.is_none() && ids(&both) == [(json!("early_supporter"), json!("real")), staff.clone()] && ids(&made) == [staff, (json!("early_supporter"), json!("7060786766c9c840eb3019e725d2b358"))] && made["bio"] == "hi";
    run.check("BadgeSelector", hooked && good, (&same, &both, &made));
    run.click("Reset").await?;
    let back = worn(run, &profile).await?;
    let quiet = run.host().writes.is_empty();
    run.check("BadgeSelector: reset", back.is_none() && quiet, &back);

    run.only(&["MoreStickers"]).await?;
    let wrong = run.command("sticker-add", &[("link", variant("text", Some(text("https://evil.example/1"))))]).await?;
    let none = run.command("sticker-add", &[("link", variant("text", Some(text("https://store.line.me/stickershop/product/5/en"))))]).await?;
    let link = "https://store.line.me/stickershop/product/1252985/en?from=sticker";
    let added = run.command("sticker-add", &[("link", variant("text", Some(text(link))))]).await?;
    let twice = run.command("sticker-add", &[("link", variant("text", Some(text("1252985"))))]).await?;
    run.check("MoreStickers: adding", wrong.starts_with("Give a link") && none.contains("no stickers") && added.starts_with("Added Pop & Pipi with 2 stickers") && twice.contains("already"), (&wrong, &none, &added, &twice));
    run.command("stickers", &[]).await?;
    let page = run.page();
    let pictures = page.contains("Pop & Pipi") && page.contains("/sticker/11/android/sticker.png") && page.contains("/sticker/12/android/sticker.png");
    run.click("Send").await?;
    let asks = run.host().fetched.clone();
    let sent = run.wrote("post", &format!("/channels/{CHANNEL}/messages"), "up/loaded");
    run.check("MoreStickers", pictures && sent && asks.iter().any(|ask| ask == "put https://uploads.example/slot"), (&page, &asks));
    run.command("stickers", &[]).await?;
    run.click("Remove Pack").await?;
    let page = run.page();
    run.check("MoreStickers: removing", page.contains("No packs yet"), &page);

    run.only(&["OpenInMpv"]).await?;
    let clip = "https://cdn.discordapp.com/attachments/1/2/clip.mp4?ex=1&is=2";
    for (more, want) in [
        (json!({"attachments": [{"id": "1", "filename": "clip.mp4", "content_type": "video/mp4", "url": clip}]}), Some(clip)),
        (json!({"embeds": [{"video": {"url": "https://site.example/a.mp4", "proxy_url": "https://images-ext-1.discordapp.net/external/x/a.mp4"}}]}), Some("https://images-ext-1.discordapp.net/external/x/a.mp4")),
        (json!({"attachments": [{"id": "1", "filename": "a.png", "content_type": "image/png", "url": "https://cdn.discordapp.com/a.png"}]}), None),
        (json!({"attachments": [{"id": "1", "filename": "a.mp4", "content_type": "video/mp4", "url": "https://evil.example/a.mp4"}]}), None),
    ] {
        run.host().taken.clear();
        let shown = run.press("OpenInMpv", None, message(born(NOW - 80), ANN, "look", more.clone())).await?;
        let taken = run.host().taken.clone();
        run.check("OpenInMpv", shown == want.is_some() && taken == want.map(|want| format!("legalcord:mpv:{want}")).into_iter().collect::<Vec<_>>(), (&more, shown, &taken));
    }

    run.only(&["PrivateSearchBrowser"]).await?;
    run.command("private-search", &[]).await?;
    run.set("PrivateSearchBrowser_engine", typed("degoog")).await?;
    run.set("PrivateSearchBrowser_browser", typed("firefox")).await?;
    run.command("private-search", &[]).await?;
    let taken = run.host().taken.clone();
    run.check("PrivateSearchBrowser", taken == ["legalcord:private:edge:qwant", "legalcord:private:firefox:degoog"], &taken);

    run.only(&["FileUpload"]).await?;
    let sheet = message(born(NOW - 79), ANN, "", json!({"attachments": [{"id": "1", "filename": "a\"b.txt", "content_type": "text/plain", "url": "https://cdn.discordapp.com/notes.txt"}]}));
    let bare = run.press("FileUpload", None, message(born(NOW - 78), ANN, "x", json!({}))).await?;
    run.press("FileUpload", None, sheet.clone()).await?;
    let (ask, copied) = (run.host().asks.last().cloned().unwrap_or_default(), run.host().copied.clone());
    let good = ask.starts_with("https://litterbox.catbox.moe/") && ask.contains("name=\"time\"\r\n\r\n1h\r\n") && ask.contains("filename=\"ab.txt\"") && copied == ["https://files.example/x.txt"];
    run.check("FileUpload", !bare && good, (&ask, &copied));
    run.set("FileUpload_service", typed("zipline")).await?;
    run.wipe();
    run.press("FileUpload", None, sheet.clone()).await?;
    let told = run.shown("token or key") && run.host().asks.iter().all(|ask| !ask.contains("form-data"));
    run.check("FileUpload: no key", told, ());
    run.set("FileUpload_key", typed("zk")).await?;
    run.set("FileUpload_server", typed("zip.example/")).await?;
    run.set("FileUpload_insert", yes(true)).await?;
    run.press("FileUpload", None, sheet).await?;
    let ask = run.host().asks.last().cloned().unwrap_or_default();
    let put = run.host().composer == "https://zip.example/u/x.txt";
    run.check("FileUpload: Zipline", put && ask.starts_with("https://zip.example/api/upload\n") && ask.contains("Authorization: zk"), &ask);

    run.only(&["VoiceMessageTranscriber"]).await?;
    let spoken = message(born(NOW - 77), ANN, "", json!({"attachments": [{"id": "1", "filename": "voice-message.ogg", "content_type": "audio/ogg", "url": "https://cdn.discordapp.com/notes.txt"}]}));
    run.press("VoiceMessageTranscriber", None, spoken.clone()).await?;
    let told = run.shown("options first") && run.host().fetched.is_empty();
    run.check("VoiceMessageTranscriber: no key", told, ());
    run.set("VoiceMessageTranscriber_endpoint", typed("http://ai.example/v1")).await?;
    run.press("VoiceMessageTranscriber", None, spoken.clone()).await?;
    let told = run.shown("must start with https://") && run.host().fetched.is_empty();
    run.check("VoiceMessageTranscriber: safe address", told, ());
    run.set("VoiceMessageTranscriber_endpoint", typed("http://127.0.0.1:8080/inference")).await?;
    run.press("VoiceMessageTranscriber", None, spoken.clone()).await?;
    let ask = run.host().asks.last().cloned().unwrap_or_default();
    let drawn = run.under("VoiceMessageTranscriber", spoken).await?.unwrap_or_default();
    run.check("VoiceMessageTranscriber", ask.contains("name=\"model\"\r\n\r\nwhisper-1") && !ask.contains("Authorization") && drawn.contains("hello there"), (&ask, &drawn));

    run.only(&["FlattenCopyServerInfo"]).await?;
    for child in 0..5 {
        run.menu("FlattenCopyServerInfo", "guild", Some(child), GUILD).await?;
    }
    let copied = run.host().copied.clone();
    run.check("FlattenCopyServerInfo", copied.first().is_some_and(|name| name == "Rustaceans") && copied.iter().any(|copied| copied.starts_with("https://cdn.discordapp.com/icons/")) && copied.last().is_some_and(|count| count == "1200"), &copied);

    run.only(&["VoiceButtons"]).await?;
    run.menu("VoiceButtons", "user", Some(1), ANN).await?;
    let told = run.shown("aren't in a server's voice channel") && run.host().writes.is_empty();
    run.check("VoiceButtons: not in a call", told, ());
    run.voice(ANN, Some(VOICE), json!({})).await?;
    run.menu("VoiceButtons", "user", Some(3), ANN).await?;
    let writes = run.host().writes.clone();
    run.check("VoiceButtons", writes == [("patch".to_owned(), format!("/guilds/{GUILD}/members/{ANN}"), "{\"deaf\":true}".to_owned())], &writes);

    run.only(&["NoRPC"]).await?;
    let frame = json!({"status": "online", "since": 0, "afk": false, "activities": [{"name": "Custom Status", "type": 4, "state": "hi"}, {"name": "Game", "type": 0, "application_id": "123"}, {"name": "Spotify", "type": 2, "id": "spotify:1"}]});
    let new = presence(run, &frame).await?;
    let names: Vec<&Json> = new["activities"].as_array().into_iter().flatten().map(|activity| &activity["name"]).collect();
    run.check("NoRPC", names == ["Custom Status", "Spotify"], &new);

    run.only(&["GpuBinder"]).await?;
    let quiet = run.host().taken.is_empty();
    run.set("GpuBinder_card", typed("high")).await?;
    let taken = run.host().taken.clone();
    run.check("GpuBinder", quiet && taken.last().is_some_and(|ask| ask == "legalcord:gpu:high"), &taken);

    run.only(&["DiscordCleaner"]).await?;
    let quiet = run.host().taken.is_empty();
    run.command("clean-logs", &[]).await?;
    let taken = run.host().taken.clone();
    run.check("DiscordCleaner", quiet && taken == ["legalcord:clean-logs"], &taken);

    run.only(&["ClientIcon"]).await?;
    let none = run.host().live.values().all(|hook| !hook.contains("legalcord:icon"));
    run.set("ClientIcon_file", typed("\"C:\\Pictures\\my.ico\"")).await?;
    let held = run.host().live.values().any(|hook| hook == "hold legalcord:icon:C:\\Pictures\\my.ico");
    run.check("ClientIcon", none && held, ());

    run.only(&["XSOverlay"]).await?;
    let direct = |at: u64, who: u64, words: &str| message(born(NOW - at), who, words, json!({"channel_id": DM.to_string(), "guild_id": null}));
    run.emit("MESSAGE_CREATE", direct(70, ME, "mine")).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 69), ANN, "just talk", json!({}))).await?;
    let quiet = run.host().taken.is_empty();
    run.emit("MESSAGE_CREATE", direct(68, ANN, "say \"hi\"")).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 67), BOB, "you there", json!({"mentions": [{"id": ME.to_string()}]}))).await?;
    let notices: Vec<Json> = run.host().taken.iter().filter_map(|ask| serde_json::from_str(ask.strip_prefix("legalcord:xsoverlay:")?).ok()).collect();
    let good = notices.len() == 2 && notices[0]["title"] == "Ann" && notices[0]["content"] == "say \"hi\"" && notices[0]["volume"] == 0.2 && notices[1]["title"] == "Bob (Rustaceans, #general)";
    run.check("XSOverlay", quiet && good, &notices);
    run.host().taken.clear();
    let ring = |who: &[u64]| json!({"channel_id": DM.to_string(), "message_id": "1", "ringing": who.iter().map(u64::to_string).collect::<Vec<_>>()});
    run.emit("CALL_CREATE", ring(&[ME])).await?;
    run.emit("CALL_UPDATE", ring(&[ME])).await?;
    run.emit("CALL_UPDATE", ring(&[])).await?;
    let taken = run.host().taken.clone();
    run.check("XSOverlay: calls", taken.len() == 1 && taken[0].contains("Incoming call"), &taken);
    Ok(())
}

/// `profile` as the plugin hands it to Discord, if it changes it.
async fn worn(run: &mut Run, profile: &Json) -> Result<Option<Json>> {
    let (body, _) = run.json("body", profile.clone())?;
    let answer = run.call("discord-write-handler", "on-response", &[Val::U32(7), request("get", "/users/1/profile"), Val::U16(200), body], true).await?;
    Ok(if let Val::Option(Some(answer)) = answer { serde_json::from_str(&string(field(&answer, "body"))).ok() } else { None })
}

fn words(value: &str) -> Val {
    variant("text", Some(text(value)))
}

/// What changes servers, channels and people before Discord takes them in, and the newest pages.
async fn last(run: &mut Run) -> Result<()> {
    let channel = |more: Json| {
        let mut json = json!({"id": "555000000000000071", "guild_id": GUILD.to_string(), "type": 0, "name": "general", "flags": 0, "permission_overwrites": []});
        for (key, value) in more.as_object().cloned().unwrap_or_default() {
            json[&key] = value;
        }
        json
    };
    let guild = |more: Json| {
        let mut json = json!({"id": GUILD.to_string(), "properties": {"name": "Rustaceans", "owner_id": ME.to_string(), "mfa_level": 1, "features": ["COMMUNITY", "PARTNERED"]}, "channels": [], "roles": []});
        for (key, value) in more.as_object().cloned().unwrap_or_default() {
            json[&key] = value;
        }
        json
    };

    run.only(&["CleanChannelName"]).await?;
    let new = run.rewritten("CHANNEL_CREATE", channel(json!({"name": "\u{1f4ac}\u{30fb}chat"}))).await?.unwrap();
    let ready = run.rewritten("READY", json!({"guilds": [guild(json!({"channels": [channel(json!({"name": "\u{1f4ac}\u{30fb}chat"}))]}))]})).await?.unwrap();
    let part = run.rewritten("READY", json!({"guilds": [guild(json!({"partial_updates": {"channels": [channel(json!({"name": "\u{1f4ac}\u{30fb}chat"}))]}}))]})).await?.unwrap();
    run.check("CleanChannelName", new["name"] == "chat" && ready["guilds"][0]["channels"][0]["name"] == "chat" && part["guilds"][0]["partial_updates"]["channels"][0]["name"] == "chat", (&new, &ready, &part));
    run.menu("CleanChannelName", "channel", None, 555_000_000_000_000_071).await?;
    let same = run.rewritten("CHANNEL_UPDATE", channel(json!({"name": "\u{1f4ac}\u{30fb}chat"}))).await?.unwrap();
    run.check("CleanChannelName: left alone", same["name"] == "\u{1f4ac}\u{30fb}chat", &same);
    run.wipe();
    run.set("CleanChannelName_real", yes(true)).await?;
    let given = run.host().enqueued.clone();
    let real = run.rewritten("CHANNEL_UPDATE", channel(json!({"id": "72", "name": "\u{1f4ac}\u{30fb}chat"}))).await?.unwrap();
    run.check("CleanChannelName: as it was", given.len() >= 4 && given.iter().all(|(event, json)| event == "CHANNEL_UPDATE" && json.contains("guild_id")) && real["name"] == "\u{1f4ac}\u{30fb}chat", &given);

    run.only(&["ShowResourceChannels"]).await?;
    let new = run.rewritten("CHANNEL_CREATE", channel(json!({"flags": 130}))).await?.unwrap();
    run.check("ShowResourceChannels", new["flags"] == 2, &new);

    run.only(&["OverrideForumDefaults"]).await?;
    run.set("OverrideForumDefaults_layout", typed("2")).await?;
    let new = run.rewritten("CHANNEL_CREATE", channel(json!({"type": 15, "default_forum_layout": 0}))).await?.unwrap();
    let other = run.rewritten("CHANNEL_CREATE", channel(json!({}))).await?.unwrap();
    run.check("OverrideForumDefaults", new["default_forum_layout"] == 2 && new["default_sort_order"] == 0 && other["default_forum_layout"].is_null(), (&new, &other));

    run.only(&["NoPushToTalk"]).await?;
    let rule = json!([{"id": "1", "type": 0, "allow": "0", "deny": "33555456"}]);
    let new = run.rewritten("GUILD_CREATE", guild(json!({"channels": [channel(json!({"type": 2, "permission_overwrites": rule}))], "roles": [{"id": "1", "permissions": "1024"}]}))).await?.unwrap();
    let role = run.rewritten("GUILD_ROLE_UPDATE", json!({"guild_id": GUILD.to_string(), "role": {"id": "1", "permissions": "1024"}})).await?.unwrap();
    run.check("NoPushToTalk", new["channels"][0]["permission_overwrites"][0]["deny"] == "1024" && new["roles"][0]["permissions"] == "33555456" && role["role"]["permissions"] == "33555456", (&new, &role));

    run.only(&["HideModeratorTwoFactor"]).await?;
    let new = run.rewritten("GUILD_CREATE", guild(json!({}))).await?.unwrap();
    run.check("HideModeratorTwoFactor", new["properties"]["mfa_level"] == 0, &new);

    run.only(&["ServerBadges"]).await?;
    let same = run.rewritten("GUILD_CREATE", guild(json!({}))).await?.unwrap();
    // The made-up server is Ann's.
    run.menu("ServerBadges", "guild", Some(1), GUILD).await?;
    let told = run.shown("Only a server you own");
    run.check("ServerBadges: not yours", told && same["properties"]["features"] == json!(["COMMUNITY", "PARTNERED"]), &same);
    run.host().storage.insert("server_badges".to_owned(), format!("{{\"{GUILD}\":1}}"));
    let new = run.rewritten("GUILD_CREATE", guild(json!({}))).await?.unwrap();
    run.check("ServerBadges", new["properties"]["features"] == json!(["COMMUNITY", "VERIFIED"]), &new);

    run.only(&["HideServers"]).await?;
    run.menu("HideServers", "guild", None, GUILD).await?;
    let gone = run.host().enqueued.clone();
    let new = run.rewritten("READY", json!({"guilds": [{"id": "5"}, guild(json!({}))], "merged_members": [["five"], ["crabs"]]})).await?.unwrap();
    let dropped = run.rewritten("GUILD_CREATE", guild(json!({}))).await?.is_none();
    run.check("HideServers", gone == [("GUILD_DELETE".to_owned(), format!("{{\"id\":\"{GUILD}\"}}"))] && new == json!({"guilds": [{"id": "5"}], "merged_members": [["five"]]}) && dropped, (&gone, &new));
    run.command("hidden-servers", &[]).await?;
    let page = run.page();
    run.click("Show").await?;
    let back = run.rewritten("GUILD_CREATE", guild(json!({}))).await?.is_some();
    run.check("HideServers: back", page.contains("Rustaceans") && back, &page);

    run.only(&["NoNitroUpsell"]).await?;
    let ready = run.rewritten("READY", json!({"user": {"id": ME.to_string(), "premium_type": 0}})).await?.unwrap();
    let new = run.rewritten("USER_UPDATE", json!({"id": ME.to_string(), "premium_type": 0})).await?.unwrap();
    run.check("NoNitroUpsell", ready["user"]["premium_type"] == 2 && new["premium_type"] == 2, (&ready, &new));

    let playing = json!({"user": {"id": ANN.to_string()}, "activities": [{"type": 2, "name": "Spotify", "details": "Crab Rave"}, {"type": 0, "name": "Game"}, {"type": 4, "name": "Custom Status"}]});
    let listed = json!({"guild_id": GUILD.to_string(), "ops": [{"op": "SYNC", "items": [{"group": {"id": "online"}}, {"member": {"user": {"id": ANN.to_string()}, "presence": playing}}]}, {"op": "UPDATE", "item": {"member": {"presence": playing}}}]});
    run.only(&["ShowSongName"]).await?;
    let new = run.rewritten("PRESENCE_UPDATE", playing.clone()).await?.unwrap();
    let list = run.rewritten("GUILD_MEMBER_LIST_UPDATE", listed.clone()).await?.unwrap();
    let good = |presence: &Json| presence["activities"][0]["status_display_type"] == 2 && presence["activities"][1]["status_display_type"].is_null();
    run.check("ShowSongName", good(&new) && good(&list["ops"][0]["items"][1]["member"]["presence"]) && good(&list["ops"][1]["item"]["member"]["presence"]), (&new, &list));

    run.only(&["BetterActivities"]).await?;
    run.emit("GUILD_MEMBER_LIST_UPDATE", listed).await?;
    let drawn = run.drawn("BetterActivities", ANN).await?.unwrap_or_default();
    run.emit("PRESENCE_UPDATE", json!({"user": {"id": ANN.to_string()}, "activities": []})).await?;
    let none = run.drawn("BetterActivities", ANN).await?;
    run.check("BetterActivities", drawn.contains("\u{1f3a7}\u{1f3ae}") && none.is_none(), (&drawn, &none));

    run.only(&["DisableCameras"]).await?;
    let voice = |user: u64| json!({"user_id": user.to_string(), "channel_id": VOICE.to_string(), "self_video": true});
    let (ann, me) = (run.rewritten("VOICE_STATE_UPDATE", voice(ANN)).await?.unwrap(), run.rewritten("VOICE_STATE_UPDATE", voice(ME)).await?.unwrap());
    run.set("DisableCameras_show", yes(true)).await?;
    let seen = run.rewritten("VOICE_STATE_UPDATE", voice(ANN)).await?.unwrap();
    run.check("DisableCameras", ann["self_video"] == false && me["self_video"] == true && seen["self_video"] == true, (&ann, &me, &seen));

    let picture = json!({"embeds": [{"type": "image", "url": "https://a.example/b.png"}], "attachments": [{"id": "1", "filename": "a.png", "content_type": "image/png", "url": "https://cdn.discordapp.com/a.png", "proxy_url": "https://media.discordapp.net/a.png"}]});
    run.only(&["ImageLink"]).await?;
    let new = run.rewritten("MESSAGE_CREATE", message(born(NOW - 60), ANN, "https://a.example/b.png", picture.clone())).await?.unwrap();
    let talk = run.rewritten("MESSAGE_CREATE", message(born(NOW - 59), ANN, "see https://a.example/b.png", picture.clone())).await?.unwrap();
    run.check("ImageLink", new["content"] == "https://a.example/b.png\u{200b}" && talk["content"] == "see https://a.example/b.png", (&new, &talk));
    run.only(&["FixImagesQuality"]).await?;
    let new = run.rewritten("MESSAGE_CREATE", message(born(NOW - 58), ANN, "", picture.clone())).await?.unwrap();
    run.check("FixImagesQuality", new["attachments"][0]["proxy_url"] == "https://cdn.discordapp.com/a.png", &new);

    run.only(&["BetterForwards"]).await?;
    run.host().choice = Some(0);
    run.press("BetterForwards", None, message(born(NOW - 57), ANN, "one\ntwo", picture)).await?;
    let copied = run.host().copied.clone();
    run.host().choice = Some(1);
    run.press("BetterForwards", None, message(born(NOW - 56), ANN, "three", json!({}))).await?;
    let sent = run.wrote("post", &format!("/channels/{DM}/messages"), "> three");
    run.host().choice = None;
    let seen = (run.host().writes.clone(), run.host().shown.clone(), run.host().asked.clone());
    run.check("BetterForwards", sent && copied == [format!("> *Forwarded from <#{CHANNEL}>*\n> one\n> two\n> Attachments:\n> https://cdn.discordapp.com/a.png")], (&copied, &seen));

    run.only(&["PictureInPicture"]).await?;
    let clip = "https://cdn.discordapp.com/attachments/1/2/clip.mp4";
    let shown = run.press("PictureInPicture", None, message(born(NOW - 55), ANN, "", json!({"attachments": [{"id": "1", "filename": "clip.mp4", "content_type": "video/mp4", "url": clip}]}))).await?;
    let none = run.press("PictureInPicture", None, message(born(NOW - 54), ANN, "hi", json!({}))).await?;
    let taken = run.host().taken.clone();
    run.check("PictureInPicture", shown && !none && taken == [format!("legalcord:pip:{clip}")], &taken);

    run.only(&["Dragify"]).await?;
    run.menu("Dragify", "user", None, ANN).await?;
    run.menu("Dragify", "channel", None, CHANNEL).await?;
    let put = run.host().composer.clone();
    run.check("Dragify", put == format!("<@{ANN}> <#{CHANNEL}> "), &put);
    run.menu("Dragify", "guild", None, GUILD).await?;
    let writes = run.host().writes.clone();
    run.check("Dragify: invite", writes.len() == 1 && writes[0].1 == "/channels/51/invites" && writes[0].2.contains("\"max_age\":86400"), &writes);

    run.only(&["BetterRoleDot"]).await?;
    run.menu("BetterRoleDot", "user", None, CAT).await?;
    let told = run.shown("no colored role");
    run.check("BetterRoleDot: no color", told, ());

    run.only(&["USRBG"]).await?;
    run.menu("USRBG", "user", None, BOB).await?;
    let told = run.shown("no USRBG banner");
    run.menu("USRBG", "user", None, ANN).await?;
    let page = run.page();
    run.check("USRBG", told && page.contains(&format!("https://pic.example/usrbg/v2/{ANN}?e1")), &page);

    run.only(&["SidebarChat"]).await?;
    run.menu("SidebarChat", "channel", None, CHANNEL).await?;
    let before = run.page();
    run.emit("MESSAGE_CREATE", message(born(NOW - 53), BOB, "just now", json!({}))).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 52), BOB, "elsewhere", json!({"channel_id": DM.to_string()}))).await?;
    let after = run.page();
    run.event(41_001, variant("submit", Some(text("hello there")))).await?;
    let sent = run.wrote("post", &format!("/channels/{CHANNEL}/messages"), "\"content\":\"hello there\"");
    run.check("SidebarChat", before.contains("Ann: newest") && after.contains("Bob: just now") && !after.contains("elsewhere") && sent, (&before, &after));

    run.only(&["IllegalcordDynamicIsland"]).await?;
    run.voice(ME, Some(VOICE), json!({})).await?;
    run.emit("MESSAGE_CREATE", message(born(NOW - 51), ANN, "psst", json!({"mentions": [{"id": ME.to_string()}]}))).await?;
    let page = run.page();
    run.event(41_006, variant("press", None)).await?;
    let taken = run.host().taken.clone();
    run.check("IllegalcordDynamicIsland", page.contains("Lounge, 1 here") && page.contains("Ann: psst") && taken == ["legalcord:media:play"], (&page, &taken));
    run.voice(ME, None, json!({})).await?;

    run.only(&["DraftNavigator"]).await?;
    run.host().composer = "half a thought".to_owned();
    run.settle(8).await?;
    run.command("drafts", &[]).await?;
    let page = run.page();
    run.host().composer.clear();
    run.settle(8).await?;
    run.command("drafts", &[]).await?;
    let empty = run.host().nodes.values().rev().any(|(_, words)| words.starts_with("No unsent drafts"));
    run.check("DraftNavigator", page.contains("half a thought") && empty, &page);

    run.only(&["FrequentQuickSwitcher"]).await?;
    run.command("frequent", &[]).await?;
    let page = run.page();
    run.check("FrequentQuickSwitcher", page.contains("general, in Rustaceans (7)"), &page);

    run.only(&["DragFavoriteEmotes"]).await?;
    run.command("favorite-emojis", &[]).await?;
    let page = run.page();
    // The newest button is the last, which puts at the end. The one before is :wave:'s.
    run.click("Move").await?;
    run.click("Put Last").await?;
    let writes = run.host().writes.clone();
    // Field 5 with 31 first, then wave.
    let want = "{\"settings\":\"KgoKAjMxCgR3YXZl\"}";
    run.check("DragFavoriteEmotes", page.contains(":wave:") && page.contains("/emojis/31.webp") && writes == [("patch".to_owned(), "/users/@me/settings-proto/2".to_owned(), want.to_owned())], (&page, &writes));

    run.only(&["IconViewer"]).await?;
    run.command("icons", &[("search", words("Microphone"))]).await?;
    run.click("Microphone").await?;
    let copied = run.host().copied.clone();
    run.check("IconViewer", copied == ["Microphone"], &copied);

    run.only(&["MessageFetchTimer"]).await?;
    run.request("get", "/channels/1/messages", json!({})).await?;
    let (body, _) = run.json("body", json!([]))?;
    run.call("discord-handler", "on-response", &[Val::U32(10), request("get", "/channels/1/messages"), Val::U16(200), body], false).await?;
    run.settle(1).await?;
    let page = run.page();
    run.check("MessageFetchTimer", page.contains(" ms"), &page);

    for name in ["LoadingQuotes", "IllegalcordEasterEgg"] {
        run.only(&[name]).await?;
        run.set(&format!("{name}_preset"), yes(false)).await?;
        run.set(&format!("{name}_quotes"), typed("my own words")).await?;
        run.wipe();
        run.call("lifecycle", "init", &[], true).await?;
        run.settle(2).await?;
        let told = run.shown("my own words");
        run.check(name, told, ());
    }

    run.only(&["IllegalcordTutorial"]).await?;
    run.wipe();
    run.call("lifecycle", "init", &[], true).await?;
    run.settle(2).await?;
    let quiet = run.host().pages.is_empty();
    run.command("tutorial", &[]).await?;
    let page = run.page();
    run.check("IllegalcordTutorial", quiet && page.contains("Welcome to Legalcord"), &page);

    run.only(&["SekaiStickers"]).await?;
    let wrong = run.command("sekai", &[("character", words("Nobody"))]).await?;
    run.command("sekai", &[("character", words("airi 01")), ("text", words("hi crab"))]).await?;
    let sent = run.wrote("post", &format!("/channels/{CHANNEL}/messages"), "sekai.png");
    run.command("sekai-characters", &[("search", words("airi"))]).await?;
    let page = run.page();
    run.check("SekaiStickers", wrong.contains("no such character") && sent && page.contains("https://st.ayaka.one/img/"), (&wrong, &page));

    for (name, key, value, want) in [
        ("PartyMode", "intensity", typed("3"), "party:3"),
        ("Equissant", "amount", Val::Variant("number".to_owned(), Some(Box::new(Val::Float64(4.0)))), "clicks:4"),
        ("MicLoopbackTester", "volume", Val::Variant("number".to_owned(), Some(Box::new(Val::Float64(50.0)))), "microphone:50:"),
        ("SoundPad", "device", typed("CABLE Input"), "microphone:100:CABLE Input"),
        ("DiscordLock", "password", typed("crab"), "lock:5:crab\n"),
    ] {
        run.only(&[name]).await?;
        run.set(&format!("{name}_{key}"), value).await?;
        let held: Vec<String> = run.host().live.values().filter(|hook| hook.starts_with("hold ")).cloned().collect();
        run.check(name, held == [format!("hold legalcord:{want}")], &held);
    }
    run.only(&["LimitlessScreenshare"]).await?;
    let held = run.host().live.values().any(|hook| hook == "hold unlock-stream-quality");
    run.check("LimitlessScreenshare", held, ());
    run.only(&["SecretRingToneEnabler"]).await?;
    let held = run.host().live.values().any(|hook| hook == "hold legalcord:ringtone");
    run.check("SecretRingToneEnabler", held, ());
    run.only(&["SoundPad"]).await?;
    run.set("SoundPad_sounds", typed("C:\\Sounds\\boo.wav")).await?;
    run.host().taken.clear();
    run.command("soundpad", &[]).await?;
    let page = run.page();
    run.click("Play").await?;
    let taken = run.host().taken.clone();
    run.check("SoundPad: a sound", page.contains("boo") && taken == ["legalcord:sound-file:80:CABLE Input|C:\\Sounds\\boo.wav", "legalcord:sound-file:80:|C:\\Sounds\\boo.wav"], (&page, &taken));
    run.only(&["DiscordLock"]).await?;
    run.host().taken.clear();
    run.set("DiscordLock_channels", typed(&CHANNEL.to_string())).await?;
    run.settle(12).await?;
    let once = run.host().taken.clone();
    run.command("lock", &[]).await?;
    let both = run.host().taken.clone();
    run.check("DiscordLock: places", once.iter().filter(|ask| *ask == "legalcord:lock-now").count() == 1 && both.len() == once.len() + 1, (&once, &both));
    Ok(())
}
