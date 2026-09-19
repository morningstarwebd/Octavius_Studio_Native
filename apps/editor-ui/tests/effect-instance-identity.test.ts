/**
 * effect-instance-identity.test.ts — Fix 5c
 *
 * The one contract: **an effect in `clip.appliedEffects` is identified by
 * `id`, never by `kind`.** Everything downstream already honours it:
 *
 *   - `engine-core` APPLY_EFFECT dedupes on `e.id === effect.id` and appends,
 *     so N same-kind instances are legal and ordered.
 *   - `engine-core` REMOVE_EFFECT / UPDATE_EFFECT / TOGGLE_EFFECT all resolve
 *     by `effectId`.
 *   - the native reducer (`octavius-core/src/reducer.rs`) mirrors this exactly
 *     (`iter().find(|e| e.id == effectId)`), so the desktop path and the web
 *     path agree.
 *   - the keyframe property path is `effect.{effectId}.{param}`
 *     (`property-registry.ts::makeEffectPropertyId`), i.e. instance-keyed.
 *   - `serializeSnapshot`'s canonicalizer resolves an adjustment track through
 *     `snapshotClip.appliedEffects.find((e) => e.kind === def.kind)` but emits
 *     the result under `effect.{effect.id}.{param}` — so it *consumes* the
 *     instance the writer created.
 *
 * The writer that creates those adjustment instances is
 * `syncAdjustmentEffects`, which keyed by `kind`. That is the divergence: it
 * is the only producer of a kind-keyed decision in the effect pipeline, and
 * when a generic same-kind effect (e.g. "brightness" from the Effects tab,
 * which shares the `adjustmentEffects.brightness` kind) is ahead of the
 * adjustment instance in the stack, the adjustment write lands on the wrong
 * instance and the generic one's id survives.
 *
 * These tests pin the contract on each surface independently, so a future
 * kind-keyed shortcut in *either* place fails here.
 */

import { test } from "node:test";
import assert from "node:assert/strict";

import {
  ADJUSTMENT_DEFS,
  findOwnedAdjustment,
  syncAdjustmentEffects,
} from "../src/features/editor/engine/adjustment-effects";
import { makeEffectPropertyId } from "../src/features/editor/engine/property-registry";
import { canonicalizeClipKeyframes } from "../src/features/editor/render/export/snapshot-canonicalize";
import type { AppliedEffect, KeyframeTrack } from "../src/features/editor/engine/engine-core";

// ─── helpers ────────────────────────────────────────────────────────────────

const eff = (
  id: string,
  kind: string,
  params: Record<string, number | string | boolean> = {},
): AppliedEffect => ({ id, kind, params, enabled: true });

/** The adjustment instance created by the quick-Adjustments panel. */
const ADJ_BRIGHTNESS = ADJUSTMENT_DEFS.brightness; // { kind: "brightness", paramKey: "brightness", default: 100 }
const ADJ_CONTRAST = ADJUSTMENT_DEFS.contrast; // { kind: "contrast", paramKey: "contrast", default: 100 }

/**
 * The adjustment instance is the one whose id was minted by the module
 * (`{kind}_{nanoid}`). A generic same-kind instance carries a plain id, so the
 * prefix is what distinguishes "owned by the quick-Adjustments panel" from
 * "applied from the Effects tab".
 */
const ADJ_PREFIX = `${ADJ_BRIGHTNESS.kind}_`;
const isAdjBrightness = (e: AppliedEffect) => e.kind === ADJ_BRIGHTNESS.kind && e.id.startsWith(ADJ_PREFIX);
const adjBrightness = (list: AppliedEffect[]) => list.filter(isAdjBrightness);
const genericOf = (list: AppliedEffect[], id: string) => list.find((e) => e.id === id);

/** The generic same-kind instance: same kind, plain (non-adjustment) id. */
const GERERIC_BRIGHTNESS_ID = "generic-brightness";
const genericBrightness = (value: number) =>
  eff(GERERIC_BRIGHTNESS_ID, ADJ_BRIGHTNESS.kind, { [ADJ_BRIGHTNESS.paramKey]: value });
const track = (
  property: string,
  keyframes: Array<{ time: number; value: number }>,
): KeyframeTrack =>
  ({
    property,
    keyframes: keyframes.map((k, i) => ({ id: `${property}_kf${i}`, ...k })),
    defaultValue: 0,
  }) as unknown as KeyframeTrack;

// ─── 1. the writer creates instances, not kinds ─────────────────────────────

test("a non-default adjustment creates exactly one instance of its kind", () => {
  const next = syncAdjustmentEffects({ brightness: 150 }, []);
  const created = next.filter((e) => e.kind === ADJ_BRIGHTNESS.kind);
  assert.equal(created.length, 1, "exactly one brightness instance");
  assert.equal(created[0].params[ADJ_BRIGHTNESS.paramKey], 150);
  assert.ok(created[0].id, "the created instance carries an id");
});

