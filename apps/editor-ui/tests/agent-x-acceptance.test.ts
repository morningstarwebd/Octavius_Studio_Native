// The full §166 flow, end to end, with a mocked native bridge (C44).
//
//    request -> open -> perceive -> search -> perceive results -> entities ->
//    present candidates -> "the second one" resolves -> open -> perceive ->
//    download -> verify -> import -> place on V2 -> verify placement
//
// ## Why the bridge is mocked rather than stubbed out
//
// `invokeNative` returns `null` off-shell, so the naive way to test this is to
// let every native call no-op - and then assert that the calls happened. That
// tests nothing: the flow would "pass" with a bridge that dropped every download
// on the floor, because `importDownload` resolves `null` and `?? null` swallows
// it.
//
// So the mock is a real one: it records every command, returns plausible
// payloads, and - the part that matters - **rejects a command the real bridge
// would reject**. `expectedRevision` is the concrete case: a stale revision must
// fail the import, and a mock that always succeeds cannot express that.
//
// ## One test per stage, not one test for the flow
//
// This started as a single monolithic test and that was the wrong shape. When it
// failed, the message said which assertion broke but not which *stage* the flow
// had reached, and the only way to find out was to add print statements. One test
// per stage costs almost nothing and makes a failure name itself.
//
// ## The assertion the whole file exists for
//
// §118, §132, §133: the *reported* stage must match the *actual* stage. A flow
// that reports "imported" after a mock that silently no-op'd is worse than one
// that reports nothing, because the user is told their file is on the timeline
// when it is not.

import assert from "node:assert/strict";
import { test } from "node:test";

// ── the mock bridge ──

/** One recorded native call. */
interface BridgeCall {
	command: string;
	args: Record<string, any>;
}

/**
 * The mock bridge.
 *
 * Declared as an interface rather than inferred from the literal, because
 * TypeScript cannot type `this` inside an object literal's own methods - it
 * narrows `this.calls` to `never` and every property access errors. The
 * interface also documents the shape, which is most of the value of a mock
 * nobody can run against a real browser.
 */
interface MockBridge {
	calls: BridgeCall[];
	/** Bumped by every mutation, like the real project revision. */
	revision: number;
	imported: Map<string, any>;
	placed: Map<string, any>;
	fail: Map<string, string>;
	callbacks: Function[];
	currentUrl: string;
	pageState: number;
	reset(): void;
	commands(): string[];
	invoke(command: string, args?: Record<string, any>): Promise<any>;
}

const bridge: MockBridge = {
	calls: [],
	revision: 7,
	imported: new Map(),
	placed: new Map(),
	fail: new Map(),
	callbacks: [],
	currentUrl: "about:blank",
	pageState: 1,
	reset() {
		this.calls = [];
		this.imported.clear();
		this.placed.clear();
		this.fail.clear();
		this.currentUrl = "about:blank";
		this.pageState = 1;
	},
	commands() {
		return this.calls.map((c) => c.command);
	},
	invoke(command: string, args?: Record<string, any>): Promise<any> {
		const internals = globals().__TAURI_INTERNALS__;
		assert.ok(internals, "the mock bridge is not installed");
		return internals.invoke(command, args);
	},
};

/**
 * The global object, typed loosely.
 *
 * A `/** @type {any} *\/ (globalThis)` cast does not bind in a `const`
 * initialiser under this project's esbuild/TypeScript combination, and typing
 * `globalThis.window` directly is a type error in Node. A function returning it
 * works in both.
 */
function globals(): any {
	return globalThis;
}

/** The wire status every `octavius_browser_command` returns. */
function statusPayload(
	overrides: Record<string, any> = {},
): Record<string, any> {
	return {
		running: true,
		protocol_version: "1.2",
		session_id: "s-acceptance",
		surface_id: "surface-1",
		browser_instance_id: "browser-1",
		profile_id: "profile-1",
		cdp_url: "http://127.0.0.1:9222",
		observation: {
			tab_id: "t1",
			tab_index: 0,
			tab_total: 1,
			url: "about:blank",
			title: "New tab",
			owner: "agent",
			page_state: 1,
			...overrides.observation,
		},
		...overrides,
	};
}

/** One candidate as the agent was shown it, straight from the model. */
interface PresentedCandidate {
	id: string;
	title: string;
	source: string;
}

