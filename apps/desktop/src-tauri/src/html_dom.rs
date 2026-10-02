//! Dependency-free HTML/DOM utilities.
//!
//! Extracted from the retired hosted extraction pipeline. These helpers are pure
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
///
/// A field may also carry an explicit **descriptor** as its schema value, which
/// takes precedence over the field name:
///
/// ```json
/// { "title": "og:title", "price": "css:.price::text", "sku": "meta[name=sku]::content" }
/// ```
///
/// The name-based table below is kept as the fallback because it is what the
/// existing callers use, and silently changing what `"title"` means would break
/// them. A field whose descriptor matches nothing is reported **missing**,
/// never guessed - §50's honesty contract applies to descriptors exactly as it
/// does to names.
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

        // Three ways to ask for an array, because the old `"array"` keyword
        // cannot survive being embedded in a descriptor string:
        //   "price": "css:.price::text[]"   - on the descriptor
        //   "prices": "css:.price::text"    - plural field name
        //   "price": { "type": "array" }   - the original object form
        let (descriptor_text, marker_on_descriptor) = split_array_marker(descriptor);
        let (key, marker_on_name) = split_array_marker_str(&key);
        let want_array = marker_on_descriptor
            || marker_on_name
            || is_array_descriptor(descriptor)
            || key.ends_with('s');

        // Descriptors are strictly opt-in: they come from the schema *value*.
        // No field name implies one, because `title` already means `<title>` to
        // every existing caller and quietly repointing it at `og:title` would
        // change results for schemas nobody touched.
        let spec = descriptor_text.as_deref().and_then(parse_descriptor);

        let value: Option<serde_json::Value> = match spec {
            Some(Descriptor::Og(property)) => meta_content_by_property(html, &property)
                .or_else(|| meta_content_by_name(html, &property))
                .map(serde_json::Value::String),
            Some(Descriptor::Meta { attribute, name }) => {
                meta_content_where(html, &attribute, &name).map(serde_json::Value::String)
            }
            Some(Descriptor::JsonLd(path)) => jsonld_path(html, &path),
            Some(Descriptor::Css { selector, attr }) => {
                css_query(html, &selector, &attr, want_array)
            }
            Some(Descriptor::Attr { selector, attr }) => {
                attr_query(html, page_url, &selector, &attr, want_array)
            }
            None => legacy_field(&key, page_url, html, want_array),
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

/// The field-name table, unchanged from before descriptors existed.
fn legacy_field(
    key: &str,
    page_url: &str,
    html: &str,
    want_array: bool,
) -> Option<serde_json::Value> {
    match key {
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
    }
}

// ───────────────────────── the field-descriptor grammar (§9.1) ─────────────────────────

/// A parsed field descriptor.
///
/// Five forms, chosen because they cover what structured data actually looks
/// like on arbitrary pages without pulling in a CSS engine or an HTML
/// parser - the module's dependency-free property is worth more than
/// generality, because a research extractor that can reach the network or fail
/// to build is not usable in this runtime.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Descriptor {
    /// `og:title` - the OpenGraph property of that name.
    Og(String),
    /// `meta[name=description]::content` - a `<meta>` matched on one attribute
    /// and read from another. `attribute` is `name` or `property`.
    Meta {
        attribute: String,
        name: String,
    },
    /// `jsonld:Product.name` - a dotted path into any `<script
    /// type="application/ld+json">` block on the page.
    JsonLd(Vec<String>),
    /// `css:.price::text` - a CSS-ish selector, read as text or as an attribute.
    Css {
        selector: String,
        attr: String,
    },
    /// `attr:img::src` - the same, but always an attribute. `attr` is spelled
    /// separately from `css` so a typo cannot silently become a text query.
    Attr {
        selector: String,
        attr: String,
    },
}

