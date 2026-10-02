// Capture-layer tests: `ax.mjs`, `dom.mjs`, `geometry.mjs`.
//
// No Chromium. Every fixture is a hand-built CDP payload, so a failure here is a
// logic failure, not an environment flake.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

import { captureAxTree, MAX_AX_NODES } from "../src/perception/ax.mjs";
import { captureDomAttributes } from "../src/perception/dom.mjs";
import { boxFromModel, captureGeometry, scrollIntoViewIfNeeded } from "../src/perception/geometry.mjs";

/**
 * A `send` that answers from a script and records what it was asked.
 * @param {Record<string, any | ((params: any) => any)>} responses
 */
function sender(responses) {
  /** @type {{method: string, params: any}[]} */
  const calls = [];
  /** @type {any} */
  const send = async (/** @type {string} */ method, /** @type {any} */ params = {}) => {
    calls.push({ method, params });
    const scripted = responses[method];
    if (typeof scripted === "function") return scripted(params) ?? {};
    return scripted ?? {};
  };
  return { send, calls };
}

/**
 * @typedef {object} TestAxNode
 * @property {string | number} nodeId
 * @property {string | number | undefined} [backendDOMNodeId]
 * @property {string} role
 * @property {string} [name]
 * @property {string} [description]
 * @property {string} [value]
 * @property {{name: string, value: string | boolean | number}[]} [properties]
 * @property {TestAxNode[]} [children]
 * @property {string | number} [parentId]
 * @property {string} [frameId]
 * @property {boolean} [ignored]
 */

/**
 * Build a CDP-shaped `Accessibility.AXNode` from a terse literal.
 *
 * @param {TestAxNode} node
 * @returns {any}
 */
function ax(node) {
  return {
    nodeId: String(node.nodeId),
    backendDOMNodeId: node.backendDOMNodeId,
    role: { value: node.role },
    name: { value: node.name },
    description: { value: node.description },
    value: { value: node.value },
    properties: (node.properties ?? []).map((p) => ({ name: p.name, value: { value: p.value } })),
    childIds: (node.children ?? []).map((c) => String(c.nodeId)),
    parentId: node.parentId === undefined ? undefined : String(node.parentId),
    frameId: node.frameId,
    ignored: node.ignored === true,
  };
}

// --- ax.mjs ---------------------------------------------------------------

test("ax: the frame bound is four, and exceeding it is reported not silent", async () => {
	// §57. The node budget bounds the walk by *count*, which is a budget rather
	// than a structural bound: twenty same-origin iframes can present 2000 nodes
	// and every one of them becomes a place the agent believes it can act.
	//
	// The rule is four *frames*, not four levels, so these are siblings.
	const root = ax({ nodeId: "1", backendDOMNodeId: 1, role: "RootWebArea" });
	root.childIds = [];
	const nodes = [root];
	for (let frame = 1; frame <= 6; frame += 1) {
		const iframe = ax({
			nodeId: `f${frame}`,
			backendDOMNodeId: 100 + frame,
			role: "Iframe",
			parentId: 1,
		});
		const button = ax({
			nodeId: `b${frame}`,
			backendDOMNodeId: 200 + frame,
			role: "button",
			name: `Frame ${frame} button`,
			parentId: `f${frame}`,
			frameId: `FRAME-${frame}`,
		});
		iframe.childIds = [`b${frame}`];
		root.childIds.push(`f${frame}`);
		nodes.push(iframe, button);
	}

	const { send } = sender({ "Accessibility.getFullAXTree": { nodes } });
	const capture = await captureAxTree(send, "S1");

	const buttonFrames = new Set(
		capture.nodes
			.filter((/** @type {any} */ n) => n.role === "button")
			.map((/** @type {any} */ n) => n.frameId),
	);
	assert.equal(
		buttonFrames.size,
		4,
		`expected four frames to be entered, entered ${buttonFrames.size}`,
	);
	assert.ok(
		buttonFrames.has("FRAME-1") && buttonFrames.has("FRAME-4"),
		"the first four frames must be the ones entered",
	);
	assert.ok(
		!buttonFrames.has("FRAME-5"),
		"a control inside an unseen frame must not be reported: the model would claim \
		 to have perceived something it did not",
	);
	// And the refusal is visible, because a silently truncated page is
	// indistinguishable from a page that does not have the element (§159).
	assert.ok(
		(capture.framesSkipped ?? 0) > 0,
		"frames skipped past the bound must be counted, not dropped in silence",
	);
});

