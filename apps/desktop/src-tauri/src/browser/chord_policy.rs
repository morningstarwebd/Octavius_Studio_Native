//! The keyboard fence for every agent-synthesised key event.
//!
//! `runtime.rs:10-12` states why this exists: the worker's protocol is
//! reachable by anything that can write to its stdin, so a compromised caller
//! must not be able to synthesise keys the tool layer never offered. That fence
//! was an eleven-element `&[&str]` with no deny-list and no reason codes.
//!
//! Phase 3 adds chords (§6 copy/paste, shortcuts). A wildcard would defeat the
//! fence, so the set stays **closed and explicit**, and this module adds the two
//! things the bare slice lacked:
//!
//!   * a **deny-list** of browser-chrome shortcuts, so `Ctrl+W` / `Ctrl+T` /
//!     `Ctrl+L` / `F5` are refused *by name* rather than merely absent, and
//!   * a **reason** for every refusal, so `browser_keyboard` can tell the model
//!     why instead of returning an opaque `ACTION_NOT_ALLOWED`.
//!
//! ## Precedence
//!
//! [`DENIED_BROWSER_CHROME`] wins over [`ALLOWED_SINGLE_KEYS`]. This is not
//! academic: `F5` is both a function key (`F1`…`F12`) and a reload shortcut.
//! It is deliberately **denied**, and `f5_is_denied_even_though_it_is_a_function_key`
//! pins that so a future edit cannot quietly re-allow it.
//!
//! ## Relationship to the worker's allow-list
//!
//! This list and the worker's `PRESS_ALLOWLIST` (`adapter.mjs:11-14`) are two
//! copies of one fence on purpose: Rust is the outer fence, the worker is
//! defence-in-depth. They are asserted **equal** by
//! `test/actions-act-chords.test.mjs` (checklist C21), the same way the press
//! allow-list mirrors today. Until that test lands, note that this module is
//! *wider* than the worker's current 11 keys — it additionally permits `Space`
//! and `F1`…`F12`, which is why `legacy_runtime_press_keys_are_a_subset` and the
//! Phase 6 tool-schema update travel together.

/// Single keys an agent may dispatch (§5.6).
pub const ALLOWED_SINGLE_KEYS: &[&str] = &[
    "Enter",
    "Tab",
    "Escape",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "PageUp",
    "PageDown",
    "Home",
    "End",
    "Space",
];

/// Function keys `F1`…`F12`, generated so the list is never hand-maintained.
///
/// Exists so the worker's `PRESS_ALLOWLIST` mirror can be asserted **equal**
/// against a derived list rather than a second hand-typed copy.
pub fn allowed_function_keys() -> Vec<String> {
    (1..=12).map(|n| format!("F{n}")).collect()
}

/// Modifier chords an agent may dispatch (§5.6).
pub const ALLOWED_CHORDS: &[&str] = &[
    "Ctrl+A",
    "Ctrl+C",
    "Ctrl+X",
    "Ctrl+V",
    "Ctrl+Z",
    "Ctrl+Y",
    "Ctrl+S",
    "Shift+Tab",
    "Ctrl+Enter",
    "Alt+ArrowLeft",
    "Alt+ArrowRight",
];

/// Browser-chrome shortcuts that are refused **by name** (§5.6).
///
/// These would let the agent escape the page or spawn untracked tabs. Tab
/// control belongs to `browser_new_tab` / `_switch_tab` / `_close_tab`, where
/// page state and ownership are enforced.
pub const DENIED_BROWSER_CHROME: &[&str] = &[
    "Ctrl+W",     // close tab
    "Ctrl+T",     // new tab
    "Ctrl+N",     // new window
    "Ctrl+Shift+N", // new incognito window
    "Ctrl+Shift+T", // reopen closed tab
    "Ctrl+L",     // focus the address bar (navigates outside the tool layer)
    "F5",         // reload — also a bare function key, hence the precedence rule
];

/// Normalise a key spec for comparison: trim, collapse internal whitespace,
/// and fold case. Folding case never widens the allowed set — it only stops
/// `"ctrl+v"` being refused for a cosmetic reason.
fn normalise(spec: &str) -> String {
    spec.split_whitespace().collect::<Vec<_>>().join(" ").to_ascii_lowercase()
}

/// Why a spec was refused. `None` means it is dispatchable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Denial {
    /// A browser-chrome shortcut (§5.6).
    BrowserChrome,
    /// Not in any allow-list.
    NotAllowlisted,
}

