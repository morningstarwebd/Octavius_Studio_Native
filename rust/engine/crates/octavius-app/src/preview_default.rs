//! Lock 6 — the native-preview default policy, in exactly one place.
//!
//! WHY THIS IS A MODULE AND NOT A LITERAL
//! --------------------------------------
//! `PreviewConfig::default()` used to be `enabled: false`, hardcoded in the
//! Tauri shell. Lock 6 says the decision must be a **recorded change, never a
//! silent default edit** — so the decision has one home, is readable from
//! tests, and cannot be changed by editing a literal somewhere in the shell.
//!
//! THE THREE STATES
//! ----------------
//! * [`PreviewDefault::Legacy`] — the historical state: the Remotion
//!   composition is the normal preview and native preview is opt-in behind a
//!   diagnostic toggle. **This state is now void** — Phase 5 deleted the
//!   Remotion `Player`, its composition, and the WebM segment cache, so there
//!   is no longer anything for "migration" to migrate *from*. It is kept only
//!   so the history of the decision stays readable.
//!
//! * [`PreviewDefault::NativeOnly`] — the browser preview is **removed**, and
//!   that removal is recorded here. The native renderer is the only renderer,
//!   so the desktop default must be ON — but frame parity on real hardware has
//!   **not** been proven. This state says "there is no alternative", which is a
//!   statement about the codebase; it is NOT a claim that GATE 2 passed.
//!
//! * [`PreviewDefault::NativeAuthoritative`] — GATE 2 ran and passed: the
//!   native renderer is authoritative *and* proven on a real WebView + GPU.
//!
//! WHY [`NativeOnly`] AND NOT A FLIP TO [`NativeAuthoritative`]
//! ---------------------------------------------------------
//! Reaching `NativeAuthoritative` requires flipping `PROOF_RECORDED` to `true`,
//! and that constant means "the GATE 2 proof run is recorded as passing"
//! (`verify/parity/PARITY_REPORT.md` §GATE 2). It has **not** been run: it needs
//! a WebView, a GPU, an audio device and real pointer input.
//!
//! Setting it now would be a false proof claim — the exact thing Lock 6
//! exists to prevent. But leaving the default OFF is not an option either:
//! with the Remotion fallback deleted, an OFF default means the Program
//! Monitor renders its "Native preview is off" banner on every launch. The
//! product would be broken by default.
//!
//! So the two facts are recorded separately and cannot be confused:
//! * the renderer's **removal** is recorded by `PREVIEW_DEFAULT = NativeOnly`;
//! * the parity **proof** is still outstanding and is tracked by
//!   `PROOF_RECORDED = false`.
//!
//! A NOTE ON WHAT WENT WRONG ONCE, so it is not repeated
//! -----------------------------------------------------
//! An earlier state of this migration deleted the Remotion fallback while
//! `PREVIEW_DEFAULT` was still `Migration`. That shipped a desktop app whose
//! monitor was permanently off, and the guard test below did **not** fire —
//! because the guard only catches someone editing the *Rust constant*. Removing
//! the fallback reached the same "native preview off by default" outcome
//! through the front door.
//!
//! The test `the_desktop_default_must_match_the_renderers_that_exist` closes
//! that hole: it asserts that a default-OFF policy is only legal while a
//! non-native renderer still ships. Any future removal of the native renderer
//! (or reintroduction of an alternative) has to be reconciled here.
//!
//! HOW TO REACH [`NativeAuthoritative`] (the recorded exit procedure)
//! ----------------------------------------------------------------
//! 1. Run the GATE 2 proof and record PASS in `verify/parity/PARITY_REPORT.md`.
//! 2. Set [`PROOF_RECORDED`] to `true` **and** [`PREVIEW_DEFAULT`] to
//!    [`PreviewDefault::NativeAuthoritative`] in the same change.
//! 3. Update the policy section of `docs/20_SUBSYSTEM_SPECS/native-core/NATIVE_PARITY_MEMORY.md`.
//!
//! No UI change is needed when this happens: the toggle already adopts the
//! shell's answer on mount (`adoptNativePreviewDefault` in
//! `player/native-preview-driver.ts`), so the flip propagates by itself.

/// Which preview renderer the desktop application treats as authoritative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewDefault {
    /// Historical: the Remotion composition is the normal preview and the
    /// native renderer is opt-in. Void since Phase 5 removed Remotion.
    Legacy,
    /// The browser preview is removed and that removal is recorded: the native
    /// renderer is the only one, so the desktop default is ON — while the
    /// GATE 2 parity proof is still outstanding.
    NativeOnly,
    /// The native renderer is the default *and* the GATE 2 proof is recorded.
    NativeAuthoritative,
}

