/**
 * TS canonical parity gate: verifies TS evaluator output matches committed goldens.
 *
 * Run: node --import tsx --test tests/canonical-parity-gate.test.ts
 */

import { describe, it } from "node:test";
import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import {
  FIXTURES_DIR,
  loadFixture,
  loadGolden,
  buildCanonicalFrame,
  fixtureGoldenPath,
  deepEqualTolerant,
  type GoldenFile,
  type GoldenSample,
} from "./helpers/canonical-parity-utils";

function listFixtureFiles(dir: string): string[] {
  const results: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...listFixtureFiles(full));
    } else if (entry.name.endsWith(".json")) {
      results.push(path.relative(FIXTURES_DIR, full).replace(/\\/g, "/"));
    }
  }
  return results;
}

describe("TS canonical parity gate", () => {
  const files = listFixtureFiles(FIXTURES_DIR);

  for (const rel of files) {
    it(`TS matches golden: ${rel}`, () => {
      const fixture = loadFixture(rel);
      const goldenRel = fixtureGoldenPath(fixture);
      const golden = loadGolden(goldenRel) as GoldenFile | null;
      assert.ok(golden, `golden not found: ${goldenRel} — run canonical-golden-write.test.ts first`);

      assert.equal(golden.fps, fixture.fps, "fps mismatch");
      assert.equal(golden.canvasWidth, fixture.canvasWidth, "canvasWidth mismatch");
      assert.equal(golden.canvasHeight, fixture.canvasHeight, "canvasHeight mismatch");
      assert.equal(golden.samples.length, fixture.samples.length, "sample count mismatch");

      for (let i = 0; i < fixture.samples.length; i++) {
        const timeMs = fixture.samples[i];
        const result = buildCanonicalFrame(fixture, timeMs);
        assert.ok(result, `evaluator returned null at timeMs=${timeMs}`);
        const goldenSample: GoldenSample | undefined = golden.samples[i];
        assert.ok(goldenSample, `golden sample[${i}] missing`);
        assert.equal(result.frame, goldenSample.frame, `frame mismatch at sample[${i}]`);

        const errors: string[] = [];
        const match = deepEqualTolerant(
          result.canonicalFrame,
          goldenSample.canonicalFrame,
          `samples[${i}]`,
          errors,
        );
        assert.ok(match, `TS vs golden mismatch at sample[${i}] (timeMs=${timeMs}):\n${errors.join("\n")}`);
      }
    });
  }
});