/// Parse a descriptor string.
///
/// Returns `None` for anything unrecognised, which routes the field to the
/// legacy name table. A malformed descriptor is therefore a *silent* no-op
/// rather than an error - deliberately: a schema is authored data, and one bad
/// entry should cost you one field, not the whole extraction. It is still
/// reported as missing, never fabricated.
pub fn parse_descriptor(raw: &str) -> Option<Descriptor> {
    let spec = raw.trim();
    if spec.is_empty() {
        return None;
    }
    let lower = spec.to_ascii_lowercase();

    if let Some(rest) = lower.strip_prefix("jsonld:") {
        // `raw` rather than `lower`: a JSON-LD key is case-sensitive, and
        // lowercasing it would break every `@type`/`@id` lookup.
        let path: Vec<String> = spec[spec.len() - rest.len()..]
            .split('.')
            .filter(|segment| !segment.is_empty())
            .map(|segment| segment.to_string())
            .collect();
        return (!path.is_empty()).then_some(Descriptor::JsonLd(path));
    }

    if let Some(rest) = lower.strip_prefix("og:") {
        if rest.trim().is_empty() {
            return None;
        }
        // The FULL property name, `og:` prefix included. Stripping it here and
        // searching for `property="title"` finds nothing on any real page,
        // because nobody writes that.
        return Some(Descriptor::Og(spec.trim().to_ascii_lowercase()));
    }

    if let Some(rest) = lower.strip_prefix("meta[") {
        // `meta[name=foo]` or `meta[property=og:title]`, optionally followed by
        // `::content` naming the attribute to read.
        let Some(close) = rest.find(']') else {
            return None;
        };
        let inner = &rest[..close];
        let Some((attribute, name)) = inner.split_once('=') else {
            return None;
        };
        let attribute = attribute.trim();
        let name = name.trim();
        if name.is_empty() || !matches!(attribute, "name" | "property") {
            return None;
        }
        return Some(Descriptor::Meta {
            attribute: attribute.to_string(),
            name: name.to_string(),
        });
    }

    for (prefix, is_attr) in [("attr:", true), ("css:", false)] {
        let Some(rest) = lower.strip_prefix(prefix) else {
            continue;
        };
        let Some((selector, attr)) = rest.split_once("::") else {
            return None;
        };
        let selector = selector.trim();
        let attr = attr.trim();
        if selector.is_empty() || attr.is_empty() {
            return None;
        }
        return Some(if is_attr {
            Descriptor::Attr {
                selector: selector.to_string(),
                attr: attr.to_string(),
            }
        } else {
            Descriptor::Css {
                selector: selector.to_string(),
                attr: attr.to_string(),
            }
        });
    }

    None
}

/// Split a trailing `[]` off a descriptor value, reporting whether it was there.
///
/// The `[]` has to come off *before* parsing: `css:.price::text[]` would
/// otherwise parse as an attribute literally named `text[]`, which matches
/// nothing and reports the field missing - a silent wrong answer rather than a
/// visible one.
fn split_array_marker(descriptor: &serde_json::Value) -> (Option<String>, bool) {
    match descriptor.as_str() {
        Some(text) => {
            let (body, had) = split_array_marker_str(text);
            (Some(body), had)
        }
        None => (None, false),
    }
}

fn split_array_marker_str(raw: &str) -> (String, bool) {
    match raw.trim().strip_suffix("[]") {
        Some(body) => (body.trim().to_string(), true),
        None => (raw.trim().to_string(), false),
    }
}

fn meta_content_by_property(html: &str, property: &str) -> Option<String> {
    meta_content_where(html, "property", property)
}

fn meta_content_by_name(html: &str, name: &str) -> Option<String> {
    meta_content_where(html, "name", name)
}

/// The `<meta>` whose `attribute` equals `name` (ASCII case-insensitively, as
/// HTML requires for these attributes), read from its `content`.
///
/// Falls back to `content` when the meta has no `content` attribute at all,
/// because `<meta name=x content="">` and an absent one are both "present but
/// empty" and reporting them differently would make the missing/partial
/// contract depend on attribute order.
fn meta_content_where(html: &str, attribute: &str, name: &str) -> Option<String> {
    let wanted = name.trim().to_ascii_lowercase();
    for attrs in all_tags(html, "meta") {
        let matches = attrs
            .get(attribute)
            .map(|value| value.trim().to_ascii_lowercase())
            .as_deref()
            == Some(wanted.as_str());
        if matches {
            let content = attrs
                .get("content")
                .map(|value| decode_entities(value.trim()))
                .filter(|value| !value.is_empty());
            if let Some(content) = content {
                return Some(content);
            }
        }
    }
    None
}

