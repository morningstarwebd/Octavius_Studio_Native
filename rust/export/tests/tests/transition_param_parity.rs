//! Transition PARAMETER parity gate — Phase 2 CI.
//!
//! WHAT THIS GATE CATCHES
//! ----------------------
//! A transition's controls only reach the renderer if the whole chain
//! agrees on the KEY NAME:
//!
//! ```text
//! the panel's control key  ->  the Rust registry's control key
//!                         ->  `encode_transition_params` -> the param map
//!                         ->  the CPU renderer / the GPU executor
//! ```
//!
//! The registry is GENERATED from the panel
//! (`rust/engine/tools/migration/extract-transition-inventory.cjs`), and
//! `encode_transition_params` only emits a control the registry DECLARES.
//! A control the registry does not declare passes through ONLY when it is
//! already numeric - so a SELECT (a string) or a TOGGLE (a bool) that the
//! registry does not know is SILENTLY DROPPED and the control never reaches
//! the renderer at all.
//!
//! That is exactly how `splitDirection` (a select), `dipColor` (a colour),
//! `shadow` (a toggle) and `backContent` (a select) all stopped working:
//! the renderer read a DIFFERENT key, the registry declared a THIRD one,
//! and the control vanished in between.
//!
//! THE ASSERTIONS
//! -------------
//!   1. Every key the CPU renderer reads for a kind is either DECLARED in
//!      the registry for that kind, or a documented retired spelling
//!      (the alias list below).
//!   2. Every key the GPU executor reads is likewise declared or aliased.
//!   3. Every registry entry is known to the transition catalogue
//!      (`KNOWN_TRANSITIONS`).
//!   4. Every `CPU_IMPLEMENTED_TRANSITION_KINDS` entry is in the
//!      catalogue AND in exactly one rendering tier
//!      (`SUPPORTED_TRANSITION_KINDS` for the GPU, `CPU_ONLY_TRANSITION_KINDS`
//!      for the CPU-only ports).
//!
//! RUN: cargo test -p ner-export --test transition_param_parity

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ner_evaluation::transition_catalog::is_known_kind;
use ner_evaluation::{
    CPU_IMPLEMENTED_TRANSITION_KINDS, CPU_ONLY_TRANSITION_KINDS, SUPPORTED_TRANSITION_KINDS,
    VERIFIED_TRANSITION_KINDS,
};

/// Retired parameter spellings that a backend still accepts as an alias.
///
/// Each one is a key the renderer or the executor reads that the panel no
/// longer sends. They are kept so a project saved before a rename still
/// renders, and they are listed here so the gate can tell an intentional
/// alias from a genuine drift.
///
/// The canonical spelling is in brackets.
const ALIASES: &[(&str, &str)] = &[
    ("splitDir", "splitDirection"),
    ("orientation", "splitDirection"),
    // Whip: the panel and the Rust registry declare `blur` (the donor's
    // parameter name); `blurAmount` is the retired spelling both backends
    // still accept as a fallback.
    ("blurAmount", "blur"),
    ("exposure", "u_exposure"),
    ("startAngle", "angle"),
    ("u_width", "blockSize / width"),
    ("u_height", "blockSize / height"),
    ("u_blocks", "blocks"),
    ("u_zoomAmount", "zoomAmount"),
    ("u_intensity", "intensity"),
    ("u_segments", "segments"),
    ("u_blockSize", "blockSize"),
    ("u_flickerSpeed", "flickerSpeed"),
    ("u_dipColor_r", "dipColorR"),
    ("width", "blockSize / width"),
    ("height", "blockSize / height"),
];

/// Walk up from the CWD to the repository root (the marker is the
/// `rust/engine` directory), so the gate works from any workspace.
fn repo_root() -> PathBuf {
    let mut dir = std::env::current_dir().ok();
    while let Some(d) = dir {
        if d.join("rust/engine").is_dir() && d.join("apps/editor-ui").is_dir() {
            return d;
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }
    panic!("transition_param_parity: cannot locate the repository root");
}

fn read(rel: &str) -> String {
    let p: PathBuf = repo_root().join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| {
        panic!(
            "transition_param_parity: cannot read {}: {}",
            p.display(),
            e
        );
    })
}

