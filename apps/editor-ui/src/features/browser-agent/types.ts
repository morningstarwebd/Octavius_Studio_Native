export type BrowserOwner = "agent" | "user";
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
export type BrowserAuthState =
	| "none"
	| "required"
	| "authenticated"
	| "unknown";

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

export interface BrowserCommandResult {
	observation?: BrowserObservation;
	download?: {
		id: string;
		filename: string;
		status: string;
		path?: string | null;
	};
}

export interface BrowserTaskBudget {
	maxActions: number;
	maxNavigations: number;
	maxTabs: number;
	maxDownloads: number;
	maxRuntimeMs: number;
	maxObservationBytes: number;
	maxRelevantTextChars: number;
	maxRetriesPerAction: number;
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
};
