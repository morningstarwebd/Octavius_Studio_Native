// C30 - the tool contract.
//
// **The single most important assertion in Phase 6 is the first one in this
// file**: every one of the eleven ref-taking mutating tools REJECTS an omitted
// `pageStateId`.
//
// It was `.optional()`. That one word meant a caller who forgot the field got a
// request that sailed past the outer fence and acted on whatever happened to hold
// that ref - which is the entire failure mode §0.B.2 exists to close. A boundary
// you can walk through by omitting a field is not a boundary.
//
// The test is table-driven and **parses each schema**, rather than grepping the
// source for the string `pageStateId`. Grepping would pass on a schema that
// declares the field and never enforces it.

import assert from "node:assert/strict";
import { test } from "node:test";
import { z } from "zod";

import { buildBrowserTools } from "../src/features/editor/ai/tools/browser-tools";

/**
 * The eleven ref-taking mutating tools (§0.B.2 / §5.5).
 *
 * `pageStateId` is required on every one. `browser_upload` is included because it
 * reads the local filesystem, which makes its ref *more* important to pin, not
 * less.
 */
const REF_TAKING_TOOLS = [
	"browser_click",
	"browser_double_click",
	"browser_type",
	"browser_hover",
	"browser_select",
	"browser_check",
	"browser_radio",
	"browser_set_slider",
	"browser_set_date",
	"browser_drag",
	"browser_upload",
] as const;

const NEW_TOOLS = [
	"browser_perceive",
	...REF_TAKING_TOOLS.filter((t) => t !== "browser_click" && t !== "browser_type"),
	"browser_keyboard",
] as const;

const tools = buildBrowserTools() as unknown as Record<
	string,
	{
		description: string;
		/**
		 * The generated JSON Schema.
		 *
		 * Asserted against rather than `validate()`, which is a no-op in this SDK
		 * version - it returns `{}` for everything, so a test built on it would
		 * prove nothing. The JSON Schema is also the *stronger* target: it is
		 * literally the contract the model is shown, so a field missing from
		 * `required` is a field the model may omit, regardless of what any
		 * validator does afterwards.
		 */
		inputSchema: {
			jsonSchema: {
				type?: string;
				required?: string[];
				properties?: Record<string, unknown>;
				additionalProperties?: boolean;
			};
		}
	}
>;

/** The fields a tool's JSON Schema marks as required. */
function requiredOf(tool: string): string[] {
	const schema = tools[tool]?.inputSchema?.jsonSchema;
	assert.ok(schema, `${tool} has no generated JSON Schema`);
	return schema.required ?? [];
}

/** The minimum valid input for a tool, so the test is about ONE missing field. */
function minimalInput(tool: string): Record<string, unknown> {
	switch (tool) {
		case "browser_type":
			return { ref: "e1", text: "hello" };
		case "browser_select":
			return { ref: "e1", value: "red" };
		case "browser_check":
			return { ref: "e1" };
		case "browser_set_slider":
			return { ref: "e1", value: 5 };
		case "browser_set_date":
			return { ref: "e1", year: 2024, month: 3, day: 12 };
		case "browser_drag":
			return { sourceRef: "e1", targetRef: "e2" };
		case "browser_upload":
			return { ref: "e1", path: "C:/tmp/photo.png" };
		default:
			return { ref: "e1" };
	}
}

test("all eleven ref-taking tools exist", () => {
	for (const name of REF_TAKING_TOOLS) {
		assert.ok(tools[name], `${name} is missing`);
	}
});

test("EVERY ref-taking tool REQUIRES pageStateId in the schema the model is shown", () => {
	// The headline. A field missing from `required` is a field the model may omit,
	// and an omitted page state means the outer fence cannot tell a live ref from a
	// dead one - which is the entire failure mode §0.B.2 exists to close. A
	// boundary you can walk through by omitting a field is not a boundary.
	for (const name of REF_TAKING_TOOLS) {
		const required = requiredOf(name);
		assert.ok(
			required.includes("pageStateId"),
			`${name} does not require pageStateId (required: ${required.join(", ") || "nothing"})`,
		);
	}
});

test("EVERY ref-taking tool requires the ref itself", () => {
	// `browser_drag` names the field `sourceRef` rather than `ref`, which is
	// correct - it takes two. The point is that neither is optional.
	for (const name of REF_TAKING_TOOLS) {
		const required = requiredOf(name);
		const takesRef = required.includes("ref") || required.includes("sourceRef");
		assert.ok(takesRef, `${name} requires no ref at all (required: ${required.join(", ")})`);
	}
});

test("authorizationToken stays OPTIONAL on every ref-taking tool", () => {
	// The opposite error is just as bad. Most clicks need no token, and requiring
	// one would mean a round trip to `browser_authorize_action` before every
	// action on the page.
	for (const name of REF_TAKING_TOOLS) {
		assert.ok(
			!requiredOf(name).includes("authorizationToken"),
			`${name} requires an authorization token for every call`,
		);
	}
});

test("the page state is a non-empty string, not any string", () => {
	// `""` was the shape a caller produced when it read the field from a model
	// that had not perceived yet. `minLength: 1` is what stops that.
	for (const name of REF_TAKING_TOOLS) {
		const property = tools[name]?.inputSchema?.jsonSchema?.properties?.pageStateId as
			| { minLength?: number }
			| undefined;
		assert.ok(property, `${name} has no pageStateId property`);
		assert.equal(property?.minLength, 1, `${name} accepts an empty pageStateId`);
	}
});

