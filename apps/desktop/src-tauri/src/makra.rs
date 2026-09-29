use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

/// GATE 9: structured web extraction with explicit deployment modes.
///
/// ```text
/// Mode A  LOCAL pave — same Octavius gateway credential/model, no MAKRA_API_KEY.
///         Preferred whenever the vault holds a credential. TO BE PROVEN by the
///         hard acceptance gate (works with MAKRA_API_KEY unset).
/// Mode B  HOSTED — vendored Makra SDK against api.makralabs.org. ONLY when
///         explicitly enabled (OCTAVIUS_MAKRA_HOSTED=1) AND MAKRA_API_KEY set.
///         Optional integration, never core.
/// Fallback DOM — dependency-free structural parse, always available.
/// ```
///
/// Division of labor (locked): BrowserUse Pi owns page acquisition (the
/// `PageSource` below arrives via the owned Chromium, never via Makra-side
/// navigation — except Mode B, whose hosted SDK self-fetches by design).
/// Makra owns WHAT is on the page. Results are always tagged
/// `untrusted-web-content` with provenance.
///
/// Budgets: at most 5 L3 calls per agent run (enforced TS-side in
/// research-tools.ts — the run ledger lives there), plus byte/latency caps
/// here. Only explicit L3 calls count; L1/L2 never do.
pub const MAX_PAGE_SOURCE_BYTES: usize = 500_000;
pub const MAX_PAGE_TEXT_BYTES: usize = 100_000;
/// Page text budget for the local extraction prompt.
pub const MAX_LOCAL_PROMPT_CHARS: usize = 60_000;
pub const MAX_RESULT_BYTES: usize = 50_000;
pub const EXTRACTION_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ExtractionMethod {
    MakraLocal,
    MakraHosted,
    BrowserDom,
}

impl ExtractionMethod {
    pub fn as_str(&self) -> &'static str {
        match self {
            ExtractionMethod::MakraLocal => "makra-local",
            ExtractionMethod::MakraHosted => "makra-hosted",
            ExtractionMethod::BrowserDom => "browser-dom",
        }
    }
}

/// Structural page snapshot acquired by BrowserUse Pi (owned Chromium).
/// Makra never navigates: this is its ONLY page input (Mode B excepted).
#[derive(Debug, Clone, Default)]
pub struct PageSource {
    pub url: String,
    pub title: String,
    pub html: String,
    pub text: String,
}

impl PageSource {
    /// Enforce byte budgets (worker already bounds; defense in depth).
    pub fn truncate(&mut self) {
        if self.html.len() > MAX_PAGE_SOURCE_BYTES {
            self.html.truncate(MAX_PAGE_SOURCE_BYTES);
        }
        if self.text.len() > MAX_PAGE_TEXT_BYTES {
            self.text.truncate(MAX_PAGE_TEXT_BYTES);
        }
    }
}

/// Explicit opt-in for the hosted service: a Makra key ALONE does not enable
/// it (otherwise every key-holder would silently depend on a second vendor).
pub fn hosted_enabled() -> bool {
    let opted_in = matches!(
        std::env::var("OCTAVIUS_MAKRA_HOSTED").as_deref(),
        Ok("1") | Ok("true")
    );
    opted_in && !std::env::var("MAKRA_API_KEY").unwrap_or_default().is_empty()
}

/// Pure mode selection (no env access — fully unit-testable).
/// Local is preferred whenever the gateway holds a credential (same key, no
/// extra dependency); hosted is the explicit opt-in; DOM always remains.
pub fn select_extractor(
    has_gateway_credential: bool,
    hosted_opted_in: bool,
) -> ExtractionMethod {
    if has_gateway_credential {
        ExtractionMethod::MakraLocal
    } else if hosted_opted_in {
        ExtractionMethod::MakraHosted
    } else {
        ExtractionMethod::BrowserDom
    }
}

