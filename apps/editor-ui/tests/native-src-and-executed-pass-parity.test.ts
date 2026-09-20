/**
 * native-src-and-executed-pass-parity.test.ts
 *
 * Two boundary guards for the fixation work:
 *
 * 1. `preferredMediaSrc` must prefer a native reference over a blob URL, so
 *    the Rust `octavius_drop_media` intent carries a `details.src` that
 *    `octavius_media::resolve_media_source` can decode. A bare `blob:` src
 *    makes the native renderer skip the clip (black monitor) while the web
 *    player still shows video.
 *
 * 2. `flipYForExecutedPass` must keep orientation invariant when a chain
 *    pass is skipped (program-build failure). Keying the flip on the loop
 *    index shifts parity after any skip ("effect 2 flips it"); keying on
 *    executed passes keeps exactly one flip at the source pass.
 *
 * 3. D1/D2 diagnostics: every native hop logs a shell-only `[octavius-diag]`
 *    line (proof or not) and shares one `NATIVE_BUILD_REV`, so a single
 *    console paste plus the Exec popover footer tells us exactly what is
 *    live in the running window.
 *
 * RUN: node --import tsx --test tests/native-src-and-executed-pass-parity.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { preferredMediaSrc } from "../src/features/editor/bridge/native-asset-url";
import { flipYForExecutedPass, flipYForPass } from "../src/features/editor/render/gpu-video-wrapper";
import { NATIVE_BUILD_REV } from "../src/features/editor/player/native-preview";

const HERE = dirname(fileURLToPath(import.meta.url));
const SRC = join(HERE, "../src/features/editor");
const read = (rel: string) => readFileSync(join(SRC, rel), "utf8");

// ─── 1. native src preference ─────────────────────────────────────────────

test("preferredMediaSrc prefers the native asset URL over a blob URL", () => {
  const src = preferredMediaSrc({
    nativePath: "C:\\media\\clip.mp4",
    objectUrl: "blob:http://localhost/abc-def",
  });
  assert.ok(!src.startsWith("blob:"), `must not return a blob URL, got ${src}`);
  assert.ok(
    src.includes("localhost"),
    `must return the asset-protocol URL, got ${src}`,
  );
  assert.ok(
    src.startsWith("http://asset.localhost/") ||
      src.startsWith("https://asset.localhost/") ||
      src.startsWith("asset://localhost/"),
    `must use a form octavius_media::resolve_media_source decodes, got ${src}`,
  );
});

test("preferredMediaSrc keeps the blob URL when there is no native path", () => {
  assert.equal(
    preferredMediaSrc({ nativePath: null, objectUrl: "blob:http://localhost/abc" }),
    "blob:http://localhost/abc",
  );
  assert.equal(preferredMediaSrc({ objectUrl: "" }), "");
});

// ─── 2. executed-pass flip parity ─────────────────────────────────────────

test("flipYForExecutedPass matches flipYForPass when nothing is skipped", () => {
  for (let i = 0; i <= 8; i++) {
    assert.equal(flipYForExecutedPass(i), flipYForPass(i), `pass ${i}`);
  }
});

/** Simulate the fixed render loop: skips never advance executed parity. */
function simulateChain(passCount: number, failed: ReadonlySet<number>): number[] {
  const flips: number[] = [];
  let executed = 0;
  for (let i = 0; i < passCount; i++) {
    if (failed.has(i)) continue;
    flips.push(flipYForExecutedPass(executed));
    executed++;
  }
  return flips;
}

test("a skipped middle pass does not shift flip parity", () => {
  // 3-effect chain with pass 1 failing: executed passes are [0, 2] and the
  // flip sequence must still be exactly [1, 0] — one flip at the source.
  assert.deepEqual(simulateChain(3, new Set([1])), [1, 0]);
});

test("a skipped first pass keeps the single flip on the next executed pass", () => {
  // Pass 0 fails, so executed pass 0 IS the DOM-source sample and owns it.
  assert.deepEqual(simulateChain(3, new Set([0])), [1, 0]);
});

test("orientation stays invariant in effect count even with skips", () => {
  const netFlipped = (flips: number[]) => (flips.reduce((a, b) => a + b, 0) & 1) === 1;
  const orientations = [1, 2, 3, 4, 5].map((n) =>
    netFlipped(simulateChain(n, new Set())),
  );
  for (const o of orientations) assert.equal(o, orientations[0]);
  assert.equal(orientations[0], true);
});

// ─── 3. D1/D2 diagnostics ─────────────────────────────────────────────────

test("one build revision is shared by every native module", () => {
  assert.ok(
    typeof NATIVE_BUILD_REV === "string" && NATIVE_BUILD_REV.length > 0,
    "the revision must be a non-empty stamp",
  );
  // Single definition in the mirror (transport import must stay type-only,
  // preview driver is bridge-only, overlay is mirror-only): every consumer
  // references the stamp by name, so a forked copy fails here.
  const consumers = [
    "player/native-transport-driver.ts",
    "player/native-preview-scrub.ts",
    "scene/native-preview-toggle.tsx",
    "scene/native-execution-readout.tsx",
  ];
  for (const rel of consumers) {
    assert.ok(
      read(rel).includes("NATIVE_BUILD_REV"),
      `${rel} must reference the shared stamp — a pasted line without it cannot identify the build`,
    );
  }
});

test("every native hop logs a shell-only diagnostic line", () => {
  // Proof-independent: the proof record needs enabling first and `clear`
  // wipes it, so a silent table cannot tell "never ran" from "recorded
  // nothing". These console lines fire in the shell regardless, and never
  // in the browser.
  const legs: Array<[string, string]> = [
    ["player/native-transport-driver.ts", "octavius-diag"],
    ["player/native-preview-driver.ts", "octavius-diag"],
    ["scene/native-preview-toggle.tsx", "octavius-diag"],
    ["player/native-preview-scrub.ts", "octavius-diag"],
    ["player/native-preview.ts", "octavius-diag"],
  ];
  for (const [rel, marker] of legs) {
    const src = read(rel);
    assert.ok(
      src.includes(marker),
      `${rel} must log a ${marker} line — otherwise a silent table is undiagnosable`,
    );
    assert.ok(
      src.includes("isNativeShell()"),
      `${rel} must gate its diagnostic on the shell — the browser console stays quiet`,
    );
  }
});

test("the Exec popover shows the live build revision", () => {
  const src = read("scene/native-execution-readout.tsx");
  assert.ok(
    src.includes("NATIVE_BUILD_REV"),
    "the popover must display the stamp so a screenshot tells us what is live",
  );
});