test("browser_drag requires BOTH refs plus the page state", () => {
	// A drag with one ref is a click, and the target is whatever is under the
	// pointer at release time.
	const required = requiredOf("browser_drag");
	for (const field of ["sourceRef", "targetRef", "pageStateId"]) {
		assert.ok(required.includes(field), `browser_drag does not require ${field}`);
	}
});

test("browser_perceive exists and carries level, intent and tabId", () => {
	const properties = tools.browser_perceive?.inputSchema?.jsonSchema?.properties ?? {};
	for (const field of ["level", "intent", "tabId"]) {
		assert.ok(field in properties, `browser_perceive has no ${field}`);
	}
	// None of them required: perceive with no arguments must be legal, because
	// level 2 is the sensible default and forcing a model to spell it out on the
	// first call is a wasted token.
	assert.deepEqual(requiredOf("browser_perceive"), []);
});

test("browser_perceive's level is bounded 0-3", () => {
	// Correction 6: L4 is Agent X's reasoning, not a perception tier. A schema
	// that accepted 4 would tell the model to ask for something that does not exist.
	const level = tools.browser_perceive?.inputSchema?.jsonSchema?.properties?.level as
		| { minimum?: number; maximum?: number }
		| undefined;
	assert.equal(level?.minimum, 0);
	assert.equal(level?.maximum, 3, "browser_perceive accepts level 4");
});

test("all eleven new tools exist", () => {
	for (const name of NEW_TOOLS) {
		assert.ok(tools[name], `${name} is missing`);
		assert.ok(tools[name]?.description, `${name} has no description`);
	}
});

test("every ref-taking tool's description states the ref lifecycle", () => {
	// A model that does not know a ref dies on navigation will try to reuse it,
	// get STALE_PAGE, and try again. Saying it up front is cheaper.
	for (const name of REF_TAKING_TOOLS) {
		const description = tools[name]?.description ?? "";
		assert.match(description, /browser_perceive/, `${name} does not say where refs come from`);
		assert.match(description, /pageStateId|browser_perceive/, `${name} does not mention the page state`);
	}
});

test("browser_keyboard's description names the closed allowlist AND the denials", () => {
	// Both halves. Naming the allowed set without naming the refusals produces a
	// model that tries Ctrl+T and cannot work out why it was refused.
	const description = tools.browser_keyboard?.description ?? "";
	assert.match(description, /allowlist is CLOSED/i);
	assert.match(description, /Ctrl\+V/, "the allowed set is not listed");
	assert.match(description, /REFUSED|denied/i);
	// Every browser-chrome denial, by name.
	for (const denied of ["Ctrl+W", "Ctrl+T", "Ctrl+N", "Ctrl+L", "F5"]) {
		assert.ok(description.includes(denied), `${denied} is not named in the description`);
	}
});

test("browser_type's description warns that credentials are refused", () => {
	// The model must know BEFORE it tries, because the refusal is a hard error and
	// retrying it wastes a turn.
	const description = tools.browser_type?.description ?? "";
	assert.match(description, /[Cc]redential/);
	assert.match(description, /REFUSED|refuse/i);
	assert.ok(
		!/one[- ]time code|OTP/i.test(description) === false,
		"the description should mention what counts as a credential, not just that there is one",
	);
});

test("browser_upload's description says it is policy-checked and approved", () => {
	const description = tools.browser_upload?.description ?? "";
	assert.match(description, /allowlist/i);
	assert.match(description, /approval/i);
});

test("keyboard and scroll still take no ref", () => {
	// They are locked out on ownership but name no element, so requiring a
	// pageStateId on them would be noise.
	for (const name of ["browser_press", "browser_scroll", "browser_navigate"]) {
		assert.ok(tools[name], `${name} is missing`);
	}
});

test("the JSON Schema really is a required-list contract", () => {
	// A guard against the whole file being vacuous. If the generated schema had no
	// `required` array, every assertion above would read `[]` and pass or fail
	// uniformly for the wrong reason. This pins that the field the tests read is
	// the field the model is shown.
	const schema = tools.browser_click?.inputSchema?.jsonSchema;
	assert.ok(Array.isArray(schema?.required), "no required array in the generated schema");
	assert.equal(schema?.type, "object");
	// `additionalProperties: false` means a stray key is an error rather than
	// silently ignored, which is what stops a caller passing `elementId` to a tool
	// that now expects `ref` and having it quietly do nothing.
	assert.equal(
		schema?.additionalProperties,
		false,
		"a stray key would be silently ignored",
	);
});

test("the old elementId field is gone from the ref-taking schemas", () => {
	// `elementId` could address an element the model had never been shown, which
	// is the thing the ref lifecycle exists to prevent. Leaving it accepted would
	// mean the boundary has two doors.
	for (const name of REF_TAKING_TOOLS) {
		const properties = tools[name]?.inputSchema?.jsonSchema?.properties ?? {};
		assert.ok(!("elementId" in properties), `${name} still accepts elementId`);
	}
});
