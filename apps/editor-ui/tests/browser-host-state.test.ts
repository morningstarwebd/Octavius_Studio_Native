/**
 * browser-host-state.test.ts
 *
 * The regression that made the embedded browser invisible, stated as behaviour
 * rather than as source shape.
 *
 * The failure, exactly as it shipped: the panel hydrated `status()` once at mount
 * and found no browser, because Agent X had not opened one yet. It rendered
 * nothing. Later the agent opened the browser — native created the child, placed
 * it, focused it and drove it, and the trace showed all of it succeeding — and
 * the panel never found out. So native was running and React was not, and React
 * decides whether the panel exists.
 *
 * The fix has two halves and this file covers both:
 *   1. `applyHostState` — liveness is derived from the host's event stream, so
 *      an open browser can never be hidden by a stale snapshot.
 *   2. `shouldReportSurface` — a rectangle is reported only while the surface is
 *      genuinely on screen, which is what lets native place the child window.
 *
 * RUN: node --import tsx --test tests/browser-host-state.test.ts
 */
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import {
	acceptHostView,
	applyHostState,
	isInteractive,
	readinessLabel,
	shouldReportSurface,
} from "../src/features/browser-agent/host-state";
import { normaliseAddressInput } from "../src/features/browser-agent/browser-agent-client";
import type { BrowserStatus } from "../src/features/browser-agent/types";

function status(overrides: Partial<BrowserStatus> = {}): BrowserStatus {
	return {
		running: false,
		protocolVersion: "1.2",
		sessionId: "session-1",
		surfaceId: null,
		browserInstanceId: null,
		profileId: null,
		cdpUrl: null,
		observation: null,
		...overrides,
	};
}

test("HOST-STATE: an open browser revives a panel that hydrated as stopped", () => {
	// The shipped bug, in one line: stale `running: false`, host says live.
	const stale = status({ running: false });
	const next = applyHostState(stale, {
		live: true,
		url: "https://duckduckgo.com/",
	});
	assert.equal(
		next.running,
		true,
		"a live host must win over a stale snapshot",
	);
});

test("HOST-STATE: a null base must not hide a browser that is already open", () => {
	// Hydration is async, so the panel can receive its first event before
	// `status()` has resolved. Returning the previous value here — the obvious
	// implementation — is a second, quieter version of the same bug.
	const next = applyHostState(null, { live: true });
	assert.equal(
		next.running,
		true,
		"no snapshot yet is not evidence of no browser",
	);
	assert.equal(next.protocolVersion, "");
});

test("HOST-STATE: closing the browser takes the panel back down", () => {
	const opened = applyHostState(status(), { live: true });
	const closed = applyHostState(opened, { live: false });
	assert.equal(closed.running, false);
});

test("HOST-STATE: the host event never rewrites the page observation", () => {
	// The observation belongs to the page stream. An open/close edge knows
	// nothing about the page, and quietly replacing it would make the panel show
	// a URL it never actually saw.
	const observation = {
		url: "https://duckduckgo.com/?q=city+skyline",
		title: "city skyline at DuckDuckGo",
	} as BrowserStatus["observation"];
	const next = applyHostState(status({ observation }), { live: true });
	assert.equal(next.observation, observation);
});

test("HOST-STATE: repeated open events are idempotent", () => {
	// Native announces on every visible edge, so the panel sees several events
	// for one browser. Each must be safe to fold in.
	const once = applyHostState(status(), { live: true });
	const twice = applyHostState(once, { live: true });
	assert.deepEqual(twice, once);
});

test("SURFACE: a rectangle is reported only while the panel is really on screen", () => {
	const onScreen = { running: true, hidden: false, minimized: false };
	assert.equal(shouldReportSurface(onScreen), true);

	// Stopped: there is no surface to measure.
	assert.equal(
		shouldReportSurface({ running: false, hidden: false, minimized: false }),
		false,
		"a stopped browser must not receive a rectangle",
	);

	// Hidden and minimized both return a pill instead of the panel. Reporting
	// here would keep a browser painted over the editor the user is looking at.
	assert.equal(
		shouldReportSurface({ running: true, hidden: true, minimized: false }),
		false,
	);
	assert.equal(
		shouldReportSurface({ running: true, hidden: false, minimized: true }),
		false,
	);
});