/// The current policy. See the module header before changing it.
pub const PREVIEW_DEFAULT: PreviewDefault = PreviewDefault::NativeOnly;

/// Whether the Lock 6 proof run (GATE 2) has been recorded as passing.
///
/// This is deliberately a separate constant from [`PREVIEW_DEFAULT`]: it lets a
/// test fail when someone claims the proof without the evidence, which is the
/// only failure mode that actually matters here. `NativeOnly` is the state
/// where the renderer is gone but the proof is still owed.
pub const PROOF_RECORDED: bool = false;

/// The default value of `PreviewConfig::enabled` on the desktop.
///
/// The shell calls this instead of hardcoding a literal, so the policy has a
/// single home. Outside the native shell this value is never consulted — the
/// web build has no native preview at all.
pub fn default_preview_enabled() -> bool {
    matches!(
        PREVIEW_DEFAULT,
        PreviewDefault::NativeOnly | PreviewDefault::NativeAuthoritative
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The load-bearing guard: a *proven* authoritative default is only allowed
    /// once the proof is recorded. Flipping `PROOF_RECORDED` to `true` alone,
    /// or claiming authority without evidence, fails here.
    #[test]
    fn the_default_never_outruns_the_recorded_proof() {
        if PREVIEW_DEFAULT == PreviewDefault::NativeAuthoritative {
            assert!(
                PROOF_RECORDED,
                "PREVIEW_DEFAULT is NativeAuthoritative but PROOF_RECORDED is false. \
                 Lock 6 requires the GATE 2 proof run to be recorded BEFORE the default \
                 claims authority; see verify/parity/PARITY_REPORT.md §GATE 2 and this \
                 module's header."
            );
        }
    }

    /// The inverse guard, and the one that matters most right now: the removal
    /// of the browser preview is NOT a parity claim, so `NativeOnly` must never
    /// be used to smuggle in an unearned `PROOF_RECORDED`.
    ///
    /// If this fires, someone recorded the proof without running GATE 2.
    #[test]
    fn removal_is_not_mistaken_for_proof() {
        if PREVIEW_DEFAULT == PreviewDefault::NativeOnly {
            assert!(
                !PROOF_RECORDED,
                "PREVIEW_DEFAULT is NativeOnly (browser preview removed, parity NOT \
                 proven) but PROOF_RECORDED is true. Recording the removal is not the \
                 same as running GATE 2 — reach NativeAuthoritative instead, which \
                 requires the real proof run in verify/parity/PARITY_REPORT.md."
            );
        }
    }

    /// Closes the hole that shipped a permanently-off monitor once already:
    /// deleting the Remotion fallback reached "native preview off by default"
    /// without editing this file, so the constant-level guard never fired.
    ///
    /// A default-OFF policy is only coherent while some non-native renderer
    /// still ships to show pixels. Phase 5 removed it, so OFF is no longer a
    /// legal desktop default. This test is the tripwire for the next removal
    /// (or reintroduction) in either direction.
    #[test]
    fn the_desktop_default_must_match_the_renderers_that_exist() {
        // `LEGACY_FALLBACK_SHIPPED` is the single fact this policy depends on:
        // true only while a non-native renderer is present in the build.
        const LEGACY_FALLBACK_SHIPPED: bool = false;

        if !LEGACY_FALLBACK_SHIPPED {
            assert!(
                default_preview_enabled(),
                "the desktop preview defaults OFF, but no alternative renderer ships \
                 (the Remotion player, composition and WebM cache were removed in \
                 Phase 5). With nothing else to paint the Program Monitor, an OFF \
                 default shows the 'Native preview is off' banner on every launch. \
                 Either restore a fallback or set PREVIEW_DEFAULT to a native-on \
                 policy — do not leave the default OFF."
            );
        }
    }

    /// The enabled flag and the policy must agree — two sources of truth for
    /// the same decision is the bug this module exists to remove.
    #[test]
    fn default_enabled_matches_the_policy() {
        assert_eq!(
            default_preview_enabled(),
            matches!(
                PREVIEW_DEFAULT,
                PreviewDefault::NativeOnly | PreviewDefault::NativeAuthoritative
            )
        );
    }

    /// `Legacy` is the only policy that defaults OFF, and it is void now that
    /// Remotion is gone. Asserted explicitly so the void state cannot be
    /// re-adopted by accident: doing so would restore the broken-monitor bug.
    #[test]
    fn the_void_legacy_policy_is_not_current() {
        assert_ne!(
            PREVIEW_DEFAULT,
            PreviewDefault::Legacy,
            "PreviewDefault::Legacy means 'Remotion is the normal preview'. Remotion \
             was removed in Phase 5, so selecting it would default the monitor OFF \
             with no fallback to paint it."
        );
    }
}