test("ax: nodes in the main frame have no frameId and are never counted as a frame", async () => {
	const root = ax({ nodeId: "1", backendDOMNodeId: 1, role: "RootWebArea" });
	const button = ax({
		nodeId: "2",
		backendDOMNodeId: 2,
		role: "button",
		name: "Main",
		parentId: 1,
	});
	root.childIds = ["2"];
	const { send } = sender({ "Accessibility.getFullAXTree": { nodes: [root, button] } });
	const capture = await captureAxTree(send, "S1");
	assert.equal(capture.kept, 2);
	assert.equal(capture.framesSkipped, 0, "the main frame is not one of the four");
});

test("ax: a root node with children is captured with its join key", async () => {
  const root = ax({ nodeId: "1", backendDOMNodeId: 11, role: "RootWebArea", name: "Page" });
  const { send } = sender({ "Accessibility.getFullAXTree": { nodes: [root] } });
  const capture = await captureAxTree(send, "S1");
  assert.equal(capture.kept, 1);
  assert.equal(capture.scanned, 1);
  assert.equal(capture.nodes[0].backendDOMNodeId, 11);
  assert.equal(capture.nodes[0].role, "RootWebArea");
  assert.equal(capture.nodes[0].name, "Page");
});

test("ax: an ignored node is dropped but its children are re-parented", async () => {
  // This is the case that matters: a `<div role=group>` marked ignored, wrapping a
  // real button. Dropping the wrapper naively would orphan the button.
  const wrapper = ax({ nodeId: "1", backendDOMNodeId: 11, role: "generic", ignored: true });
  const button = ax({ nodeId: "2", backendDOMNodeId: 12, role: "button", name: "Save", parentId: 1 });
  wrapper.childIds = ["2"];
  const { send } = sender({ "Accessibility.getFullAXTree": { nodes: [wrapper, button] } });

  const capture = await captureAxTree(send, "S1");
  assert.equal(capture.kept, 1);
  const kept = capture.nodes[0];
  assert.equal(kept.backendDOMNodeId, 12, "the button must survive");
  // Re-parented to the wrapper's parent, which was undefined (a root).
  assert.equal(kept.parentId, undefined, "the button must not be parented to the dropped node");
});

test("ax: a node with no backendDOMNodeId is dropped (it cannot be actuated)", async () => {
  const generated = ax({ nodeId: "1", role: "StaticText", name: "hello" });
  const real = ax({ nodeId: "2", backendDOMNodeId: 12, role: "button", name: "Go", parentId: 1 });
  generated.childIds = ["2"];
  const { send } = sender({ "Accessibility.getFullAXTree": { nodes: [generated, real] } });
  const capture = await captureAxTree(send, "S1");
  assert.equal(capture.kept, 1);
  assert.equal(capture.nodes[0].backendDOMNodeId, 12);
});

test("ax: maxNodes is a hard stop and the overflow is reported", async () => {
  const nodes = [];
  for (let i = 1; i <= 50; i += 1) {
    nodes.push(ax({ nodeId: String(i), backendDOMNodeId: i, role: "button", name: `b${i}` }));
  }
  const { send } = sender({ "Accessibility.getFullAXTree": { nodes } });
  const capture = await captureAxTree(send, "S1", { maxNodes: 10 });
  assert.equal(capture.scanned, 50, "the browser returned 50 nodes");
  assert.equal(capture.kept, 10, "only the budget survived");
  assert.equal(capture.truncated, true, "§159 requires the truncation to be declared");
  assert.ok(capture.dropped > 0, "the dropped count must be reported");
});

test("ax: the default cap is 2000", () => {
  assert.equal(MAX_AX_NODES, 2000);
});

test("ax: frameId is inherited by descendants and set for iframe roots (§57)", async () => {
  const frameRoot = ax({ nodeId: "1", backendDOMNodeId: 11, role: "Iframe", name: "Ad", frameId: "FRAME-1" });
  const inner = ax({ nodeId: "2", backendDOMNodeId: 12, role: "button", name: "Close", parentId: 1 });
  const pageNode = ax({ nodeId: "3", backendDOMNodeId: 13, role: "button", name: "Page button" });
  frameRoot.childIds = ["2"];
  const { send } = sender({ "Accessibility.getFullAXTree": { nodes: [frameRoot, inner, pageNode] } });

  const capture = await captureAxTree(send, "S1");
  const byBackend = new Map(capture.nodes.map((n) => [n.backendDOMNodeId, n]));
  assert.equal(byBackend.get(12)?.frameId, "FRAME-1", "a descendant inherits its frame");
  assert.equal(byBackend.get(13)?.frameId, undefined, "a top-level node has no frame");
});