test("SURFACE: reporting starts exactly when the panel becomes renderable", () => {
	// The ordering that broke the surface hook: the panel only mounts the
	// surface element *after* it decides the browser is running, so `running`
	// flipping true is what makes the element exist — and therefore what must
	// re-arm the observer. A gate that ignored `running` armed it once against a
	// `null` element and never again.
	const before = shouldReportSurface({
		running: false,
		hidden: false,
		minimized: false,
	});
	const after = shouldReportSurface({
		running: true,
		hidden: false,
		minimized: false,
	});
	assert.equal(before, false);
	assert.equal(after, true, "the open edge must re-arm surface reporting");
});

// --- VIEW-STREAM: the authoritative browser view state --------------------
//
// Tabs, the address bar and the active tab render from the host-state view
// stream, ordered by sequence number. A snapshot older than what the panel
// already rendered is dropped, never painted — otherwise a late event
// resurrects a dead URL (the `about:blank`-while-on-DuckDuckGo bug).

function view(seq: number, generation = 1, live = true) {
	return {
		live,
		url: "https://duckduckgo.com/?q=desert+footage",
		title: "desert footage at DuckDuckGo",
		sessionGeneration: generation,
		viewSeq: seq,
		tabs: [
			{
				id: "tab-1",
				title: "desert footage at DuckDuckGo",
				url: "https://duckduckgo.com/?q=desert+footage",
			},
		],
		activeTabId: "tab-1",
	};
}

test("VIEW-STREAM: the first snapshot is always accepted", () => {
	const cursor = acceptHostView(view(4), null);
	assert.deepEqual(cursor, { generation: 1, seq: 4 });
});

test("VIEW-STREAM: a newer snapshot wins, an older one is dropped", () => {
	const first = acceptHostView(view(4), null);
	assert.ok(first);
	const newer = acceptHostView(view(5), first);
	assert.deepEqual(newer, { generation: 1, seq: 5 });
	// The late arrival of seq 4 after seq 5 rendered: dropped, not painted.
	assert.equal(acceptHostView(view(4), newer), null);
	// Same-sequence repeats (one mutation, announced twice) are idempotent.
	assert.equal(acceptHostView(view(5), newer), null);
});

test("VIEW-STREAM: a restarted browser resets the ordering", () => {
	const first = acceptHostView(view(9, 1), null);
	assert.ok(first);
	// An older generation is a ghost: dropped even with a higher sequence.
	assert.equal(acceptHostView(view(40, 1), { generation: 2, seq: 3 }), null);
	// A newer generation always wins and restarts the sequence comparison.
	const restarted = acceptHostView(view(1, 2), first);
	assert.deepEqual(restarted, { generation: 2, seq: 1 });
});

test("VIEW-STREAM: legacy payloads without a sequence degrade to first-wins", () => {
	const first = acceptHostView({ live: true }, null);
	assert.deepEqual(first, { generation: 0, seq: 0 });
	assert.equal(acceptHostView({ live: true }, first), null);
});

// --- VIEW-STREAM: the panel's side of the contract ------------------------

const windowSource = readFileSync(
	new URL(
		"../src/features/browser-agent/browser-agent-window.tsx",
		import.meta.url,
	),
	"utf8",
);

test("VIEW-STREAM: chrome renders from the view stream, not from perception", () => {
	for (const marker of [
		"acceptHostView",
		"viewTabs",
		"Waiting for Agent X",
		"addressRef",
	]) {
		assert.ok(
			windowSource.includes(marker),
			`the panel must render chrome from the view stream: ${marker}`,
		);
	}
});

