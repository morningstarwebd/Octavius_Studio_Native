/**
 * tests/catalog-naming-lint.test.ts
 *
 * Scoped naming lint. It inspects CATALOG DISPLAY FIELDS only - never a
 * repository-wide string search - so interoperability references, attribution
 * text, compatibility identifiers and internal implementation names are not
 * false positives.
 *
 * Deferral allowlist: the 17 Film Impact per-effect names keep their "FI:"
 * prefix until their native shader arms are audited (Revision 03 §1.4). The
 * allowlist is keyed by kind and documented, not silent.
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

import {
  VIDEO_EFFECTS,
  EFFECT_CATEGORY_LABELS,
} from "../src/features/editor/data/video-effects";
import { AUDIO_EFFECTS } from "../src/features/editor/data/audio-effects";
import {
  VIDEO_TRANSITIONS,
  ADOPTED_VIDEO_TRANSITIONS,
} from "../src/features/editor/data/video-transitions";
import { ADOPTED_TRANSITIONS } from "../src/features/editor/data/adopted-transitions";

const RENAMES_PATH = path.join(process.cwd(), "tests", "fixtures", "naming", "approved-stage-a-renames.json");
const renames = JSON.parse(fs.readFileSync(RENAMES_PATH, "utf8")) as {
  effects: { kind: string; old: string; new: string }[];
  categoryLabels: { id: string; old: string; new: string }[];
};

/** Per-effect deferral: brand prefix retained until shader verification. */
const DEFERRED_KINDS = new Set([
  ...VIDEO_EFFECTS.filter((d) => d.kind.startsWith("fi-")).map((d) => d.kind),
  ...VIDEO_TRANSITIONS.filter((d) => d.kind.startsWith("fi-")).map((d) => d.kind),
  ...ADOPTED_TRANSITIONS.flatMap((d) => [d.hostKind, d.donorId]).filter((k): k is string => !!k && k.startsWith("fi-")),
]);

/** The registry appends a capability badge; the approved name is the base. */
const baseName = (name: string) => name.replace(/ \[Rust\]$/, "");

/** Brand tokens that must not appear in catalog DISPLAY NAMES. */
const BANNED_NAME_TOKENS = ["Lumetri", "Film Impact", "FI:", "Ultra Key", "GuitarSuite", "Cineon", "Adobe", "Premiere", "DaVinci"];

test("approved Stage A effect renames are present", () => {
  const all = [...VIDEO_EFFECTS, ...AUDIO_EFFECTS];
  for (const r of renames.effects) {
    const def = all.find((d) => d.kind === r.kind);
    assert.ok(def, `missing effect kind ${r.kind}`);
    assert.equal(baseName(def.name), r.new, `${r.kind} must display as ${r.new}`);
  }
});

test("approved Stage A category labels are present and IDs unchanged", () => {
  for (const c of renames.categoryLabels) {
    assert.equal(EFFECT_CATEGORY_LABELS[c.id as keyof typeof EFFECT_CATEGORY_LABELS], c.new);
  }
});

test("no brand token in catalog display names outside the documented deferral", () => {
  // Transition display names are a separate deferred workstream
  // (Revision 03 §1.6); this lint covers effect names only.
  const entries = [
    ...VIDEO_EFFECTS.map((d) => ({ kind: d.kind, name: d.name })),
    ...AUDIO_EFFECTS.map((d) => ({ kind: d.kind, name: d.name })),
  ];
  for (const e of entries) {
    if (DEFERRED_KINDS.has(e.kind)) continue;
    for (const token of BANNED_NAME_TOKENS) {
      assert.ok(!e.name.includes(token), `${e.kind} display name still contains "${token}": ${e.name}`);
    }
  }
});

test("category labels carry no competitor branding", () => {
  // Transition category labels are a separate, deferred naming item
  // (Revision 03 §1.6); only the effect category labels are in Stage A scope.
  const labels = Object.values(EFFECT_CATEGORY_LABELS);
  for (const label of labels) {
    for (const token of ["Film Impact", "Lumetri", "Adobe", "Premiere", "DaVinci"]) {
      assert.ok(!label.includes(token), `category label contains "${token}": ${label}`);
    }
  }
});

test("approved descriptions no longer claim another product's behavior", () => {
  const files = [
    path.join(process.cwd(), "src/features/editor/data/video-transitions/transitions-base.ts"),
    path.join(process.cwd(), "src/features/editor/data/audio-effects/categories/dynamics.ts"),
  ];
  for (const f of files) {
    const text = fs.readFileSync(f, "utf8");
    assert.ok(!/Premiere/.test(text), `competitor claim remains in ${path.basename(f)}`);
  }
});