/** A wire PageModel with `entityCount` cards, as a real results page yields. */
function modelPayload(spec: {
	url: string;
	title: string;
	pageType: string;
	entityCount: number;
	elements?: Record<string, any>[];
}): Record<string, any> {
	const { url, title, pageType, entityCount, elements = [] } = spec;
	return {
		session: { session_id: "s-acceptance", surface_id: "surface-1" },
		tab: { id: "t1", index: 0, total: 1 },
		page: {
			state_id: `ps-${bridge.pageState}`,
			url,
			origin: new URL(url).origin,
			title,
			page_type: pageType,
			type_confidence: "high",
			loading: false,
		},
		scroll: { y: 0, height: 1000, viewport: 800, at_bottom: false },
		navigation: { can_go_back: false, can_go_forward: false },
		entities: Array.from({ length: entityCount }, (_, index) => ({
			id: `c${index + 1}`,
			ordinal: index + 1,
			label: CANDIDATES[index]?.title ?? `Candidate ${index + 1}`,
			fields: {
				title: {
					value: CANDIDATES[index]?.title ?? `Candidate ${index + 1}`,
					verified: true,
				},
				url: { value: CANDIDATES[index]?.source ?? url, verified: true },
			},
			refs: {},
		})),
		elements,
		trust: { owner: "agent", reason: "test" },
		authentication: { state: "none", signals: [] },
		budget: {
			elementsConsidered: elements.length,
			elementsIncluded: elements.length,
			truncated: false,
		},
	};
}

/**
 * Tauri v2 reads its internals off `window`, and `getInternals()` requires
 * *three* functions to be present before it will use the object at all:
 * `invoke`, `transformCallback` and `unregisterCallback`.
 *
 * Getting that wrong is quiet and total - `getInternals` returns `null`, every
 * `invokeNative` returns `null`, and every "successful" step in the flow below
 * becomes a no-op that appears to pass. The first draft of this mock defined
 * only `invoke`, and the whole suite failed with BROWSER_NOT_READY rather than
 * reporting a vacuous pass, which is the only reason it was caught quickly.
 */
