/**
 * Golden writer: generates golden canonical snapshots from the TS evaluator.
 * Run: CANONICAL_GOLDEN_WRITE=1 node --import tsx --test tests/canonical-golden-write.test.ts
 *
 * In default mode (no env), this test is SKIPPED.
 */

import { describe, it } from "node:test";
import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import {
  FIXTURES_DIR,
  loadFixture,
  buildGolden,
  writeGolden,
  fixtureGoldenPath,
} from "./helpers/canonical-parity-utils";

const WRITE = process.env.CANONICAL_GOLDEN_WRITE === "1";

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

describe("canonical golden writer", () => {
  it("regenerates goldens when CANONICAL_GOLDEN_WRITE=1", { skip: !WRITE }, () => {});

  it("writes goldens for all fixtures", () => {
    if (!WRITE) return; // skip guard

    const files = listFixtureFiles(FIXTURES_DIR);
    assert.ok(files.length > 0, `no fixtures found in ${FIXTURES_DIR}`);

    let written = 0;
    for (const rel of files) {
      const fixture = loadFixture(rel);
      const golden = buildGolden(fixture);
      const goldenRel = fixtureGoldenPath(fixture);
      writeGolden(goldenRel, golden);
      written++;
      console.log(`  wrote ${goldenRel} (${golden.samples.length} samples)`);
    }
    console.log(`golden writer: wrote ${written} files`);
  });
});
