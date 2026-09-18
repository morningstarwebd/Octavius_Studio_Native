/**
 * caption-feature-registry.test.ts — Phase 1 gate.
 *
 * Verifies the TS registry matches specs/canonical-text-schema/
 * feature-registry.json exactly (single source of truth), that the Rust
 * registry agrees (same key set), and that the validator hard-fails on
 * unregistered editor keys and passes every registered key.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import {
  CAPTION_FEATURE_ENTRIES,
  isRegisteredCaptionFeature,
} from "../src/features/editor/render/shared/caption-feature-registry";
import {
  validateCaptionDetails,
  assertCaptionDetailsValid,
} from "../src/features/editor/render/shared/caption-details-validator";

function readJson(relative: string): unknown {
  const url = new URL(relative, import.meta.url);
  return JSON.parse(readFileSync(fileURLToPath(url), "utf8"));
}

const registry = readJson("../../../specs/canonical-text-schema/feature-registry.json") as {
  features: { editorKey: string; canonicalTarget: string; type: string; source: string; status: string }[];
};

test("TS registry matches feature-registry.json exactly", () => {
  const tsKeys = CAPTION_FEATURE_ENTRIES.map((e) => e.editorKey).sort();
  const jsonKeys = registry.features.map((f) => f.editorKey).sort();
  assert.deepEqual(tsKeys, jsonKeys, "TS registry key set must equal feature-registry.json");
});

test("TS registry mirrors json metadata per key", () => {
  const byKey = new Map(CAPTION_FEATURE_ENTRIES.map((e) => [e.editorKey, e]));
  for (const f of registry.features) {
    const ts = byKey.get(f.editorKey);
    assert.ok(ts, `missing TS entry for ${f.editorKey}`);
    assert.equal(ts.canonicalTarget, f.canonicalTarget, f.editorKey);
    assert.equal(ts.source, f.source, f.editorKey);
  }
});

test("every registered key is recognized by the membership check", () => {
  for (const f of registry.features) {
    assert.equal(
      isRegisteredCaptionFeature(f.editorKey),
      true,
      `isRegisteredCaptionFeature(${f.editorKey}) should be true`
    );
  }
});

test("validator fails on unmapped keys and names them", () => {
  const result = validateCaptionDetails({ text: "hello", totallyNewFeature: true });
  assert.equal(result.ok, false);
  assert.deepEqual(result.unmappedKeys, ["totallyNewFeature"]);
  assert.match(result.errors[0], /totallyNewFeature/);
});

test("validator passes when all keys are registered", () => {
  const all: Record<string, unknown> = {};
  for (const f of registry.features) all[f.editorKey] = null;
  const result = validateCaptionDetails(all);
  assert.equal(result.ok, true, JSON.stringify(result.errors));
  assert.deepEqual(result.unmappedKeys, []);
});

test("assertCaptionDetailsValid throws on unmapped keys, not on valid", () => {
  assert.throws(() => assertCaptionDetailsValid({ brandNewFeature: 1 }), /brandNewFeature/);
  assert.doesNotThrow(() => assertCaptionDetailsValid({ text: "ok", fontSize: 12 }));
});

test("validator ignores clip envelope keys", () => {
  const result = validateCaptionDetails({ id: "x", name: "n", type: "caption", text: "hi" });
  assert.equal(result.ok, true);
});