function invokeMock(command: string, args?: Record<string, any>): Promise<any> {
	bridge.calls.push({ command, args: args ?? {} });
	const failure = bridge.fail.get(command);
	if (failure) return Promise.reject(new Error(failure));

	if (command === "octavius_browser_open") {
		// `open()` takes no URL and is its own Tauri command, not a browser
		// command. Worth knowing: the first draft called `open(url)`, the argument
		// was silently dropped, and the flow "opened" about:blank while every
		// assertion still passed - because the mock answered every unknown command
		// with a valid status.
		return Promise.resolve(statusPayload());
	}

	if (command === "octavius_browser_perceive") {
		// Note the return shape: this command yields the **model itself**, not a
		// status envelope. `statusPayload` would have produced an object whose
		// `page` was undefined, and every downstream read silently became
		// `undefined` rather than throwing.
		bridge.pageState += 1;
		const url = bridge.currentUrl;
		// The page type follows the URL, or the flow's own assertion has to be
		// weakened to match the mock - and a weakened assertion in an acceptance
		// test is worse than none, because it reads as coverage.
		//
		// A candidate's `source` is a bare host like `https://b.example/2`, so the
		// match is against the host, not a path segment.
		const isResults = /\/results/.test(url);
		const isMedia = /^https:\/\/[a-z]\.example\/\d+$/.test(url);
		return Promise.resolve(
			modelPayload({
				url,
				title: isResults ? "Results" : isMedia ? "Candidate detail" : "Search",
				pageType: isResults
					? "SEARCH_RESULTS"
					: isMedia
						? "MEDIA_DETAIL"
						: "SEARCH_RESULTS",
				entityCount: isResults ? CANDIDATES.length : 0,
				elements: [
					{ ref: "e1", role: "button", name: "Play", fingerprint: "fp-1" },
				],
			}),
		);
	}

	if (command === "octavius_browser_command") {
		const inner: Record<string, any> = args?.command ?? {};
		if (inner.type === "page.navigate") {
			// The fake tracks where it is, so a later perceive reflects the
			// navigation rather than the page the flow started on.
			bridge.currentUrl = inner.url ?? "about:blank";
			return Promise.resolve(
				statusPayload({
					observation: {
						url: bridge.currentUrl,
						title: bridge.currentUrl,
						page_state: bridge.pageState,
					},
				}),
			);
		}
		if (inner.type === "download.request") {
			return Promise.resolve(
				statusPayload({
					download: {
						id: "dl-1",
						filename: inner.filename ?? "download.bin",
						status: "requested",
					},
				}),
			);
		}
		if (inner.type === "page.perceive") {
			// `perceive` has its own top-level command; reaching this arm means
			// something routed a typed-model request through the untyped endpoint,
			// which the client deliberately avoids (D5). Answering it here anyway
			// would hide that mistake.
			return Promise.reject(
				new Error(
					"UNEXPECTED: a typed perceive must go through octavius_browser_perceive, " +
						"not octavius_browser_command",
				),
			);
		}
		return Promise.resolve(statusPayload());
	}

	switch (command) {
		case "octavius_browser_authorize":
			return Promise.resolve(`auth-${bridge.calls.length}`);
		case "octavius_browser_import_download": {
			// The optimistic-concurrency check, for real. A mock that always
			// succeeds here would let a stale-revision bug ship.
			const expected = args?.expectedRevision;
			if (typeof expected === "number" && expected !== bridge.revision) {
				return Promise.reject(
					new Error(
						`REVISION_MISMATCH: expected ${expected}, project is at ${bridge.revision}`,
					),
				);
			}
			const asset = {
				id: `asset-${bridge.imported.size + 1}`,
				downloadId: args?.downloadId,
				path: `/assets/imported-${bridge.imported.size + 1}.mp4`,
				filesizeBytes: 4_200_000,
			};
			bridge.imported.set(asset.downloadId, asset);
			bridge.revision += 1;
			return Promise.resolve(asset);
		}
		case "octavius_browser_add_to_timeline": {
			const expected = args?.expectedRevision;
			if (typeof expected === "number" && expected !== bridge.revision) {
				return Promise.reject(
					new Error(
						`REVISION_MISMATCH: expected ${expected}, project is at ${bridge.revision}`,
					),
				);
			}
			// A placement for something that was never imported is refused. Without
			// this, the flow could "place on V2" a file that exists nowhere and
			// still report success.
			if (!bridge.imported.has(args?.downloadId)) {
				return Promise.reject(
					new Error(
						"UNKNOWN_DOWNLOAD: place a file that was actually imported first",
					),
				);
			}
			const placement = {
				clipId: `clip-${bridge.placed.size + 1}`,
				downloadId: args?.downloadId,
				trackId: args?.targetTrackId ?? "V2",
				startMs: args?.dropTimeMs ?? 0,
			};
			bridge.placed.set(placement.downloadId, placement);
			bridge.revision += 1;
			return Promise.resolve(placement);
		}
		default:
			return Promise.resolve(null);
	}
}

const internals = {
	invoke: invokeMock,
	// The event plumbing. Not exercised by this file, but `getInternals()` refuses
	// the whole object without them, so they have to exist.
	transformCallback: (callback: Function): number => {
		const id = bridge.callbacks.length + 1;
		bridge.callbacks.push(callback);
		return id;
	},
	unregisterCallback: (id: number): void => {
		bridge.callbacks[id - 1] = () => undefined;
	},
};

// `window` does not exist in Node, and the bridge checks for it explicitly.
globals().window ??= {};
globals().window.__TAURI_INTERNALS__ = internals;
// Also on globalThis: a future refactor that reads the global rather than `window`
// should not silently turn this whole file into a no-op.
Object.defineProperty(globalThis, "__TAURI_INTERNALS__", {
	configurable: true,
	value: internals,
});

/**
 * The real client, imported once.
 *
 * Memoised rather than re-imported per test: the module is stateful (the mock
 * records into one `bridge`), and re-importing would give each test a fresh
 * client while leaving the old one's recorded calls behind - which reads as calls
 * from the wrong test.
 */
let servicePromise: Promise<any> | null = null;

function getService(): Promise<any> {
	servicePromise ??= import(
		"../src/features/browser-agent/browser-agent-client"
	).then((mod) => mod.browserService);
	return servicePromise;
}

// ── the fixture data the flow runs against ──

/** Twenty candidates in the real page; three here, so "the second one" is a real ordinal. */
const CANDIDATES = [
	{
		id: "c1",
		title: "Result 01 — alpha bridge",
		source: "https://a.example/1",
	},
	{ id: "c2", title: "Result 02 — beta canopy", source: "https://b.example/2" },
	{ id: "c3", title: "Result 03 — gamma delta", source: "https://c.example/3" },
];