/// The panel's control keys, per transition kind.
///
/// The panel is the SOURCE OF TRUTH: the registry is generated from it, so
/// this is what the user can actually control.
fn panel_controls() -> BTreeMap<String, BTreeSet<String>> {
    let src = [
        read("apps/editor-ui/src/features/editor/data/video-transitions/transitions-base.ts"),
        read("apps/editor-ui/src/features/editor/data/video-transitions/transitions-extended.ts"),
    ]
    .join("\n");
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    // The panel has three shapes:
    //   const X: VideoTransitionDef = { ... kind: "x", controls: [...] };
    //   const X: VideoTransitionDef = makeFamily("id", "kind", ...);
    //   const makeFamily = (...) => ({ ... controls: [...] });   <- a FACTORY
    // The factory's own body must NOT be attributed to the previous kind,
    // so the scan tracks which definition block it is inside.
    let mut kind: Option<String> = None;
    let mut in_literal_def = false;
    let mut depth = 0i32;
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("const ") && t.contains(": VideoTransitionDef = {") {
            in_literal_def = true;
            depth = 1;
            kind = None;
            continue;
        }
        if t.starts_with("const ") && t.contains(": VideoTransitionDef = make") {
            // A factory-built definition: the kind is the second string arg.
            in_literal_def = false;
            kind = factory_kind(t);
            if let Some(k) = &kind {
                out.entry(k.clone()).or_default();
            }
            continue;
        }
        if !in_literal_def {
            continue;
        }
        depth += t.matches('{').count() as i32;
        depth -= t.matches('}').count() as i32;
        if depth <= 0 {
            in_literal_def = false;
            kind = None;
            continue;
        }
        if let Some(k) = quoted_after(t, "kind:") {
            out.entry(k.clone()).or_default();
            kind = Some(k);
            continue;
        }
        if let Some(k) = &kind {
            if let Some(key) = control_key(t) {
                out.entry(k.clone()).or_default().insert(key);
            }
        }
    }
    out
}

/// Index of the `}` that closes the `{` at `open`, skipping quoted strings.
fn matching_brace(src: &str, open: usize) -> usize {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    for (off, ch) in src[open..].char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return open + off;
                }
            }
            _ => {}
        }
    }
    open
}

/// The registry's declared control keys, per transition kind.
///
/// The generated file has one `pub static T_<NAME>: VideoTransitionDef = ...`
/// per kind, each pointing at a `static CTL_<NAME>` block. Definitions are
/// written either on one line or spread over several, so the kind is read
/// from the whole balanced block rather than from the `pub static` line.
fn registry_controls() -> BTreeMap<String, BTreeSet<String>> {
    let src = read("rust/engine/crates/octavius-core/src/transitions_registry.rs");
    // Control blocks are delimited by their `static CTL_` header, so a
    // line scan collects the keys of exactly one block at a time.
    let mut ctl_keys: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut current: Option<(String, BTreeSet<String>)> = None;
    for line in src.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("static CTL_") {
            if let Some((name, keys)) = current.take() {
                ctl_keys.insert(name, keys);
            }
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            current = Some((name, BTreeSet::new()));
        }
        if let Some((_, keys)) = current.as_mut() {
            for part in line.split("key: \"").skip(1) {
                if let Some(end) = part.find('"') {
                    keys.insert(part[..end].to_string());
                }
            }
        }
    }
    if let Some((name, keys)) = current.take() {
        ctl_keys.insert(name, keys);
    }

    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut i = 0usize;
    while let Some(rel) = src[i..].find("pub static T_") {
        let at = i + rel;
        let Some(brace_rel) = src[at..].find('{') else {
            break;
        };
        let open = at + brace_rel;
        let end = matching_brace(&src, open);
        let body = &src[open..=end];
        if let Some(kind) = quoted_after(body, "kind:") {
            let ctl = match body.find("controls: CTL_") {
                Some(p) => body[p + "controls: CTL_".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect::<String>(),
                None => String::new(),
            };
            out.insert(kind, ctl_keys.get(&ctl).cloned().unwrap_or_default());
        }
        i = end + 1;
    }
    out
}

