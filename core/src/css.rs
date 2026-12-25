//! Web Discord themes, cut down to the colours a native client can use.

use std::collections::HashMap;

/// What `@import` rules in `css` load, in order.
pub fn imports(css: &str) -> Vec<String> {
    let css = uncommented(css);
    css.match_indices("@import")
        .filter_map(|(at, start)| {
            let rule = css[at + start.len()..].trim_start();
            let rule = rule.strip_prefix("url(").unwrap_or(rule).trim_start();
            let (quote, rule) = match rule.chars().next()? {
                quote @ ('"' | '\'') => (Some(quote), &rule[1..]),
                _ => (None, rule),
            };
            let end = rule.find(|c| quote.map_or(c == ')' || c == ';' || c == '\n', |quote| c == quote))?;
            Some(rule[..end].trim().to_owned())
        })
        .collect()
}

pub fn uncommented(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        rest = rest[at..].find("*/").map_or("", |end| &rest[at + end + 2..]);
    }
    out + rest
}

/// `link` as `from`, the file importing it, means it. Only secure addresses count.
pub fn resolved(link: &str, from: &str) -> Option<String> {
    if link.starts_with("https://") {
        return Some(link.to_owned());
    }
    if let Some(rest) = link.strip_prefix("//") {
        return Some(format!("https://{rest}"));
    }
    if link.contains("://") || !from.starts_with("https://") {
        return None;
    }
    let host_end = from[8..].find('/').map_or(from.len(), |at| at + 8);
    if link.starts_with('/') {
        return Some(format!("{}{link}", &from[..host_end]));
    }
    let mut folder = from[..from.rfind('/').filter(|at| *at >= host_end).unwrap_or(from.len())].to_owned();
    let mut link = link;
    loop {
        if let Some(rest) = link.strip_prefix("./") {
            link = rest;
        } else if let Some(rest) = link.strip_prefix("../") {
            link = rest;
            folder.truncate(folder.rfind('/').filter(|at| *at >= host_end).unwrap_or(folder.len()));
        } else {
            return Some(format!("{folder}/{link}"));
        }
    }
}