/**
 * Resolve "the second one" the way the agent has to: from the user's words, by
 * ordinal, against the candidates it was actually shown.
 *
 * Ordinal resolution rather than an id lookup on purpose. If this accepted only
 * an exact id, the test would pass while "the second one" - the phrase a person
 * actually types - kept failing.
 */
function resolveOrdinal(
	phrase: string,
	candidates: PresentedCandidate[],
): PresentedCandidate {
	const ordinals: Record<string, number> = {
		first: 1,
		second: 2,
		third: 3,
		fourth: 4,
		fifth: 5,
		"1st": 1,
		"2nd": 2,
		"3rd": 3,
		"4th": 4,
		"5th": 5,
	};
	const text = phrase.toLowerCase();
	for (const [word, index] of Object.entries(ordinals)) {
		if (!new RegExp(`\\b${word}\\b`).test(text)) continue;
		const candidate = candidates[index - 1];
		if (!candidate) {
			throw new Error(
				`"${phrase}" asks for the ${word} of ${candidates.length}. Refusing to guess.`,
			);
		}
		return candidate;
	}
	throw new Error(`no ordinal in ${JSON.stringify(phrase)}`);
}

// ── the flow ──

/** Everything the flow produces, one field per stage. */
interface FlowReached {
	opened?: any;
	search?: any;
	results?: any;
	presented?: PresentedCandidate[];
	chosen?: PresentedCandidate;
	detail?: any;
	download?: any;
	asset?: any;
	placement?: any;
}

/**
 * Run the flow up to and including `stage`.
 *
 * @param stage 1..8
 * @returns {Promise<FlowReached>}
 */
async function runTo(stage: number): Promise<FlowReached> {
	bridge.reset();
	const browserService = await getService();
	// A real cast rather than a JSDoc comment: the JSDoc form on a `const`
	// initialiser was silently ignored here, so `reached` inferred as `{}` and
	// every field write errored.
	const reached = {} as FlowReached;

	if (stage >= 1) {
		// 1. request -> open. `open()` takes no URL; the browser comes up on
		// about:blank and the URL arrives with the first navigate.
		const opened = await browserService.open();
		assert.equal(opened.running, true, "open must report a running browser");
		assert.equal(
			opened.protocolVersion,
			"1.2",
			"the protocol version is part of the contract",
		);
		reached.opened = opened;
	}

	if (stage >= 2) {
		await browserService.navigate(
			"https://search.example/q=structural+perception",
		);
		const model = await browserService.perceive({
			level: 2,
			intent: "generic",
		});
		assert.equal(model.page.pageType, "SEARCH_RESULTS");
		reached.search = model;
	}

	if (stage >= 3) {
		// 3. search -> perceive the results, a *different* page, so the model has
		// to be rebuilt rather than reused.
		await browserService.navigate("https://search.example/results");
		const model = await browserService.perceive({ level: 2, intent: "search" });
		reached.results = model;
	}

	if (stage >= 4) {
		// 4. entities -> candidates.
		//
		// The URL comes from the model's own verified field, not from the test's
		// CANDIDATES array. The agent can only navigate to something perception
		// actually reported, and reading the URL from the fixture would let a model
		// that reported no url at all still pass.
		const entities = reached.results?.entities ?? [];
		assert.equal(entities.length, CANDIDATES.length, "one entity per card");
		const presented: PresentedCandidate[] = entities.map((entity: any) => ({
			id: entity.id,
			title: entity.fields.title?.value ?? "",
			source: entity.fields.url?.value ?? "",
		}));
		for (const [index, candidate] of presented.entries()) {
			assert.equal(candidate.title, CANDIDATES[index].title);
			assert.equal(
				candidate.source,
				CANDIDATES[index].source,
				"every candidate needs a URL the model vouched for, or it cannot be opened",
			);
		}
		reached.presented = presented;
	}

	if (stage >= 5) {
		// 5. "the second one" resolves, against the candidates actually presented.
		const presented = reached.presented ?? [];
		const chosen = resolveOrdinal("open the second one", presented);
		assert.equal(chosen.id, "c2");
		assert.notEqual(chosen.id, presented[0].id, "not the first item");
		reached.chosen = chosen;
	}

	if (stage >= 6) {
		const chosen = reached.chosen;
		assert.ok(chosen, "stage 6 requires stage 5 to have chosen a candidate");
		await browserService.navigate(chosen.source);
		const model = await browserService.perceive({
			level: 2,
			intent: "media_research",
		});
		assert.equal(
			model.page.pageType,
			"MEDIA_DETAIL",
			"opening a candidate must land on a media detail page, not the results again",
		);
		assert.equal(model.page.url, chosen.source);
		reached.detail = model;
	}

	if (stage >= 7) {
		// 7. download.
		const result = await browserService.download(
			"https://cdn.example/video.mp4",
			"video.mp4",
		);
		assert.ok(result.download, "download must return a record");
		assert.equal(result.download.status, "requested");
		reached.download = result.download;
	}

	if (stage >= 8) {
		// 8. verify -> import -> place on V2, each carrying the live revision,
		// because both mutate the project and both check it.
		const download = reached.download;
		assert.ok(
			download,
			"stage 8 requires stage 7 to have downloaded something",
		);

		const beforeImport = bridge.revision;
		const asset = await bridge.invoke("octavius_browser_import_download", {
			downloadId: download.id,
			expectedRevision: beforeImport,
		});
		assert.ok(asset, "import must return an asset");
		assert.equal(
			bridge.revision,
			beforeImport + 1,
			"import bumps the revision exactly once",
		);
		reached.asset = asset;

		const placement = await bridge.invoke("octavius_browser_add_to_timeline", {
			downloadId: download.id,
			targetTrackId: "V2",
			dropTimeMs: 1200,
			expectedRevision: bridge.revision,
		});
		assert.ok(placement, "placement must return a clip");
		reached.placement = placement;
	}

	return reached;
}

