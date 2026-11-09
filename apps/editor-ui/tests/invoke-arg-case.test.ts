/**
 * Audit: every `invokeNative`/`invoke` payload key must be camelCase.
 *
 * Tauri v2 deserializes command arguments from camelCase keys and maps them
 * onto the snake_case Rust parameters. A snake_case key is silently NOT
 * matched, and a required Rust parameter then fails the whole command with
 * "missing required key <camelName>".
 *
 * This bug is invisible in unit tests (they stub the transport, so nothing
 * validates the arg shape) and only appears at runtime against the real shell.
 * It already cost us stock-media search: `api_key` / `page_size` were sent
 * snake_case and every search died before it ran.
 */
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const ROOT = "src";

/** Read a source file; if it was split into a module directory, join the parts. */
function readModule(rel: string): string {
	try {
		return readFileSync(rel, "utf8");
	} catch {
		const dir = rel.replace(/\.(ts|tsx)$/, "");
		return readdirSync(dir)
			.filter((f) => /\.(ts|tsx)$/.test(f))
			.sort()
			.map((f) => readFileSync(join(dir, f), "utf8"))
			.join("\n");
	}
}

function walk(dir: string, out: string[] = []): string[] {
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		if (statSync(full).isDirectory()) walk(full, out);
		else if (/\.(ts|tsx)$/.test(entry)) out.push(full);
	}
	return out;
}

/** Calls of the form invoke("octavius_x", { ... }) — capture the object literal. */
function nativeInvokeCalls(
	source: string,
): Array<{ command: string; body: string }> {
	const calls: Array<{ command: string; body: string }> = [];
	const re =
		/invoke(?:Native)?(?:<[^>]*>)?\(\s*"(octavius_[a-z_]+|plugin:[^"]+)"\s*,\s*\{/g;
	let match: RegExpExecArray | null;
	while ((match = re.exec(source)) !== null) {
		// Brace-match from the opening `{`.
		const start = match.index + match[0].length - 1;
		let depth = 0;
		let end = start;
		for (let i = start; i < source.length; i += 1) {
			if (source[i] === "{") depth += 1;
			else if (source[i] === "}") {
				depth -= 1;
				if (depth === 0) {
					end = i + 1;
					break;
				}
			}
		}
		calls.push({
			command: match[1],
			body: source.slice(start, end),
		});
	}
	return calls;
}

/** Strip comments so prose containing commas/braces cannot fake a key. */
function stripComments(source: string): string {
	return source
		.replace(/\/\*[\s\S]*?\*\//g, "")
		.replace(/(^|[^:"'`\\])\/\/[^\n]*/g, "$1");
}

/** Top-level keys of an object literal — nested values belong to the payload. */
function topLevelKeys(body: string): string[] {
	const inner = stripComments(body.slice(1, -1));
	const keys: string[] = [];
	let depth = 0;
	let buffer = "";
	const flush = () => {
		const m = /^\s*([A-Za-z_$][\w$]*)\s*:/.exec(buffer);
		if (m) keys.push(m[1]);
		buffer = "";
	};
	for (const ch of inner) {
		if (ch === "{" || ch === "[" || ch === "(") {
			depth += 1;
			if (depth === 1) buffer = "";
		}
		if (ch === "}" || ch === "]" || ch === ")") depth -= 1;
		if (ch === "," && depth === 0) flush();
		else if (depth === 0) buffer += ch;
	}
	flush();
	return keys;
}

test("INVOKE-CASE: no Tauri command payload uses snake_case argument keys", () => {
	const offenders: string[] = [];
	for (const file of walk(ROOT)) {
		for (const call of nativeInvokeCalls(readFileSync(file, "utf8"))) {
			for (const key of topLevelKeys(call.body)) {
				if (key.includes("_")) {
					offenders.push(`${file}: ${call.command}({ ${key} })`);
				}
			}
		}
	}
	assert.deepEqual(
		offenders,
		[],
		`Tauri v2 needs camelCase command args; these snake_case keys would be\n` +
			`silently dropped and fail the command:\n  ${offenders.join("\n  ")}`,
	);
});

test("INVOKE-CASE: media search sends the arg names the Rust command declares", () => {
	// Guards the specific regression: Rust takes `page_size` / `api_key`, and
	// Tauri expects them as `pageSize` / `apiKey`.
	const src = readModule(
		"src/features/editor/ai/tools/media-search-tools.ts",
	);
	const call = nativeInvokeCalls(src).find(
		(c) => c.command === "octavius_media_search",
	);
	assert.ok(call, "must call octavius_media_search");
	const keys = topLevelKeys(call.body);
	assert.ok(keys.includes("apiKey"), "apiKey must be camelCase");
	assert.ok(keys.includes("pageSize"), "pageSize must be camelCase");
	assert.ok(!keys.includes("api_key"), "api_key must be gone");
	assert.ok(!keys.includes("page_size"), "page_size must be gone");
});
