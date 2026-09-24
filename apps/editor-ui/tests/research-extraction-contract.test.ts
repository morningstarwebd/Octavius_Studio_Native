import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const tool = readFileSync(
	"src/features/editor/ai/tools/research-tools.ts",
	"utf8",
);
const worker = readFileSync("../../services/makra/src/index.mjs", "utf8");
const extractionCommand = "octavius_research_extract";

test("research extraction is optional, schema-bound, and separate from browser control", () => {
	assert.match(tool, new RegExp(extractionCommand));
	assert.match(tool, /untrusted-web-content/);
	assert.match(worker, /https:/);
	assert.match(worker, /EXTRACTION_SCHEMA_TOO_LARGE/);
	assert.doesNotMatch(
		worker,
		/Page\.navigate|Input\.dispatch|document\.querySelector|\.click\(/,
	);
});