test("updating the adjustment updates the existing instance and keeps its id", () => {
  const first = syncAdjustmentEffects({ brightness: 150 }, []);
  const id = first.find((e) => e.kind === ADJ_BRIGHTNESS.kind)!.id;

  const second = syncAdjustmentEffects({ brightness: 175 }, first);
  const same = second.find((e) => e.id === id);
  assert.ok(same, "the same instance id survives the update");
  assert.equal(same!.params[ADJ_BRIGHTNESS.paramKey], 175);
  assert.equal(
    second.filter((e) => e.kind === ADJ_BRIGHTNESS.kind).length,
    1,
    "still exactly one brightness instance — no duplicate was appended",
  );
});

test("returning the adjustment to its default removes the instance", () => {
  const withEffect = syncAdjustmentEffects({ brightness: 150 }, []);
  const next = syncAdjustmentEffects({ brightness: ADJ_BRIGHTNESS.defaultValue }, withEffect);
  assert.equal(next.filter((e) => e.kind === ADJ_BRIGHTNESS.kind).length, 0);
});

// ─── 2. the writer must not touch a same-kind instance it did not create ────

test("a generic same-kind effect is not mistaken for the adjustment instance", () => {
  // "brightness" is also a standalone Effects-tab effect (video-effects.ts
  // BRIGHTNESS_EFFECT) and shares this kind. A user can stack both.
  const generic = genericBrightness(120);
  const created = syncAdjustmentEffects({ brightness: 150 }, [generic]);
  const adjustment = adjBrightness(created)[0];
  assert.ok(adjustment, "the adjustment instance was created alongside the generic one");

  const stack = [generic, adjustment];
  const next = syncAdjustmentEffects({ brightness: 150 }, stack);

  const genericAfter = genericOf(next, GERERIC_BRIGHTNESS_ID);
  const adjAfter = adjBrightness(next);

  assert.equal(
    genericAfter!.params[ADJ_BRIGHTNESS.paramKey],
    120,
    "the generic instance's params must not be overwritten by the adjustment writer",
  );
  assert.equal(adjAfter.length, 1, "the adjustment instance is still present");
  assert.equal(
    adjAfter[0].params[ADJ_BRIGHTNESS.paramKey],
    150,
    "the adjustment landed on the adjustment instance",
  );
});

test("stack order does not decide which instance receives the adjustment", () => {
  const generic = genericBrightness(120);
  const adjustment = adjBrightness(syncAdjustmentEffects({ brightness: 150 }, []))[0];
  const adjId = adjustment.id;

  const genericFirst = syncAdjustmentEffects({ brightness: 150 }, [generic, adjustment]);
  const adjFirst = syncAdjustmentEffects({ brightness: 150 }, [adjustment, generic]);

  for (const [label, next] of [
    ["generic first", genericFirst],
    ["adjustment first", adjFirst],
  ] as const) {
    assert.equal(
      next.find((e) => e.id === GERERIC_BRIGHTNESS_ID)!.params[ADJ_BRIGHTNESS.paramKey],
      120,
      `${label}: the generic instance is untouched`,
    );
    assert.equal(
      next.find((e) => e.id === adjId)!.params[ADJ_BRIGHTNESS.paramKey],
      150,
      `${label}: the adjustment instance received the value`,
    );
  }
});

test("returning to default removes only the adjustment instance, not the generic one", () => {
  const generic = genericBrightness(120);
  const adjustment = adjBrightness(syncAdjustmentEffects({ brightness: 150 }, [generic]))[0];

  const next = syncAdjustmentEffects(
    { brightness: ADJ_BRIGHTNESS.defaultValue },
    [generic, adjustment],
  );

  assert.equal(
    next.filter((e) => e.id === GERERIC_BRIGHTNESS_ID).length,
    1,
    "the generic instance survives a default return of the adjustment",
  );
  assert.equal(
    next.filter((e) => e.id === adjustment.id).length,
    0,
    "the adjustment instance is removed",
  );
});

// ─── 3. the keyframe property path is already instance-keyed ────────────────

test("effect keyframe property ids are keyed by instance id, not kind", () => {
  const a = makeEffectPropertyId("inst-a", "brightness");
  const b = makeEffectPropertyId("inst-b", "brightness");
  assert.notEqual(a, b, "two same-kind instances get distinct keyframe namespaces");
  assert.equal(a, "effect.inst-a.brightness");
  assert.equal(b, "effect.inst-b.brightness");
  assert.ok(!a.includes("brightness.brightness"), "the kind is never the namespace");
});

// ─── 4. the export/snapshot boundary consumes the instance ──────────────────

