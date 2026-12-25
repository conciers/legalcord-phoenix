//! `{{name}}` and `{{name=default}}` blanks in saved commands.

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Blank {
    pub name: String,
    pub default: Option<String>,
}

fn blank(inner: &str) -> Option<Blank> {
    let (name, default) = match inner.split_once('=') {
        Some((name, default)) => (name, Some(default.trim().to_owned())),
        None => (inner, None),
    };
    let name = option_name(name);
    (!name.is_empty()).then_some(Blank { name, default })
}

/// `raw` as Discord accepts an option name.
fn option_name(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
        .take(32)
        .collect()
}

/// Walks `text`, handing plain stretches and blanks to `visit`.
fn walk(text: &str, mut visit: impl FnMut(Result<Blank, &str>)) {
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        let Some(close) = rest[open + 2..].find("}}") else { break };
        visit(Err(&rest[..open]));
        let end = open + 2 + close;
        match blank(&rest[open + 2..end]) {
            Some(found) => visit(Ok(found)),
            None => visit(Err(&rest[open..end + 2])),
        }
        rest = &rest[end + 2..];
    }
    visit(Err(rest));
}

/// Each distinct blank, the ones without a default first, since Discord wants
/// required options before optional ones.
#[must_use]
pub fn blanks(text: &str) -> Vec<Blank> {
    let mut found: Vec<Blank> = Vec::new();
    walk(text, |piece| {
        if let Ok(blank) = piece
            && !found.iter().any(|known| known.name == blank.name)
        {
            found.push(blank);
        }
    });
    found.sort_by_key(|blank| blank.default.is_some());
    found
}

/// `text` with its blanks filled and typed `\n` turned into line breaks.
#[must_use]
pub fn fill(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    walk(text, |piece| match piece {
        Ok(blank) => {
            let filled = value(&blank.name).or(blank.default);
            out.push_str(&filled.unwrap_or_else(|| format!("{{{{{}}}}}", blank.name)));
        }
        Err(plain) => out.push_str(&plain.replace("\\n", "\n")),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_required_blanks_first_and_once() {
        let names: Vec<_> = blanks("{{mood=ok}} {{Who}} {{who}}")
            .into_iter()
            .map(|b| (b.name, b.default))
            .collect();
        assert_eq!(names, [("who".into(), None), ("mood".into(), Some("ok".into()))]);
    }

    #[test]
    fn fills_values_defaults_and_line_breaks() {
        let out = fill(r"hi {{who}},\nfeeling {{mood=ok}} {{", |name| {
            (name == "who").then(|| "Sam".to_owned())
        });
        assert_eq!(out, "hi Sam,\nfeeling ok {{");
    }
}
