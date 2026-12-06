use super::*;

/// Returns true if the GPU executor has a shader to render this transition kind.
pub fn is_rendered_transition_kind(kind: &str) -> bool {
    let kind = resolve_donor_transition_alias(kind);
    SUPPORTED_TRANSITION_KINDS.contains(&kind) || CPU_ONLY_TRANSITION_KINDS.contains(&kind)
}

/// Strict resolver: maps a transition kind (after donor-alias resolution) to
/// the canonical kind in `SUPPORTED_TRANSITION_KINDS`, or `None` when the kind
/// cannot be rendered at all.
///
/// This is the ONLY resolution the graph builder and the executors should use.
/// [`normalize_transition_kind`] deliberately keeps a forgiving
/// cross-dissolve fallback for a single internal shader-dispatch site, and
/// callers that can act on an unsupported kind must use THIS function instead
/// so an unknown kind is reported rather than quietly rendered as a dissolve.
///
/// A caller receiving `None` must fail loudly (or omit the transition and
/// report it) — it must never substitute `cross-dissolve` on its own.
pub fn resolve_transition_kind(kind: &str) -> Option<&'static str> {
    let kind = resolve_donor_transition_alias(kind);
    // A kind is renderable if EITHER backend can render it: the GPU list
    // (`SUPPORTED_TRANSITION_KINDS`) or the CPU-only donor ports
    // (`CPU_ONLY_TRANSITION_KINDS`). A CPU-only kind really does render -
    // on the CPU - so resolving it to `None` here would make it degrade to
    // cross-dissolve and the donor's kernel would never run.
    //
    // The GPU executor still bails loudly on a kind it has no shader for
    // (the never-fail contract), and the renderer routes the frames that carry
    // one to the CPU compositor, so the GPU and the CPU never draw DIFFERENT
    // algorithms.
    SUPPORTED_TRANSITION_KINDS
        .iter()
        .chain(CPU_ONLY_TRANSITION_KINDS.iter())
        .copied()
        .find(|&k| k == kind)
}

/// Maps any transition kind (including unknown / corrupted / empty) to a kind
/// the GPU executor can render. Unknown kinds degrade to `cross-dissolve`.
///
/// **This is a last-resort internal shader-dispatch helper, not a policy.**
/// New code must use [`resolve_transition_kind`] and log loudly on `None`.
/// The EXPORT path never reaches this helper with an unverified kind:
/// preflight rejects the job first via [`export_transition_blockers`]
/// (fail-closed, PRA-03). This fallback remains for preview/internal
/// dispatch sites only, where it is always paired with an error diagnostic.
pub fn normalize_transition_kind(kind: &str) -> &'static str {
    resolve_transition_kind(kind).unwrap_or(FALLBACK_TRANSITION_KIND)
}

/// Donor (FilmCraft) legacy transition ids, pixel-identical to their base
/// arms (`filmcraft-main/crates/render/src/transitions/legacy.rs` strips
/// `_legacy` and dispatches on the base id). Resolves to the host canonical
/// kind so legacy ids validate and render as their verified base instead of
/// degrading to cross-dissolve. `split_legacy` is excluded on purpose (donor
/// `split` differs from host center-split; adopted as its own kind).
pub fn resolve_donor_transition_alias(kind: &str) -> &str {
    match kind {
        // `morph_cut` IS the donor's plain cross dissolve (donor
        // `transitions/mod.rs:21` says so outright), so it resolves to the
        // cross dissolve.
        "morph_cut" => "cross-dissolve",
        // The donor's `_legacy` ids are their OWN kernels, not aliases of the
        // modern ones. The donor's `legacy.rs` strips the suffix and
        // dispatches on the base id, but those arms render DIFFERENTLY from
        // the modern ones - the donor's own test asserts it (the legacy push,
        // clock wipe, cross zoom and whip all differ from their modern
        // counterparts by more than 1e-4). So each one is adopted as its
        // own kind.
        "cross_dissolve_legacy" => "cross-dissolve-legacy",
        "additive_dissolve_legacy" => "additive-dissolve-legacy",
        "film_dissolve_legacy" => "film-dissolve-legacy",
        "dip_to_black_legacy" => "dip-to-black-legacy",
        "dip_to_white_legacy" => "dip-to-white-legacy",
        "clock_wipe_legacy" => "clock-wipe-legacy",
        "radial_wipe_legacy" => "radial-wipe-legacy",
        "push_legacy" => "push-legacy",
        "whip_legacy" => "whip-legacy",
        "slide_legacy" => "slide-legacy",
        "cross_zoom_legacy" => "cross-zoom-legacy",
        "split_legacy" => "split-legacy",
        other => other,
    }
}