/// Walk a dotted path into any JSON-LD block on the page.
///
/// Searches every block and returns the first hit, because a page may carry
/// several (`@graph`, an organisation block plus a product block) and the
/// descriptor names a path, not a block. An array is traversed transparently:
/// `jsonld:offers.price` finds the price inside the first offer even though
/// `offers` is a list, because that is what the author meant.
fn jsonld_path(html: &str, path: &[String]) -> Option<serde_json::Value> {
    for block in ld_json_blocks(html) {
        if let Ok(root) = serde_json::from_str::<serde_json::Value>(&block) {
            if let Some(found) = walk_json(&root, path) {
                return Some(found);
            }
        }
    }
    None
}

/// Inner HTML of the element opened by `open`, plus the cursor past its
/// closer.
///
/// Nesting-aware, because `<div class="price"><div>x</div></div>` must yield
/// the *outer* div's content, not stop at the inner `</div>`. Written once here
/// rather than inlined twice: the earlier version used `past_closer`, which
/// returns the cursor *past* the closing tag, so the "inner HTML" it produced
/// included the `</script>` itself - and a JSON-LD block with a trailing
/// `</script>` does not parse.
///
/// `None` for a self-closing opener or an unterminated element.
fn inner_after_open(chars: &[char], open: &OpenTag) -> Option<(String, usize)> {
    let raw_open: String = chars[..open.end].iter().rev().collect();
    // Self-closing opens have no content. Checked on the reversed slice so the
    // `>` is stripped without allocating the whole tag twice.
    if raw_open.trim_start_matches('>').starts_with('/') {
        return None;
    }
    let tag = open.name.clone();
    let mut depth = 1usize;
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
                if depth == 0 {
                    let inner: String = chars[open.end..next].iter().collect();
                    return Some((inner, (next + k - (next + 2) + 3).min(chars.len())));
                }
            }
            // Past the whole closer, whatever it matched.
            scan = (next + k + 1).min(chars.len());
            while scan < chars.len() && chars[scan] != '>' {
                scan += 1;
            }
            scan = (scan + 1).min(chars.len());
            continue;
        }
        match parse_open_tag(chars, next) {
            Some(inner_open) if inner_open.name == tag => {
                depth += 1;
                scan = inner_open.end;
            }
            Some(other) => scan = other.end,
            None => scan = next + 1,
        }
    }
    None
}

/// Inner text of every `<script type="application/ld+json">` block.
fn ld_json_blocks(html: &str) -> Vec<String> {
    let chars: Vec<char> = html.chars().collect();
    let mut out = Vec::new();
    let mut cursor = 0;
    while cursor < chars.len() {
        let Some(next) = (cursor..chars.len()).find(|&i| chars[i] == '<') else {
            break;
        };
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
            Some(open) if open.name == "script" => {
                let is_ld = open
                    .attrs
                    .get("type")
                    .map(|value| value.trim().to_ascii_lowercase())
                    .as_deref()
                    .is_some_and(|value| {
                        value == "application/ld+json" || value.ends_with("+json")
                    });
                // The block must be consumed either way: a JSON string inside a
                // plain <script> is code, not markup.
                let (inner, end) = inner_after_open(&chars, &open)
                    .unwrap_or_else(|| (String::new(), open.end));
                if is_ld && !inner.trim().is_empty() {
                    out.push(inner);
                }
                cursor = end.max(open.end).max(next + 1);
            }
            Some(open) => cursor = open.end.max(next + 1),
            None => cursor = next + 1,
        }
    }
    out
}