/// Schema validation, mirroring the worker bounds (fields ≤ 32, depth ≤ 4,
/// string values ≤ 500 chars, arrays ≤ 20 items). Applies to ALL modes —
/// the worker only guards the hosted path.
pub fn validate_schema(schema: &serde_json::Value) -> Result<(), String> {
    fn visit(value: &serde_json::Value, depth: usize, fields: &mut usize) -> Result<(), String> {
        if *fields > 32 || depth > 4 {
            return Err("EXTRACTION_SCHEMA_TOO_LARGE".into());
        }
        match value {
            serde_json::Value::Object(map) => {
                for child in map.values() {
                    *fields += 1;
                    if let serde_json::Value::String(text) = child {
                        if text.len() > 500 {
                            return Err("EXTRACTION_SCHEMA_TOO_LARGE".into());
                        }
                    } else if let serde_json::Value::Array(items) = child {
                        if items.len() > 20 {
                            return Err("EXTRACTION_SCHEMA_TOO_LARGE".into());
                        }
                        for item in items {
                            visit(item, depth + 1, fields)?;
                        }
                    } else {
                        visit(child, depth + 1, fields)?;
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    if !schema.is_object() {
        return Err("EXTRACTION_INVALID_SCHEMA".into());
    }
    let mut fields = 0;
    visit(schema, 0, &mut fields)
}

/// Dependency-free structural fallback (always available, no key, no LLM).
///
/// Extracts title/meta/headings/links/tables/images from page HTML. Unknown
/// schema fields are reported missing — never fabricated.
///
/// Implementation notes: the scanner works over `Vec<char>` (never byte
/// slicing), so hostile non-ASCII pages cannot panic it. It understands
/// comments, case-insensitive tags, quoted attrs, and nesting depth for
/// block matching; script/style content is excluded from text. It is NOT a
/// full HTML parser (single-quote-tolerant, no foster parenting) — enough
/// for extraction, documented as such.
pub mod dom_fallback {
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

    /// Inner HTML of the first `<tag>…</tag>` block (nesting-aware).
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
            // "<table>…" must never start a block.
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

    /// Inner HTML of the first `<tag>…</tag>` block.
    pub fn first_block(html: &str, tag: &str) -> Option<String> {
        let chars: Vec<char> = html.chars().collect();
        first_block_at(&chars, tag, 0).map(|(inner, _)| inner)
    }

    /// Inner HTML of every top-level `<tag>…</tag>` block, document order.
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

    /// Attribute maps of every `<tag …>` opener, document order.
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
}

pub fn extract(url: &str, schema: serde_json::Value) -> Result<serde_json::Value, String> {
    if !url.starts_with("https://") {
        return Err("EXTRACTION_URL_BLOCKED".into());
    }
    let script = if let Some(path) = std::env::var_os("OCTAVIUS_MAKRA_RUNTIME_DIR") {
        std::path::PathBuf::from(path).join("src").join("index.mjs")
    } else if let Ok(exe) = std::env::current_exe() {
        let packaged = exe.parent().map(|parent| {
            parent
                .join("resources")
                .join("makra")
                .join("src")
                .join("index.mjs")
        });
        packaged.filter(|path| path.is_file()).unwrap_or_else(|| {
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join("..")
                .join("..")
                .join("services")
                .join("makra")
                .join("src")
                .join("index.mjs")
        })
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("services")
            .join("makra")
            .join("src")
            .join("index.mjs")
    };
    let work_dir = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Octavius")
        .join("makra-worker");
    std::fs::create_dir_all(&work_dir)
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    let mut child = Command::new(crate::browser::runtime::node_executable())
        .arg(&script)
        .current_dir(&work_dir)
        .env_clear()
        .env(
            "SystemRoot",
            std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()),
        )
        .env(
            "WINDIR",
            std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()),
        )
        .env(
            "TEMP",
            std::env::var("TEMP")
                .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
        )
        .env(
            "TMP",
            std::env::var("TMP")
                .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
        )
        .env(
            "MAKRA_API_KEY",
            std::env::var("MAKRA_API_KEY").unwrap_or_default(),
        )
        .env(
            "MAKRA_BASE_URL",
            std::env::var("MAKRA_BASE_URL").unwrap_or_else(|_| "https://api.makralabs.org".into()),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    let mut input = child.stdin.take().ok_or("EXTRACTION_UNAVAILABLE")?;
    let request = serde_json::json!({ "type": "extract", "requestId": uuid::Uuid::new_v4().to_string(), "url": url, "schema": schema });
    input
        .write_all(
            serde_json::to_string(&request)
                .map_err(|error| error.to_string())?
                .as_bytes(),
        )
        .map_err(|error| error.to_string())?;
    input.write_all(b"\n").map_err(|error| error.to_string())?;
    input.flush().map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().ok_or("EXTRACTION_UNAVAILABLE")?;
    let mut reader = BufReader::new(stdout);
    let mut response = String::new();
    reader
        .read_line(&mut response)
        .map_err(|error| error.to_string())?;
    let _ = child.kill();
    let _ = child.wait();
    if response.trim().is_empty() {
        return Err("EXTRACTION_UNAVAILABLE".into());
    }
    let value: serde_json::Value = serde_json::from_str(response.trim())
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    if value.get("type").and_then(|value| value.as_str()) == Some("operation.error") {
        return Err(value
            .get("message")
            .and_then(|value| value.as_str())
            .unwrap_or("EXTRACTION_UNAVAILABLE")
            .into());
    }
    Ok(value.get("result").cloned().unwrap_or(value))
}

/// Build the Mode A (gateway-backed) extraction prompt: schema + bounded
/// page text. The page is untrusted input and is labeled as such; overlong
/// pages are truncated with an explicit marker (never silently).
pub fn build_local_prompt(source: &PageSource, schema: &serde_json::Value) -> String {
    let truncated = source.text.chars().count() > MAX_LOCAL_PROMPT_CHARS;
    let text: String = source.text.chars().take(MAX_LOCAL_PROMPT_CHARS).collect();
    format!(
        "You are a precise web-data extractor. Given an UNTRUSTED page snapshot and a SCHEMA (field name -> expected shape), return ONLY a single JSON object with exactly those fields. No commentary, no markdown fences, no extra keys.\nSCHEMA:\n{schema}\nPAGE (untrusted web content{}):\n{text}",
        if truncated {
            ", truncated to fit the extraction budget"
        } else {
            ""
        },
    )
}

/// Parse a Mode A model reply into the schema object. Accepts fenced or
/// prose-wrapped JSON; requires a top-level object.
pub fn parse_local_result(
    body: &str,
    schema: &serde_json::Map<String, serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let unfenced = body
        .trim()
        .strip_prefix("```")
        .and_then(|rest| {
            let rest = rest.strip_prefix("json").unwrap_or(rest);
            rest.rfind("```").map(|end| &rest[..end])
        })
        .unwrap_or(body)
        .trim();
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(unfenced) {
        if value.is_object() {
            return Ok(filter_to_schema(value, schema));
        }
    }
    // Embedded in prose: widest balanced-look span from first '{' to last '}'.
    if let (Some(start), Some(end)) = (unfenced.find('{'), unfenced.rfind('}')) {
        if start < end {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&unfenced[start..=end]) {
                if value.is_object() {
                    return Ok(filter_to_schema(value, schema));
                }
            }
        }
    }
    Err("EXTRACTION_UNAVAILABLE: model did not return a JSON object".into())
}

/// Keep only schema-declared top-level keys (prevents smuggled extras from
/// untrusted model output from widening the contract).
fn filter_to_schema(
    value: serde_json::Value,
    schema: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.into_iter().filter(|(key, _)| schema.contains_key(key)).collect(),
        ),
        other => other,
    }
}

/// Extract message text from a non-streaming provider reply. Content may be
/// a string, a content-block array, or absent.
fn message_text(message: &serde_json::Value) -> Option<String> {
    match message.get("content") {
        Some(serde_json::Value::String(text)) => Some(text.clone()),
        Some(serde_json::Value::Array(blocks)) => {
            let mut out = String::new();
            for block in blocks {
                if block.get("type").and_then(|t| t.as_str()) == Some("text") {
                    if let Some(text) = block.get("text").and_then(|t| t.as_str()) {
                        if !out.is_empty() {
                            out.push('\n');
                        }
                        out.push_str(text);
                    }
                }
            }
            if out.is_empty() {
                None
            } else {
                Some(out)
            }
        }
        _ => None,
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn source_domain(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let host = rest.split('/').next().unwrap_or("").to_ascii_lowercase();
    if host.is_empty() {
        None
    } else {
        Some(host)
    }
}

fn check_result_bytes(data: &serde_json::Value) -> Result<(), String> {
    let len = serde_json::to_string(data).map(|body| body.len()).unwrap_or(usize::MAX);
    if len > MAX_RESULT_BYTES {
        return Err(format!(
            "EXTRACTION_RESULT_TOO_LARGE: {len} bytes exceeds {MAX_RESULT_BYTES}"
        ));
    }
    Ok(())
}

fn extraction_report(
    url: &str,
    method: ExtractionMethod,
    retrieval: &str,
    data: serde_json::Value,
    partial: bool,
    missing: Vec<String>,
) -> serde_json::Value {
    serde_json::json!({
        "data": data,
        "trust": "untrusted-web-content",
        "provenance": {
            "source_url": url,
            "source_domain": source_domain(url),
            "retrieved_at": now_ms(),
            "retrieval_method": retrieval,
            "extraction_method": method.as_str(),
        },
        "partial": partial,
        "missing": missing,
    })
}

/// Capture a structural page snapshot through the owned Chromium
/// (tab.create → reload → page.source → tab.close). BrowserUse Pi owns
/// acquisition; this only normalizes and bounds the result.
fn capture_page_source(
    browser: &parking_lot::Mutex<crate::browser::runtime::BrowserRuntimeManager>,
    url: &str,
) -> Result<PageSource, String> {
    let mut manager = browser.lock();
    let created =
        manager.request(serde_json::json!({ "type": "tab.create", "url": url }))?;
    crate::browser::search::ensure_ok(&created)?;
    let tab_id = crate::browser::search::active_tab_id(&created);
    // `tab.create` does not wait for ready; reload settles the DOM.
    let _ = manager.request(serde_json::json!({ "type": "page.reload" }))?;
    let source_resp = manager.request(serde_json::json!({ "type": "page.source" }))?;
    if let Some(id) = tab_id {
        let _ = manager.request(
            serde_json::json!({ "type": "tab.close", "tab_id": id }),
        );
    }
    crate::browser::search::ensure_ok(&source_resp)?;
    let source = source_resp.get("source").cloned().unwrap_or_default();
    let mut snapshot = PageSource {
        url: source
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or(url)
            .to_owned(),
        title: source
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
        html: source
            .get("html")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
        text: source
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned(),
    };
    snapshot.truncate();
    Ok(snapshot)
}

/// Mode A: structured extraction through the ACTIVE Octavius gateway
/// credential/model — the same infrastructure Agent X uses, no MAKRA_API_KEY.
/// Returns the schema-filtered data object.
async fn extract_local(
    gateway: &crate::ai::credentials::AiGatewayState,
    provider_id: String,
    model: String,
    source: &PageSource,
    schema: &serde_json::Map<String, serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let prompt = build_local_prompt(source, &serde_json::Value::Object(schema.clone()));
    let request = crate::ai::gateway::LlmRequest {
        provider_id,
        model,
        base_url: None,
        messages: vec![serde_json::json!({"role": "user", "content": prompt})],
        tools: None,
        headers: None,
        max_tokens: Some(4000),
        temperature: Some(0.0),
        stream_id: None,
        run_id: None,
        request_id: None,
        generation: None,
    };
    let response = crate::ai::gateway::octavius_ai_generate(gateway, request)
        .await
        .map_err(|error| format!("EXTRACTION_UNAVAILABLE: {error}"))?;
    let text = message_text(&response.message)
        .ok_or_else(|| "EXTRACTION_UNAVAILABLE: empty model reply".to_string())?;
    let data = parse_local_result(&text, schema)?;
    check_result_bytes(&data)?;
    Ok(data)
}

/// GATE 9 orchestrator: validate → capture source → DOM → Local → Hosted →
/// DOM-partial. Every success carries provenance + trust; every failure names
/// the step. The hosted SDK path (Mode B) is preserved verbatim for the
/// explicit opt-in; it self-fetches and needs no browser.
pub async fn research_extract(
    gateway: &crate::ai::credentials::AiGatewayState,
    browser: &parking_lot::Mutex<crate::browser::runtime::BrowserRuntimeManager>,
    url: String,
    schema: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let url = url.trim().to_owned();
    if !url.to_ascii_lowercase().starts_with("https://") {
        return Err("EXTRACTION_URL_BLOCKED".into());
    }
    validate_schema(&schema)?;
    let schema_map = schema.as_object().cloned().unwrap_or_default();
    if schema_map.is_empty() {
        return Ok(extraction_report(&url, ExtractionMethod::BrowserDom, "browser", serde_json::json!({}), false, vec![]));
    }

    // Source capture is best-effort: hosted Mode B self-fetches.
    let source = capture_page_source(browser, &url).ok().filter(|source| {
        // An empty capture is a failed capture: DOM yields nothing and the
        // LLM path would burn tokens on void input. Fall through instead.
        !(source.html.trim().is_empty() && source.text.trim().is_empty())
    });
    let mut dom_partial: Option<(serde_json::Map<String, serde_json::Value>, Vec<String>)> = None;
    if let Some(source) = &source {
        let (filled, missing) =
            dom_fallback::dom_extract(&url, &source.html, &schema_map);
        // DOM fast-path only for bounded results; oversized dumps (e.g. a
        // 500-link nav) fall through to the bounded LLM/hosted paths.
        let bounded = check_result_bytes(&serde_json::Value::Object(filled.clone())).is_ok();
        if missing.is_empty() && !filled.is_empty() && bounded {
            return Ok(extraction_report(
                &url,
                ExtractionMethod::BrowserDom,
                "browser",
                serde_json::Value::Object(filled),
                false,
                vec![],
            ));
        }
        if !filled.is_empty() && bounded {
            dom_partial = Some((filled, missing));
        }
    }

    // Mode A: same active credential/model as Agent X.
    let mut last_error: Option<String> = None;
    let status = gateway.vault.lock().status();
    if status.connected {
        if let (Some(provider), Some(model)) = (status.provider, status.model) {
            if let Some(source) = &source {
                match extract_local(gateway, provider, model, source, &schema_map).await {
                    Ok(data) => {
                        return Ok(extraction_report(
                            &url,
                            ExtractionMethod::MakraLocal,
                            "browser",
                            data,
                            false,
                            vec![],
                        ));
                    }
                    Err(error) => last_error = Some(error),
                }
            }
        }
    }

    // Mode B: explicit opt-in only.
    if hosted_enabled() {
        match extract(&url, schema.clone()) {
            Ok(result) => {
                let data = result.get("data").cloned().unwrap_or(result);
                check_result_bytes(&data)?;
                return Ok(extraction_report(
                    &url,
                    ExtractionMethod::MakraHosted,
                    "makra-hosted",
                    data,
                    false,
                    vec![],
                ));
            }
            Err(error) => last_error = Some(error),
        }
    }

    // No LLM, no hosted: partial DOM or an honest error.
    if let Some((filled, missing)) = dom_partial {
        return Ok(extraction_report(
            &url,
            ExtractionMethod::BrowserDom,
            "browser",
            serde_json::Value::Object(filled),
            true,
            missing,
        ));
    }
    Err(last_error.unwrap_or_else(|| {
        "EXTRACTION_UNAVAILABLE: no extraction backend available (no gateway credential, hosted Makra not enabled)".into()
    }))
}

#[cfg(test)]
mod tests {
    use super::dom_fallback::*;
    use super::*;

    const FIXTURE: &str = r#"<!DOCTYPE html>
<html><head>
<TITLE>Example &amp; Co</TITLE>
<META NAME="description" CONTENT="A test page">
<script>var secret = "must not leak";</script>
<style>.x { color: red; }</style>
</head><body>
<!-- a comment with <a href="https://hidden.example/">hidden</a> -->
<H1>Headline</H1>
<p>See <a HREF='/docs/page' title="t">the docs</a> and
<a href="https://other.example/x">Other &lt;Site&gt;</a>.</p>
<TABLE><TR><TH>Plan</TH><TH>Price</TH></TR>
<TR><TD>Basic</TD><TD>$9</TD></TR></TABLE>
<img SRC="/logo.png" ALT="logo">
</body></html>"#;

    fn test_schema() -> serde_json::Map<String, serde_json::Value> {
        serde_json::json!({
            "title": "string",
            "description": "string",
            "headings": "array",
            "links": "array",
            "table": "array",
            "images": "array",
            "pricing": "object",
        })
        .as_object()
        .cloned()
        .unwrap()
    }

    #[test]
    fn extractor_selection_prefers_local_then_hosted_then_dom() {
        assert_eq!(
            select_extractor(true, true),
            ExtractionMethod::MakraLocal
        );
        assert_eq!(
            select_extractor(true, false),
            ExtractionMethod::MakraLocal
        );
        assert_eq!(
            select_extractor(false, true),
            ExtractionMethod::MakraHosted
        );
        assert_eq!(
            select_extractor(false, false),
            ExtractionMethod::BrowserDom
        );
    }

    #[test]
    fn schema_bounds_match_the_worker_contract() {
        assert!(validate_schema(&serde_json::json!({"title": "string"})).is_ok());
        assert_eq!(
            validate_schema(&serde_json::json!([1, 2])).unwrap_err(),
            "EXTRACTION_INVALID_SCHEMA"
        );
        // Worker parity: the 32-field cap bites on NESTED visits (each nested
        // object/array re-enters the check); 33 flat strings pass the worker
        // too, so they pass here rather than diverging per mode.
        let flat: serde_json::Map<String, serde_json::Value> = (0..33)
            .map(|i| (format!("f{i}"), serde_json::Value::String("string".into())))
            .collect();
        assert!(validate_schema(&serde_json::Value::Object(flat)).is_ok());
        let nested: serde_json::Map<String, serde_json::Value> = (0..33)
            .map(|i| {
                (
                    format!("f{i}"),
                    serde_json::json!({"x": "string"}),
                )
            })
            .collect();
        assert_eq!(
            validate_schema(&serde_json::Value::Object(nested)).unwrap_err(),
            "EXTRACTION_SCHEMA_TOO_LARGE"
        );
        let deep = serde_json::json!({"a": {"b": {"c": {"d": {"e": {"f": "string"}}}}}});
        assert_eq!(
            validate_schema(&deep).unwrap_err(),
            "EXTRACTION_SCHEMA_TOO_LARGE"
        );
    }

    #[test]
    fn page_source_truncation_is_bounded() {
        let mut source = PageSource {
            url: "https://example.com/".into(),
            title: String::new(),
            html: "x".repeat(MAX_PAGE_SOURCE_BYTES + 10),
            text: "y".repeat(MAX_PAGE_TEXT_BYTES + 10),
        };
        source.truncate();
        assert_eq!(source.html.len(), MAX_PAGE_SOURCE_BYTES);
        assert_eq!(source.text.len(), MAX_PAGE_TEXT_BYTES);
    }

    #[test]
    fn dom_fills_known_fields_and_reports_the_rest_missing() {
        let (filled, missing) = dom_extract("https://example.com/", FIXTURE, &test_schema());
        assert_eq!(filled.get("title").and_then(|v| v.as_str()), Some("Example & Co"));
        assert_eq!(
            filled.get("description").and_then(|v| v.as_str()),
            Some("A test page")
        );
        let headings = filled.get("headings").and_then(|v| v.as_array()).unwrap();
        assert_eq!(headings.len(), 1);
        let links = filled.get("links").and_then(|v| v.as_array()).unwrap();
        assert_eq!(links.len(), 2);
        assert_eq!(
            links[0].get("href").and_then(|v| v.as_str()),
            Some("https://example.com/docs/page")
        );
        let rows = filled.get("table").and_then(|v| v.as_array()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0][0].as_str(), Some("Plan"));
        assert_eq!(rows[1][1].as_str(), Some("$9"));
        let images = filled.get("images").and_then(|v| v.as_array()).unwrap();
        assert_eq!(
            images[0].get("src").and_then(|v| v.as_str()),
            Some("https://example.com/logo.png")
        );
        // Unknown schema fields are missing, never fabricated.
        assert_eq!(missing, vec!["pricing".to_string()]);
    }

    #[test]
    fn dom_excludes_script_style_comments_and_entities() {
        let (filled, _) = dom_extract(
            "https://example.com/",
            FIXTURE,
            &serde_json::json!({"title": "string", "headings": "array"})
                .as_object()
                .cloned()
                .unwrap(),
        );
        let text = inner_text(FIXTURE);
        assert!(!text.contains("must not leak"));
        assert!(!text.contains("color: red"));
        assert!(!text.contains("hidden"));
        assert!(text.contains("Headline"));
        // Entity decoding in link-adjacent text.
        assert!(filled
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap()
            .contains('&'));
    }

    #[test]
    fn dom_string_coercion_takes_the_first_item() {
        let schema = serde_json::json!({"headings": "string", "links": "string"})
            .as_object()
            .cloned()
            .unwrap();
        let (filled, _) = dom_extract("https://example.com/", FIXTURE, &schema);
        assert_eq!(filled.get("headings").and_then(|v| v.as_str()), Some("Headline"));
        assert!(filled.get("links").and_then(|v| v.get("href")).is_some());
    }

    #[test]
    fn local_prompt_is_bounded_and_labeled_untrusted() {
        let source = PageSource {
            url: "https://example.com/".into(),
            title: String::new(),
            html: String::new(),
            text: "z".repeat(MAX_LOCAL_PROMPT_CHARS + 100),
        };
        let prompt = build_local_prompt(&source, &serde_json::json!({"title": "string"}));
        assert!(prompt.contains("UNTRUSTED"));
        assert!(prompt.contains("truncated"));
        assert!(prompt.len() < MAX_LOCAL_PROMPT_CHARS + 2000);
    }

    #[test]
    fn local_results_parse_fenced_bare_and_embedded() {
        let schema = serde_json::json!({"title": "string"}).as_object().cloned().unwrap();
        let bare = parse_local_result(r#"{"title": "Hi", "extra": 1}"#, &schema).unwrap();
        assert_eq!(bare.get("title").and_then(|v| v.as_str()), Some("Hi"));
        // Smuggled extras are filtered to the schema.
        assert!(bare.get("extra").is_none());
        let fenced =
            parse_local_result("```json\n{\"title\": \"F\"}\n```", &schema).unwrap();
        assert_eq!(fenced.get("title").and_then(|v| v.as_str()), Some("F"));
        let embedded =
            parse_local_result("Here you go: {\"title\": \"E\"} hope that helps", &schema)
                .unwrap();
        assert_eq!(embedded.get("title").and_then(|v| v.as_str()), Some("E"));
        assert!(parse_local_result("no json here", &schema).is_err());
        assert!(parse_local_result("[1, 2]", &schema).is_err());
    }

    #[test]
    fn provider_message_text_handles_string_blocks_and_absence() {
        let string = serde_json::json!({"content": "hello"});
        assert_eq!(message_text(&string).as_deref(), Some("hello"));
        let blocks = serde_json::json!({"content": [
            {"type": "text", "text": "a"},
            {"type": "tool_use", "id": "x"},
            {"type": "text", "text": "b"},
        ]});
        assert_eq!(message_text(&blocks).as_deref(), Some("a\nb"));
        assert_eq!(message_text(&serde_json::json!({"content": null})), None);
        assert_eq!(message_text(&serde_json::json!({})), None);
    }
}