/// Returns true if this transition kind is PARITY-VERIFIED (faithful native
/// port with Preview-vs-Native MSE <= threshold evidence) and therefore
/// exportable. This is the EXPORT gate: implemented-but-unverified kinds are
/// deliberately excluded so an old project can never silently export a
/// best-effort approximation or a cross-dissolve substitution.
pub fn is_exportable_transition_kind(kind: &str) -> bool {
    VERIFIED_TRANSITION_KINDS.contains(&kind)
}

/// Validates that the native runtime can render `kind` with PARITY evidence.
/// Returns an error message carrying the kind and its family when the kind is
/// not parity-verified, so the export job fails loudly with
/// UNSUPPORTED_TRANSITION (instead of silently degrading).
pub fn validate_transition_supported(kind: &str) -> Result<(), String> {
    let kind = resolve_donor_transition_alias(kind);
    if is_exportable_transition_kind(kind) {
        Ok(())
    } else {
        let family = family_of(kind).unwrap_or("unknown");
        Err(format!(
            "UNSUPPORTED_TRANSITION kind='{}' family='{}' — not parity-verified for native export (Preview-vs-Native MSE gate); export must not silently degrade. stage=capability/parity",
            kind, family
        ))
    }
}

/// The single fail-closed export gate for transitions (PRA-03).
///
/// Given `(id, kind, timeline_location_ms)` for every transition in a
/// project/snapshot, returns one blocker string per transition that
/// [`validate_transition_supported`] rejects. Export preflight in BOTH
/// runtime paths (shell pipeline + WS job) must abort on any blocker before
/// rendering: an unverified kind must never reach dispatch, where
/// [`normalize_transition_kind`] would silently substitute cross-dissolve.
/// Preview does not use this gate (preview approximation is a display
/// choice; export substitution would corrupt the delivered file).
pub fn export_transition_blockers<'a>(
    transitions: impl IntoIterator<Item = (&'a str, &'a str, Option<f64>)>,
) -> Vec<String> {
    transitions
        .into_iter()
        .filter_map(|(id, kind, location_ms)| match validate_transition_supported(kind) {
            Ok(()) => None,
            Err(msg) => {
                let whereabouts = location_ms
                    .map(|ms| format!("at {ms:.0}ms"))
                    .unwrap_or_else(|| "at unknown timeline position".to_string());
                Some(format!(
                    "transition '{id}' (kind='{kind}') {whereabouts}: {msg}"
                ))
            }
        })
        .collect()
}

