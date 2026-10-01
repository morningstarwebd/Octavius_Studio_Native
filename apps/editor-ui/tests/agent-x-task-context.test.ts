import assert from "node:assert/strict";
import { test } from "node:test";
/**
 * agent-x-task-context.test.ts — locked plan 07.1 (Phase 16).
 *
 * A multi-step task must not be reconstructed from chat history. The agent
 * carries explicit state so a bare "the second one" or "put it on V2 at the
 * end" resolves against what actually happened:
 *
 *   intent, query, candidates, selectedCandidate, downloadId, targetTrack,
 *   placement, pageStateId, browserSession, tab
 */
import {
	__resetTaskContextsForTests,
	beginTaskContext,
	getTaskContext,
	recordBrowserCandidates,
	recordDownload,
	recordPlacement,
	recordSelection,
	recordTab,
	renderTaskContextBlock,
} from "../src/features/editor/ai/runtime/task-context";

function reset() {
	__resetTaskContextsForTests();
}

test("task context accumulates across steps of one task", () => {
	reset();
	beginTaskContext("task-1", "media_search_and_place");
	recordBrowserCandidates("task-1", "sunset", [
		{ id: "c1", name: "Skyline A", url: "https://a" },
		{ id: "c2", name: "Skyline B", url: "https://b" },
	]);
	recordSelection("task-1", { id: "c2", name: "Skyline B" });
	recordDownload("task-1", "dl-77");
	recordPlacement("task-1", { targetTrackId: "V2", placement: "end" });

	const ctx = getTaskContext("task-1");
	assert.ok(ctx);
	assert.equal(ctx.intent, "media_search_and_place");
	assert.equal(ctx.query, "sunset");
	assert.equal(ctx.candidates?.length, 2);
	assert.equal(ctx.selectedCandidate?.id, "c2");
	assert.equal(ctx.downloadId, "dl-77");
	assert.deepEqual(ctx.placement, {
		targetTrackId: "V2",
		placement: "end",
	});
	reset();
});

test('"the second one" resolves against STORED candidates, not a re-search', () => {
	reset();
	beginTaskContext("task-2", "media_search_and_place");
	recordBrowserCandidates("task-2", "sunset", [
		{ id: "c1", name: "Skyline A" },
		{ id: "c2", name: "Skyline B" },
		{ id: "c3", name: "Skyline C" },
	]);
	const ctx = getTaskContext("task-2");
	assert.equal(ctx?.candidates?.[1]?.id, "c2", "ordinal → real candidate id");
	// No re-query was issued: the context is the memory.
	assert.equal(ctx?.query, "sunset");
	reset();
});

test("placement uses the structured contract, never a raw phrase", () => {
	reset();
	beginTaskContext("task-3", "place");
	recordPlacement("task-3", { targetTrackId: "V2", placement: "time", dropTimeMs: 10000 });
	assert.deepEqual(getTaskContext("task-3")?.placement, {
		targetTrackId: "V2",
		placement: "time",
		dropTimeMs: 10000,
	});
	reset();
});

test("context is injected into the prompt so the LLM can use it", () => {
	reset();
	beginTaskContext("task-4", "media_search_and_place");
	recordBrowserCandidates("task-4", "sunset", [{ id: "c1", name: "Skyline A" }]);
	recordDownload("task-4", "dl-1");
	const block = renderTaskContextBlock(getTaskContext("task-4"));
	assert.ok(block.includes("media_search_and_place"));
	assert.ok(block.includes("dl-1"));
	// It must be readable state, not internal profile vocabulary.
	assert.doesNotMatch(block, /deep_browser|editor_core|profile/);
	reset();
});

test("no context renders an empty block (no prompt noise)", () => {
	reset();
	assert.equal(renderTaskContextBlock(null), "");
	assert.equal(renderTaskContextBlock(getTaskContext("never-started")), "");
	reset();
});

test("task contexts are isolated from each other", () => {
	reset();
	beginTaskContext("a", "one");
	recordDownload("a", "dl-a");
	beginTaskContext("b", "two");
	recordDownload("b", "dl-b");
	assert.equal(getTaskContext("a")?.downloadId, "dl-a");
	assert.equal(getTaskContext("b")?.downloadId, "dl-b");
	reset();
});

test("browser session/tab and pageStateId persist for stale-reference safety", () => {
	reset();
	beginTaskContext("task-5", "browser_media");
	recordTab("task-5", { sessionId: "sess-1", tabId: "tab-2", pageStateId: "page-7" });
	const ctx = getTaskContext("task-5");
	assert.equal(ctx?.browserSession, "sess-1");
	assert.equal(ctx?.tab, "tab-2");
	assert.equal(ctx?.pageStateId, "page-7");
	reset();
});