impl Denial {
    /// The wire error code the worker and the model both see.
    pub fn code(self) -> &'static str {
        match self {
            Denial::BrowserChrome => "CHORD_DENIED_BROWSER_CHROME",
            Denial::NotAllowlisted => "KEY_NOT_ALLOWLISTED",
        }
    }

    /// A human/model-readable explanation. Never opaque.
    pub fn message(self, spec: &str) -> String {
        match self {
            Denial::BrowserChrome => format!(
                "CHORD_DENIED_BROWSER_CHROME: {spec:?} is a browser-chrome shortcut. \
                 It would let the agent escape the page or open an untracked tab. \
                 Use browser_new_tab / browser_switch_tab / browser_close_tab, or \
                 browser_navigate for the address bar."
            ),
            Denial::NotAllowlisted => format!(
                "KEY_NOT_ALLOWLISTED: {spec:?} is not in the closed keyboard allow-list. \
                 Nothing outside that set is dispatchable."
            ),
        }
    }
}

/// Resolve a key spec to its dispatch decision.
pub fn evaluate(spec: &str) -> Result<(), Denial> {
    let key = normalise(spec);
    // Deny-list first: it must beat the allow-list (see the F5 note above).
    if DENIED_BROWSER_CHROME.iter().any(|d| normalise(d) == key) {
        return Err(Denial::BrowserChrome);
    }
    if ALLOWED_SINGLE_KEYS.iter().any(|k| normalise(k) == key) {
        return Ok(());
    }
    if ALLOWED_CHORDS.iter().any(|k| normalise(k) == key) {
        return Ok(());
    }
    if is_function_key(&key) {
        return Ok(());
    }
    Err(Denial::NotAllowlisted)
}

/// True when the agent may dispatch `spec`.
///
/// `spec` may be a single key (`"Enter"`), a function key (`"F5"` — refused, see
/// [`DENIED_BROWSER_CHROME`]) or a chord (`"Ctrl+V"`). Comparison is
/// whitespace- and case-insensitive.
pub fn is_allowed(spec: &str) -> bool {
    evaluate(spec).is_ok()
}

/// The refusal reason for `spec`, or `None` when it is dispatchable.
///
/// Returning `None` for an allowed spec is what lets a caller write
/// `if let Some(reason) = denial_reason(k) { bail!(reason) }` without also
/// having to re-derive allowability.
pub fn denial_reason(spec: &str) -> Option<String> {
    evaluate(spec).err().map(|denial| denial.message(spec))
}

/// `f1`…`f12`, case-insensitive.
fn is_function_key(key: &str) -> bool {
    let Some(rest) = key.strip_prefix('f') else {
        return false;
    };
    matches!(rest, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "10" | "11" | "12")
}

#[cfg(test)]
mod tests {
    use super::*;

    // =====================================================================
    // Content pins.
    //
    // These use LITERALS and never reference the exported constants. That is
    // deliberate: a test shaped as `for k in ALLOWED_SINGLE_KEYS { assert!(is_allowed(k)) }`
    // is tautological — delete an entry and it still passes, having verified
    // less. Mutation testing caught exactly that (removing `Ctrl+T`,
    // `Ctrl+L` and `Space` all escaped). Only a literal expectation can detect
    // a *shrunk* fence, and a shrunk fence is the dangerous direction.
    // =====================================================================

    #[test]
    fn allowed_single_keys_are_exactly_the_documented_twelve() {
        let mut expected = vec![
            "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
            "PageUp", "PageDown", "Home", "End", "Space",
        ];
        expected.sort_unstable();
        let mut actual: Vec<&str> = ALLOWED_SINGLE_KEYS.to_vec();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }

    #[test]
    fn allowed_chords_are_exactly_the_documented_eleven() {
        let mut expected = vec![
            "Ctrl+A", "Ctrl+C", "Ctrl+X", "Ctrl+V", "Ctrl+Z", "Ctrl+Y", "Ctrl+S",
            "Shift+Tab", "Ctrl+Enter", "Alt+ArrowLeft", "Alt+ArrowRight",
        ];
        expected.sort_unstable();
        let mut actual: Vec<&str> = ALLOWED_CHORDS.to_vec();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }

    #[test]
    fn denied_browser_chrome_is_exactly_the_documented_seven() {
        let mut expected = vec![
            "Ctrl+W", "Ctrl+T", "Ctrl+N", "Ctrl+Shift+N", "Ctrl+Shift+T", "Ctrl+L", "F5",
        ];
        expected.sort_unstable();
        let mut actual: Vec<&str> = DENIED_BROWSER_CHROME.to_vec();
        actual.sort_unstable();
        assert_eq!(actual, expected);
    }

    #[test]
    fn every_literal_browser_chrome_shortcut_is_refused_by_name() {
        // Literal list, independent of the constant.
        for spec in [
            "Ctrl+W", "Ctrl+T", "Ctrl+N", "Ctrl+Shift+N", "Ctrl+Shift+T", "Ctrl+L", "F5",
        ] {
            assert!(!is_allowed(spec), "{spec} must be refused");
            let reason = denial_reason(spec)
                .unwrap_or_else(|| panic!("{spec} must carry a refusal reason"));
            assert!(
                reason.contains("CHORD_DENIED_BROWSER_CHROME"),
                "{spec} reason must name the code, got: {reason}"
            );
            assert!(
                reason.contains(spec),
                "{spec} reason must name the spec, got: {reason}"
            );
        }
    }