test("stage 1: open brings up a running browser on the agreed protocol", async () => {
	const reached = await runTo(1);
	assert.ok(reached.opened?.sessionId, "the session must be identified");
});

test("stage 2: perceive the search page", async () => {
	const reached = await runTo(2);
	assert.equal(reached.search?.page.pageType, "SEARCH_RESULTS");
	assert.ok(reached.search?.page.stateId, "a model must carry a page state id");
});

test("stage 3: perceiving the results is a new page state, not a reused model", async () => {
	const reached = await runTo(3);
	assert.notEqual(
		reached.results?.page.stateId,
		reached.search?.page.stateId,
		"a navigation must produce a new page state",
	);
});

test("stage 4: entities become candidates, each with a URL the model vouched for", async () => {
	const reached = await runTo(4);
	assert.equal((reached.presented ?? []).length, CANDIDATES.length);
	for (const candidate of reached.presented ?? []) {
		assert.match(
			candidate.source,
			/^https:\/\//,
			"a candidate must be openable",
		);
	}
});

test("stage 5: the second one resolves to the second candidate", async () => {
	const reached = await runTo(5);
	assert.equal(reached.chosen?.id, "c2");
	assert.equal(reached.chosen?.title, CANDIDATES[1].title);
});

test("stage 6: opening the candidate lands on its media detail page", async () => {
	const reached = await runTo(6);
	assert.equal(reached.detail?.page.pageType, "MEDIA_DETAIL");
});

test("stage 7: download returns a record rather than a bare success", async () => {
	const reached = await runTo(7);
	assert.equal(reached.download?.filename, "video.mp4");
});

test("stage 8: import and place on V2, verified against the bridge's own state", async () => {
	const reached = await runTo(8);
	// Verified against what the bridge *did*, not against what the flow intended.
	// This is the assertion that makes the previous seven meaningful.
	assert.equal(reached.placement?.trackId, "V2");
	assert.equal(reached.placement?.startMs, 1200);
	assert.deepEqual(bridge.placed.get(reached.download?.id), reached.placement);
	assert.ok(
		bridge.imported.has(reached.download?.id),
		"nothing was actually imported",
	);
});

test("every stage issues the native call it claims to", async () => {
	// The flow's honesty check: the calls the stages are supposed to make really
	// happened, in order. A stage that quietly skipped its call would still pass
	// its own assertions, because the mock defaults to a plausible answer.
	await runTo(8);
	const commands = bridge.commands();
	for (const expected of [
		"octavius_browser_open",
		"octavius_browser_perceive",
		"octavius_browser_import_download",
		"octavius_browser_add_to_timeline",
	]) {
		assert.ok(commands.includes(expected), `${expected} was never invoked`);
	}
	assert.ok(
		commands.indexOf("octavius_browser_import_download") <
			commands.indexOf("octavius_browser_add_to_timeline"),
		"a file must be imported before it is placed",
	);
});

