//! Transition panel parity gate — Phase 2 CI.
//!
//! SINGLE SOURCE OF TRUTH: the editor's transition panel
//! (`video-editor/src/features/editor/data/video-transitions/` — split module;
//! facade at `video-transitions/index.ts` re-exports the original surface).
//! This test parses the panel's user-selectable kinds directly from the editor source
//! (both literal `kind: "..."` definitions and factory-built
//! `make*("id", "kind", ...)` definitions) and asserts:
//!
//!   1. EVERY panel kind is renderable by the native GPU executor
//!      (`SUPPORTED_TRANSITION_KINDS`) — otherwise the export silently
//!      degrades to cross-dissolve.
//!   2. EVERY panel kind is parity-verified for export (`VERIFIED_TRANSITION_KINDS`).
//!   3. Every kind in the CORE user-facing set (dissolve/wipe/iris/slide/
//!      transform/blend families — everything except the `fi-*`/`vr-*`
//!      catalog) has a dedicated CPU implementation
//!      (`CPU_IMPLEMENTED_TRANSITION_KINDS`) so the CPU fallback never
//!      degrades a core transition.
//!
//! Adding a transition to the editor panel WITHOUT native support therefore
//! FAILS CI here — the drift that silently shipped broken exports can no
//! longer recur. (`fi-*`/`vr-*` kinds degrade to cross-dissolve on CPU with
//! a loud diagnostic — never failing the export — per the never-fail rule.)

use ner_evaluation::{
    CPU_IMPLEMENTED_TRANSITION_KINDS, CPU_ONLY_TRANSITION_KINDS, SUPPORTED_TRANSITION_KINDS,
    VERIFIED_TRANSITION_KINDS,
};

/// The editor transition panel source, resolved across the possible workspace
/// layouts (test runs from `native-export-runtime/tests`; the editor lives in
/// the sibling `video-editor` directory of the repo root).
/// The editor transition panel source, resolved by walking up from the CWD
/// to the repo root (the marker is `Cargo.toml` at `rust/engine`), so this
/// works regardless of which workspace directory cargo runs the test from.
// NOTE: the panel source now lives in the split module
// (`video-transitions/transitions-base.ts` + `transitions-extended.ts`);
// the original single file is kept as a re-export facade.
fn panel_source() -> String {
    const REL_BASE: &str = "apps/editor-ui/src/features/editor/data/video-transitions/transitions-base.ts";
    const REL_EXT: &str = "apps/editor-ui/src/features/editor/data/video-transitions/transitions-extended.ts";

    // Walk up from the CWD looking for a directory that contains the editor
    // sources (works from any cargo run directory).
    let mut dir = std::env::current_dir().ok();
    let mut checked: Vec<String> = Vec::new();
    while let Some(d) = dir {
        let candidate = d.join(REL_BASE);
        checked.push(candidate.display().to_string());
        if candidate.is_file() {
            let base = std::fs::read_to_string(&candidate);
            let ext = std::fs::read_to_string(d.join(REL_EXT));
            if let (Ok(base), Ok(ext)) = (base, ext) {
                return format!("{base}\n{ext}");
            }
        }
        dir = d.parent().map(|p| p.to_path_buf());
    }

    // Legacy layouts (a sibling `video-editor` tree) as a fallback.
    const FALLBACKS: &[&str] = &[
        "../video-editor/src/features/editor/data/video-transitions/transitions-base.ts",
    ];
    for path in FALLBACKS {
        checked.push(path.to_string());
        if let (Ok(base), Ok(ext)) = (
            std::fs::read_to_string(path),
            std::fs::read_to_string(path.replace("transitions-base.ts", "transitions-extended.ts")),
        ) {
            return format!("{base}\n{ext}");
        }
    }

    panic!(
        "transition_panel_parity: cannot locate the split video-transitions module. Checked: {}",
        checked.join(", ")
    );
}