/// The variables `sheets` set on the whole client, later sheets winning, as one theme. None when
/// they set none.
pub fn variables(sheets: &[String], light: bool) -> Option<String> {
    let mut found: Vec<(String, String)> = Vec::new();
    for sheet in sheets {
        let sheet = uncommented(sheet);
        for (selector, body) in blocks(&sheet) {
            let whole = selector.split(',').any(|part| {
                let part = part.trim();
                let other = if light { "theme-dark" } else { "theme-light" };
                part.split([' ', '>']).filter(|word| !word.is_empty()).count() <= 2
                    && !part.contains(other)
                    && [":root", "html", "body", "*", ".theme-", ".visual-refresh"].iter().any(|start| part.starts_with(start))
            });
            if !whole {
                continue;
            }
            for rule in split(body, ';') {
                let Some((name, value)) = rule.split_once(':') else { continue };
                let (name, value) = (name.trim(), value.trim().trim_end_matches("!important").trim());
                if name.starts_with("--") && !value.is_empty() && !value.contains(['{', '}']) {
                    found.retain(|(known, _)| known != name);
                    found.push((name.to_owned(), value.to_owned()));
                }
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let known: HashMap<&str, &str> = found.iter().map(|(name, value)| (name.as_str(), value.as_str())).collect();
    let mode = if light { "/* @mode light */\n" } else { "" };
    let rules: String = found
        .iter()
        // Pictures and shadows are nothing Discord's palette takes.
        .filter(|(_, value)| !value.contains("url(") && value.len() < 2000)
        .map(|(name, value)| format!("  {name}: {};\n", computed(value, &known).unwrap_or_else(|| value.clone())))
        .collect();
    Some(format!("{mode}:root {{\n{rules}}}\n"))
}

/// `text` cut at each `at` outside quotes and brackets.
fn split(text: &str, at: char) -> Vec<&str> {
    let (mut parts, mut start, mut depth, mut quote) = (Vec::new(), 0, 0usize, None);
    for (place, c) in text.char_indices() {
        match (quote, c) {
            // A string left open ends with its line.
            (Some(open), c) if c == open || c == '\n' => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => depth += 1,
            (None, ')') => depth = depth.saturating_sub(1),
            (None, c) if c == at && depth == 0 => {
                parts.push(&text[start..place]);
                start = place + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

/// `value` with its variables put in and its `calc()` and `color-mix()` worked out. None when a
/// variable is missing.
fn computed(value: &str, known: &HashMap<&str, &str>) -> Option<String> {
    let mut whole = filled(value, known, 0)?;
    // The innermost come first, so each round leaves one fewer.
    for _ in 0..200 {
        let Some((start, name)) = ["calc(", "color-mix("].iter().filter_map(|name| Some((whole.rfind(name)?, *name))).max() else { break };
        let inside = start + name.len();
        let end = closing(&whole, inside)?;
        let new = if name == "calc(" { sum(&whole[inside..end])? } else { mixed(&whole[inside..end])? };
        whole.replace_range(start..=end, &new);
    }
    if whole != value
        && let Some(color) = color(&whole)
    {
        return Some(written(color));
    }
    Some(whole)
}

/// Where the bracket opened just before `from` closes.
fn closing(text: &str, from: usize) -> Option<usize> {
    let mut depth = 0;
    for (at, c) in text[from..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(from + at),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn filled(value: &str, known: &HashMap<&str, &str>, depth: u32) -> Option<String> {
    // Variables may name each other in a ring, or double in length at each step.
    if depth > 12 || value.len() > 4000 {
        return None;
    }
    let mut out = String::new();
    let mut rest = value;
    while let Some(at) = rest.find("var(") {
        out.push_str(&rest[..at]);
        let end = closing(rest, at + 4)?;
        let (name, other) = rest[at + 4..end].split_once(',').map_or((&rest[at + 4..end], None), |(name, other)| (name, Some(other)));
        let new = known.get(name.trim()).and_then(|value| filled(value, known, depth + 1));
        out.push_str(&match (new, other) {
            (Some(new), _) => new,
            (None, Some(other)) => filled(other.trim(), known, depth + 1)?,
            (None, None) => return None,
        });
        if out.len() > 4000 {
            return None;
        }
        rest = &rest[end + 1..];
    }
    Some(out + rest)
}

/// What `calc()` around `text` comes to, for numbers, percentages and one other unit at a time.
fn sum(text: &str) -> Option<String> {
    struct Reader<'a> {
        rest: &'a str,
        unit: &'a str,
    }
    impl Reader<'_> {
        fn next(&mut self, signs: &[char]) -> Option<char> {
            self.rest = self.rest.trim_start();
            let sign = self.rest.chars().next().filter(|c| signs.contains(c))?;
            self.rest = &self.rest[1..];
            Some(sign)
        }

        fn one(&mut self, depth: u32) -> Option<f64> {
            if self.next(&['(']).is_some() {
                let value = if depth < 20 { self.terms(depth + 1)? } else { return None };
                return self.next(&[')']).map(|_| value);
            }
            let minus = self.next(&['-', '+']) == Some('-');
            let digits = self.rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(self.rest.len());
            let number: f64 = self.rest[..digits].parse().ok()?;
            self.rest = &self.rest[digits..];
            let letters = self.rest.find(|c: char| !c.is_ascii_alphabetic() && c != '%').unwrap_or(self.rest.len());
            let (unit, rest) = self.rest.split_at(letters);
            if !unit.is_empty() {
                if !self.unit.is_empty() && self.unit != unit {
                    return None;
                }
                self.unit = unit;
            }
            self.rest = rest;
            Some(if minus { -number } else { number })
        }

        fn product(&mut self, depth: u32) -> Option<f64> {
            let mut value = self.one(depth)?;
            while let Some(sign) = self.next(&['*', '/']) {
                let by = self.one(depth)?;
                value = if sign == '*' { value * by } else { value / by };
            }
            Some(value)
        }

        fn terms(&mut self, depth: u32) -> Option<f64> {
            let mut value = self.product(depth)?;
            while let Some(sign) = self.next(&['+', '-']) {
                let by = self.product(depth)?;
                value = if sign == '+' { value + by } else { value - by };
            }
            Some(value)
        }
    }
    let mut reader = Reader { rest: text, unit: "" };
    let value = reader.terms(0).filter(|value| value.is_finite())?;
    reader.rest.trim().is_empty().then(|| format!("{}{}", (value * 1000.0).round() / 1000.0, reader.unit))
}

/// The color `text` writes, as red, green, blue and alpha from 0 to 1.
fn color(text: &str) -> Option<[f64; 4]> {
    let text = text.trim().to_ascii_lowercase();
    match text.as_str() {
        "white" => return Some([1.0; 4]),
        "black" => return Some([0.0, 0.0, 0.0, 1.0]),
        "transparent" => return Some([0.0; 4]),
        _ => {}
    }
    if let Some(hex) = text.strip_prefix('#') {
        let digits: Vec<f64> = hex.chars().map(|c| c.to_digit(16).map(f64::from)).collect::<Option<_>>()?;
        let mut color = [1.0; 4];
        match digits.len() {
            3 | 4 => color.iter_mut().zip(&digits).for_each(|(part, digit)| *part = digit / 15.0),
            6 | 8 => color.iter_mut().zip(digits.chunks(2)).for_each(|(part, pair)| *part = (pair[0] * 16.0 + pair[1]) / 255.0),
            _ => return None,
        }
        return Some(color);
    }
    let (kind, inside) = text.strip_suffix(')')?.split_once('(')?;
    let parts: Vec<&str> = inside.split([',', ' ', '/']).filter(|part| !part.is_empty()).collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let number = |part: &str, whole: f64| -> Option<f64> {
        match part.strip_suffix('%') {
            Some(share) => Some(share.parse::<f64>().ok()? / 100.0),
            None => Some(part.trim_end_matches("deg").parse::<f64>().ok()? / whole),
        }
    };
    let alpha = parts.get(3).map_or(Some(1.0), |part| number(part, 1.0))?.clamp(0.0, 1.0);
    let [a, b, c] = [parts[0], parts[1], parts[2]];
    match kind {
        "rgb" | "rgba" => Some([number(a, 255.0)?.clamp(0.0, 1.0), number(b, 255.0)?.clamp(0.0, 1.0), number(c, 255.0)?.clamp(0.0, 1.0), alpha]),
        "hsl" | "hsla" => {
            let (hue, strong, light) = (number(a, 360.0)?.rem_euclid(1.0) * 12.0, number(b, 100.0)?.clamp(0.0, 1.0), number(c, 100.0)?.clamp(0.0, 1.0));
            let reach = strong * light.min(1.0 - light);
            let part = |from: f64| {
                let at = (from + hue) % 12.0;
                light - reach * (at - 3.0).min(9.0 - at).clamp(-1.0, 1.0)
            };
            Some([part(0.0), part(8.0), part(4.0), alpha])
        }
        _ => None,
    }
}

/// What `color-mix()` around `text` gives. Every color space is taken as plain RGB, which is near
/// enough for a palette.
fn mixed(text: &str) -> Option<String> {
    let parts = split(text, ',');
    let [space, first, second] = parts.as_slice() else { return None };
    if !space.trim().starts_with("in ") {
        return None;
    }
    let read = |part: &str| -> Option<([f64; 4], Option<f64>)> {
        let part = part.trim();
        let share = |word: &str| word.strip_suffix('%')?.parse::<f64>().ok().map(|share| share / 100.0);
        if let Some((before, last)) = part.rsplit_once(char::is_whitespace)
            && let (Some(share), Some(color)) = (share(last), color(before))
        {
            return Some((color, Some(share)));
        }
        if let Some((first, after)) = part.split_once(char::is_whitespace)
            && let (Some(share), Some(color)) = (share(first), color(after))
        {
            return Some((color, Some(share)));
        }
        Some((color(part)?, None))
    };
    let ((a, one), (b, two)) = (read(first)?, read(second)?);
    let (one, two) = match (one, two) {
        (Some(one), Some(two)) => (one, two),
        (Some(one), None) => (one, 1.0 - one),
        (None, Some(two)) => (1.0 - two, two),
        (None, None) => (0.5, 0.5),
    };
    let all = one + two;
    if all <= 0.0 {
        return None;
    }
    let (one, two) = (one / all, two / all);
    let alpha = a[3] * one + b[3] * two;
    let part = |at: usize| if alpha > 0.0 { (a[at] * a[3] * one + b[at] * b[3] * two) / alpha } else { 0.0 };
    Some(written([part(0), part(1), part(2), alpha * all.min(1.0)]))
}

fn written(color: [f64; 4]) -> String {
    let [red, green, blue, alpha] = color.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
    if alpha == 255 { format!("#{red:02x}{green:02x}{blue:02x}") } else { format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}") }
}

/// Each rule's selector and body, looking inside `@media`, `@supports` and `@layer`.
fn blocks(css: &str) -> Vec<(&str, &str)> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut at = 0;
    let bytes = css.as_bytes();
    let mut quote = 0;
    // Whether the byte is inside a string, or opens or closes one.
    let mut quoted = |byte: u8| {
        let was = quote != 0;
        if was && (byte == quote || byte == b'\n') {
            quote = 0;
        } else if !was && (byte == b'"' || byte == b'\'') {
            quote = byte;
        }
        was || quote != 0
    };
    while at < bytes.len() {
        if quoted(bytes[at]) {
            at += 1;
            continue;
        }
        match bytes[at] {
            b';' => start = at + 1,
            b'{' => {
                let selector = css[start..at].trim();
                let mut depth = 1;
                let mut end = at + 1;
                while end < bytes.len() && depth > 0 {
                    if !quoted(bytes[end]) {
                        depth += i32::from(bytes[end] == b'{') - i32::from(bytes[end] == b'}');
                    }
                    end += 1;
                }
                let body = &css[at + 1..end.saturating_sub(usize::from(depth == 0)).max(at + 1)];
                if ["@media", "@supports", "@layer"].iter().any(|name| selector.starts_with(name)) {
                    found.extend(blocks(body));
                } else {
                    found.push((selector, body));
                }
                at = end;
                start = end;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    found
}

/// ClientTheme: a whole theme from one colour, light when the colour is.
pub fn from_color(color: u32) -> String {
    let [r, g, b] = [16, 8, 0].map(|shift| f64::from(color >> shift & 255));
    let light = 0.299 * r + 0.587 * g + 0.114 * b > 150.0;
    let shade = |by: f64| {
        let part = |part: f64| if by < 0.0 { part * (1.0 + by) } else { part + (255.0 - part) * by }.round() as u32;
        format!("#{:02x}{:02x}{:02x}", part(r), part(g), part(b))
    };
    let (steps, accent, text, muted) = if light { ([-0.12, -0.06, 0.0, 0.25], -0.45, "#111318", "#4a4f5a") } else { ([-0.35, -0.18, 0.0, 0.1], 0.45, "#f2f3f5", "#b5bac1") };
    let mut css = if light { "/* @mode light */\n:root {\n".to_owned() } else { ":root {\n".to_owned() };
    for (name, by) in ["bg-tertiary", "bg-secondary", "bg-primary", "bg-elevated", "accent-color", "ui-border-color"].iter().zip([steps[0], steps[1], steps[2], steps[3], accent, if light { -0.2 } else { 0.18 }]) {
        css.push_str(&format!("  --{name}: {};\n", shade(by)));
    }
    css.push_str(&format!("  --text-normal: {text};\n  --text-muted: {muted};\n}}\n"));
    css
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_imports() {
        let css = "/* @import url('x'); */ @import url(\"https://a.b/c;d.css\"); @import 'e.css';\n@import url(//f.g/h.css);";
        assert_eq!(imports(css), ["https://a.b/c;d.css", "e.css", "//f.g/h.css"]);
        assert_eq!(resolved("../x.css", "https://a.b/c/d/e.css").as_deref(), Some("https://a.b/c/x.css"));
        assert_eq!(resolved("/x.css", "https://a.b/c/d.css").as_deref(), Some("https://a.b/x.css"));
        assert_eq!(resolved("http://a.b/x.css", "https://a.b/"), None);
    }

    #[test]
    fn keeps_what_themes_the_whole_client() {
        let sheets = [
            ".theme-dark, .theme-light { --bg-primary: red !important; } .button { --bg-primary: blue }".to_owned(),
            "@media (x) { :root { --a: rgb(1, 2, 3); } } .theme-light { --a: white; } :root{--bg-primary:green}".to_owned(),
        ];
        assert_eq!(variables(&sheets, false).unwrap(), ":root {\n  --a: rgb(1, 2, 3);\n  --bg-primary: green;\n}\n");
        assert!(variables(&sheets, true).unwrap().contains("--a: white"));
        assert_eq!(variables(&[".x { color: red }".to_owned()], false), None);
    }

    #[test]
    fn works_out_values() {
        let theme = |css: &str| variables(&[css.to_owned()], false).unwrap();
        let css = theme(":root { --rgb: 18, 16, 25; --half: 0.5; --bg-1: rgba(var(--rgb), var(--half)); --icon: url(\"data:a;{b}\"); --bg-2: hsl(0, calc(var(--none, 1) * 0%), calc(20% * (1 + var(--half)))); }");
        assert!(css.contains("--bg-1: #12101980;") && css.contains("--bg-2: #4d4d4d;") && !css.contains("--icon"), "{css}");
        let css = theme(":root { --a: color-mix(in oklab, #fff 50%, black); --b: color-mix(in srgb, red, #000); --c: var(--missing); --d: var(--d); --e: color-mix(in hsl, var(--a) 25%, transparent) }");
        assert!(css.contains("--a: #808080;") && css.contains("--b: color-mix(in srgb, red, #000);") && css.contains("--c: var(--missing);") && css.contains("--d: var(--d);") && css.contains("--e: #80808040;"), "{css}");
        assert_eq!(sum("(1 + 2) * 3px - 1px").as_deref(), Some("8px"));
        assert_eq!((sum("1px + 1%"), sum("1 / 0"), sum("var(--a)")), (None, None, None));
        assert_eq!(color("hsl(120deg 100% 50% / 50%)"), Some([0.0, 1.0, 0.0, 0.5]));
    }

    #[test]
    fn survives_rings_and_bombs() {
        let bomb: String = (0..40).map(|at| format!("--v{at}: var(--v{}) var(--v{});", at + 1, at + 1)).collect();
        assert!(variables(&[format!(":root {{ {bomb} --v40: x; --p: var(--q); --q: var(--p) }}")], false).is_some());
        assert!(sum(&"(".repeat(5000)).is_none());
    }

    #[test]
    fn one_color_makes_a_theme() {
        let css = from_color(0x313338);
        assert!(css.contains("--bg-primary: #313338") && !css.contains("light"));
        assert!(from_color(0xFFEEDD).starts_with("/* @mode light */"));
    }
}