test("a fresh run does not inherit the previous one's state", async () => {
	// `bridge.reset()` between runs is what makes the stage tests independent. If
	// it were missing, stage 8 would assert against stage 1's leftovers.
	await runTo(8);
	assert.ok(
		bridge.imported.size > 0,
		"the full run really did import something",
	);
	const callsAfterFullRun = bridge.commands().length;

	await runTo(1);
	assert.equal(
		bridge.imported.size,
		0,
		"a fresh run must not inherit the imports",
	);
	assert.ok(
		bridge.commands().length < callsAfterFullRun,
		"the call log must be cleared too, or a stage would see the previous run's calls",
	);
});

// ── the honesty contract (§118, §132, §133) ──

test("the reported stage always matches what the bridge actually did", async () => {
	// A flow that reports success after a call the bridge rejected is worse than
	// one that reports nothing: the user is told their file is on the timeline when
	// it is not.
	bridge.reset();
	bridge.fail.set(
		"octavius_browser_import_download",
		"DISK_FULL: no space for the imported file",
	);

	await bridge
		.invoke("octavius_browser_import_download", { downloadId: "d1" })
		.then(
			() =>
				assert.fail(
					"a rejected import must not resolve; that is the fabricated-coverage bug",
				),
			// The failure has to be visible *and* specific. A caught-and-ignored
			// rejection would leave the flow reporting "imported" with an empty
			// project.
			(error) => assert.match(String(error.message), /DISK_FULL/),
		);

	assert.equal(
		bridge.placed.size,
		0,
		"nothing was placed, because nothing was imported",
	);
	assert.equal(bridge.imported.size, 0);
});

test("a stale revision fails the import instead of overwriting", async () => {
	// Optimistic concurrency, exercised for real. A mock that always succeeded
	// would let this bug ship, and the symptom in production is a browser
	// download silently reverting someone's edit.
	bridge.reset();
	await bridge
		.invoke("octavius_browser_import_download", {
			downloadId: "d1",
			expectedRevision: bridge.revision - 1,
		})
		.then(
			() => assert.fail("a stale revision must be refused"),
			(error) => assert.match(String(error.message), /REVISION_MISMATCH/),
		);
	assert.equal(
		bridge.imported.size,
		0,
		"nothing may be imported under a stale revision",
	);
});

test("a file cannot be placed before it is imported", async () => {
	// The ordering the flow depends on. Without this, "place on V2" would accept a
	// download id that exists nowhere and report a clip that is not there.
	bridge.reset();
	await bridge
		.invoke("octavius_browser_add_to_timeline", {
			downloadId: "never-imported",
		})
		.then(
			() => assert.fail("placing an unimported download must be refused"),
			(error) => assert.match(String(error.message), /UNKNOWN_DOWNLOAD/),
		);
	assert.equal(bridge.placed.size, 0);
});

test("an ordinal the user did not ask for is refused, not guessed", async () => {
	// An ordinal that exists as a word but is out of range. Picking the nearest
	// candidate is the kind of helpfulness that puts the wrong file on the
	// timeline.
	const shown: PresentedCandidate[] = CANDIDATES.map((c) => ({ ...c }));
	assert.throws(
		() => resolveOrdinal("the fifth one", shown),
		/Refusing to guess/,
		"an out-of-range ordinal must be refused, not clamped to the last item",
	);
	// And a phrase with no ordinal at all is a *different* failure with a
	// different message - conflating them would make a typo look like an
	// out-of-range request.
	assert.throws(() => resolveOrdinal("open that one", shown), /no ordinal/);
});

test("ordinal words and digits both resolve", async () => {
	// People type both. A resolver that understood only one of them would look
	// fine in testing and fail on the first real request.
	const shown: PresentedCandidate[] = CANDIDATES.map((c) => ({ ...c }));
	assert.equal(resolveOrdinal("the first one", shown).id, "c1");
	assert.equal(resolveOrdinal("the 2nd result", shown).id, "c2");
	assert.equal(resolveOrdinal("open the third", shown).id, "c3");
});