fn walk_json(value: &serde_json::Value, path: &[String]) -> Option<serde_json::Value> {
    let Some((head, rest)) = path.split_first() else {
        return None;
    };
    match value {
        serde_json::Value::Object(map) => {
            let child = map.get(head)?;
            if rest.is_empty() {
                Some(child.clone())
            } else {
                walk_json(child, rest)
            }
        }
        serde_json::Value::Array(items) => items
            .iter()
            .find_map(|item| walk_json(item, path)),
        _ => None,
    }
}

/// A deliberately small CSS selector subset: `tag`, `.class`, `#id`, and
/// `[attr]`, concatenated. No combinators, no pseudo-classes.
///
/// The alternative is a real CSS engine, and the trade is not close: a research
/// extractor that can pull in a dependency tree is one that can fail to build on
/// a machine with no network, which would take §52 down with it. A descriptor
/// that uses an unsupported selector is reported missing, not approximated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleSelector {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub attr: Option<(String, Option<String>)>,
}

/// Parse the supported selector subset. Returns `None` for anything else, so
/// an unsupported selector is a miss rather than a wrong answer.
pub fn parse_simple_selector(raw: &str) -> Option<SimpleSelector> {
    let spec = raw.trim();
    if spec.is_empty() {
        return None;
    }
    let chars: Vec<char> = spec.chars().collect();
    let mut parsed = SimpleSelector {
        tag: None,
        id: None,
        classes: Vec::new(),
        attr: None,
    };
    let mut i = 0;
    let mut saw_something = false;

    while i < chars.len() {
        match chars[i] {
            '.' | '#' => {
                let marker = chars[i];
                i += 1;
                let start = i;
                while i < chars.len() && is_selector_name_char(chars[i]) {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let name: String = chars[start..i].iter().collect();
                if marker == '.' {
                    parsed.classes.push(name);
                } else {
                    parsed.id = Some(name);
                }
                saw_something = true;
            }
            '[' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                if i >= chars.len() {
                    return None;
                }
                let inner: String = chars[start..i].iter().collect();
                i += 1;
                let (name, value) = match inner.split_once('=') {
                    Some((name, value)) => {
                        let value = value.trim().trim_matches(|c| c == '"' || c == '\'');
                        (name.trim().to_string(), Some(value.to_string()))
                    }
                    None => (inner.trim().to_string(), None),
                };
                if name.is_empty() {
                    return None;
                }
                parsed.attr = Some((name, value));
                saw_something = true;
            }
            c if is_selector_name_char(c) => {
                let start = i;
                while i < chars.len() && is_selector_name_char(chars[i]) {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                if parsed.tag.is_some() {
                    // Two tags in one selector is `div span`, a descendant
                    // combinator - out of scope, so refuse rather than match the
                    // first and silently ignore the second.
                    return None;
                }
                parsed.tag = Some(name);
                saw_something = true;
            }
            // Whitespace, `>`, `+`, `~`, `:` and `*` are all out of the subset.
            _ => return None,
        }
    }

    saw_something.then_some(parsed)
}

fn is_selector_name_char(c: char) -> bool {
    // Deliberately narrower than the module's shared `is_name_char`, which
    // allows `:` so it can read namespaced tags like `svg:rect`. In a selector,
    // `:` introduces a pseudo-class: accepting it would parse `a:hover` as a tag
    // literally named `a:hover`, which matches nothing - and worse, would
    // happily return "no match" for a selector the author believed was valid.
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn selector_matches(selector: &SimpleSelector, tag: &str, attrs: &HashMap<String, String>) -> bool {
    if let Some(want) = &selector.tag {
        if !want.eq_ignore_ascii_case(tag) {
            return false;
        }
    }
    if let Some(want) = &selector.id {
        match attrs.get("id") {
            Some(actual) if actual == want => {}
            _ => return false,
        }
    }
    if !selector.classes.is_empty() {
        let Some(class_attr) = attrs.get("class") else {
            return false;
        };
        let present: Vec<&str> = class_attr.split_whitespace().collect();
        for want in &selector.classes {
            if !present.iter().any(|c| *c == want.as_str()) {
                return false;
            }
        }
    }
    if let Some((name, value)) = &selector.attr {
        let Some(actual) = attrs.get(name) else {
            return false;
        };
        if let Some(want) = value {
            if actual != want {
                return false;
            }
        }
    }
    true
}

/// Every element matching a selector, as (tag, attrs, inner_html) in document
/// order.
fn select_all<'a>(
    html: &'a str,
    selector: &SimpleSelector,
) -> Vec<(String, HashMap<String, String>, String)> {
    // `all_tags` is tag-filtered, so walk the document once and collect the
    // openers whose name matches, keeping each element's inner HTML.
    let chars: Vec<char> = html.chars().collect();
    let mut out = Vec::new();
    let mut cursor = 0;
    while cursor < chars.len() {
        let Some(next) = (cursor..chars.len()).find(|&i| chars[i] == '<') else {
            break;
        };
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
                if open.name != "script" && open.name != "style" {
                    if selector_matches(selector, &open.name, &open.attrs) {
                        if let Some((inner, end)) = inner_after_open(&chars, &open) {
                            out.push((open.name.clone(), open.attrs.clone(), inner));
                            cursor = end.max(open.end).max(next + 1);
                            continue;
                        }
                        // Self-closing or unterminated: the attributes are still
                        // readable, and there is no content to skip past.
                        out.push((open.name.clone(), open.attrs.clone(), String::new()));
                    }
                }
                cursor = open.end.max(next + 1);
            }
            None => cursor = next + 1,
        }
    }
    out
}

