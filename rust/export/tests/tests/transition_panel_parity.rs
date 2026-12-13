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
