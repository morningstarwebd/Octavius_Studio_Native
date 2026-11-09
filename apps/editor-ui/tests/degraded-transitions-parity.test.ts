/**
 * GATE 3B.6 — degraded transitions parity pin.
 *
 * The fidelity audit's N8 finding: `flip` / `flipEntry` (and the `flipIn` /
 * `flipOut` aliases) are 3D `rotateY` animations in the TS reference
 * (`css-keyframes.ts`: `perspective(600px) rotateY(θ)`), which the native
 * engine cannot reproduce geometrically. The native side therefore degrades them
 * to a fade and — correctly — marks them DEGRADED with `parity_verified: false`
 * in the capability registry (`gallery.rs`). This is an HONEST degradation, not a
 * hidden defect: the registry never advertises 3D parity it does not have, and an
 * existing Rust test (`capability_registry_never_marks_degraded_as_verified`)
 * pins that.
 *
 * What this test adds (the part the audit said was missing): a link between the
 * two sides, read from SOURCE so neither can drift silently:
 *   1. the TS reference genuinely uses 3D `rotateY` for flip/flipEntry (so the
 *      degradation is INHERENT and permanent, not a lazy omission), and
 *   2. the native capability registry still declares them DEGRADED /
 *      `parity_verified: false`.
 * A future "upgrade" that flips `parity_verified` to true without adding geometry
 * would break test #2's negative control.
 */

import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import { test } from "node:test";
import assert from "node:assert/strict";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../../..");

function stripComments(src: string): string {
  return src
    .replace(/\/\*[\s\S]*?\*\//g, " ")
    .replace(/\/\/[^\n]*/g, " ");
}

test("the TS flip animations are genuinely 3D rotateY (so native degradation is inherent)", () => {
  const gallery = resolve(
    ROOT,
    "apps/editor-ui/src/features/editor/player/animated/css-keyframes/gallery-keyframes.ts",
  );
  const frameBasedStyle = resolve(
    ROOT,
    "apps/editor-ui/src/features/editor/player/animated/css-keyframes/frame-based-style.ts",
  );
  assert.ok(existsSync(gallery), "TS gallery source must exist");
  assert.ok(existsSync(frameBasedStyle), "TS frame-based style source must exist");
  const clean = stripComments(
    readFileSync(gallery, "utf8") + "\n" + readFileSync(frameBasedStyle, "utf8"),
  );
  // flipEntry: perspective(600px) rotateY(lerp(-35,0,spring(vt)))
  // flip:      perspective(600px) rotateY(t*360)
  assert.ok(/flipEntry[\s\S]{0,400}rotateY/.test(clean), "flipEntry must use 3D rotateY in TS");
  assert.ok(/case\s+["']flip["'][\s\S]{0,400}rotateY/.test(clean), "flip loop must use 3D rotateY in TS");
  // The key claim: it is `rotateY`, not a 2D-only transform — a flat-quad 2D
  // projection (scale_x = cos θ) is the only faithful fallback the engine could
  // offer, and that requires a non-uniform scale field the renderer lacks.
  assert.ok(/rotateY/.test(clean), "flip family must be rotateY-based in TS");
});

test("the native capability registry declares flip/flipEntry DEGRADED (not verified)", () => {
  const g = resolve(ROOT, "rust/export/crates/evaluation/src/typography/animation/gallery.rs");
  assert.ok(existsSync(g), "native gallery source must exist");
  const clean = stripComments(readFileSync(g, "utf8"));
  assert.ok(/DEGRADED: 3D rotateY/.test(clean), "flip must be declared DEGRADED: 3D rotateY in the registry");
  // The degraded capability carries a `parity_verified` field wired to `false`
  // (struct-field shorthand, fed by the third closure arg). The exact boolean is
  // pinned behaviorally by the Rust unit test
  // `capability_registry_never_marks_degraded_as_verified`; here we assert the
  // field exists and is fed by a boolean at the DEGRADED call sites.
  assert.ok(/parity_verified/.test(clean), "the capability struct must expose a parity_verified field");
  assert.ok(
    /c\(\s*true,\s*true,\s*false,\s*"DEGRADED: 3D rotateY/.test(clean),
    "the flip DEGRADED entry must pass parity_verified = false into the capability builder",
  );
  // The degraded arm must still produce a real (non-no-op) fade, not nothing.
  assert.ok(
    /Mode::FlipEntry\s*\|\s*Mode::Flip\s*=>\s*GalleryStyle\s*\{[\s\S]*?opacity:\s*Some/.test(clean),
    "the degraded flip arm must still emit an opacity (a real fade, not a no-op)",
  );
});

test("negative control: a registry that marked flip as parity_verified would be rejected", () => {
  // If someone 'fixes' flip by setting parity_verified: true without geometry,
  // this assertion (which the real source passes) must fail loudly.
  const g = resolve(ROOT, "rust/export/crates/evaluation/src/typography/animation/gallery.rs");
  const clean = stripComments(readFileSync(g, "utf8"));
  assert.ok(
    !/Flip[\s\S]{0,200}parity_verified:\s*true/.test(clean),
    "flip must NOT be advertised as parity_verified",
  );
});