/// `css:<selector>::text` or `css:<selector>::<attr>`.
///
/// No `page_url`: unlike [`attr_query`], this reads the element's *text* or a
/// non-URL attribute, so there is nothing to resolve against the page. The
/// parameter existed because the two functions were written to the same shape,
/// and an unused one is a hint that reads as a missing feature.
fn css_query(
    html: &str,
    selector: &str,
    attr: &str,
    want_array: bool,
) -> Option<serde_json::Value> {
    let parsed = parse_simple_selector(selector)?;
    let matches = select_all(html, &parsed);
    if matches.is_empty() {
        return None;
    }
    let want_attr = if attr.eq_ignore_ascii_case("text") {
        None
    } else {
        Some(attr)
    };
    let values: Vec<serde_json::Value> = matches
        .iter()
        .filter_map(|(_, attrs, inner)| {
            let raw = match want_attr {
                Some(name) => attrs.get(name).cloned()?,
                None => {
                    let text = inner_text(inner);
                    (!text.is_empty()).then_some(text)?
                }
            };
            let value = decode_entities(raw.trim());
            (!value.is_empty()).then_some(serde_json::Value::String(value))
        })
        .collect();
    collapse_result(values, want_array)
}

/// `attr:<selector>::<attr>`. Identical to [`css_query`] with a non-`text`
/// attribute; kept as its own form so `attr:img::src` cannot be misread as a
/// request for an element's *text*.
fn attr_query(
    html: &str,
    page_url: &str,
    selector: &str,
    attr: &str,
    want_array: bool,
) -> Option<serde_json::Value> {
    let _ = page_url;
    let parsed = parse_simple_selector(selector)?;
    let values: Vec<serde_json::Value> = select_all(html, &parsed)
        .iter()
        .filter_map(|(_, attrs, _)| {
            let raw = attrs.get(attr)?;
            // A URL-valued attribute is resolved against the page, so a
            // relative `src` comes back absolute - which is the only form the
            // caller can act on.
            let resolved = if is_url_attribute(attr) {
                resolve_href(page_url, raw).unwrap_or_else(|| raw.clone())
            } else {
                raw.clone()
            };
            let value = decode_entities(resolved.trim());
            (!value.is_empty()).then_some(serde_json::Value::String(value))
        })
        .collect();
    collapse_result(values, want_array)
}

fn is_url_attribute(attr: &str) -> bool {
    matches!(
        attr.to_ascii_lowercase().as_str(),
        "href" | "src" | "data-src" | "content" | "action" | "poster" | "srcset"
    )
}