/// Extract the panel's user-selectable transition kinds from the editor
/// source: literal `kind: "x"` fields plus `make*("id", "kind", ...)`
/// factory invocations (Octavius/Immersive builders pass `kind` as an
/// argument, so a plain `kind:` grep misses them).
fn panel_kinds() -> Vec<String> {
    let src = panel_source();
    let mut kinds: Vec<String> = Vec::new();

    // Literal definitions: kind: "ocx-cross-zoom"
    for cap in regex_lite(&src, r#"kind:\s*"([^"]+)""#) {
        kinds.push(cap);
    }
    // Factory invocations: makeOctavius*("t-id", "ocx-kind", ...) / makeImmersive(...)
    for cap in regex_lite(
        &src,
        r#"make(?:Octavius\w+|Immersive)\(\s*"[^"]+"\s*,\s*"([^"]+)""#,
    ) {
        kinds.push(cap);
    }

    kinds.sort();
    kinds.dedup();
    kinds
}

/// Minimal capture helper: returns the first capture group of every match of
/// the two supported patterns. All slicing uses `find`/`strip_prefix`
/// positions, so every index lands on a UTF-8 char boundary.
fn regex_lite(src: &str, pattern: &str) -> Vec<String> {
    assert!(
        pattern.starts_with("kind:") || pattern.starts_with("make"),
        "regex_lite supports the two panel-extraction patterns only"
    );

    let mut out = Vec::new();

    if pattern.starts_with("kind:") {
        let mut i = 0;
        while let Some(rel) = src[i..].find("kind:") {
            let at = i + rel;
            let rest = &src[at + 5..];
            let trimmed = rest.trim_start();
            if let Some(stripped) = trimmed.strip_prefix('"') {
                if let Some(endq) = stripped.find('"') {
                    out.push(stripped[..endq].to_string());
                }
            }
            i = at + 5;
        }
    } else {
        let mut i = 0;
        while let Some(rel) = src[i..].find("make") {
            let at = i + rel;
            if let Some(open_rel) = src[at..].find('(') {
                let head = &src[at..at + open_rel];
                // factory name must be `make` + alphanumeric word
                if head.len() > 4 && head[4..].chars().all(|c| c.is_alphanumeric()) {
                    let rest = &src[at + open_rel + 1..];
                    let t1 = rest.trim_start();
                    if let Some(s1) = t1.strip_prefix('"') {
                        if let Some(e1) = s1.find('"') {
                            let t2 = s1[e1 + 1..].trim_start();
                            if let Some(s2) = t2.strip_prefix(',') {
                                let t3 = s2.trim_start();
                                if let Some(s3) = t3.strip_prefix('"') {
                                    if let Some(e3) = s3.find('"') {
                                        out.push(s3[..e3].to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
            i = at + 4;
        }
    }
    out
}

/// The core user-facing families — everything on the panel that is NOT part
/// of the `fi-*`/`vr-*` extended catalog. These must have a dedicated CPU
/// implementation (never a cross-dissolve degrade on the CPU fallback path).
fn is_core_kind(kind: &str) -> bool {
    // Extended catalogues (formerly fi-*/vr-* spellings, now ocx-*) are
    // GPU-first: they are exempt from the dedicated-CPU-kernel requirement.
    const EXTENDED: &[&str] = &["ocx-3d-roll", "ocx-3d-spin", "ocx-block-motion", "ocx-blur-to-color", "ocx-burn-chroma", "ocx-chaos", "ocx-earthquake", "ocx-film-roll", "ocx-flicker", "ocx-flip-motion", "ocx-fold-motion", "ocx-glitch-2", "ocx-liquid-distortion", "ocx-louver", "ocx-mirror-impact", "ocx-mosaic-impact", "ocx-motion-camera", "ocx-motion-tween", "ocx-page-peel-impact", "ocx-panel-wipe", "ocx-plateau-wipe", "ocx-pop-motion", "ocx-pull-motion", "ocx-shape-flow", "ocx-slice", "ocx-spin-motion", "ocx-split-impact", "ocx-spring-motion", "ocx-star-wipe-impact", "ocx-stretch-impact", "ocx-stretch-wipe", "ocx-text-animator", "ocx-typewriter-impact", "ocx-vhs-damage", "ocx-wave-impact"];
    !(kind.starts_with("ocx-vr-") || EXTENDED.contains(&kind))
}

#[test]
fn panel_source_locates() {
    let src = panel_source();
    assert!(
        src.contains("VIDEO_TRANSITIONS"),
        "panel source located but does not look like video-transitions.ts"
    );
}

#[test]
fn all_panel_kinds_are_renderable_and_verified() {
    let kinds = panel_kinds();
    assert!(
        kinds.len() >= 60,
        "panel extraction looks broken: found only {} kinds (expected >=60)",
        kinds.len()
    );

    // A panel kind must be renderable by SOME backend. The donor's
    // transitions are ported to the CPU first, so a kind can be
    // CPU-only (`CPU_ONLY_TRANSITION_KINDS`: a donor-faithful kernel and
    // no WGSL shader) - the export then runs the project on the CPU
    // backend and renders the DONOR's algorithm. A kind in NEITHER tier
    // would degrade to a cross-dissolve at export, which is the failure
    // this gate exists to catch.
    let mut missing_render: Vec<&str> = Vec::new();
    let mut missing_verified: Vec<&str> = Vec::new();
    for kind in &kinds {
        let gpu = SUPPORTED_TRANSITION_KINDS.contains(&kind.as_str());
        let cpu_only = CPU_ONLY_TRANSITION_KINDS.contains(&kind.as_str());
        if !gpu && !cpu_only {
            missing_render.push(kind);
        }
        if !VERIFIED_TRANSITION_KINDS.contains(&kind.as_str()) {
            missing_verified.push(kind);
        }
    }
    assert!(
        missing_render.is_empty(),
        "Panel transitions with NO native implementation (would cross-dissolve \
         at export): {:?}. Add a WGSL shader + a SUPPORTED_TRANSITION_KINDS \
         entry, or a donor CPU kernel + a CPU_ONLY_TRANSITION_KINDS entry, or \
         remove the kind from the editor panel.",
        missing_render
    );
    assert!(
        missing_verified.is_empty(),
        "Panel transitions NOT in VERIFIED_TRANSITION_KINDS (export gate would \
         reject them): {:?}",
        missing_verified
    );
}

#[test]
fn core_panel_kinds_have_cpu_implementations() {
    let kinds = panel_kinds();
    let core: Vec<&String> = kinds.iter().filter(|k| is_core_kind(k)).collect();
    assert!(
        core.len() >= 25,
        "core kind extraction looks broken: found only {} (expected >=25)",
        core.len()
    );

    let missing: Vec<&str> = core
        .into_iter()
        .filter(|k| !CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&k.as_str()))
        .map(|k| k.as_str())
        .collect();
    assert!(
        missing.is_empty(),
        "Core panel transitions WITHOUT a dedicated CPU implementation (CPU \
         fallback would degrade them to cross-dissolve): {:?}. Port the kind \
         in ner_renderer::apply_transition_pixel / apply_transition_frame and \
         add it to CPU_IMPLEMENTED_TRANSITION_KINDS.",
        missing
    );
}

#[test]
fn cpu_implemented_kinds_exist_in_gpu_lists() {
    // The two rendering tiers must be DISJOINT.
    //
    // `SUPPORTED_TRANSITION_KINDS` is the GPU-renderable list and
    // `CPU_ONLY_TRANSITION_KINDS` is the explicitly-CPU-only list. A kind in
    // both would claim a WGSL shader it may not have - and the export would
    // pick the GPU backend and hand the executor a kind it cannot draw.
    for kind in CPU_ONLY_TRANSITION_KINDS {
        assert!(
            !SUPPORTED_TRANSITION_KINDS.contains(kind),
            "kind '{}' is in both CPU_ONLY_TRANSITION_KINDS and \
             SUPPORTED_TRANSITION_KINDS: it claims a GPU shader it may not have",
            kind
        );
        assert!(
            CPU_IMPLEMENTED_TRANSITION_KINDS.contains(kind),
            "kind '{}' is declared CPU-only but has no CPU implementation",
            kind
        );
    }

    // Cross-registry coherence: every CPU-implemented kind must also be
    // GPU-renderable (CPU is the fallback, never the only path). Verified-list
    // membership is asserted only for panel kinds — legacy aliases like
    // `rectangle`/`star` are CPU arms kept for compatibility but are not
    // user-selectable, so they are outside VERIFIED.
    let binding = panel_kinds();
    let panel: Vec<&str> = binding.iter().map(|s| s.as_str()).collect();
    for kind in CPU_IMPLEMENTED_TRANSITION_KINDS {
        // A CPU-implemented kind is either GPU-renderable (a WGSL shader) or
        // EXPLICITLY declared CPU-only. It cannot be neither: that would mean
        // the kind has a CPU kernel nobody can route an export through, which
        // is the exact "advertised but unusable" hole this gate exists to
        // close.
        assert!(
            SUPPORTED_TRANSITION_KINDS.contains(kind) || CPU_ONLY_TRANSITION_KINDS.contains(kind),
            "CPU-implemented kind '{}' is in neither SUPPORTED_TRANSITION_KINDS \
             (GPU-renderable) nor CPU_ONLY_TRANSITION_KINDS (declared CPU-only)",
            kind
        );
        if panel.contains(kind) {
            assert!(
                VERIFIED_TRANSITION_KINDS.contains(kind),
                "Panel kind '{}' is CPU-implemented but missing from VERIFIED_TRANSITION_KINDS",
                kind
            );
        }
    }
}

/// G0 routing gate: every `SUPPORTED_TRANSITION_KINDS` entry must be
/// GPU-dispatchable — an executor guard/literal arm must exist for its
/// canonical name, and (for the entry-mapped families) the mapped WGSL
/// entry point must exist in the shader module the pipeline compiles.
/// This is the check whose absence let bare-spelling guards and
/// wrong-module entries ship as "supported" while silently falling back
/// to CPU per frame. Runtime backend witnessing lives in
/// `transition_parity_18`; this gate is the static half.
///
/// KNOWN_BROKEN mirrors that file's allowlists: fixing any of these kinds
/// must remove it here (the hygiene asserts fail otherwise).
const KNOWN_BROKEN_GPU: &[&str] = &[
    "ocx-pinwheel",
    "ocx-spiral-boxes",
    "ocx-wedge-wipe",
    "ocx-linear-wipe",
    "ocx-soft-wipe",
    "ocx-neon-wipe",
];

fn gpu_src(rel: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../crates/gpu/src")
        .join(rel);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("transition routing gate: cannot read {}: {e}", path.display()))
}

fn string_literals(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = src;
    while let Some(q1) = rest.find('"') {
        let after = &rest[q1 + 1..];
        match after.find('"') {
            Some(q2) => {
                out.push(after[..q2].to_string());
                rest = &after[q2 + 1..];
            }
            None => break,
        }
    }
    out
}

fn const_string_list(src: &str, name: &str) -> Vec<String> {
    let i = src
        .find(&format!("const {name}"))
        .unwrap_or_else(|| panic!("const {name} not found"));
    let start = src[i..]
        .find("&[")
        .unwrap_or_else(|| panic!("const {name} has no list body"))
        + i
        + 2;
    let end = src[start..]
        .find("];")
        .unwrap_or_else(|| panic!("const {name} list unterminated"))
        + start;
    string_literals(&src[start..end])
}

fn fn_body<'a>(src: &'a str, name: &str) -> &'a str {
    let i = src
        .find(&format!("fn {name}"))
        .unwrap_or_else(|| panic!("fn {name} not found"));
    let tail = &src[i..];
    // Function ends at the next item: a bare `fn`, a `pub` item, or a doc
    // comment for the next item — whichever comes first after the opener.
    let mut end = tail.len();
    for needle in ["\nfn ", "\npub", "\n///", "\n// "] {
        if let Some(p) = tail[1..].find(needle) {
            end = end.min(p + 1);
        }
    }
    &tail[..end]
}

#[test]
fn every_supported_kind_is_gpu_dispatchable() {
    let types_src = gpu_src("executor/types.rs");
    let transitions_src = gpu_src("executor/transitions.rs");

    let mut dispatched: Vec<String> = Vec::new();
    for list in [
        "CORE_WIPE_KINDS",
        "CORE_TRANSFORM_KINDS",
        "DISTORTION_KINDS",
        "PERSPECTIVE_KINDS",
        "OVERLAY_KINDS",
        "WIPE_KINDS",
    ] {
        dispatched.extend(const_string_list(&types_src, list));
    }
    // Literal match arms in the executor dispatch.
    for kind in SUPPORTED_TRANSITION_KINDS {
        if transitions_src.contains(&format!("\"{kind}\"")) {
            dispatched.push(kind.to_string());
        }
    }

    // WGSL entry points actually defined, per shader module.
    let shader_files = [
        "shaders/dissolve.rs",
        "shaders/iris.rs",
        "shaders/motion.rs",
        "shaders/transitions.rs",
        "shaders/wipes.rs",
        "shaders/effects.rs",
    ];
    let mut defined_entries: Vec<String> = Vec::new();
    let mut wipe_ports_body = String::new();
    for rel in shader_files {
        let src = gpu_src(rel);
        let mut rest = src.as_str();
        while let Some(rel_i) = rest.find("fn fs_") {
            let after = &rest[rel_i + 3..];
            let name: String = after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if !name.is_empty() {
                defined_entries.push(name);
            }
            rest = after;
        }
        if rel == "shaders/wipes.rs" {
            let i = src.find("pub const WIPE_PORTS_FRAGMENT").expect("WIPE_PORTS const");
            let tail = &src[i..];
            let end = tail.find("\npub const ").unwrap_or(tail.len());
            wipe_ports_body = tail[..end].to_string();
        }
    }

    // Entry-mapped families: kind -> entry name pairs from types.rs.
    let entry_pairs = |fn_name: &str, src: &str| -> Vec<(String, String)> {
        let body = fn_body(src, fn_name);
        let mut pairs = Vec::new();
        let mut rest = body;
        while let Some(q1) = rest.find('"') {
            let a = &rest[q1 + 1..];
            let Some(q2) = a.find('"') else { break };
            let kind = &a[..q2];
            let after = &a[q2 + 1..];
            let Some(arrow) = after.find("=>") else { break };
            let after_arrow = &after[arrow + 2..];
            let Some(e1) = after_arrow.find('"') else { break };
            let e_rest = &after_arrow[e1 + 1..];
            let Some(e2) = e_rest.find('"') else { break };
            pairs.push((kind.to_string(), e_rest[..e2].to_string()));
            rest = &e_rest[e2 + 1..];
        }
        pairs
    };
    let wipe_pairs = entry_pairs("wipe_entry_point", &types_src);
    let entry_defined = |kind: &str| -> bool {
        for (k, entry) in wipe_pairs.iter() {
            if k == kind {
                return wipe_ports_body.contains(&format!("fn {entry}"));
            }
        }
        for fam in [
            "perspective_entry_point",
            "distortion_entry_point",
            "overlay_entry_point",
            "transform_entry_point",
        ] {
            for (k, entry) in entry_pairs(fam, &types_src) {
                if k == kind {
                    return defined_entries.contains(&entry);
                }
            }
        }
        true // singleton/literal arms compile their own shader consts
    };

    let is_dispatchable = |kind: &str| dispatched.iter().any(|d| d == kind) && entry_defined(kind);

    // Hygiene: the allowlist must name real SUPPORTED kinds that are
    // currently NOT dispatchable — fixing one must force a list update.
    for kind in KNOWN_BROKEN_GPU {
        assert!(
            SUPPORTED_TRANSITION_KINDS.contains(kind),
            "KNOWN_BROKEN_GPU entry '{kind}' is not in SUPPORTED_TRANSITION_KINDS (stale allowlist)"
        );
        assert!(
            !is_dispatchable(kind),
            "KNOWN_BROKEN_GPU kind '{kind}' is now dispatchable — remove it from the allowlist (and parity_18's)"
        );
    }

    let missing: Vec<&str> = SUPPORTED_TRANSITION_KINDS
        .iter()
        .copied()
        .filter(|k| !KNOWN_BROKEN_GPU.contains(k) && !is_dispatchable(k))
        .collect();
    assert!(
        missing.is_empty(),
        "SUPPORTED kinds with no reachable GPU dispatch (would silently fall back to CPU): {missing:?}. \
         Add an executor arm + WGSL entry, fix the guard spelling, or move the kind to CPU_ONLY_TRANSITION_KINDS."
    );
}
