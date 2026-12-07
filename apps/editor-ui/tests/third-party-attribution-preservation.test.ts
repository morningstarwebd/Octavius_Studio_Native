/**
 * tests/third-party-attribution-preservation.test.ts
 *
 * A naming change must never remove or rewrite attribution. This test checks
 * file CONTENTS (hash + required text), not merely that a filename exists.
 *
 * Baseline regeneration is gated:
 *   UPDATE_ATTRIBUTION_BASELINE=1 node --import tsx --test tests/third-party-attribution-preservation.test.ts
 * It must only be regenerated when an upstream license notice legitimately
 * changes, with the diff reviewed.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const ROOT = path.resolve(process.cwd(), "..", "..");
const BASELINE = path.join(process.cwd(), "tests", "fixtures", "naming", "attribution-baseline.json");
const UPDATE = process.env.UPDATE_ATTRIBUTION_BASELINE === "1";

const REQUIRED: Record<string, string[]> = {
  "filmcraft-main/LICENSE-MIT": ["MIT License", "ArtCraft Team and the FilmCraft contributors"],
  "filmcraft-main/LICENSE-APACHE": ["Apache License", "Version 2.0"],
  "filmcraft-main/NOTICE": ["FilmCraft", "MIT License", "Apache License"],
  "filmcraft-main/ATTRIBUTION.md": ["# Attribution"],
  "rust/export/crates/renderer/src/vendor/VENDOR.md": ["FilmCraft donor copies", "Provenance"],
  "apps/editor-ui/tests/fixtures/donor-transition-ids.txt.attribution": ["FilmCraft", "MIT OR Apache-2.0"],
  "rust/export/crates/renderer/tests/fixtures/transition_goldens.txt.attribution": ["FilmCraft", "MIT OR Apache-2.0"],
  "docs/20_SUBSYSTEM_SPECS/audio/THIRD-PARTY-NOTICES.md": ["Third-party notices"],
  "rust/engine/vendor/transit/TRANSIT-ATTRIBUTION.md": ["# Attribution"],
};

function digest(rel: string) {
  const buf = fs.readFileSync(path.join(ROOT, rel));
  return { sha256: crypto.createHash("sha256").update(buf).digest("hex"), size: buf.length };
}

test("attribution and license files are present with their original contents", () => {
  const current: Record<string, { sha256: string; size: number }> = {};
  for (const rel of Object.keys(REQUIRED).sort()) {
    const abs = path.join(ROOT, rel);
    assert.ok(fs.existsSync(abs), `missing attribution file: ${rel}`);
    const text = fs.readFileSync(abs, "utf8");
    assert.ok(text.trim().length > 0, `empty attribution file: ${rel}`);
    for (const needle of REQUIRED[rel]) {
      assert.ok(text.includes(needle), `${rel} lost required content: ${needle}`);
    }
    current[rel] = digest(rel);
  }

  if (UPDATE) {
    fs.mkdirSync(path.dirname(BASELINE), { recursive: true });
    fs.writeFileSync(BASELINE, `${JSON.stringify(current, null, 2)}\n`, "utf8");
    return;
  }
  assert.ok(fs.existsSync(BASELINE), `missing attribution baseline ${BASELINE}`);
  assert.deepEqual(current, JSON.parse(fs.readFileSync(BASELINE, "utf8")));
});