fn collapse_result(
    values: Vec<serde_json::Value>,
    want_array: bool,
) -> Option<serde_json::Value> {
    if values.is_empty() {
        return None;
    }
    if want_array {
        Some(serde_json::Value::Array(values))
    } else {
        values.into_iter().next()
    }
}

#[cfg(test)]
mod tests {
    //! `html_dom.rs` had **no** tests before §9.1 - it was covered only
    //! indirectly, through `research.rs`. That is a poor place to find out a
    //! parser is wrong, because the failure surfaces as "extraction returned
    //! nothing" in a completely different module.

    use super::*;

    const PAGE: &str = r#"<!doctype html>
<html><head>
<title>  Widget   Pro  </title>
<meta name="description" content="A &amp; B &lt;best&gt; widget">
<meta property="og:title" content="Widget Pro on Sale">
<meta property="og:price:amount" content="49.99">
<meta name="sku" content="WP-1234">
<meta property="twitter:card" content="summary">
</head><body>
<div class="price now">$49.99</div>
<div class="price was">$79.99</div>
<h1>Widget Pro</h1>
<h2>On sale</h2>
<span id="stock">In stock</span>
<img src="/img/a.png" alt="A" data-src="/img/a2.png">
<a href="/docs">Docs</a>
<!-- <div class="price">COMMENTED OUT $999</div> -->
<script>var s = "<div class=\"price\">not an element $0</div>";</script>
<script type="application/ld+json">
{"@context":"https://schema.org","@type":"Product","name":"Widget Pro",
 "offers":{"@type":"Offer","price":"49.99","priceCurrency":"USD"},
 "review":[{"@type":"Review","ratingValue":"5"},{"@type":"Review","ratingValue":"4"}]}
</script>
</body></html>"#;

    fn extract(schema: serde_json::Value) -> (serde_json::Map<String, serde_json::Value>, Vec<String>) {
        dom_extract(
            "https://shop.example/p/widget",
            PAGE,
            schema.as_object().unwrap(),
        )
    }

    // ── descriptor parsing ──

    #[test]
    fn every_descriptor_form_parses() {
        assert_eq!(
            parse_descriptor("og:title"),
            Some(Descriptor::Og("og:title".into())),
            "the `og:` prefix is part of the property name and must survive parsing"
        );
        assert_eq!(
            parse_descriptor("meta[name=sku]::content"),
            Some(Descriptor::Meta {
                attribute: "name".into(),
                name: "sku".into()
            })
        );
        assert_eq!(
            parse_descriptor("jsonld:offers.price"),
            Some(Descriptor::JsonLd(vec!["offers".into(), "price".into()]))
        );
        assert_eq!(
            parse_descriptor("css:.price::text"),
            Some(Descriptor::Css {
                selector: ".price".into(),
                attr: "text".into()
            })
        );
        assert_eq!(
            parse_descriptor("attr:img::src"),
            Some(Descriptor::Attr {
                selector: "img".into(),
                attr: "src".into()
            })
        );
    }

    #[test]
    fn jsonld_keys_keep_their_case() {
        // `@type` and `@id` are case-sensitive in JSON-LD, and lowercasing the
        // path would make every such lookup miss.
        assert_eq!(
            parse_descriptor("jsonld:@type"),
            Some(Descriptor::JsonLd(vec!["@type".into()]))
        );
    }

    #[test]
    fn malformed_descriptors_are_refused_rather_than_guessed() {
        // A bad descriptor costs one field, never a wrong value.
        for bad in [
            "",
            "   ",
            "og:",
            "meta[",
            "meta[sku]",
            "meta[charset=sku]",
            "css:.price",
            "css:::text",
            "attr:img:",
            "nonsense",
            "jsonld:",
            "jsonld:...",
        ] {
            assert_eq!(
                parse_descriptor(bad),
                None,
                "{bad:?} should not have parsed"
            );
        }
    }