test("VIEW-STREAM: mount never collects a full PageModel", () => {
	// A Level-2 model is ~600KB AX + ~800KB DOM on the one WebView2 UI thread.
	// The shell collecting one on every mount/reconnect is how it used to
	// compete with the agent it frames; Agent X owns perception.
	const mount =
		/void browserService\s*\.status\(\)[\s\S]*?\.catch\(\(\) => undefined\);/.exec(
			windowSource,
		)?.[0];
	assert.ok(mount, "the mount hydration block was not found");
	assert.ok(
		!mount.includes("perceive()"),
		"mount still collects a full PageModel before rendering chrome",
	);
});

test("VIEW-STREAM: browser chrome stays usable while the agent works", () => {
	// Back/forward/reload/tabs/new-tab are view operations, not agent actions.
	// Gating them on `busy` makes the address bar unusable because an agent is
	// analyzing a page — the opposite of a real browser.
	for (const label of ["Back", "Forward", "Reload", "New tab"]) {
		const at = windowSource.indexOf(`aria-label="${label}"`);
		assert.ok(at > 0, `${label} chrome was not found`);
		const open = windowSource.lastIndexOf("<button", at);
		const block = windowSource.slice(open, at);
		assert.ok(
			!block.includes("disabled"),
			`${label} chrome is gated while the agent works`,
		);
	}
	// Ownership-sensitive actions (not chrome) stay gated.
	assert.ok(
		windowSource.includes("disabled={busy}"),
		"Take Control / Resume Agent must stay gated on in-flight panel work",
	);
});

// ── readiness: the first-open lifecycle ──────────────────────────
//
// `live: true` was the only state the panel knew, and a browser that was live
// but boundless, hidden, or silent all presented identically — as "the browser
// is black". These pin the replacement: a stage that names where an open
// stopped, and one rule about which stage ends the wait.

test("READINESS: each stage says something different, and only interactive says nothing", () => {
	// A single permanent spinner is what made the failure undiagnosable. Each
	// stage must be distinguishable, because each is a different bug.
	const labels = (["closed", "starting", "host_ready", "surface_ready", "visible"] as const).map(
		(stage) => readinessLabel({ live: true, readiness: stage }),
	);
	for (const [index, label] of labels.entries()) {
		assert.ok(label, `stage ${index} must say something`);
	}
	assert.equal(
		new Set(labels).size,
		labels.length,
		`stages must be distinguishable, got: ${JSON.stringify(labels)}`,
	);
	// `interactive` is the only stage with nothing left to say.
	assert.equal(readinessLabel({ live: true, readiness: "interactive" }), null);
	// And a host that has not reported readiness at all must not invent a stage.
	assert.equal(readinessLabel({ live: true, readiness: undefined }), null);
});

test("READINESS: a browser with no bounds must not read as ready", () => {
	// The specific failure: native created the child, the panel rendered, and
	// the user saw a window with nothing in it.
	assert.equal(isInteractive({ live: true, readiness: "host_ready" }), false);
	assert.equal(isInteractive({ live: true, readiness: "visible" }), false);
	assert.equal(isInteractive({ live: true, readiness: "interactive" }), true);
});