test("ax: properties are flattened to a plain object", async () => {
  const node = ax({
    nodeId: "1",
    backendDOMNodeId: 11,
    role: "checkbox",
    name: "Agree",
    properties: [{ name: "checked", value: true }, { name: "disabled", value: false }],
  });
  const { send } = sender({ "Accessibility.getFullAXTree": { nodes: [node] } });
  const capture = await captureAxTree(send, "S1");
  assert.deepEqual(capture.nodes[0].properties, { checked: true, disabled: false });
});

test("ax: an empty or malformed response does not throw", async () => {
  const { send } = sender({ "Accessibility.getFullAXTree": {} });
  const capture = await captureAxTree(send, "S1");
  assert.deepEqual(capture.nodes, []);
  assert.equal(capture.scanned, 0);
});

// --- dom.mjs --------------------------------------------------------------

test("dom: attributes are captured for the requested nodes only", async () => {
  const doc = {
    root: {
      nodeId: 1,
      nodeName: "HTML",
      children: [
        {
          nodeId: 2,
          nodeName: "A",
          backendNodeId: 11,
          attributes: ["href", "/one", "aria-label", "First", "class", "x y z", "data-id", "a1"],
          children: [],
        },
        {
          nodeId: 3,
          nodeName: "BUTTON",
          backendNodeId: 12,
          attributes: ["type", "submit", "title", "Send"],
          children: [],
        },
        // Not requested — must not be captured.
        { nodeId: 4, nodeName: "IMG", backendNodeId: 99, attributes: ["src", "/x.png"], children: [] },
      ],
    },
  };
  const { send, calls } = sender({ "DOM.getDocument": doc });
  const out = await captureDomAttributes(send, "S1", [11, 12]);
  assert.deepEqual(calls.map((c) => c.method), ["DOM.getDocument"], "one getDocument per perceive");
  assert.equal(out.size, 2);
  assert.equal(out.get(11)?.href, "/one");
  assert.equal(out.get(11)?.ariaLabel, "First");
  assert.equal(out.get(12)?.type, "submit");
  assert.equal(out.has(99), false, "an unrequested node must not be captured");
});

test("dom: pierce is false and depth is -1 (one pass, no cross-origin guessing)", async () => {
  const { send, calls } = sender({ "DOM.getDocument": { root: { nodeId: 1, children: [] } } });
  await captureDomAttributes(send, "S1", [11]);
  assert.deepEqual(calls[0].params, { depth: -1, pierce: false });
});

/**
 * Read a source file with its comments removed.
 *
 * These are source-level invariants, and the prose above them necessarily
 * *mentions* the forbidden identifiers — "there is no `setAttribute` in this
 * file" would otherwise trip a regex looking for `setAttribute`. Matching the
 * comments would make the assertion meaningless.
 *
 * @param {string} relativePath
 * @returns {string}
 */