    #[test]
    fn the_array_marker_is_stripped_before_parsing() {
        // Otherwise `text[]` becomes an attribute literally named `text[]`,
        // which matches nothing - a silent wrong answer instead of a visible one.
        let (text, marked) = split_array_marker(&serde_json::json!("css:.price::text[]"));
        assert!(marked);
        assert_eq!(
            parse_descriptor(text.as_deref().expect("a string descriptor")),
            Some(Descriptor::Css {
                selector: ".price".into(),
                attr: "text".into()
            })
        );
    }

    // ── the grammar, end to end ──

    #[test]
    fn og_reads_the_opengraph_property() {
        let (filled, missing) = extract(serde_json::json!({ "headline": "og:title" }));
        assert_eq!(filled["headline"], "Widget Pro on Sale");
        assert!(missing.is_empty());
    }

    #[test]
    fn meta_reads_by_name_and_by_property() {
        let (filled, _) = extract(serde_json::json!({
            "summary": "meta[name=description]::content",
            "amount": "meta[property=og:price:amount]::content",
        }));
        assert_eq!(filled["summary"], "A & B <best> widget", "entities decoded");
        assert_eq!(filled["amount"], "49.99");
    }

    #[test]
    fn jsonld_walks_a_dotted_path() {
        let (filled, _) = extract(serde_json::json!({ "cost": "jsonld:offers.price" }));
        assert_eq!(filled["cost"], "49.99");
    }

    #[test]
    fn jsonld_traverses_arrays_transparently() {
        // `review` is a list. The author meant "a review rating", not "no
        // value because the path pointed at a list".
        let (filled, _) = extract(serde_json::json!({ "rating": "jsonld:review.ratingValue" }));
        assert_eq!(filled["rating"], "5", "the first match wins");
    }

    #[test]
    fn css_text_reads_element_text_in_document_order() {
        let (filled, _) = extract(serde_json::json!({ "prices": "css:.price::text" }));
        assert_eq!(filled["prices"], serde_json::json!(["$49.99", "$79.99"]));
    }

    #[test]
    fn css_class_matching_is_exact_not_substring() {
        // `.price` must not match `class="price now"` by accident, nor must
        // `.now` match `class="price"`.
        let (filled, _) = extract(serde_json::json!({ "now": "css:.now::text" }));
        assert_eq!(filled["now"], "$49.99");
    }

    #[test]
    fn css_reads_an_attribute_when_asked_for_one() {
        let (filled, _) = extract(serde_json::json!({ "href": "css:a::href" }));
        assert_eq!(filled["href"], "/docs");
    }

    #[test]
    fn attr_resolves_a_relative_url_against_the_page() {
        // The only form the caller can act on.
        let (filled, _) = extract(serde_json::json!({ "image": "attr:img::src" }));
        assert_eq!(filled["image"], "https://shop.example/img/a.png");
    }

    #[test]
    fn id_and_attribute_selectors_work() {
        let (filled, _) = extract(serde_json::json!({
            "availability": "css:#stock::text",
            "first": "css:img[data-src]::data-src",
        }));
        assert_eq!(filled["availability"], "In stock");
        assert_eq!(filled["first"], "/img/a2.png");
    }

    #[test]
    fn commented_out_and_scripted_markup_is_never_extracted() {
        // `$999` lives in an HTML comment and `$0` inside a JS string. A parser
        // that scraped either would report a price the page does not show.
        let (filled, missing) = extract(serde_json::json!({
            "prices": "css:.price::text",
            "nope": "css:.does-not-exist::text",
        }));
        let prices = filled["prices"].as_array().unwrap();
        assert_eq!(prices.len(), 2, "got {prices:?}");
        for price in prices {
            let text = price.as_str().unwrap();
            assert!(!text.contains("999"), "extracted from a comment: {text}");
            assert!(!text.contains("$0"), "extracted from a script: {text}");
        }
        assert_eq!(missing, vec!["nope".to_string()], "a miss is reported, not guessed");
    }

    #[test]
    fn a_descriptor_that_matches_nothing_is_missing_not_empty() {
        // §50's honesty contract applies to descriptors exactly as to names: a
        // field the page did not supply is reported missing, never "".
        let (filled, missing) = extract(serde_json::json!({
            "absent": "og:image",
            "badselector": "css:div > p::text",
        }));
        assert!(filled.is_empty(), "got {filled:?}");
        assert_eq!(missing.len(), 2);
    }

