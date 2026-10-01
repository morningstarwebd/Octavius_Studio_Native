//! Dependency-free HTML/DOM utilities.
//!
//! Extracted from the retired Makra extraction pipeline. These helpers are pure
//! string parsing with no network, no LLM and no third-party dependency, and are
//! used by stock-media title parsing as well as structured page extraction.
//!
//! Budgets and trust: extraction results are always tagged untrusted-web-content.

use std::collections::HashMap;

pub fn collapse_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn decode_entities(input: &str) -> String {
    let mut out = input.to_owned();
    for (entity, replacement) in [
        ("&amp;", "&"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&nbsp;", " "),
    ] {
        out = out.replace(entity, replacement);
    }
    // Numeric references: decimal `&#123;` and hex `&#x1F;`.
    let mut result = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(start) = rest.find("&#") {
        result.push_str(&rest[..start]);
        let tail = &rest[start + 2..];
        let (digits, hex) = match tail.strip_prefix('x').or_else(|| tail.strip_prefix('X')) {
            Some(hex_tail) => (
                hex_tail
                    .chars()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .collect::<String>(),
                true,
            ),
            None => (
                tail.chars()
                    .take_while(|c| c.is_ascii_digit())
                    .collect::<String>(),
                false,
            ),
        };
        let valid = !digits.is_empty()
            && tail.chars().nth(digits.len()) == Some(';')
            && u32::from_str_radix(&digits, if hex { 16 } else { 10 })
                .ok()
                .and_then(char::from_u32)
                .is_some();
        if valid {
            let code =
                u32::from_str_radix(&digits, if hex { 16 } else { 10 }).unwrap_or(0);
            result.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
            rest = &tail[digits.len() + 1..];
        } else {
            result.push_str("&#");
            rest = tail;
        }
    }
    result.push_str(rest);
    result
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == ':'
}

fn starts_ci(chars: &[char], at: usize, pat: &str) -> bool {
    let pat: Vec<char> = pat.chars().collect();
    if at + pat.len() > chars.len() {
        return false;
    }
    chars[at..at + pat.len()]
        .iter()
        .zip(pat.iter())
        .all(|(a, b)| a.to_ascii_lowercase() == *b)
}

/// End of the tag starting at `chars[from] == '<'` (quote-aware).
/// Returns the index just past `>`, or None when unterminated.
fn tag_end(chars: &[char], from: usize) -> Option<usize> {
    let mut j = from;
    let mut quote: Option<char> = None;
    while j < chars.len() {
        let c = chars[j];
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '>' {
            return Some(j + 1);
        }
        j += 1;
    }
    None
}

/// Visible text of raw HTML: tags/comments/script-style stripped,
/// entities decoded, whitespace collapsed.
pub fn inner_text(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut skip: Option<String> = None;
    while i < chars.len() {
        if let Some(name) = skip.clone() {
            if chars[i] == '<' && starts_ci(&chars, i + 1, &format!("/{name}")) {
                let after = i + 2 + name.len();
                let boundary = chars.get(after).map(|c| !is_name_char(*c)).unwrap_or(true);
                if boundary {
                    i = tag_end(&chars, i).unwrap_or(chars.len());
                    skip = None;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        if chars[i] != '<' {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        if starts_ci(&chars, i + 1, "!--") {
            let mut j = i + 4;
            while j + 2 < chars.len()
                && !(chars[j] == '-' && chars[j + 1] == '-' && chars[j + 2] == '>')
            {
                j += 1;
            }
            i = (j + 3).min(chars.len());
            continue;
        }
        let mut k = i + 1;
        let closing = if chars.get(k) == Some(&'/') {
            k += 1;
            true
        } else {
            false
        };
        let name_start = k;
        while k < chars.len() && is_name_char(chars[k]) {
            k += 1;
        }
        let name: String = chars[name_start..k].iter().collect::<String>().to_ascii_lowercase();
        if !closing && (name == "script" || name == "style") {
            skip = Some(name);
        }
        i = tag_end(&chars, i).unwrap_or(chars.len());
        out.push(' ');
    }
    collapse_ws(&decode_entities(&out))
}

#[derive(Debug)]
pub struct OpenTag {
    pub name: String,
    pub attrs: HashMap<String, String>,
    pub end: usize,
}

/// Parse the tag at `chars[from] == '<'`. None for closers, comments,
/// declarations, and malformed input. `end` is the index past `>`.
pub fn parse_open_tag(chars: &[char], from: usize) -> Option<OpenTag> {
    if chars.get(from) != Some(&'<') {
        return None;
    }
    let mut i = from + 1;
    if chars.get(i) == Some(&'/') || chars.get(i) == Some(&'!') {
        return None;
    }
    let name_start = i;
    while i < chars.len() && is_name_char(chars[i]) {
        i += 1;
    }
    if i == name_start {
        return None;
    }
    let name: String = chars[name_start..i].iter().collect::<String>().to_ascii_lowercase();
    let mut attrs = HashMap::new();
    loop {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            return None;
        }
        if chars[i] == '>' {
            return Some(OpenTag { name, attrs, end: i + 1 });
        }
        if chars[i] == '/' {
            i += 1;
            continue;
        }
        let attr_start = i;
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '='
            && chars[i] != '>'
            && chars[i] != '/'
        {
            i += 1;
        }
        if i == attr_start {
            i += 1;
            continue;
        }
        let attr: String = chars[attr_start..i]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if chars.get(i) == Some(&'=') {
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            if let Some(&quote) = chars.get(i) {
                if quote == '"' || quote == '\'' {
                    i += 1;
                    let value_start = i;
                    while i < chars.len() && chars[i] != quote {
                        i += 1;
                    }
                    value = chars[value_start..i].iter().collect();
                    i += 1;
                }
            }
            if value.is_empty() {
                let value_start = i;
                while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '>' {
                    i += 1;
                }
                value = chars[value_start..i].iter().collect();
            }
        }
        attrs.insert(attr, decode_entities(&value));
    }
}

/// Inner HTML of the first `<tag>â€¦</tag>` block (nesting-aware).
fn first_block_at(chars: &[char], tag: &str, from: usize) -> Option<(String, usize)> {
    let mut cursor = from;
    while cursor < chars.len() {
        let mut rel = cursor;
        while rel < chars.len() && chars[rel] != '<' {
            rel += 1;
        }
        if rel >= chars.len() {
            return None;
        }
        if starts_ci(chars, rel + 1, "!--") {
            let mut j = rel + 4;
            while j + 2 < chars.len()
                && !(chars[j] == '-' && chars[j + 1] == '-' && chars[j + 2] == '>')
            {
                j += 1;
            }
            cursor = (j + 3).min(chars.len());
            continue;
        }
        let Some(open) = parse_open_tag(chars, rel) else {
            cursor = rel + 1;
            continue;
        };
        // Script/style CONTENT is code, not markup: a JS string like
        // "<table>â€¦" must never start a block.
        if open.name == "script" || open.name == "style" {
            cursor = past_closer(chars, open.end, &open.name).max(open.end);
            continue;
        }
        if open.name != tag {
            cursor = open.end;
            continue;
        }
        // Self-closing opens cannot start a block.
        let raw_open: String = chars[rel..open.end].iter().collect();
        if raw_open.trim_end_matches('>').ends_with('/') {
            cursor = open.end;
            continue;
        }
        let mut depth = 1;
        let mut scan = open.end;
        while scan < chars.len() {
            let mut next = scan;
            while next < chars.len() && chars[next] != '<' {
                next += 1;
            }
            if next >= chars.len() {
                return None;
            }
            if starts_ci(chars, next + 1, "!--") {
                let mut j = next + 4;
                while j + 2 < chars.len()
                    && !(chars[j] == '-' && chars[j + 1] == '-' && chars[j + 2] == '>')
                {
                    j += 1;
                }
                scan = (j + 3).min(chars.len());
                continue;
            }
            if chars.get(next + 1) == Some(&'/') {
                let mut k = next + 2;
                while k < chars.len() && is_name_char(chars[k]) {
                    k += 1;
                }
                let closer: String = chars[next + 2..k]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                if closer == tag {
                    depth -= 1;
                    let end = tag_end(chars, next).unwrap_or(chars.len());
                    if depth == 0 {
                        let inner: String =
                            chars[open.end..next].iter().collect();
                        return Some((inner, end));
                    }
                    scan = end;
                    continue;
                }
                scan = next + 1;
                continue;
            }
            match parse_open_tag(chars, next) {
                Some(inner) if inner.name == tag => {
                    let raw: String = chars[next..inner.end].iter().collect();
                    if !raw.trim_end_matches('>').ends_with('/') {
                        depth += 1;
                    }
                    scan = inner.end;
                }
                Some(inner)
                    if inner.name == "script" || inner.name == "style" =>
                {
                    scan = past_closer(chars, inner.end, &inner.name).max(inner.end);
                }
                _ => scan = next + 1,
            }
        }
        return None;
    }
    None
}

/// Inner HTML of the first `<tag>â€¦</tag>` block.
pub fn first_block(html: &str, tag: &str) -> Option<String> {
    let chars: Vec<char> = html.chars().collect();
    first_block_at(&chars, tag, 0).map(|(inner, _)| inner)
}

/// Inner HTML of every top-level `<tag>â€¦</tag>` block, document order.
pub fn all_blocks(html: &str, tag: &str) -> Vec<String> {
    let chars: Vec<char> = html.chars().collect();
    let mut out = Vec::new();
    let mut cursor = 0;
    while cursor < chars.len() {
        match first_block_at(&chars, tag, cursor) {
            Some((inner, end)) => {
                out.push(inner);
                cursor = end.max(cursor + 1);
            }
            None => break,
        }
    }
    out
}

/// Attribute maps of every `<tag â€¦>` opener, document order.
/// Comments and script/style CONTENT are skipped: a JS string like
/// `"<a href=x>"` is page code, not a link.
pub fn all_tags(html: &str, tag: &str) -> Vec<HashMap<String, String>> {
    let chars: Vec<char> = html.chars().collect();
    let mut out = Vec::new();
    let mut cursor = 0;
    while cursor < chars.len() {
        let mut next = cursor;
        while next < chars.len() && chars[next] != '<' {
            next += 1;
        }
        if next >= chars.len() {
            break;
        }
        if starts_ci(&chars, next + 1, "!--") {
            let mut j = next + 4;
            while j + 2 < chars.len()
                && !(chars[j] == '-' && chars[j + 1] == '-' && chars[j + 2] == '>')
            {
                j += 1;
            }
            cursor = (j + 3).min(chars.len());
            continue;
        }
        match parse_open_tag(&chars, next) {
            Some(open) => {
                if open.name == "script" || open.name == "style" {
                    cursor = past_closer(&chars, open.end, &open.name).max(open.end);
                    continue;
                }
                if open.name == tag {
                    out.push(open.attrs);
                }
                cursor = open.end.max(cursor + 1);
            }
            None => cursor = next + 1,
        }
    }
    out
}

/// Cursor past the matching `</name>` closer, or end of input when
/// unterminated. `open_end` is just past the opener's `>`.
fn past_closer(chars: &[char], open_end: usize, name: &str) -> usize {
    let mut scan = open_end;
    while scan < chars.len() {
        let mut k = scan;
        while k < chars.len() && chars[k] != '<' {
            k += 1;
        }
        if k >= chars.len() {
            return chars.len();
        }
        if chars.get(k + 1) == Some(&'/') {
            let mut n = k + 2;
            while n < chars.len() && is_name_char(chars[n]) {
                n += 1;
            }
            let closer: String = chars[k + 2..n]
                .iter()
                .collect::<String>()
                .to_ascii_lowercase();
            if closer == name {
                return tag_end(chars, k).unwrap_or(chars.len());
            }
        }
        scan = k + 1;
    }
    chars.len()
}

fn origin_of(page_url: &str) -> Option<String> {
    let rest = page_url.split("://").nth(1)?;
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() {
        return None;
    }
    let scheme = page_url.split("://").next().unwrap_or("https");
    Some(format!("{scheme}://{host}"))
}

fn resolve_href(page_url: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() {
        return None;
    }
    let lower = href.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(href.to_owned());
    }
    if lower.starts_with("javascript:")
        || lower.starts_with("data:")
        || lower.starts_with("mailto:")
    {
        return None;
    }
    let origin = origin_of(page_url)?;
    if let Some(path) = href.strip_prefix('/') {
        return Some(format!("{origin}/{path}"));
    }
    Some(format!("{origin}/{href}"))
}

fn is_array_descriptor(descriptor: &serde_json::Value) -> bool {
    match descriptor {
        serde_json::Value::String(text) => {
            text.to_ascii_lowercase().contains("array") || text.starts_with('[')
        }
        serde_json::Value::Array(_) => true,
        _ => false,
    }
}

/// Extract known fields from page HTML. Returns (filled, missing).
/// Only these field names are understood (case-insensitive); everything
/// else is reported missing rather than fabricated.
pub fn dom_extract(
    page_url: &str,
    html: &str,
    schema: &serde_json::Map<String, serde_json::Value>,
) -> (
    serde_json::Map<String, serde_json::Value>,
    Vec<String>,
) {
    let mut filled = serde_json::Map::new();
    let mut missing = Vec::new();
    for (field, descriptor) in schema {
        let key = field.to_ascii_lowercase();
        let want_array = is_array_descriptor(descriptor);
        let value: Option<serde_json::Value> = match key.as_str() {
            "title" => first_block(html, "title")
                .map(|inner| inner_text(&inner))
                .filter(|text| !text.is_empty())
                .map(serde_json::Value::String),
            "description" => all_tags(html, "meta")
                .into_iter()
                .find(|attrs| {
                    attrs
                        .get("name")
                        .map(|name| name.to_ascii_lowercase())
                        .as_deref()
                        == Some("description")
                        || attrs
                            .get("property")
                            .map(|property| property.to_ascii_lowercase())
                            .as_deref()
                            == Some("og:description")
                })
                .and_then(|attrs| attrs.get("content").cloned())
                .filter(|content| !content.trim().is_empty())
                .map(serde_json::Value::String),
            "headings" | "h1" | "h2" | "h3" => {
                let mut headings = Vec::new();
                for level in ["h1", "h2", "h3"] {
                    for inner in all_blocks(html, level) {
                        let text = inner_text(&inner);
                        if !text.is_empty() {
                            headings.push(serde_json::Value::String(text));
                        }
                    }
                }
                if headings.is_empty() {
                    None
                } else if want_array {
                    Some(serde_json::Value::Array(headings))
                } else {
                    headings.into_iter().next()
                }
            }
            "links" | "urls" => {
                let mut links = Vec::new();
                for attrs in all_tags(html, "a") {
                    let Some(href) = attrs.get("href") else {
                        continue;
                    };
                    let Some(resolved) = resolve_href(page_url, href) else {
                        continue;
                    };
                    links.push(serde_json::json!({ "href": resolved }));
                }
                if links.is_empty() {
                    None
                } else if want_array {
                    Some(serde_json::Value::Array(links))
                } else {
                    links.into_iter().next()
                }
            }
            "images" | "image" => {
                let mut images = Vec::new();
                for attrs in all_tags(html, "img") {
                    let Some(src) = attrs.get("src") else {
                        continue;
                    };
                    let Some(resolved) = resolve_href(page_url, src) else {
                        continue;
                    };
                    images.push(serde_json::json!({
                        "src": resolved,
                        "alt": attrs.get("alt").cloned().unwrap_or_default(),
                    }));
                }
                if images.is_empty() {
                    None
                } else if want_array {
                    Some(serde_json::Value::Array(images))
                } else {
                    images.into_iter().next()
                }
            }
            "table" | "tables" => first_block(html, "table").and_then(|inner| {
                let mut rows = Vec::new();
                for row_inner in all_blocks(&inner, "tr") {
                    let mut cells = Vec::new();
                    for cell_tag in ["th", "td"] {
                        for cell_inner in all_blocks(&row_inner, cell_tag) {
                            cells.push(serde_json::Value::String(inner_text(&cell_inner)));
                        }
                    }
                    cells.retain(|cell| {
                        cell.as_str().map(|text| !text.is_empty()).unwrap_or(true)
                    });
                    if cells.is_empty() {
                        // Text-only rows (no td/th) survive as one cell.
                        let text = inner_text(&row_inner);
                        if !text.is_empty() {
                            cells.push(serde_json::Value::String(text));
                        }
                    }
                    if !cells.is_empty() {
                        rows.push(serde_json::Value::Array(cells));
                    }
                }
                if rows.is_empty() {
                    None
                } else {
                    Some(serde_json::Value::Array(rows))
                }
            }),
            _ => None,
        };
        match value {
            Some(data) => {
                filled.insert(field.clone(), data);
            }
            None => missing.push(field.clone()),
        }
    }
    (filled, missing)
}
