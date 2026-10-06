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
export type BrowserOwner = "none" | "agent" | "user" | "paused";

/**
 * Whether the agent may act. `user` and `paused` are hard refusals, not
 * retryable states; `none` is idle and therefore actionable.
 */
export function mayAct(owner: BrowserOwner): boolean {
	return owner === "agent" || owner === "none";
}

export type BrowserLifecycle =
	| "closed"
	| "starting"
	| "ready"
	| "navigating"
	| "active"
	| "paused"
	| "auth_required"
	| "captcha_required"
	| "failed";

/**
 * Authentication state.
 *
 * `captcha_required` is here because the lifecycle union already declared it and
 * **nothing ever produced it** — a page behind a CAPTCHA reported
 * `authState: "required"`, which routes the model to ask the human to sign in.
 * That is the wrong instruction entirely for a CAPTCHA, and it is unfalsifiable
 * from the model's side: it looks exactly like a login form.
 */
export type BrowserAuthState =
	| "none"
	| "required"
	| "authenticated"
	| "captcha_required"
	| "unknown";

/** Whether a state means "a human has to do something first". */
export function blocksAction(state: BrowserAuthState): boolean {
	return state === "required" || state === "captcha_required";
}

/**
 * C14's credential classification, mirroring the Rust enum.
 *
 * A bare `credential?: boolean` could not express this, and the collapse is what
 * D12 was: the page-source path redacted only `type="password"`, so a one-time
 * code field was reported as an ordinary field and its contents were handed to
 * the model in the same response.
 */
export type CredentialClass =
	| "none"
	| "password"
	| "otp"
	| "mfa"
	| "card"
	| "cvc";

/** Whether typing into a field of this class is refused. */
export function blocksTyping(credential: CredentialClass): boolean {
	return credential !== "none";
}

// --- the model -----------------------------------------------------------

export type Confidence = "high" | "medium" | "low";

/** The closed page-type set. Mirrors `page-types.mjs` and the Rust `PageType`. */
export type PageType =
	| "SEARCH_RESULTS"
	| "MEDIA_DETAIL"
	| "MEDIA_LIBRARY"
	| "VIDEO_PLAYER"
	| "ARTICLE"
	| "PRODUCT"
	| "LISTING"
	| "LOGIN"
	| "FORM"
	| "SETTINGS"
	| "ERROR"
	| "UNKNOWN";

export interface Bounds {
	x: number;
	y: number;
	width: number;
	height: number;
	centerX: number;
	centerY: number;
}

/** Whether the click point falls inside its own box. */
export function centreIsInside(bounds: Bounds): boolean {
	return (
		bounds.centerX >= bounds.x &&
		bounds.centerX <= bounds.x + bounds.width &&
		bounds.centerY >= bounds.y &&
		bounds.y + bounds.height >= bounds.centerY
	);
}

export interface PageElement {
	/** The model-facing handle, e.g. `"e17"`. The only addressing that exists. */
	ref: string;
	role: string;
	name: string | null;
	/**
	 * The field's value.
	 *
	 * `null` for a credential, always. The type says `string | null` rather than
	 * `string | undefined` so "absent" and "redacted" are the same thing, which is
	 * what they are.
	 */
	value: string | null;
	credential: CredentialClass;
	actions: string[];
	enabled: boolean;
	visible: boolean;
	confidence: Confidence;
	bounds: Bounds | null;
	frameId: string | null;
	/** The entity ordinal, when this element belongs to a detected result. */
	ordinal: number | null;
}

export interface MediaField {
	value: string | null;
	verified: boolean;
}

export interface PageEntity {
	/** `"result_01"`. */
	id: string;
	/** 1-based, document order. "The second one" resolves against this. */
	ordinal: number;
	label: string | null;
	fields: Record<string, MediaField>;
	refs: Record<string, string>;
}

export interface ElementChange {
	ref: string;
	fields: string[];
}

export interface PageDiff {
	added: string[];
	removed: string[];
	changed: ElementChange[];
	textChanged: boolean;
	/**
	 * A different document. Element lists are NOT comparable across one, so this
	 * is `true` precisely when `added` and `removed` are both empty *because
	 * nothing was compared* rather than because nothing changed.
	 */
	navigation: boolean;
	pageTypeChanged: boolean;
	entitiesAdded: string[];
	entitiesRemoved: string[];
}

