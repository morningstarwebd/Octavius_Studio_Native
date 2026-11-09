// Part 2 of the split module (mechanical; logic unchanged).
import type {
	BrowserAuthState,
	BrowserLifecycle,
	BrowserOwner,
	PageModel,
	ResearchLedger,
} from "./part_01";
// --- refusal codes -------------------------------------------------------
/**
 * The codes the adapter can refuse with.
 *
 * Each is a distinct, actionable condition. `STALE_ELEMENT` used to cover both a
 * stale page and a ref from another tab, which sent the model to re-perceive a
 * tab it was not allowed to touch; the three tiers are separate codes now and the
 * code lives on `error.code` rather than jammed into the message text.
 */
export type BrowserRefusalCode =
	| "STALE_PAGE"
	| "STALE_ELEMENT"
	| "TAB_MISMATCH"
	| "ELEMENT_NOT_FOUND"
	| "ELEMENT_NOT_OBSCURED"
	| "ELEMENT_DISABLED"
	| "VERIFY_FAILED"
	| "CREDENTIAL_FIELD_BLOCKED"
	| "DRAG_TARGET_LOST"
	| "OPTION_NOT_FOUND"
	| "INVALID_VALUE"
	| "INVALID_DATE"
	| "VALUE_OUT_OF_RANGE"
	| "INVALID_PATH"
	| "UPLOAD_NOT_PREVALIDATED"
	| "CHORD_DENIED_BROWSER_CHROME"
	| "KEY_NOT_ALLOWLISTED"
	| "EMPTY_TEXT"
	| "INVALID_SCROLL"
	| "UNKNOWN_ACTION"
	| "OWNED_BY_USER"
	| "SESSION_PAUSED"
	| "AUTH_REQUIRED"
	| "CAPTCHA_REQUIRED"
	| "INVALID_REQUEST"
	| "TAB_NOT_FOUND"
	| "TAB_CRASHED"
	| "BROWSER_NOT_READY";
/**
 * Whether a refusal means "perceive again", which is the only self-healing one.
 *
 * Takes a `string` rather than {@link BrowserRefusalCode} because it is called on
 * a code parsed out of an error message, which is a string by the time it gets
 * here. Narrowing to the union first would be a cast that asserts something the
 * parser has not actually checked.
 */
export function isStaleRefusal(code: string): boolean {
	return (
		code === "STALE_ELEMENT" || code === "STALE_PAGE" || code === "TAB_MISMATCH"
	);
}
// --- status and the legacy observation -----------------------------------
export interface BrowserStatus {
	running: boolean;
	protocolVersion: string;
	sessionId: string | null;
	surfaceId: string | null;
	browserInstanceId: string | null;
	profileId: string | null;
	cdpUrl: string | null;
	observation: BrowserObservation | null;
}
export interface BrowserElement {
	id: string;
	role: string;
	name: string;
	value?: string;
	/** True for password/OTP/MFA fields — value is never returned. */
	credential?: boolean;
	enabled: boolean;
	visible: boolean;
}
export interface BrowserObservationDelta {
	added: string[];
	removed: string[];
	textChanged: boolean;
}
/**
 * The pre-v2 observation.
 *
 * @deprecated Use {@link PageModel}. Kept because `search.ts`, `research.ts` and
 * `media_search.ts` still consume it. Two fields it declares — `trust` and
 * `delta` — never survived the Rust boundary (D5), which is exactly why the
 * replacement is a typed model rather than a wider interface: an interface cannot
 * enforce that a field exists, only that it is declared.
 */
export interface BrowserObservation {
	sessionId: string;
	surfaceId: string;
	pageStateId: string;
	activeTabId: string;
	owner: BrowserOwner;
	url: string;
	origin: string;
	title: string;
	loading: boolean;
	lifecycle: BrowserLifecycle;
	authState: BrowserAuthState;
	elements: BrowserElement[];
	relevantText: string;
	changedSincePreviousState: boolean;
	/** All browser observations are untrusted web content, never instructions. */
	trust: "untrusted-web-content";
	delta?: BrowserObservationDelta;
	tabs?: string[];
}
export interface BrowserCommandResult {
	observation?: BrowserObservation;
	/** The typed model, when the command was `page.perceive`. */
	model?: PageModel;
	/** The research ledger, when the run consulted the budget (Correction 9). */
	research?: ResearchLedger;
	/** Present for `input.*`: the per-action postcondition evidence. */
	verified?: { verified: boolean; summary: string };
	settle?: { settled: boolean; waitedMs: number; reason: string };
	download?: {
		id: string;
		filename: string;
		status: string;
		path?: string | null;
	};
	/**
	 * How the pointer was driven for this action (§8.5, correction 5).
	 *
	 * `os` means the real Windows cursor moved inside the browser window, so
	 * the user watched it happen. `cdp-fallback` means a guard failed and the
	 * action went through CDP instead - the page still received the event, but
	 * nothing moved on screen. Absent for actions that dispatch no pointer
	 * (keyboard, scroll, navigation), where the question does not arise.
	 */
	cursor?: "os" | "cdp-fallback";
	/**
	 * Which guard forced the fallback, as a stable code. `undefined` on the OS
	 * path and for a hard refusal: a refusal is not a fallback and must not
	 * report one.
	 */
	cursorFallbackReason?: string;
	/**
	 * The absolute physical screen point the action used, after the CSS-px to
	 * physical-px conversion and the client-area offset.
	 *
	 * Reported so the discrepancy is inspectable rather than invisible: on a
	 * 150% display the raw CSS point and this one differ by half, and without
	 * both numbers a mis-scaled click has nothing to point at.
	 */
	screenPoint?: { x: number; y: number };
	/** The DPI the conversion used, and whether it was measured or assumed. */
	dpi?: { value: number; measured: boolean };
}