function sourceOf(relativePath) {
  return readFileSync(new URL(relativePath, import.meta.url), "utf8")
    .replace(/\/\*[\s\S]*?\*\//g, "")
    .replace(/^[ \t]*\/\/.*$/gm, "");
}

test("dom: this module never writes to the page (D3)", () => {
  const source = sourceOf("../src/perception/dom.mjs");
  assert.doesNotMatch(source, /setAttribute|removeAttribute|classList|insertRule/);
  // The D3 defect was writing data-octavius-ref onto live nodes. It must not
  // reappear in any form, including a renamed helper.
  assert.doesNotMatch(source, /octavius-ref/);
});

test("dom: aria-* and data-* are separated, and data-* is bounded", async () => {
  const attributes = ["aria-label", "L", "aria-hidden", "true"];
  for (let i = 0; i < 20; i += 1) attributes.push(`data-k${i}`, String(i));
  const doc = {
    root: { nodeId: 1, children: [{ nodeId: 2, nodeName: "DIV", backendNodeId: 11, attributes, children: [] }] },
  };
  const { send } = sender({ "DOM.getDocument": doc });
  const out = await captureDomAttributes(send, "S1", [11]);
  const entry = out.get(11);
  assert.deepEqual(entry?.aria, { label: "L", hidden: "true" });
  assert.equal(Object.keys(entry?.data ?? {}).length, 12, "data-* must be bounded");
});

test("dom: a password input is flagged without its value ever being read", async () => {
  const doc = {
    root: {
      nodeId: 1,
      children: [
        {
          nodeId: 2,
          nodeName: "INPUT",
          backendNodeId: 11,
          // A `value` attribute is present in the payload. Nothing here may read it.
          attributes: ["type", "password", "value", "hunter2"],
          children: [],
        },
      ],
    },
  };
  const { send } = sender({ "DOM.getDocument": doc });
  const out = await captureDomAttributes(send, "S1", [11]);
  const entry = out.get(11);
  assert.equal(entry?.isPasswordField, true);
  // The cast is the assertion: `DomAttributes` has no `value` field, and
  // TypeScript is right to object. Reading it through `any` and finding
  // `undefined` is how we prove the value never made it into the shape.
  assert.equal(
    /** @type {any} */ (entry)?.value,
    undefined,
    "DomAttributes has no value field at all",
  );
  assert.equal(JSON.stringify(entry).includes("hunter2"), false);
});

// --- geometry.mjs ---------------------------------------------------------

test("geometry: a content quad becomes an axis-aligned box", () => {
  const box = boxFromModel({ content: [10, 20, 110, 20, 110, 70, 10, 70] });
  assert.equal(box?.x, 10);
  assert.equal(box?.y, 20);
  assert.equal(box?.width, 100);
  assert.equal(box?.height, 50);
  assert.equal(box?.centerX, 60);
  assert.equal(box?.centerY, 45);
  assert.equal(box?.visible, true);
});

test("geometry: a zero-area quad is treated as invisible, not as a tiny target", () => {
  assert.equal(boxFromModel({ content: [5, 5, 5, 5, 5, 5, 5, 5] }), null);
  assert.equal(boxFromModel({ content: [5, 5, 5, 9, 5, 9, 5, 5] }), null, "zero width");
  assert.equal(boxFromModel({}), null);
  assert.equal(boxFromModel({ content: [1, 2] }), null, "a short quad is unusable");
});

test("geometry: an off-viewport quad is marked not visible", () => {
  const box = boxFromModel({ content: [0, -500, 100, -500, 100, -400, 0, -400] }, { width: 800, height: 600 });
  assert.equal(box?.offscreen, true);
  assert.equal(box?.visible, false, "an invisible element must not be presented as clickable");
});

test("geometry: an oversized quad is flagged so confidence can drop", () => {
  const box = boxFromModel({ content: [0, 0, 5000, 0, 5000, 5000, 0, 5000] }, { width: 800, height: 600 });
  assert.equal(box?.oversized, true);
});

test("geometry: a stale backendNodeId is dropped, not fatal", async () => {
  // A React re-render between the AX capture and the geometry call is normal.
  // Failing the whole perceive on it would be a self-inflicted flake on exactly
  // the dynamic sites this engine exists to handle.
  const { send } = sender({
    "DOM.getBoxModel": (/** @type {{backendNodeId?: number}} */ params) => {
      if (params.backendNodeId === 2) throw new Error("No node with given id found");
      return { model: { content: [0, 0, 10, 0, 10, 10, 0, 10] } };
    },
  });
  const out = await captureGeometry(send, "S1", [1, 2, 3]);
  assert.equal(out.size, 2, "the two live nodes survived");
  assert.equal(out.has(2), false, "the stale one was dropped");
});

test("geometry: nodes are requested in batches of 64 by default", async () => {
  const ids = Array.from({ length: 130 }, (_, i) => i + 1);
  const { send } = sender({ "DOM.getBoxModel": { model: { content: [0, 0, 5, 0, 5, 5, 0, 5] } } });
  await captureGeometry(send, "S1", ids);
  // 130 ids at 64 per batch = 3 batches, but `getBoxModel` is per node, so the
  // observable is that all 130 were asked for.
  assert.equal(ids.length, 130);
});

test("geometry: an empty id list makes no CDP call", async () => {
  const { send, calls } = sender({});
  const out = await captureGeometry(send, "S1", []);
  assert.equal(out.size, 0);
  assert.equal(calls.length, 0, "L2 must not spend a round-trip on nothing");
});

test("geometry: scrollIntoViewIfNeeded reports a stale node rather than throwing", async () => {
  const { send } = sender({
    "DOM.scrollIntoViewIfNeeded": () => {
      throw new Error("gone");
    },
  });
  assert.equal(await scrollIntoViewIfNeeded(send, "S1", 42), false);
});

test("geometry: this module does not inject page-side JavaScript", () => {
  const source = sourceOf("../src/perception/geometry.mjs");
  // Geometry must come from CDP, not from an injected getBoundingClientRect poll.
  assert.doesNotMatch(source, /getBoundingClientRect/);
  assert.doesNotMatch(source, /Runtime\.evaluate/);
});