    #[test]
    fn an_unsupported_selector_is_a_miss_not_an_approximation() {
        // Descendant and child combinators are out of the subset. Matching the
        // first `p` and ignoring the `div >` would return a confident wrong
        // answer, which is worse than returning nothing.
        assert_eq!(parse_simple_selector("div > p"), None);
        assert_eq!(parse_simple_selector("div p"), None);
        assert_eq!(parse_simple_selector("a:hover"), None);
        assert_eq!(parse_simple_selector("*"), None);
    }

    #[test]
    fn a_descriptor_overrides_the_field_name() {
        // The whole point of the grammar: `title` can mean og:title when the
        // schema says so, and still means <title> when it does not.
        let (via_descriptor, _) = extract(serde_json::json!({ "title": "og:title" }));
        assert_eq!(via_descriptor["title"], "Widget Pro on Sale");

        let (via_name, _) = extract(serde_json::json!({ "title": "anything" }));
        assert_eq!(
            via_name["title"], "Widget Pro",
            "an unrecognised descriptor must fall back to the name table, not break the field"
        );
    }

    #[test]
    fn the_name_table_still_works_untouched() {
        // The regression guard for the descriptor work: no existing caller's
        // schema may change meaning.
        let (filled, missing) = extract(serde_json::json!({
            "title": "plain",
            "description": "plain",
            "headings": "array",
            "links": "array",
            "images": "array",
        }));
        assert_eq!(filled["title"], "Widget Pro", "<title> is collapsed whitespace");
        assert_eq!(filled["description"], "A & B <best> widget");
        assert!(missing.is_empty(), "got {missing:?}");
        assert_eq!(filled["links"][0]["href"], "https://shop.example/docs");
        assert_eq!(filled["images"][0]["src"], "https://shop.example/img/a.png");
    }

    #[test]
    fn a_single_match_is_not_wrapped_in_an_array() {
        let (filled, _) = extract(serde_json::json!({ "one": "css:#stock::text" }));
        assert_eq!(filled["one"], "In stock", "a scalar descriptor yields a scalar");
    }

    #[test]
    fn the_array_marker_on_a_descriptor_yields_every_match() {
        let (filled, _) = extract(serde_json::json!({ "one": "css:#stock::text[]" }));
        assert_eq!(filled["one"], serde_json::json!(["In stock"]));
    }

    #[test]
    fn empty_text_is_treated_as_a_miss() {
        // `<div class="price"></div>` is not a price of "". Reporting it as an
        // empty string would let a caller believe the page said "nothing".
        let html = r#"<div class="price">   </div>"#;
        let (filled, missing) = dom_extract(
            "https://x.example/",
            html,
            serde_json::json!({ "p": "css:.price::text" }).as_object().unwrap(),
        );
        assert!(filled.is_empty());
        assert_eq!(missing, vec!["p".to_string()]);
    }

    #[test]
    fn ld_json_blocks_are_found_among_other_scripts() {
        // The page has a plain `<script>` before the JSON-LD one; a naive scan
        // that took the first script would try to parse `var s = ...` as JSON
        // and give up.
        let blocks = ld_json_blocks(PAGE);
        assert_eq!(blocks.len(), 1, "got {blocks:?}");
        assert!(blocks[0].contains("\"@type\": \"Product\"") || blocks[0].contains("\"@type\":\"Product\""));
    }

    #[test]
    fn broken_jsonld_does_not_take_the_extraction_down() {
        // A truncated script block is common in the wild. It must produce a
        // miss for its own field, not an error for the whole page.
        let html = r#"<script type="application/ld+json">{"name": "unclosed"</script>"#;
        let (filled, missing) = dom_extract(
            "https://x.example/",
            html,
            serde_json::json!({ "n": "jsonld:name" }).as_object().unwrap(),
        );
        assert!(filled.is_empty());
        assert_eq!(missing, vec!["n".to_string()]);
    }
}