    #[test]
    fn every_literal_allowed_key_and_chord_is_dispatchable() {
        for spec in [
            "Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight",
            "PageUp", "PageDown", "Home", "End", "Space",
            "Ctrl+A", "Ctrl+C", "Ctrl+X", "Ctrl+V", "Ctrl+Z", "Ctrl+Y", "Ctrl+S",
            "Shift+Tab", "Ctrl+Enter", "Alt+ArrowLeft", "Alt+ArrowRight",
            "F1", "F2", "F3", "F4", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
        ] {
            assert!(is_allowed(spec), "{spec} must be dispatchable");
            assert_eq!(denial_reason(spec), None, "{spec} must have no reason");
        }
    }

    #[test]
    fn the_fence_did_not_shrink() {
        // One number, asserted independently of any list: the total count of
        // dispatchable specs must be exactly 12 + 11 + 11 (F1-F12 minus F5).
        let dispatchable = ALLOWED_SINGLE_KEYS.len() + ALLOWED_CHORDS.len() + 11;
        assert_eq!(dispatchable, 34, "the keyboard fence changed size");
    }

    // --- internal consistency (these complement, not replace, the pins) ---

    #[test]
    fn every_allowed_single_key_is_dispatchable() {
        for key in ALLOWED_SINGLE_KEYS {
            assert!(is_allowed(key), "{key} should be dispatchable");
            assert_eq!(denial_reason(key), None, "{key} should have no reason");
        }
    }

    #[test]
    fn every_allowed_chord_is_dispatchable() {
        for chord in ALLOWED_CHORDS {
            assert!(is_allowed(chord), "{chord} should be dispatchable");
            assert_eq!(denial_reason(chord), None, "{chord} should have no reason");
        }
    }

    #[test]
    fn every_denied_browser_chrome_shortcut_is_rejected_with_a_reason() {
        for denied in DENIED_BROWSER_CHROME {
            assert!(!is_allowed(denied), "{denied} must be refused");
            let reason = denial_reason(denied)
                .unwrap_or_else(|| panic!("{denied} must carry a refusal reason"));
            assert!(
                reason.contains("CHORD_DENIED_BROWSER_CHROME"),
                "{denied} reason must name the code, got: {reason}"
            );
        }
    }

    #[test]
    fn function_keys_f1_through_f12_are_dispatchable_except_f5() {
        for n in 1..=12 {
            let key = format!("F{n}");
            if key == "F5" {
                // Deliberately refused: F5 is a reload shortcut (see the
                // precedence note at the top of this module). Asserted in both
                // directions so the exception can never be forgotten.
                assert!(!is_allowed(&key), "{key} must stay denied");
                continue;
            }
            assert!(is_allowed(&key), "{key} should be dispatchable");
        }
    }

    #[test]
    fn f13_and_beyond_are_not_function_keys() {
        for key in ["F0", "F13", "F99", "FX", "F"] {
            assert!(!is_allowed(key), "{key} must not be dispatchable");
        }
    }

    #[test]
    fn f5_is_denied_even_though_it_is_a_function_key() {
        // The precedence rule. If this ever passes with `is_allowed("F5") == true`
        // the agent can reload the page behind the tool layer's back.
        assert!(is_function_key(&normalise("F5")));
        assert!(!is_allowed("F5"));
        assert_eq!(evaluate("F5"), Err(Denial::BrowserChrome));
        // …while its neighbours stay allowed, so the rule is not over-broad.
        assert!(is_allowed("F4"));
        assert!(is_allowed("F6"));
    }

    #[test]
    fn the_deny_list_and_the_single_key_list_do_not_overlap() {
        // F5 must not appear in ALLOWED_SINGLE_KEYS, otherwise the two exported
        // lists would contradict each other in source even though the
        // precedence rule resolves it at runtime.
        for denied in DENIED_BROWSER_CHROME {
            assert!(
                !ALLOWED_SINGLE_KEYS.contains(denied),
                "{denied} is in both exported lists"
            );
            assert!(
                !ALLOWED_CHORDS.contains(denied),
                "{denied} is in both exported lists"
            );
        }
    }

    #[test]
    fn an_unknown_single_key_is_rejected() {
        for spec in ["Backspace", "Delete", "CapsLock", "Meta", "ContextMenu", "PrintScreen"] {
            assert!(!is_allowed(spec), "{spec} must not be dispatchable");
            assert!(denial_reason(spec).unwrap().contains("KEY_NOT_ALLOWLISTED"));
        }
    }