/// Transition kinds implemented by the CPU renderer's
/// `ner_renderer::apply_transition_pixel` (the per-pixel CPU fallback used
/// when the GPU path is unavailable). This is the single source of truth for
/// CPU transition coverage — the preflight/backend-selection registries and
/// the CI parity gate both derive from it, so a kind added to the editor
/// panel without a CPU implementation fails coverage checks instead of
/// silently degrading to cross-dissolve at export time.
///
/// IMPORTANT: a kind absent here still exports — `apply_transition_pixel`
/// logs a diagnostic and renders `FALLBACK_TRANSITION_KIND` (cross-dissolve).
/// Exports must never abort because of an unsupported transition.
pub const CPU_IMPLEMENTED_TRANSITION_KINDS: &[&str] = &[
    "additive-dissolve",
    "circle",
    "clockWipe",
    "cross-dissolve",
    "dip-to-black",
    "dip-to-white",
    "fade",
    "iris-box",
    "iris-cross",
    "iris-diamond",
    "iris-round",
    "page-peel",
    "page-turn",
    "push",
    "rectangle",
    "slide",
    "star",
    "wipe",
    "band-slide",
    "center-split",
    "checkerboard",
    "cross-zoom",
    "film-dissolve",
    "inset",
    "non-additive-dissolve",
    "pinwheel",
    "radial-wipe",
    "random-blocks",
    "random-wipe",
    "spiral-boxes",
    "wedge-wipe",
    "whip",
    "burn-alpha",
    "dip-to-color",
    "luma-fade",
    "linear-wipe",
    "soft-wipe",
    "star-wipe",
    "panel-wipe",
    "plateau-wipe",
    "stretch-wipe",
    "neon-wipe",
    "barn-doors",
    "vr-iris-wipe",
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid-distortion",
    "tv-power",
    "vhs-damage",
    "vr-chroma-leaks",
    "vr-light-leaks",
    "vr-gradient-wipe",
    "vr-light-rays",
    "vr-mobius-zoom",
    "vr-random-blocks",
    "vr-spherical-blur",
    "shape-dissolve",
    "shape-flow",
    "text-animator",
    "typewriter",
    "burn-chroma",
    "chroma-leak",
    "light-leak",
    "zoom-blur",
    "directional-blur-transition",
    "flare",
    "flash",
    "glow",
    "lens-blur",
    "light-sweep",
    "phosphor",
    "radial-blur",
    "ray",
    "solarize",
    "stripe",
    "venetian-blinds",
    "checker-wipe",
    "gradient-wipe",
    "split-legacy",
    "flip-over",
    "cube-spin",
    "blur-dissolve",
    "mosaic-transition",
    "cross-dissolve-legacy",
    "additive-dissolve-legacy",
    "film-dissolve-legacy",
    "dip-to-black-legacy",
    "dip-to-white-legacy",
    "clock-wipe-legacy",
    "radial-wipe-legacy",
    "push-legacy",
    "whip-legacy",
    "slide-legacy",
    "cross-zoom-legacy",
    "split",
    "roll",
    "roll-3d",
    "film-roll",
    "stretch",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "frame",
    "louver",
    "mirror-transition",
    "slice",
    "wave",
    "motion-camera",
    "motion-tween",
];

/// Transition kinds that have a native CPU kernel but NO WGSL shader.
///
/// WHY THIS TIER EXISTS
/// -------------------
/// A donor transition can be ported faithfully to the CPU long before it has
/// a GPU counterpart. Such a kind is a FIRST-CLASS citizen, not a gap: the
/// export detects it and produces the donor's result, drawing the frames that
/// carry it on the CPU compositor while the rest of the timeline stays on the
/// GPU (see `renderer::pipeline::cpu_only_transition_in_frame`).
///
/// The list is the machine-checkable statement of "this kind is CPU-only".
/// It must be a SUBSET of [`CPU_IMPLEMENTED_TRANSITION_KINDS`] and
/// DISJOINT from `SUPPORTED_TRANSITION_KINDS` (which is the GPU-renderable
/// list). The CI gate `cpu_implemented_kinds_exist_in_gpu_lists` enforces
/// both invariants, so a kind cannot silently claim GPU support it does not
/// have, and cannot be CPU-only without saying so.
pub const CPU_ONLY_TRANSITION_KINDS: &[&str] = &[
    "burn-alpha",
    "dip-to-color",
    "luma-fade",
    "star-wipe",
    "panel-wipe",
    "plateau-wipe",
    "stretch-wipe",
    "barn-doors",
    "circle",
    "iris-box",
    "iris-diamond",
    "iris-cross",
    "inset",
    "radial-wipe",
    "clockWipe",
    "vr-iris-wipe",
    "chaos",
    "earthquake",
    "flicker",
    "glass",
    "glitch",
    "grunge",
    "kaleidoscope",
    "liquid-distortion",
    "tv-power",
    "vhs-damage",
    "vr-chroma-leaks",
    "vr-light-leaks",
    "vr-gradient-wipe",
    "vr-light-rays",
    "vr-mobius-zoom",
    "vr-random-blocks",
    "vr-spherical-blur",
    "shape-dissolve",
    "shape-flow",
    "text-animator",
    "typewriter",
    "burn-chroma",
    "chroma-leak",
    "light-leak",
    "cross-zoom",
    "zoom-blur",
    "directional-blur-transition",
    "flare",
    "flash",
    "glow",
    "lens-blur",
    "light-sweep",
    "phosphor",
    "radial-blur",
    "ray",
    "solarize",
    "stripe",
    "film-dissolve",
    "additive-dissolve",
    "dip-to-black",
    "dip-to-white",
    "wipe",
    "venetian-blinds",
    "checker-wipe",
    "gradient-wipe",
    "center-split",
    "split-legacy",
    "band-slide",
    "flip-over",
    "cube-spin",
    "page-turn",
    "blur-dissolve",
    "mosaic-transition",
    "non-additive-dissolve",
    "cross-dissolve-legacy",
    "additive-dissolve-legacy",
    "film-dissolve-legacy",
    "dip-to-black-legacy",
    "dip-to-white-legacy",
    "clock-wipe-legacy",
    "radial-wipe-legacy",
    "push-legacy",
    "whip-legacy",
    "slide-legacy",
    "cross-zoom-legacy",
    "push",
    "slide",
    "split",
    "whip",
    "roll",
    "roll-3d",
    "film-roll",
    "stretch",
    "block-motion",
    "flip-motion",
    "spin-3d",
    "spinback-3d",
    "fold-motion",
    "pop-motion",
    "pull-motion",
    "spin-motion",
    "spring-motion",
    "travel-motion",
    "frame",
    "louver",
    "mirror-transition",
    "page-peel",
    "slice",
    "wave",
    "motion-camera",
    "motion-tween",
];