test("READINESS: the panel reads the stage from the host stream", () => {
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.match(
		src,
		/readinessLabel\(/,
		"the panel must render the native readiness stage instead of a bare spinner",
	);
	assert.match(
		src,
		/readiness:\s*host\.readiness/,
		"the stage must come from the host lifecycle stream, not be inferred locally",
	);
});

test("READINESS: the surface still reports bounds before the browser is interactive", () => {
	// Readiness must not become a reason to stop placing the window: bounds are
	// what make the browser reachable in the first place, so gating placement on
	// `interactive` would deadlock at `surface_ready`.
	assert.ok(
		shouldReportSurface({ running: true, hidden: false, minimized: false }),
		"bounds are reported while the panel is on screen, whatever the stage",
	);
});

test("TAB-ACK: a refused creation is announced, and rendered as prose", () => {
	// The gap this closes: a failed create produced only a rejected promise. The
	// tab correctly did not appear, so there was no phantom — but the user saw
	// nothing, and nothing is indistinguishable from "still working".
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.match(
		src,
		/listenTabEvents\(/,
		"the panel must subscribe to the creation-outcome stream",
	);
	assert.match(
		src,
		/create_failed/,
		"the failure branch must be handled explicitly",
	);
	// Prose, not the runtime code. `HOST_ENV_FAILED: the embedded browser is not
	// running` is a runtime state; nobody can act on it.
	const failure = src.slice(src.indexOf("create_failed"));
	const shown = failure.slice(0, 600);
	assert.ok(
		shown.includes("Could not open a new tab"),
		"the user must be told the tab did not open",
	);
	assert.ok(
		!/setTabs\(/.test(shown),
		"a failed creation must never add a tab — the view stream is the only authority",
	);
});

test("TAB-ACK: the panel still renders tabs from the view stream, not the event", () => {
	// The event is an acknowledgement, not a second source of truth. If the panel
	// ever renders a tab from it, ordering between the two streams becomes a race.
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	const handler = src.slice(
		src.indexOf("listenTabEvents("),
		src.indexOf("listenTabEvents(") + 700,
	);
	assert.ok(
		/event\.tab/.test(handler) === false,
		"a created tab must not be read out of the event; it arrives on the view stream",
	);
	assert.match(handler, /event\.kind !== "create_failed"/);
});

test("TAB-ACK: creation order comes from native as a monotonic ordinal", () => {
	// Ids restart per session, so they cannot order tabs. `createdSeq` can, and
	// it must survive a browser restart rather than rewinding.
	const client = readFileSync(
		"src/features/browser-agent/browser-agent-client.ts",
		"utf8",
	);
	assert.match(client, /createdSeq: number;/);
	const host = readFileSync(
		"src/features/browser-agent/host-state.ts",
		"utf8",
	);
	assert.ok(
		host.includes("createdSeq") || host.includes("HostViewTab"),
		"the host view contract must carry the creation ordinal",
	);
});

// ── address bar: the fence stays strict, the human edge adapts ───
//
// A live run typed `duckduckgo` into the address bar and got
// `NAVIGATION_BLOCKED`. The fence was right and the input was wrong:
// `validate_navigation_url` splits on `://`, so a bare host has no authority
// component and is refused. Weakening the fence would weaken the SSRF rule for
// the agent too, so the normalisation belongs at the human edge instead.

test("ADDRESS: a bare hostname is accepted and given a scheme", () => {
	assert.equal(normaliseAddressInput("duckduckgo.com"), "https://duckduckgo.com");
	assert.equal(normaliseAddressInput("example.com"), "https://example.com");
	assert.equal(normaliseAddressInput("example.com/some/path"), "https://example.com/some/path");
	// Hosts with no dot are still hosts when they are dev/loopback names.
	assert.equal(normaliseAddressInput("localhost:5173"), "https://localhost:5173");
	assert.equal(normaliseAddressInput("127.0.0.1:8080"), "https://127.0.0.1:8080");
});

test("ADDRESS: an explicit scheme is never rewritten", () => {
	// The user chose it. Re-writing a scheme they typed is the fence's job to
	// judge, not the address bar's job to "fix".
	assert.equal(normaliseAddressInput("http://example.com"), "http://example.com");
	assert.equal(normaliseAddressInput("https://example.com"), "https://example.com");
	// `about:blank` has no authority, so the navigation fence refuses it
	// regardless of what the bar does. It therefore resolves as a search term
	// rather than pretending to be navigable — asserting the opposite would be
	// asserting a round trip that cannot succeed.
	const blank = normaliseAddressInput("about:blank");
	assert.match(blank!, /q=about%3Ablank$/);
});

test("ADDRESS: words in the address bar are a search, which is what a browser does", () => {
	// The user's own acceptance step is `search "duckduckgo"`. A person typing
	// words into a browser means search, and every browser does this.
	const search = normaliseAddressInput("duckduckgo");
	assert.ok(search, "a plain word must resolve to something navigable");
	assert.ok(search!.startsWith("https://duckduckgo.com/?q="), search);
	assert.match(search!, /q=duckduckgo$/);
	// A phrase is encoded, never interpolated raw into the query string.
	const phrase = normaliseAddressInput("desert dune footage vertical");
	assert.match(phrase!, /q=desert%20dune%20footage%20vertical$/);
});

test("ADDRESS: an empty bar is refused rather than navigated", () => {
	assert.equal(normaliseAddressInput(""), null);
	assert.equal(normaliseAddressInput("   "), null);
});

test("ADDRESS: the address bar normalises before it navigates", () => {
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.match(
		src,
		/normaliseAddressInput\(address\)/,
		"the bar must normalise human input before crossing the fence",
	);
	assert.match(src, /browserService\.navigate\(\s*target,\s*"user"/);
	// And a bar with nothing usable in it must not dispatch at all.
	assert.match(src, /Enter a web address to open/);
});


test("GEOMETRY: the placement proof is rendered, so it can be read live", () => {
	// The whole point of the apparatus: during a desktop acceptance session there
	// is no way to attach a debugger to a HWND, so the numbers have to be visible
	// on screen. A console-only diagnostic is invisible in the one situation it
	// exists for.
	const src = readFileSync(
		"src/features/browser-agent/browser-agent-window.tsx",
		"utf8",
	);
	assert.match(src, /data-testid="browser-geometry"/);
	assert.match(src, /geometry\}/, "the proof line must be rendered");
});

test("GEOMETRY: the proof compares Windows against us, not us against ourselves", () => {
	const client = readFileSync(
		"src/features/browser-agent/browser-agent-client.ts",
		"utf8",
	);
	assert.match(
		client,
		/octavius_browser_host_geometry_proof/,
		"there must be a dedicated proof command, not a re-read of applied bounds",
	);
	// And it must be a separate call from the placement: a proof folded into the
	// placement reply would be comparing our bookkeeping with our bookkeeping.
	assert.match(client, /geometryProof: async/);
	assert.match(client, /describeGeometryProof/);
});

test("GEOMETRY: the line names all four rectangles and the verdict", async () => {
	// A reader has to be able to identify the failing layer without reading code,
	// so every leg must be present and explicitly labelled.
	const { describeGeometryProof } = await import(
		"../src/features/browser-agent/browser-agent-client"
	);
	const line = describeGeometryProof({
		domCss: { x: 64.8, y: 231.59, width: 1080.4, height: 431.81 },
		scale: 1.25,
		expectedScreen: { x: 81, y: 289, width: 1351, height: 540 },
		appliedClient: { x: 81, y: 289, width: 1351, height: 540 },
		actualScreen: { x: 81, y: 289, width: 1351, height: 540 },
		delta: { x: 0, y: 0, width: 0, height: 0 },
		withinTolerance: true,
	});
	for (const part of [
		"domCss",
		"scale=1.25",
		"expectedScreen",
		"appliedClient",
		"actualScreen",
		"delta=dx=0 dy=0 dw=0 dh=0",
		"withinTolerance=true",
	]) {
		assert.ok(line.includes(part), `missing ${part} in: ${line}`);
	}

	// And the unproven case must read as unproven, not as a pass.
	const unknown = describeGeometryProof({
		domCss: { x: 0, y: 0, width: 10, height: 10 },
		scale: 1,
		expectedScreen: { x: 0, y: 0, width: 10, height: 10 },
		appliedClient: { x: 0, y: 0, width: 10, height: 10 },
		actualScreen: null,
		delta: null,
		withinTolerance: null,
	});
	assert.ok(unknown.includes("withinTolerance=null"), unknown);
	assert.ok(unknown.includes("actualScreen=none"), unknown);
});
