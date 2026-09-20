//! Lock 6 — the native-preview default policy, in exactly one place.
//!
//! WHY THIS IS A MODULE AND NOT A LITERAL
//! --------------------------------------
//! `PreviewConfig::default()` used to be `enabled: false`, hardcoded in the
//! Tauri shell. Lock 6 says the flip to "native preview is the desktop default"
//! must be a **recorded exit condition, never a silent default change** — so
//! the decision has one home, is readable from tests, and cannot be changed by
//! editing a literal somewhere in the shell.
//!
//! THE TWO STATES
//! --------------
//! * [`PreviewDefault::Migration`] — the toggle exists as a diagnostic and
//!   fallback switch, the default is OFF, and the Remotion composition is the
//!   normal preview. This is the state during migration, and it is also what
//!   the web build keeps permanently.
//! * [`PreviewDefault::NativeAuthoritative`] — the desktop default is ON: the
//!   native renderer is authoritative and the toggle becomes a
//!   diagnostic/recovery control.
//!
//! WHY THE FLIP IS GATED
//! ---------------------
//! The plan's proof gate (GATE 2: real WebView + GPU, frame parity, in/out,
//! loop, scrub, seek) is protocol-ready but **not yet run**
//! (`verify/parity/PARITY_REPORT.md` §GATE 2). Flipping the default ahead of
//! that evidence would claim a proof that does not exist, which is precisely
//! what Lock 6 forbids. So [`PREVIEW_DEFAULT`] stays `Migration` and
//! [`PROOF_RECORDED`] stays `false`, and the test below makes an accidental
//! flip fail loudly instead of shipping quietly.
//!
//! HOW TO FLIP (the recorded exit procedure)
//! -----------------------------------------
//! 1. Run the GATE 2 proof and record PASS in `verify/parity/PARITY_REPORT.md`.
//! 2. Set [`PROOF_RECORDED`] to `true` **and** [`PREVIEW_DEFAULT`] to
//!    `NativeAuthoritative` in the same change.
//! 3. Update the policy section of `docs/NATIVE_PARITY_MEMORY.md`.
//!
//! No UI change is needed when this happens: the toggle already adopts the
//! shell's answer on mount (`adoptNativePreviewDefault` in
//! `player/native-preview-driver.ts`), so the flip propagates by itself.

/// Which preview renderer the desktop application treats as authoritative.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewDefault {
    /// Migration: native preview is opt-in (the toggle), Remotion is normal.
    /// The web build keeps this permanently.
    Migration,
    /// Final: native preview is the desktop default; the toggle is a
    /// diagnostic/fallback control.
    NativeAuthoritative,
}

/// The current policy. See the module header before changing it.
pub const PREVIEW_DEFAULT: PreviewDefault = PreviewDefault::Migration;

/// Whether the Lock 6 proof run (GATE 2) has been recorded as passing.
///
/// This is deliberately a separate constant from [`PREVIEW_DEFAULT`]: it lets a
/// test fail when someone flips the default without the evidence, which is the
/// only failure mode that actually matters here.
pub const PROOF_RECORDED: bool = false;

/// The default value of `PreviewConfig::enabled` on the desktop.
///
/// The shell calls this instead of hardcoding `false`, so the policy has a
/// single home. Outside the native shell this value is never consulted — the
/// web build has no native preview at all.
pub fn default_preview_enabled() -> bool {
    matches!(PREVIEW_DEFAULT, PreviewDefault::NativeAuthoritative)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The load-bearing guard: an authoritative default is only allowed once
    /// the proof is recorded. Flipping `PREVIEW_DEFAULT` alone fails here.
    #[test]
    fn the_default_never_outruns_the_recorded_proof() {
        if PREVIEW_DEFAULT == PreviewDefault::NativeAuthoritative {
            assert!(
                PROOF_RECORDED,
                "PREVIEW_DEFAULT is NativeAuthoritative but PROOF_RECORDED is false. \
                 Lock 6 requires the GATE 2 proof run to be recorded BEFORE the default \
                 flips; see verify/parity/PARITY_REPORT.md §GATE 2 and this module's header."
            );
        }
    }

    /// The enabled flag and the policy must agree — two sources of truth for
    /// the same decision is the bug this module exists to remove.
    #[test]
    fn default_enabled_matches_the_policy() {
        assert_eq!(
            default_preview_enabled(),
            PREVIEW_DEFAULT == PreviewDefault::NativeAuthoritative
        );
    }

    /// During migration the default must be OFF: the plan keeps the verified
    /// transport behaviour unchanged until a real user action opts in.
    #[test]
    fn migration_keeps_the_default_off() {
        if PREVIEW_DEFAULT == PreviewDefault::Migration {
            assert!(
                !default_preview_enabled(),
                "Migration policy must not enable native preview by default"
            );
        }
    }
}
