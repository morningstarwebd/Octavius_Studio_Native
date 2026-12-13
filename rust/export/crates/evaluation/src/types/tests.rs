use super::*;

#[cfg(test)]
mod provider_key_tests {
    use super::*;

    /// The provider key is the IDENTITY of a clip's decoder cursor, and
    /// every site that names one derives it here. A src that differs only by
    /// surrounding whitespace must therefore produce the SAME key — otherwise
    /// the provider map holds a key the renderer never asks for, the lookup
    /// falls back to the bare-`src` alias, and the clip is served the
    /// source's PRIMARY cursor: the shared cursor the per-clip key exists to
    /// avoid.
    #[test]
    fn a_padded_src_names_the_same_cursor_as_a_trimmed_one() {
        assert_eq!(
            provider_key_for("  clip.mp4  ", "c1"),
            provider_key_for("clip.mp4", "c1"),
            "a stray space must not move a clip onto another cursor"
        );
    }

    /// The key must still separate different clips and different sources.
    #[test]
    fn the_key_separates_clips_and_sources() {
        assert_ne!(
            provider_key_for("a.mp4", "c1"),
            provider_key_for("a.mp4", "c2")
        );
        assert_ne!(
            provider_key_for("a.mp4", "c1"),
            provider_key_for("b.mp4", "c1")
        );
    }

    /// The derived key can never collide with the bare-`src` alias it falls
    /// back to: the separator cannot occur in a path, so a key always
    /// contains it and a bare src never does.
    #[test]
    fn the_key_never_collides_with_the_bare_src_alias() {
        let key = provider_key_for("clip.mp4", "c1");
        assert!(
            key.contains('\u{1}'),
            "the key must carry the separator that no path can contain"
        );
        assert_eq!(key, "clip.mp4\u{1}c1");
        assert_ne!(key, "clip.mp4", "a key is never a bare src");
    }
}

#[cfg(test)]
mod transition_support_tests {
    use super::*;

    #[test]
    fn rendered_kinds_are_recognized() {
        for &k in SUPPORTED_TRANSITION_KINDS {
            assert!(is_rendered_transition_kind(k), "{} should be rendered", k);
        }
    }

    #[test]
    fn unknown_kind_falls_back_to_cross_dissolve() {
        assert_eq!(
            normalize_transition_kind("ocx-unknown-kind-xyz"),
            "ocx-cross-dissolve"
        );
        assert_eq!(normalize_transition_kind(""), "ocx-cross-dissolve");
        assert_eq!(normalize_transition_kind("garbage"), "ocx-cross-dissolve");
    }

    /// The formerly "hash/noise blocked" kinds now use the cross-backend
    /// deterministic integer hash (ihash/iinoise, identical in Preview GLSL
    /// and WGSL) and pass parity — they must be exportable.
    #[test]
    fn former_hash_noise_kinds_are_now_exportable() {
        for k in ["ocx-chaos", "ocx-typewriter-impact"] {
            assert!(
                validate_transition_supported(k).is_ok(),
                "{} passed parity and must be exportable",
                k
            );
        }
        // Truly unknown kinds still fail the gate.
        assert!(validate_transition_supported("garbage").is_err());
    }

    /// Verified kinds pass the export gate.
    #[test]
    fn verified_kinds_are_exportable() {
        for &k in VERIFIED_TRANSITION_KINDS {
            assert!(
                validate_transition_supported(k).is_ok(),
                "{} is VERIFIED and must be exportable",
                k
            );
        }
    }

    #[test]
    fn known_kind_passthrough() {
        assert_eq!(normalize_transition_kind("wipe"), "wipe");
        assert_eq!(
            normalize_transition_kind("ocx-cross-dissolve"),
            "ocx-cross-dissolve"
        );
    }

