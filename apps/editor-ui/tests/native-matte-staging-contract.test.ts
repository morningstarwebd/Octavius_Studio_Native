/**
 * tests/native-matte-staging-contract.test.ts
 *
 * Source-level wiring contract for the five native matte-staging surfaces.
 * These call sites reach native through the module-global `invokeNative`, so
 * the command names cannot be injected into a recording invoke. The proof is
 * the same shape used by native-command-scope-contract.test.ts: read the real
 * source, strip comments (the gate scans code, not prose), and pin the exact
 * quoted literal plus the arguments that travel with it.
 *
 * RUN: node --import tsx --test tests/native-matte-staging-contract.test.ts
 */

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor/rotoscope/bridge");
const STAGE_CLIENT = join(SRC, "matte-stage-client.ts");
const PREVIEW_STAGER = join(SRC, "matte-preview-stager.ts");

/** Source with comments stripped — a mention in prose is not a wiring. */
function code(path: string): string {
	return readFileSync(path, "utf8")
		.replace(/\/\*[\s\S]*?\*\//g, " ")
		.replace(/(^|[^:])\/\/.*$/gm, "$1 ");
}

function assertQuotedInvoke(src: string, command: string, file: string): void {
	assert.ok(
		src.includes(`"${command}"`),
		`${file} must invoke "${command}" as a quoted literal`,
	);
}

test("the stage client begins a session with the exact expected-PTS set", () => {
	const src = code(STAGE_CLIENT);
	assertQuotedInvoke(src, "octavius_matte_stage_begin", "matte-stage-client.ts");
	assert.match(
		src,
		/invokeNative<MatteStageBeginResult>\("octavius_matte_stage_begin",\s*\{\s*setId:\s*plan\.setId,\s*version:\s*plan\.version,\s*width:\s*plan\.width,\s*height:\s*plan\.height,\s*format:\s*MATTE_STAGE_FORMAT,\s*fps:\s*plan\.fps,\s*totalFrames:\s*plan\.totalFrames,\s*expectedPtsUs:\s*plan\.requests\.map\(\(request\)\s*=>\s*request\.ptsUs\),\s*\}\)/,
		"begin must declare the geometry and every timestamp it will append",
	);
	assert.ok(
		src.includes("open.add(session.staging_id)"),
		"the returned staging id must be tracked so an interrupted pass can abort it",
	);
});

test("the stage client appends each alpha frame with staging id, PTS and base64 bytes", () => {
	const src = code(STAGE_CLIENT);
	assertQuotedInvoke(src, "octavius_matte_stage_append", "matte-stage-client.ts");
	assert.match(
		src,
		/invokeNative<number>\("octavius_matte_stage_append",\s*\{\s*stagingId:\s*session\.staging_id,\s*ptsUs:\s*request\.ptsUs,\s*dataBase64:\s*bytesToBase64\(alpha\),\s*\}\)/,
		"each append must carry the session, the requested PTS and the encoded alpha bytes",
	);
	assert.ok(
		src.indexOf('"octavius_matte_stage_begin"') <
			src.indexOf('"octavius_matte_stage_append"'),
		"append must follow begin",
	);
});

test("the stage client finishes the session it began and publishes the reply", () => {
	const src = code(STAGE_CLIENT);
	assertQuotedInvoke(src, "octavius_matte_stage_finish", "matte-stage-client.ts");
	assert.match(
		src,
		/invokeNative<MatteStageFinishedResult>\("octavius_matte_stage_finish",\s*\{\s*stagingId:\s*session\.staging_id,\s*\}\)/,
		"finish must close the same session begin opened",
	);
	assert.ok(
		src.indexOf('"octavius_matte_stage_append"') <
			src.indexOf('"octavius_matte_stage_finish"'),
		"finish must follow every append",
	);
	assert.ok(
		src.includes("frameCount: done.frame_count") && src.includes("dir: done.dir"),
		"the staged result must come from the native finish reply",
	);
});

test("the preview stager aborts one in-flight session by its staging id", () => {
	const src = code(PREVIEW_STAGER);
	assertQuotedInvoke(src, "octavius_matte_stage_abort", "matte-preview-stager.ts");
	assert.match(
		src,
		/abortSession:\s*\(stagingId\)\s*=>\s*invokeNative<boolean>\("octavius_matte_stage_abort",\s*\{\s*stagingId\s*\}\)/,
		"the injected abort leg must send exactly the staging id",
	);
	assert.ok(
		src.includes("await deps.abortSession(id)"),
		"the pass must actually drain its interrupted sessions",
	);
});

test("the preview stager syncs the native provider once per pass with the force flag", () => {
	const src = code(PREVIEW_STAGER);
	assertQuotedInvoke(src, "octavius_matte_preview_sync", "matte-preview-stager.ts");
	assert.match(
		src,
		/sync:\s*\(force\)\s*=>\s*invokeNative<boolean>\("octavius_matte_preview_sync",\s*\{\s*force\s*\}\)/,
		"the injected sync leg must forward the cache-invalidation flag",
	);
	assert.ok(
		src.includes("await deps.sync(landed)"),
		"force must be driven by whether this pass actually landed files",
	);
});