    #[test]
    fn an_unknown_chord_is_rejected() {
        for spec in [
            "Ctrl+Q", "Ctrl+P", "Ctrl+D", "Ctrl+Shift+I", "Alt+F4", "Super+V", "Ctrl+Alt+Delete",
        ] {
            assert!(!is_allowed(spec), "{spec} must not be dispatchable");
            assert!(denial_reason(spec).unwrap().contains("KEY_NOT_ALLOWLISTED"));
        }
    }

    #[test]
    fn a_wildcard_or_injection_shaped_spec_is_rejected() {
        for spec in ["*", "Ctrl+*", "Enter; rm -rf /", "Ctrl+V\nPage.navigate", "' OR 1=1"] {
            assert!(!is_allowed(spec), "{spec:?} must not be dispatchable");
        }
    }

    #[test]
    fn an_empty_spec_is_rejected() {
        for spec in ["", "   ", "\t"] {
            assert!(!is_allowed(spec), "empty spec must not be dispatchable");
        }
    }

    #[test]
    fn nothing_outside_the_lists_is_dispatchable() {
        // Brute force over a large plausible key space: only the three lists
        // plus F1-F12 may pass. This is the "closed set" property as a test.
        let mut alphabet: Vec<String> = vec![
            "Enter", "Tab", "Escape", "Backspace", "Delete", "Home", "End", "Space",
            "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageUp", "PageDown",
            "Ctrl+A", "Ctrl+C", "Ctrl+V", "Ctrl+W", "Ctrl+L", "Ctrl+T", "Ctrl+N",
            "Shift+Tab", "Alt+F4", "Meta+X",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        alphabet.extend((0..=14).map(|n| format!("F{n}")));
        for spec in alphabet {
            let in_lists = ALLOWED_SINGLE_KEYS.contains(&spec.as_str())
                || ALLOWED_CHORDS.contains(&spec.as_str())
                || (is_function_key(&normalise(&spec))
                    && !DENIED_BROWSER_CHROME.contains(&spec.as_str()));
            assert_eq!(
                evaluate(&spec).is_ok(),
                in_lists,
                "allow-list membership disagreed with evaluate() for {spec}"
            );
        }
    }

    // --- ergonomics, without widening the fence --------------------------

    #[test]
    fn comparison_is_case_and_whitespace_insensitive() {
        assert!(is_allowed("ctrl+v"));
        assert!(is_allowed("CTRL+V"));
        assert!(is_allowed("  Ctrl+V  "));
        assert!(is_allowed("enter"));
        assert!(!is_allowed("ctrl+w"));
        assert_eq!(evaluate("CTRL+W"), Err(Denial::BrowserChrome));
    }

    #[test]
    fn denial_messages_are_specific_and_never_empty() {
        for spec in ["Ctrl+W", "Backspace", "Ctrl+Q"] {
            let reason = denial_reason(spec).unwrap();
            assert!(reason.len() > 20, "{spec} reason too terse: {reason}");
            assert!(reason.contains(spec.trim()), "{spec} reason must name the spec");
        }
    }

    #[test]
    fn denial_codes_are_distinct_and_stable() {
        assert_eq!(Denial::BrowserChrome.code(), "CHORD_DENIED_BROWSER_CHROME");
        assert_eq!(Denial::NotAllowlisted.code(), "KEY_NOT_ALLOWLISTED");
    }

    // --- the mirror relationship with runtime.rs -------------------------

    #[test]
    fn legacy_runtime_press_keys_are_a_subset() {
        // `runtime.rs:13-25` holds the eleven keys that are live today. Phase 1
        // (C10) replaces that slice with a delegation here. This test fails if
        // someone tightens this list without noticing the tool schema still
        // offers the old keys — `browser_press`'s zod enum is the real contract
        // until Phase 6 (C30/C31) updates it.
        const LEGACY: &[&str] = &[
            "Enter",
            "Tab",
            "Escape",
            "ArrowUp",
            "ArrowDown",
            "ArrowLeft",
            "ArrowRight",
            "PageUp",
            "PageDown",
            "Home",
            "End",
        ];
        for key in LEGACY {
            assert!(is_allowed(key), "{key} is live today and must stay allowed");
        }
        assert_eq!(LEGACY.len(), 11, "legacy list changed — re-check C10/C30");
    }

    #[test]
    fn allowed_function_keys_helper_returns_f1_to_f12() {
        let keys = allowed_function_keys();
        assert_eq!(keys.len(), 12);
        assert_eq!(keys.first().map(String::as_str), Some("F1"));
        assert_eq!(keys.last().map(String::as_str), Some("F12"));
        for key in &keys {
            assert!(is_function_key(&normalise(key)), "{key} malformed");
        }
        // F5 is generated but still denied — generation must not imply allowance.
        assert!(keys.contains(&"F5".to_string()));
        assert!(!is_allowed("F5"));
    }
}
