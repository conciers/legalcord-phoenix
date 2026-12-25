//! Requests to Discord, through the client's own session, and to the web.

use crate::http::{Method, Request, fetch};
use crate::sunbird::plugin::{
    discord,
    discord_write::{Write, WriteMethod, send},
    json::Value,
    stores::{Cell, sql},
};

/// `text` as a JSON string.
pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn refusal(status: u16) -> String {
    match status {
        401 | 403 => "Discord doesn't allow that here".to_owned(),
        429 => "Discord asks to slow down, try again soon".to_owned(),
        _ => format!("Discord answered {status}"),
    }
}

pub async fn read(path: &str) -> Result<Value, String> {
    let response = discord::get(path.to_owned()).await?;
    if !(200..300).contains(&response.status) {
        return Err(refusal(response.status));
    }
    Value::parse(&response.body).ok_or_else(|| "Discord's answer can't be read".to_owned())
}

pub async fn write(method: WriteMethod, path: String, body: Option<String>) -> Result<Option<Value>, String> {
    let response = send(Write { method, path, body }).await?;
    if !(200..300).contains(&response.status) {
        return Err(refusal(response.status));
    }
    Ok(Value::parse(&response.body))
}

pub async fn post_message(channel: u64, content: &str) -> Result<(), String> {
    let body = format!("{{\"content\":{}}}", quoted(content));
    write(WriteMethod::Post, format!("/channels/{channel}/messages"), Some(body)).await?;
    Ok(())
}

/// Uploads `bytes` and sends them as a message with nothing else in it.
pub async fn post_file(channel: u64, name: &str, bytes: Vec<u8>) -> Result<(), String> {
    let name = quoted(name);
    let ask = format!("{{\"files\":[{{\"id\":\"0\",\"filename\":{name},\"file_size\":{}}}]}}", bytes.len());
    let slot = write(WriteMethod::Post, format!("/channels/{channel}/attachments"), Some(ask))
        .await?
        .and_then(|answer| answer.get("attachments")?.items().into_iter().next())
        .ok_or("Discord gave no place to upload to")?;
    let text = |key: &str| slot.get(key).and_then(|value| value.text());
    let (Some(url), Some(uploaded)) = (text("upload_url"), text("upload_filename")) else {
        return Err("Discord gave no place to upload to".to_owned());
    };
    if !url.starts_with("https://") {
        return Err("Discord gave an unsafe place to upload to".to_owned());
    }
    let put = fetch(Request { method: Method::Put, url, headers: vec![], body: Some(bytes) }).await?;
    if !(200..300).contains(&put.status) {
        return Err(format!("The upload failed ({})", put.status));
    }
    let body = format!(
        "{{\"content\":\"\",\"attachments\":[{{\"id\":\"0\",\"filename\":{name},\"uploaded_filename\":{}}}]}}",
        quoted(&uploaded)
    );
    write(WriteMethod::Post, format!("/channels/{channel}/messages"), Some(body)).await?;
    Ok(())
}

/// Status and body of a web address.
pub async fn web(method: Method, url: &str) -> Result<(u16, Vec<u8>), String> {
    let headers = vec![("User-Agent".to_owned(), "phoenix-commands/0.1".to_owned())];
    let response = fetch(Request { method, url: url.to_owned(), headers, body: None }).await?;
    Ok((response.status, response.body))
}

pub async fn download(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Give a full link, starting with https://".to_owned());
    }
    match web(Method::Get, url).await? {
        (200..=299, body) => Ok(body),
        (status, _) => Err(format!("The site answered {status}")),
    }
}

pub async fn web_json(url: &str) -> Result<Value, String> {
    let body = download(url).await?;
    Value::parse(&String::from_utf8_lossy(&body)).ok_or_else(|| "The site's answer can't be read".to_owned())
}

/// The first column of each row, as text.
pub async fn column(query: &str, args: &[String]) -> Result<Vec<String>, String> {
    let rows = sql(query.to_owned(), args.to_vec()).await?;
    Ok(rows
        .rows
        .into_iter()
        .filter_map(|row| match row.into_iter().next()? {
            Cell::Text(text) => Some(text),
            Cell::Integer(number) => Some(number.to_string()),
            _ => None,
        })
        .collect())
}

/// A picture of `user`, in `guild` when they have one there.
pub async fn avatar(user: u64, guild: Option<u64>, size: u32) -> Result<Vec<u8>, String> {
    let mut url = None;
    if let Some(guild) = guild {
        let query = "SELECT json_extract(CAST(v AS TEXT), '$.avatar') FROM members WHERE k = ?";
        url = column(query, &[format!("{guild:020}:{user:020}")])
            .await
            .unwrap_or_default()
            .first()
            .map(|hash| format!("https://cdn.discordapp.com/guilds/{guild}/users/{user}/avatars/{hash}.png?size={size}"));
    }
    if url.is_none() {
        let query = "SELECT json_extract(CAST(v AS TEXT), '$.avatar') FROM users WHERE k IN (?, ?)";
        let mut hash = column(query, &[format!("{user:020}"), user.to_string()]).await.unwrap_or_default().into_iter().next();
        if hash.is_none() {
            hash = read(&format!("/users/{user}")).await.ok().and_then(|user| user.get("avatar")?.text());
        }
        url = hash.map(|hash| format!("https://cdn.discordapp.com/avatars/{user}/{hash}.png?size={size}"));
    }
    let url = url.unwrap_or_else(|| format!("https://cdn.discordapp.com/embed/avatars/{}.png", (user >> 22) % 6));
    download(&url).await
}