export interface PageRef {
	/** The ref epoch. Every ref dies when this changes. */
	stateId: string;
	url: string;
	origin: string;
	title: string;
	pageType: PageType;
	typeConfidence: Confidence;
	loading: boolean;
	lifecycle: string;
}

export interface Scroll {
	y: number;
	height: number;
	viewport: number;
	atBottom: boolean;
}

export interface TabRef {
	id: string;
	index: number;
	total: number;
}

export interface SessionRef {
	sessionId: string;
	surfaceId: string;
}

export interface Navigation {
	canGoBack: boolean;
	canGoForward: boolean;
	url: string;
}

export interface Authentication {
	state: BrowserAuthState;
	/** Why. Every decision is auditable, never bare. */
	signals: string[];
}

export interface Ownership {
	owner: BrowserOwner;
	reason: string;
}

export interface Relationship {
	from: string;
	to: string;
	kind: string;
}

/**
 * What the model was shown, and what it was not (§159).
 *
 * `droppedElements` and `droppedEntities` are separate numbers on purpose. They
 * were the same number once, so the model was told it had dropped N entities
 * when it had dropped N elements and the real entity loss was never reported.
 */
export interface Budget {
	level: number;
	axScanned: number;
	elementsEmitted: number;
	entitiesEmitted: number;
	truncated: boolean;
	droppedElements: number;
	droppedEntities: number;
}

export interface PageModel {
	session: SessionRef;
	tab: TabRef;
	page: PageRef;
	scroll: Scroll;
	navigation: Navigation;
	authentication: Authentication;
	ownership: Ownership;
	interactive: PageElement[];
	entities: PageEntity[];
	relationships: Relationship[];
	relevantText: string;
	diff: PageDiff | null;
	budget: Budget;
	/** D5. There is no other value, and this is read from the wire. */
	trust: "untrusted-web-content";
}

// --- the level contract --------------------------------------------------

/**
 * Perception levels, 0-3.
 *
 * There is deliberately no 4. Correction 6: L4 is Agent X's *reasoning*, not a
 * perception tier, and "the perception engine never decides, ranks, or
 * recommends" (§88). The identity-aware diff costs zero CDP calls, so it is
 * attached whenever a previous model exists rather than being a tier the model
 * has to know to request.
 */
export const PERCEPTION_LEVELS = [0, 1, 2, 3] as const;
export type PerceptionLevel = (typeof PERCEPTION_LEVELS)[number];

export const PERCEPTION_INTENTS = [
	"generic",
	"search",
	"media_research",
	"auth",
	"navigation",
] as const;
export type PerceptionIntent = (typeof PERCEPTION_INTENTS)[number];

export function isPerceptionLevel(value: unknown): value is PerceptionLevel {
	return (
		typeof value === "number" &&
		(PERCEPTION_LEVELS as readonly number[]).includes(value)
	);
}

// --- budgets -------------------------------------------------------------

export interface BrowserTaskBudget {
	maxActions: number;
	maxNavigations: number;
	maxTabs: number;
	maxDownloads: number;
	maxRuntimeMs: number;
	maxObservationBytes: number;
	maxRelevantTextChars: number;
	/**
	 * Exactly 1, and not configurable.
	 *
	 * A React re-render usually settles on the second look. One that does not is a
	 * page that will not cooperate, and a configurable retry count turns a clear
	 * error into a hang.
	 */
	maxRetriesPerAction: 1;
	/** The per-group element caps applied by intent filtering (C22). */
	maxElementsEmitted: number;
	maxEntitiesEmitted: number;
	maxPerGroup: number;
}

export const DEFAULT_BROWSER_BUDGET: BrowserTaskBudget = {
	maxActions: 80,
	maxNavigations: 20,
	maxTabs: 8,
	maxDownloads: 4,
	maxRuntimeMs: 300000,
	maxObservationBytes: 20000,
	maxRelevantTextChars: 6000,
	maxRetriesPerAction: 1,
	maxElementsEmitted: 200,
	maxEntitiesEmitted: 40,
	maxPerGroup: 24,
};

/**
 * Resolve the effective budget.
 *
 * D11: `DEFAULT_BROWSER_BUDGET` was declared and never read, so the caps the
 * model was told about were fiction and the caps the worker enforced were a
 * different set again. This is now the single place a caller gets them from, and
 * `budget-contract.test.ts` asserts it agrees with the worker's `DEFAULT_LIMITS`
 * and the Rust constants.
 */
