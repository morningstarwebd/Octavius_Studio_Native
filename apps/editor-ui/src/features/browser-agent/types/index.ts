// Split module entry point (mechanical restructure — public API unchanged).
// The PageModel v2 boundary types (C28, §5.1).
//
// This file is the TypeScript mirror of `browser/perception/model.rs`. Two
// enums here are **load-bearing**, and the reason is the same in both languages:
//
//   - `BrowserOwner` is compared to decide whether the agent may act at all.
//     `owner === "user"` is a hard refusal, so a widened union is a widened
//     permission.
//   - `CredentialClass` decides whether `type` may proceed. `"password"` as a
//     bare boolean (which is what `BrowserElement.credential` was) cannot
//     distinguish a password from an OTP from a card number, and D12 exists
//     because that distinction was collapsed somewhere.
//
// `DEFAULT_BROWSER_BUDGET` was declared here and **read by nothing** (D11). It is
// now exported through `resolveBudget()` and asserted against the worker's
// `DEFAULT_LIMITS` and the Rust caps, so a limit cannot be changed in one place
// and quietly not changed in the others.
//
// The legacy `BrowserObservation` is kept, because `search.rs`, `research.rs`
// and `media_search.rs` still speak it and Phase 6 migrates its callers. It is
// marked deprecated rather than deleted, and the difference is documented: it has
// no `trust` that survives, and no `diff`.

// --- ownership -----------------------------------------------------------

/**
 * Who holds the tab.
 *
 * `none` (Phase 7) is a real state: the browser exists but nobody is driving it.
 * It is actionable — the agent may take it — but it is NOT the same claim as
 * `agent`, which asserts current authority.
 */
export {
	mayAct,
	blocksAction,
	blocksTyping,
	centreIsInside,
	PERCEPTION_LEVELS,
	PERCEPTION_INTENTS,
	isPerceptionLevel,
	DEFAULT_BROWSER_BUDGET,
	resolveBudget,
	MAX_SCROLL_DELTA,
	DEFAULT_RESEARCH_BUDGET,
	ACTION_PROTOCOL_TAGS,
	REF_TAKING_ACTIONS,
	requiresPageState,
} from "./part_01";
export type {
	BrowserOwner,
	BrowserLifecycle,
	BrowserAuthState,
	CredentialClass,
	Confidence,
	PageType,
	Bounds,
	PageElement,
	MediaField,
	PageEntity,
	ElementChange,
	PageDiff,
	PageRef,
	Scroll,
	TabRef,
	SessionRef,
	Navigation,
	Authentication,
	Ownership,
	Relationship,
	Budget,
	PageModel,
	PerceptionLevel,
	PerceptionIntent,
	BrowserTaskBudget,
	ResearchBudget,
	Coverage,
	ResearchLedger,
	BrowserAction,
} from "./part_01";
export { isStaleRefusal } from "./part_02";
export type {
	BrowserRefusalCode,
	BrowserStatus,
	BrowserElement,
	BrowserObservationDelta,
	BrowserObservation,
	BrowserCommandResult,
} from "./part_02";