/// FX-3: map a FilmImpact panel kind (`fi-*`) to the donor/CPU spelling
/// the CPU coverage list uses (`fi-chaos` → `chaos`, `fi-mosaic-impact` →
/// `mosaic-transition`). Generic rule: strip the `fi-` prefix and the
/// `-impact` suffix; irregular names are tabled. `fi-blur-to-color` has
/// NO donor equivalent (GPU bespoke only) and maps to a spelling absent
/// from the CPU list, so coverage correctly reports it unimplemented.
/// Keep in sync with `ner_renderer::vendor::transitions::donor_id`.
pub fn fi_cpu_spelling(kind: &str) -> &str {
    match kind {
        "fi-mosaic-impact" => "mosaic-transition",
        "fi-glitch-2" => "glitch",
        "fi-3d-roll" => "roll-3d",
        "fi-3d-spin" => "spin-3d",
        "fi-mirror-impact" => "mirror-transition",
        other => {
            let base = other.strip_prefix("fi-").unwrap_or(other);
            base.strip_suffix("-impact").unwrap_or(base)
        }
    }
}

/// Returns true if the CPU renderer has a dedicated implementation
/// for this transition kind (i.e. it does NOT degrade to cross-dissolve).
/// FX-3: `fi-*` kinds count when their donor spelling is CPU-implemented,
/// matching the renderer donor dispatch.
pub fn is_cpu_implemented_transition_kind(kind: &str) -> bool {
    CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&kind)
        || CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&fi_cpu_spelling(kind))
}

/// Returns true if the kind is CPU-only: it has a CPU kernel and no GPU
/// shader, so the frames carrying it are drawn by the CPU compositor
/// (`RenderPipeline` routes them per frame; the rest of the timeline stays on
/// the GPU).
pub fn is_cpu_only_transition_kind(kind: &str) -> bool {
    CPU_ONLY_TRANSITION_KINDS.contains(&kind)
}

/// Returns true when ONLY the CPU compositor can draw this kind.
///
/// Resolves the donor `_legacy` alias first, because the lists are keyed by the
/// canonical spelling while snapshots can carry the donor's.
pub fn transition_requires_cpu_renderer(kind: &str) -> bool {
    is_cpu_only_transition_kind(resolve_donor_transition_alias(kind))
}

pub use crate::transition_catalog::{capability_report, family_of, TransitionCapabilityReport};