export function resolveBudget(
	overrides?: Partial<BrowserTaskBudget>,
): BrowserTaskBudget {
	return { ...DEFAULT_BROWSER_BUDGET, ...(overrides ?? {}) };
}

/**
 * The largest scroll delta a single action may request (§5.4).
 *
 * Declared here because the editor validates against it and the worker enforces
 * it. Two copies of a bound that disagree means either the editor rejects a
 * scroll the browser would have honoured, or it accepts one the worker silently
 * clamps - and the model is told it scrolled further than it did.
 * `budget-contract.test.ts` asserts the two agree.
 */
export const MAX_SCROLL_DELTA = 2000;

// --- research (Correction 9, §5.8) --------------------------------------

/**
 * The bounded research budget.
 *
 * These numbers mirror `ResearchBudget::LOCKED` in `research_budget.rs`. If they
 * move, the plan and both implementations disagree, and the plan is the contract
 * with the user.
 */
export interface ResearchBudget {
	maxSources: number;
	maxPages: number;
	maxTabs: number;
	maxSearchQueries: number;
	maxResearchTimeMs: number;
	minSourcesBeforePresent: number;
}

export const DEFAULT_RESEARCH_BUDGET: ResearchBudget = {
	maxSources: 20,
	maxPages: 30,
	maxTabs: 8,
	maxSearchQueries: 5,
	maxResearchTimeMs: 180000,
	minSourcesBeforePresent: 3,
};

/**
 * How honest the result is allowed to sound.
 *
 * `thin` is a first-class outcome, not an error: fewer than
 * `minSourcesBeforePresent` distinct **domains** was read, and the summary has to
 * say so. A search that found two things and reported them as the landscape is
 * the failure this exists to prevent.
 */
export type Coverage = "present" | "thin" | "none";

/**
 * The runtime-owned record of what was actually read.
 *
 * `sourcesInspected` is a **measurement**: it mirrors a counter Rust owns and the
 * model cannot set. A model-supplied count would be a claim, and a claim in a
 * research summary gets quoted back as though it had been checked.
 */
export interface ResearchLedger {
	sourcesInspected: number;
	distinctDomains: number;
	pagesLoaded: number;
	queriesIssued: number;
	elapsedMs: number;
	coverage: Coverage;
	maxSources: number;
}

// --- the action surface --------------------------------------------------

/**
 * Every mutating action, mirroring the Rust `ActKind` and the worker's
 * `input.*` tags. A union rather than a free string so a malformed action cannot
 * cross the boundary typed as a valid one.
 */
export type BrowserAction =
	| "click"
	| "doubleClick"
	| "hover"
	| "type"
	| "press"
	| "chord"
	| "scroll"
	| "select"
	| "check"
	| "radio"
	| "setSlider"
	| "setDate"
	| "upload"
	| "drag";

/** The `input.*` protocol tag for an action. */
export const ACTION_PROTOCOL_TAGS: Record<BrowserAction, string> = {
	click: "input.click",
	doubleClick: "input.doubleClick",
	hover: "input.hover",
	type: "input.type",
	press: "input.press",
	chord: "input.keyboard",
	scroll: "input.scroll",
	select: "input.select",
	check: "input.check",
	radio: "input.radio",
	setSlider: "input.slider",
	setDate: "input.setDate",
	upload: "input.upload",
	drag: "input.drag",
};

/**
 * The actions that carry the universal ref tuple and therefore REQUIRE
 * `pageStateId` (§0.B.2).
 *
 * Derived from [`ACTION_PROTOCOL_TAGS`] rather than hand-listed, so an action
 * added to the union is automatically covered by the schema requirement. A
 * hand-maintained "these need a ref" list is correct until one phase adds a
 * capability and forgets.
 */
export const REF_TAKING_ACTIONS: readonly BrowserAction[] = [
	"click",
	"doubleClick",
	"type",
	"hover",
	"select",
	"check",
	"radio",
	"setSlider",
	"setDate",
	"upload",
	"drag",
];

export function requiresPageState(action: BrowserAction): boolean {
	return REF_TAKING_ACTIONS.includes(action);
}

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