test("an adjustment keyframe canonicalizes under the adjustment instance's own id", () => {
  const generic = genericBrightness(120);
  const adjustment = adjBrightness(syncAdjustmentEffects({ brightness: 150 }, [generic]))[0];
  const snapshotClip = {
    id: "clip-1",
    appliedEffects: [generic, adjustment],
  } as never;

  const out = canonicalizeClipKeyframes(
    "clip-1",
    // The editor's legacy adjustment track name is the plain key.
    { brightness: track("brightness", [{ time: 0, value: 120 }, { time: 500, value: 150 }]) },
    snapshotClip,
  );

  assert.ok(
    out[`effect.${adjustment.id}.${ADJ_BRIGHTNESS.paramKey}`],
    "the track lands on the instance the writer created",
  );
  assert.equal(
    out[`effect.${generic.id}.${ADJ_BRIGHTNESS.paramKey}`],
    undefined,
    "the generic same-kind instance must not capture the adjustment track",
  );
});

// ─── 5. N same-kind instances stay fully independent ────────────────────────

test("three same-kind instances keep three independent ids and param values", () => {
  // Stack: an adjustment plus two generic same-kind instances.
  const a = eff("g1", ADJ_BRIGHTNESS.kind, { [ADJ_BRIGHTNESS.paramKey]: 110 });
  const b = eff("g2", ADJ_BRIGHTNESS.kind, { [ADJ_BRIGHTNESS.paramKey]: 130 });
  const stack = syncAdjustmentEffects({ brightness: 150 }, [a, b]);
  const adj = adjBrightness(stack)[0];
  assert.ok(adj, "the adjustment instance was created alongside the two generic ones");

  const ids = [a.id, b.id, adj.id];
  assert.equal(new Set(ids).size, 3, "three distinct instances");

  const next = syncAdjustmentEffects({ brightness: 160 }, stack);
  assert.equal(next.length, 3, "no instance was appended or dropped");
  assert.equal(next.find((e) => e.id === "g1")!.params[ADJ_BRIGHTNESS.paramKey], 110);
  assert.equal(next.find((e) => e.id === "g2")!.params[ADJ_BRIGHTNESS.paramKey], 130);
  assert.equal(next.find((e) => e.id === adj.id)!.params[ADJ_BRIGHTNESS.paramKey], 160);
});

test("a second adjustment writes through its own kind only", () => {
  // brightness and contrast both live in the stack; each keeps its own id.
  const stack = syncAdjustmentEffects({ brightness: 150, contrast: 120 }, []);
  const bId = stack.find((e) => e.kind === ADJ_BRIGHTNESS.kind)!.id;
  const cId = stack.find((e) => e.kind === ADJ_CONTRAST.kind)!.id;
  assert.notEqual(bId, cId);

  const next = syncAdjustmentEffects({ brightness: 150, contrast: 130 }, stack);
  assert.equal(next.find((e) => e.id === bId)!.params[ADJ_BRIGHTNESS.paramKey], 150);
  assert.equal(next.find((e) => e.id === cId)!.params[ADJ_CONTRAST.paramKey], 130);
});

// ─── 6. every reader shares one ownership rule ──────────────────────────────

test("findOwnedAdjustment resolves the adjustment, not a same-kind generic instance", () => {
  const generic = genericBrightness(120);
  const adjustment = adjBrightness(syncAdjustmentEffects({ brightness: 150 }, [generic]))[0];

  // The generic instance is FIRST — a bare kind match would pick it.
  const resolved = findOwnedAdjustment([generic, adjustment], ADJ_BRIGHTNESS.kind);

  assert.ok(resolved, "an owned adjustment instance was found");
  assert.equal(
    resolved!.id,
    adjustment.id,
    "the resolution is by ownership, not by stack position or kind",
  );
  assert.notEqual(resolved!.id, GERERIC_BRIGHTNESS_ID);
});

test("findOwnedAdjustment does not claim an unowned same-kind instance", () => {
  const generic = genericBrightness(120);
  const resolved = findOwnedAdjustment([generic], ADJ_BRIGHTNESS.kind);
  assert.equal(
    resolved,
    undefined,
    "with no owned instance the reader reports none — it must not fall back to the generic one",
  );
});

test("the playback override targets the adjustment instance, not the generic one", () => {
  // Mirrors use-keyframe-playback: `paramsForEffect[instance.id]` must be the
  // adjustment instance's id for the same stack shape the UI can produce.
  const generic = genericBrightness(120);
  const adjustment = adjBrightness(syncAdjustmentEffects({ brightness: 150 }, [generic]))[0];

  const instance = findOwnedAdjustment([generic, adjustment], ADJ_BRIGHTNESS.kind);
  assert.equal(instance!.id, adjustment.id);
  assert.equal(
    instance!.id === GERERIC_BRIGHTNESS_ID,
    false,
    "the animated adjustment value must never be written onto the generic instance",
  );
});
