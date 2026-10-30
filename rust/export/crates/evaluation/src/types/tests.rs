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
            normalize_transition_kind("fi-unknown-kind-xyz"),
            "cross-dissolve"
        );
        assert_eq!(normalize_transition_kind(""), "cross-dissolve");
        assert_eq!(normalize_transition_kind("garbage"), "cross-dissolve");
    }

    /// The formerly "hash/noise blocked" kinds now use the cross-backend
    /// deterministic integer hash (ihash/iinoise, identical in Preview GLSL
    /// and WGSL) and pass parity — they must be exportable.
    #[test]
    fn former_hash_noise_kinds_are_now_exportable() {
        for k in ["fi-chaos", "fi-typewriter-impact"] {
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
            normalize_transition_kind("cross-dissolve"),
            "cross-dissolve"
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
            ("cross_dissolve_legacy", "cross-dissolve-legacy"),
            ("additive_dissolve_legacy", "additive-dissolve-legacy"),
            ("film_dissolve_legacy", "film-dissolve-legacy"),
            ("dip_to_black_legacy", "dip-to-black-legacy"),
            ("dip_to_white_legacy", "dip-to-white-legacy"),
            ("clock_wipe_legacy", "clock-wipe-legacy"),
            ("radial_wipe_legacy", "radial-wipe-legacy"),
            ("push_legacy", "push-legacy"),
            ("whip_legacy", "whip-legacy"),
            ("slide_legacy", "slide-legacy"),
            ("cross_zoom_legacy", "cross-zoom-legacy"),
            ("split_legacy", "split-legacy"),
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
            "cross-dissolve"
        );
        assert_eq!(normalize_transition_kind("morph_cut"), "cross-dissolve");
    }
}