/// The keys a match arm reads, per kind, from a Rust source file.
///
/// The arms are `        "kind" => {` (the CPU renderer) or
/// `            "kind" => {` (the GPU executor). The arm's extent is found
/// by brace counting.
fn arm_reads(rel: &str, fn_marker: &str) -> BTreeMap<String, BTreeSet<String>> {
    let src = read(rel);
    let lines: Vec<&str> = src.lines().collect();
    let Some(start) = lines.iter().position(|l| l.contains(fn_marker)) else {
        panic!("transition_param_parity: {} has no {}", rel, fn_marker);
    };
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut i = start;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim();
        // An arm opener: a quoted kind (or several) then `=> {`.
        if trimmed.starts_with('"') && trimmed.contains("=> {") {
            let kinds: Vec<String> = trimmed
                .split('"')
                .skip(1)
                .step_by(2)
                .map(|s| s.to_string())
                .collect();
            if !kinds.is_empty()
                && kinds[0]
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                // Find the arm's end by brace counting.
                let mut depth = 0i32;
                let mut j = i;
                let mut body = String::new();
                while j < lines.len() {
                    depth += lines[j].matches('{').count() as i32;
                    depth -= lines[j].matches('}').count() as i32;
                    body.push_str(lines[j]);
                    body.push('\n');
                    if depth <= 0 && j > i {
                        break;
                    }
                    j += 1;
                }
                let keys: BTreeSet<String> = body
                    .match_indices("params.get(\"")
                    .map(|(k, _)| {
                        let rest = &body[k + "params.get(\"".len()..];
                        let end = rest.find('"').unwrap_or(0);
                        rest[..end].to_string()
                    })
                    .collect();
                for k in &kinds {
                    out.entry(k.clone())
                        .or_default()
                        .extend(keys.iter().cloned());
                }
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// The value of `marker: "value"` on a line, if any.
fn quoted_after(line: &str, marker: &str) -> Option<String> {
    let pos = line.find(marker)?;
    let rest = &line[pos + marker.len()..];
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// The kind of a FACTORY-built definition: `makeFilmImpact*(..., "kind", ...)`
/// or `makeImmersive(..., "kind", ...)`.
fn factory_kind(line: &str) -> Option<String> {
    let t = line.trim();
    // The kind is the SECOND string argument of the factory call.
    let after = t.find("= make")?;
    let t = &t[after + 2..];
    if !(t.starts_with("makeFilmImpact") || t.starts_with("makeImmersive")) {
        return None;
    }
    // The kind is the SECOND string argument.
    let mut strings = t.split('"').skip(1).step_by(2);
    let _id = strings.next()?;
    strings.next().map(|s| s.to_string())
}

/// The `key: "x"` of a control object on a line, if any.
fn control_key(line: &str) -> Option<String> {
    let t = line.trim();
    if !t.starts_with('{') {
        return None;
    }
    quoted_after(t, "key:")
}

/// `true` when the key is acceptable for a kind that declares `declared`.
///
/// Accepted: the key itself, a colour COMPONENT of a declared colour key
/// (the encoder emits `{key}R` / `{key}G` / `{key}B`), or a documented
/// retired spelling.
fn key_is_accepted(key: &str, declared: &BTreeSet<String>) -> bool {
    if declared.contains(key) {
        return true;
    }
    for d in declared {
        if let Some(base) = key
            .strip_suffix('R')
            .or_else(|| key.strip_suffix('G'))
            .or_else(|| key.strip_suffix('B'))
        {
            if d == base {
                return true;
            }
        }
    }
    ALIASES.iter().any(|(a, _)| *a == key)
}

#[test]
fn the_registry_declares_every_control_the_panel_has() {
    let panel = panel_controls();
    let registry = registry_controls();
    let mut missing: Vec<String> = Vec::new();
    for (kind, keys) in &panel {
        let Some(declared) = registry.get(kind) else {
            // The registry is generated from the panel, so a panel kind with
            // NO registry entry is a generator failure, not a drift.
            missing.push(format!("{}: no registry entry", kind));
            continue;
        };
        for k in keys {
            if !declared.contains(k) {
                missing.push(format!("{}: control '{}' is not in the registry", kind, k));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "the Rust transition registry has drifted from the panel:\n  {}",
        missing.join("\n  ")
    );
}

#[test]
fn every_key_the_cpu_renderer_reads_is_declared_or_an_alias() {
    let registry = registry_controls();
    let reads = arm_reads(
        "rust/export/crates/renderer/src/transitions.rs",
        "fn apply_transition_pixel(",
    );
    let mut bad: Vec<String> = Vec::new();
    for (kind, keys) in &reads {
        let declared = registry.get(kind).cloned().unwrap_or_default();
        for k in keys {
            if !key_is_accepted(k, &declared) {
                bad.push(format!(
                    "{}: reads '{}' which the registry does not declare",
                    kind, k
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "the CPU renderer reads parameter keys the registry does not declare:\n  {}\n\
         (a SELECT or a TOGGLE control with such a key is DROPPED by \
         `encode_transition_params` and never reaches the renderer)",
        bad.join("\n  ")
    );
}

#[test]
fn every_key_the_gpu_executor_reads_is_declared_or_an_alias() {
    let registry = registry_controls();
    let panel = panel_controls();
    let reads = arm_reads(
        "rust/export/crates/gpu/src/executor/transitions.rs",
        "fn render_transition(",
    );
    let mut bad: Vec<String> = Vec::new();
    for (kind, keys) in &reads {
        let declared = registry.get(kind).cloned().unwrap_or_default();
        if declared.is_empty() {
            // A kind with NO registry entry has NO panel controls, so
            // `encode_transition_params` has nothing to drop. That is the
            // Adopted-only kinds (the donor ids the panel does not expose).
            // A kind the PANEL does expose must have an entry.
            if panel.get(kind).map(|c| !c.is_empty()).unwrap_or(false) {
                bad.push(format!(
                    "{}: the panel exposes it but the registry has no entry",
                    kind
                ));
            }
            continue;
        }
        for k in keys {
            if !key_is_accepted(k, &declared) {
                bad.push(format!(
                    "{}: reads '{}' which the registry does not declare",
                    kind, k
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "the GPU executor reads parameter keys the registry does not declare:\n  {}",
        bad.join("\n  ")
    );
}

#[test]
fn every_cpu_implemented_kind_is_known_catalogue_and_tiered() {
    let mut bad: Vec<String> = Vec::new();
    for kind in CPU_IMPLEMENTED_TRANSITION_KINDS {
        if !is_known_kind(kind) {
            bad.push(format!("{}: not in KNOWN_TRANSITIONS", kind));
        }
        let gpu = SUPPORTED_TRANSITION_KINDS.contains(kind);
        let cpu_only = CPU_ONLY_TRANSITION_KINDS.contains(kind);
        if gpu == cpu_only {
            bad.push(format!(
                "{}: must be in EXACTLY ONE rendering tier (SUPPORTED = GPU, CPU_ONLY = CPU-only)",
                kind
            ));
        }
        if !VERIFIED_TRANSITION_KINDS.contains(kind) {
            bad.push(format!("{}: not verified", kind));
        }
    }
    assert!(
        bad.is_empty(),
        "the CPU-implemented transition tier is incoherent:\n  {}",
        bad.join("\n  ")
    );
}

#[test]
fn the_repository_has_a_donor_inventory_to_check_against() {
    // The donor inventory gate needs the donor's own registry. If the
    // donor folder is not present the other gates still run, but this one
    // cannot - so it is a hard requirement of the checkout.
    let p: PathBuf = donor_vtransition_path();
    // (kept for assertion parity with the original test)
    assert!(p.is_file(), "the donor transition inventory is missing: {}", p.display());
}

// ── The Adopted catalogue ────────────────────────────────────────────────

/// The Adopted panel's catalogue rows: (donorId, status, hostKind).
///
/// The file is `apps/editor-ui/src/features/editor/data/adopted-transitions.ts`
/// and every row is a call to one of the three builders `ready(...)`,
/// `partial(...)` or `pending(...)`.
/// The catalog rows now live in the split module's family parts (same order).
fn adopted_rows() -> Vec<(String, String, Option<String>)> {
    let src = [
        read("apps/editor-ui/src/features/editor/data/adopted-transitions/catalog-base.ts"),
        read("apps/editor-ui/src/features/editor/data/adopted-transitions/catalog-legacy.ts"),
        read("apps/editor-ui/src/features/editor/data/adopted-transitions/catalog-extended.ts"),
    ]
    .join("\n");
    let mut rows = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        // Find the next builder call.
        let rest = &src[i..];
        let found = ["ready(", "partial(", "pending("]
            .iter()
            .filter_map(|b| rest.find(b).map(|p| (p, *b)))
            .min_by_key(|(p, _)| *p);
        let Some((pos, builder)) = found else { break };
        // The builder name must be a whole word, and the builder's own
        // DEFINITION (`function ready(`) is not a row.
        if pos > 0 {
            let prev = rest.as_bytes()[pos - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' {
                i += pos + builder.len();
                continue;
            }
        }
        let line_start = rest[..pos].rfind('\n').map(|p| p + 1).unwrap_or(0);
        if rest[line_start..pos].contains("function") {
            i += pos + builder.len();
            continue;
        }
        let open = i + pos + builder.len() - 1; // the '('
                                                // Collect the string arguments until the matching ')'.
        let mut depth = 0i32;
        let mut j = open;
        let mut args: Vec<String> = Vec::new();
        let mut cur = String::new();
        let mut in_str = false;
        while j < bytes.len() {
            let c = bytes[j] as char;
            if in_str {
                if c == '"' {
                    args.push(std::mem::take(&mut cur));
                    in_str = false;
                } else {
                    cur.push(c);
                }
            } else if c == '"' {
                in_str = true;
            } else if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            j += 1;
        }
        let status = match builder {
            "ready(" => "ready",
            "partial(" => "partial",
            _ => "pending-kernel",
        };
        let donor_id = args.first().cloned().unwrap_or_default();
        // `ready` and `partial` rows carry a host kind; `pending` rows do
        // not.
        let host = if status == "pending-kernel" {
            None
        } else {
            args.get(3).cloned()
        };
        rows.push((donor_id, status.to_string(), host));
        i = j + 1;
    }
    rows
}

/// The donor registry, resolved across both plausible layouts: this
/// checkout imports `filmcraft-main/` flattened, while the upstream clone
/// (nested) has the same crates under `filmcraft-main/filmcraft-main/`.
/// Asserts with both candidates listed, never a silent guess.
fn donor_vtransition_path() -> PathBuf {
    const CANDIDATES: &[&str] = &[
        "filmcraft-main/crates/project/src/vtransition.rs",
        "filmcraft-main/filmcraft-main/crates/project/src/vtransition.rs",
    ];
    let root = repo_root();
    for rel in CANDIDATES {
        let p = root.join(rel);
        if p.is_file() {
            return p;
        }
    }
    panic!(
        "the donor transition inventory is missing. Checked (relative to repo root {}): {}",
        root.display(),
        CANDIDATES.join(", ")
    );
}

/// The donor's own transition ids, from the donor's registry.
fn donor_ids() -> std::collections::BTreeSet<String> {
    let src = std::fs::read_to_string(donor_vtransition_path()).unwrap_or_else(|e| {
        panic!("cannot read the donor's vtransition.rs: {e}")
    });
    let mut ids = std::collections::BTreeSet::new();
    // The donor's definitions are `tr("id", "Name", ...)`. The `fn tr(` at
    // the top of the file is the BUILDER, so the quote must follow the
    // opening parenthesis directly.
    let mut rest = src.as_str();
    while let Some(i) = rest.find("tr(") {
        let after = rest[i + 3..].trim_start();
        let after = &after[1..];
        if let Some(end) = after.find('"') {
            let id = &after[..end];
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                ids.insert(id.to_string());
            }
        }
        rest = after;
    }
    ids
}

#[test]
fn every_adopted_catalogue_row_names_a_real_donor_transition() {
    let donor = donor_ids();
    let mut bad = Vec::new();
    for (donor_id, status, _) in adopted_rows() {
        if donor_id.is_empty() {
            bad.push("<empty donor id>".to_string());
            continue;
        }
        if !donor.contains(&donor_id) {
            bad.push(format!(
                "{}: the donor has no transition with this id (the catalogue has drifted)",
                donor_id
            ));
        }
        let _ = status;
    }
    assert!(
        bad.is_empty(),
        "the Adopted catalogue names transitions the donor does not have:
  {}",
        bad.join("\n  ")
    );
}

#[test]
fn every_ready_adopted_row_names_a_dispatched_transition() {
    let mut bad = Vec::new();
    for (donor_id, status, host) in adopted_rows() {
        let Some(host) = host else { continue };
        if status != "ready" {
            continue;
        }
        if !CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&host.as_str()) {
            bad.push(format!(
                "{}: the ready row's host kind '{}' has no CPU kernel",
                donor_id, host
            ));
            continue;
        }
        let gpu = SUPPORTED_TRANSITION_KINDS.contains(&host.as_str());
        let cpu_only = CPU_ONLY_TRANSITION_KINDS.contains(&host.as_str());
        if gpu == cpu_only {
            bad.push(format!(
                "{}: the ready row's host kind '{}' is in neither rendering tier",
                donor_id, host
            ));
        }
        if !VERIFIED_TRANSITION_KINDS.contains(&host.as_str()) {
            bad.push(format!(
                "{}: the ready row's host kind '{}' is not verified",
                donor_id, host
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "the Adopted catalogue promises transitions the native path cannot render:\n  {}",
        bad.join("\n  ")
    );
}

#[test]
fn every_adopted_row_with_a_host_kind_is_dispatched() {
    let mut bad = Vec::new();
    for (donor_id, status, host) in adopted_rows() {
        let Some(host) = host else { continue };
        if status == "pending-kernel" {
            continue;
        }
        if !CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&host.as_str()) {
            bad.push(format!(
                "{}: the host kind '{}' has no CPU kernel, so the row does nothing",
                donor_id, host
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "the Adopted catalogue points at transitions the renderer cannot dispatch:\n  {}",
        bad.join("\n  ")
    );
}