    #[test]
    fn the_donors_legacy_ids_are_their_own_kinds() {
        // The donor's `_legacy` ids are NOT aliases of the modern ones. The
        // donor's `legacy.rs` strips the suffix and dispatches on the base id,
        // but those arms render DIFFERENTLY from the modern ones - the
        // donor's own test asserts it (the legacy push, clock wipe, cross
        // zoom and whip all differ from their modern counterparts by more
        // than 1e-4).
        //
        // So each `_legacy` id is adopted as its own Octavius kind, and the
        // donor's legacy kernel renders it.
        for (legacy, own) in [
            ("cross_dissolve_legacy", "ocx-cross-dissolve-legacy"),
            ("additive_dissolve_legacy", "ocx-additive-dissolve-legacy"),
            ("film_dissolve_legacy", "ocx-film-dissolve-legacy"),
            ("dip_to_black_legacy", "ocx-dip-to-black-legacy"),
            ("dip_to_white_legacy", "ocx-dip-to-white-legacy"),
            ("clock_wipe_legacy", "ocx-clock-wipe-legacy"),
            ("radial_wipe_legacy", "ocx-radial-wipe-legacy"),
            ("push_legacy", "ocx-push-legacy"),
            ("whip_legacy", "ocx-whip-legacy"),
            ("slide_legacy", "ocx-slide-legacy"),
            ("cross_zoom_legacy", "ocx-cross-zoom-legacy"),
            ("split_legacy", "ocx-split-legacy"),
        ] {
            assert_eq!(resolve_donor_transition_alias(legacy), own);
            assert_eq!(normalize_transition_kind(legacy), own);
            assert!(
                is_rendered_transition_kind(legacy),
                "{legacy} must render as {own}"
            );
            assert!(
                CPU_IMPLEMENTED_TRANSITION_KINDS.contains(&own),
                "{own} must have a CPU kernel"
            );
        }

        // `morph_cut` IS the donor's plain cross dissolve (donor
        // transitions/mod.rs:21), so it resolves to the cross dissolve.
        assert_eq!(
            resolve_donor_transition_alias("morph_cut"),
            "ocx-cross-dissolve"
        );
        assert_eq!(normalize_transition_kind("morph_cut"), "ocx-cross-dissolve");
    }

    /// PRA-03: the shared fail-closed export gate. Verified kinds (including
    /// donor aliases that resolve to verified kinds) produce no blockers;
    /// unknown/future/empty kinds are blocked with id, kind and location.
    #[test]
    fn export_blockers_reject_unknown_and_empty_kinds() {
        let blockers = export_transition_blockers([
            ("t-ok", "ocx-cross-dissolve", Some(1000.0)),
            ("t-wipe", "wipe", Some(2000.0)),
            ("t-donor", "morph_cut", Some(3000.0)),
            ("t-legacy", "cross_dissolve_legacy", Some(4000.0)),
        ]);
        assert!(blockers.is_empty(), "verified kinds must not block: {blockers:?}");

        let blockers = export_transition_blockers([
            ("t-bad", "future-kind-xyz", Some(5000.0)),
            ("t-empty", "", None),
        ]);
        assert_eq!(blockers.len(), 2);
        assert!(blockers[0].contains("t-bad"), "must name the transition: {}", blockers[0]);
        assert!(blockers[0].contains("future-kind-xyz"), "must name the kind: {}", blockers[0]);
        assert!(blockers[0].contains("5000ms"), "must carry timeline location: {}", blockers[0]);
        assert!(blockers[0].contains("UNSUPPORTED_TRANSITION"), "must carry the gate reason: {}", blockers[0]);
        assert!(blockers[1].contains("t-empty"), "empty kind blocked by id: {}", blockers[1]);
    }

    /// PRA-03 invariant: every kind with an actual native implementation
    /// (GPU-supported or CPU-implemented) is export-verified today. If a
    /// future kind is implemented without verification, this fails loudly
    /// instead of letting export silently degrade.
    #[test]
    fn every_implemented_kind_is_export_verified() {
        for &k in SUPPORTED_TRANSITION_KINDS {
            assert!(
                is_exportable_transition_kind(k),
                "GPU-supported {k} must be export-verified or preflight will reject real projects"
            );
        }
        for &k in CPU_IMPLEMENTED_TRANSITION_KINDS {
            assert!(
                is_exportable_transition_kind(k),
                "CPU-implemented {k} must be export-verified or preflight will reject real projects"
            );
        }
    }

    /// FX-3: `fi-*` panel kinds are CPU-implemented through their donor
    /// kernels (the renderer dispatch resolves the same spellings), so a
    /// GPU-less export renders the donor effect instead of failing the
    /// GPU-required gate or degrading to a cross-dissolve.
    #[test]
    fn fi_kinds_are_cpu_implemented_via_donor_spelling() {
        for kind in [
            "ocx-chaos",
            "ocx-earthquake",
            "ocx-mosaic-impact",
            "ocx-star-wipe-impact",
            "ocx-block-motion",
            "ocx-3d-roll",
            "ocx-mirror-impact",
            "ocx-glitch-2",
            "ocx-page-peel-impact",
            "ocx-stretch-impact",
        ] {
            assert!(
                is_cpu_implemented_transition_kind(kind),
                "{kind} must be CPU-implemented via its donor spelling {}",
                fi_cpu_spelling(kind)
            );
        }
        assert!(
            !is_cpu_implemented_transition_kind("ocx-blur-to-color"),
            "no donor equivalent: stays GPU-only (loud CPU degrade)"
        );
        assert!(!is_cpu_implemented_transition_kind("no-such-kind"));
        // Non-fi kinds unaffected.
        assert!(is_cpu_implemented_transition_kind("ocx-chaos"));
        assert!(is_cpu_implemented_transition_kind("ocx-cross-dissolve"));
    }
}
