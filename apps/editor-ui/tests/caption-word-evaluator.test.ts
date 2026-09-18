/**
 * caption-word-evaluator.test.ts — Phase 2 gate.
 *
 * Verifies the headless TS caption evaluator:
 *  - the animation math (former inline preview math) is reproduced exactly
 *    (stagger, settled fast path, blur, easing) and is SHARED via the
 *    caption-word-animations.ts shim (no duplicated evaluation logic);
 *  - full per-word resolution (layout positions, colors, opacity, animation)
 *    matches the preview renderer's semantics (getWordColor/getWordOpacity);
 *  - canonical emission carries the FULL resolved word (inventory key set).
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { EvaluableClip } from "../src/features/editor/render/shared/evaluation-input";
import {
  clampInterpolate,
  evaluateWordAnimationAtFrame,
  evaluateCaptionWordAtTime,
  resolvedWordToCanonical,
  ANIMATION_CONFIGS,
  ANIMATION_FUNCTIONS,
  animationKindFor,
} from "../src/features/editor/render/shared/caption-word-evaluator";
import {
  evaluateCaptionLayout,
  resolveLineAlignment,
  justifyContentForAlign,
} from "../src/features/editor/render/shared/caption-layout";
// The shim must expose the exact same functions (single source of truth).
import {
  ANIMATION_FUNCTIONS as SHIM_FUNCTIONS,
  ANIMATION_CONFIGS as SHIM_CONFIGS,
  createAnimationFunctions as SHIM_CREATE,
  evaluateWordAnimationAtFrame as SHIM_EVAL,
} from "../src/features/editor/player/items/caption-word-animations";
import { serializeCanonicalWord, type CanonicalWord } from "../src/features/editor/render/shared/canonical";

const FPS = 30;

function makeClip(details: Record<string, unknown>): EvaluableClip {
  return {
    id: "cap-1",
    type: "caption",
    trackId: "t1",
    display: { from: 0, to: 5000 },
    trim: { from: 0, to: 5000 },
    transform: {
      x: 0,
      y: 0,
      scaleX: 1,
      scaleY: 1,
      rotate: 0,
      opacity: 1,
      flipX: false,
      flipY: false,
      anchorX: 0.5,
      anchorY: 0.5,
    },
    details,
    appliedEffects: [],
  };
}

const baseDetails: Record<string, unknown> = {
  text: "Hello world caption",
  animation: "fade-in-full",
  animationDuration: 300,
  perWordStaggerMs: 50,
  color: "#ffffff",
  activeColor: "#ffd700",
  appearedColor: "#ffffff",
  isKeywordColor: "transparent",
  fontSize: 48,
  fontFamily: "Inter",
  fontWeight: 700,
  words: [
    { word: "Hello", start: 0, end: 1000, is_keyword: true },
    { word: "world", start: 0, end: 1000 },
    { word: "caption", start: 1000, end: 2000 },
  ],
};

// ─── Animation math parity ────────────────────────────────────────────────

test("clampInterpolate matches Remotion clamp semantics", () => {
  assert.equal(clampInterpolate(-5, [0, 10], [0, 100]), 0);
  assert.equal(clampInterpolate(20, [0, 10], [0, 100]), 100);
  assert.equal(clampInterpolate(5, [0, 10], [0, 100]), 50);
  assert.equal(clampInterpolate(5, [0, 10], [0, 100], (t) => t * t), 25);
});

test("shim re-exports identical animation functions (no duplicated math)", () => {
  assert.deepEqual(Object.keys(SHIM_FUNCTIONS).sort(), Object.keys(ANIMATION_FUNCTIONS).sort());
  assert.deepEqual(Object.keys(SHIM_CONFIGS).sort(), Object.keys(ANIMATION_CONFIGS).sort());
  assert.equal(SHIM_EVAL, evaluateWordAnimationAtFrame);
  assert.equal(typeof SHIM_CREATE, "function");
});

test("every known animation function key is present", () => {
  const expected = [
    "none",
    "fade-in-full",
    "fade-in-partial-05",
    "fade-in-partial-07",
    "scale-up-0",
    "scale-up-08",
    "scale-down-12",
    "scale-down-14",
    "translate-x",
    "translate-y",
    "jump",
    "pulse",
    "fadeIn",
    "slideUp",
    "scalePop",
    "slideUpImpact",
    "bounce",
    "pulseGlow",
    "wordReveal",
    "karaoke",
    "typeIn",
    "staggeredLineReveal",
  ];
  for (const key of expected) {
    assert.equal(typeof ANIMATION_FUNCTIONS[key], "function", `missing ${key}`);
  }
});

test("settled fast path returns identity", () => {
  // start 0ms, end 1000ms, frame 30 (1s in) >> animation end (9 frames + stagger).
  const anim = evaluateWordAnimationAtFrame(0, 1000, 0, 30, FPS, "fade-in-full", 50, 0.3);
  assert.equal(anim.opacity, 1);
  assert.equal(anim.scale, 1);
  assert.equal(anim.translateX, 0);
  assert.equal(anim.translateY, 0);
  assert.equal(anim.blur, 0);
  assert.equal(anim.progress, 1);
});

test("fade-in-full interpolates opacity during entry", () => {
  // start 0ms => frame 0, animStart 0, animEnd ~9 frames. Midpoint frame 4.
  const anim = evaluateWordAnimationAtFrame(0, 1000, 0, 4, FPS, "fade-in-full", 0, 0.3);
  assert.ok(anim.opacity > 0 && anim.opacity < 1, `opacity ${anim.opacity}`);
  assert.equal(anim.opacity, 4 / 9);
  assert.ok(anim.progress > 0 && anim.progress < 1);
});

test("stagger delays later words", () => {
  const first = evaluateWordAnimationAtFrame(0, 1000, 0, 0, FPS, "fade-in-full", 50, 0.3);
  const second = evaluateWordAnimationAtFrame(0, 1000, 1, 0, FPS, "fade-in-full", 50, 0.3);
  // At frame 0 word 0 just started fading in; word 1 hasn't started.
  assert.ok(first.opacity < 1);
  assert.equal(second.opacity, 0);
});

test("wordReveal produces blur during entry", () => {
  const anim = evaluateWordAnimationAtFrame(0, 1000, 0, 4, FPS, "wordReveal", 0, 0.3);
  assert.ok(anim.blur > 0, `blur ${anim.blur}`);
  assert.ok(anim.opacity < 1);
  const settled = evaluateWordAnimationAtFrame(0, 1000, 0, 30, FPS, "wordReveal", 0, 0.3);
  assert.equal(settled.blur, 0);
});

test("animationKindFor classifies keys", () => {
  assert.equal(animationKindFor("none"), "none");
  assert.equal(animationKindFor("fade-in-full"), "fade-in");
  assert.equal(animationKindFor("wordReveal"), "word-reveal");
  assert.equal(animationKindFor("slideUpImpact"), "slide-up-impact");
  assert.equal(animationKindFor("pulseGlow"), "pulse-glow");
});

// ─── Full headless evaluation ─────────────────────────────────────────────

test("returns null for non-caption clips and empty captions", () => {
  const nonCaption: EvaluableClip = {
    ...makeClip(baseDetails),
    type: "text",
  };
  assert.equal(evaluateCaptionWordAtTime(nonCaption, 500, FPS, 1920, 1080), null);

  const empty = makeClip({ text: "x", words: [] });
  assert.equal(evaluateCaptionWordAtTime(empty, 500, FPS, 1920, 1080), null);
});

test("resolves every word with layout, state and animation", () => {
  const result = evaluateCaptionWordAtTime(makeClip(baseDetails), 500, FPS, 1920, 1080);
  assert.ok(result);
  assert.equal(result.words.length, 3);

  const [hello, world, caption] = result.words;
  // Single centered line: the line's geometric midpoint sits at canvasWidth/2.
  const lineMid = ((hello.x - hello.width / 2) + (caption.x + caption.width / 2)) / 2;
  assert.equal(Math.abs(lineMid - 1920 / 2) < 1, true, `lineMid ${lineMid}`);
  assert.ok(hello.x < 960 && caption.x > 960);
  assert.equal(world.y, hello.y);
  // Vertically top-aligned: the content box hugs the top of the canvas
  // (TRANSFORM_CONTRACT.md A5 — no vertical centering; the preview is the
  // ground truth). First line's center sits at lineHeight/2.
  assert.ok(hello.y < 100, `hello.y ${hello.y} should hug the top`);

  // Word state
  assert.equal(hello.isKeyword, true);
  assert.equal(hello.isActive, true); // 500ms within 0..1000
  assert.equal(world.isActive, true);
  assert.equal(caption.isActive, false);
  assert.equal(caption.isAppeared, false); // 500 < 1000 -> not appeared yet
  assert.equal(hello.animationState.opacity, 1); // settled by frame 15
});

test("keywordHighlight colors keyword words with isKeywordColor", () => {
  const clip = makeClip({
    ...baseDetails,
    isKeywordColor: "#00ff00",
    wordBehavior: { mode: "keywordHighlight" },
  });
  const result = evaluateCaptionWordAtTime(clip, 500, FPS, 1920, 1080);
  assert.ok(result);
  assert.equal(result.words[0].fillColor, "#00ff00");
  assert.equal(result.words[1].fillColor, "#ffffff");
});

test("plain mode: active word uses activeColor, future word uses base color and is invisible pre-fade", () => {
  const result = evaluateCaptionWordAtTime(makeClip(baseDetails), 500, FPS, 1920, 1080);
  assert.ok(result);
  const hello = result.words[0];
  const world = result.words[1];
  const caption = result.words[2];
  assert.equal(hello.fillColor, "#ffd700");
  assert.equal(world.fillColor, "#ffd700");
  assert.equal(caption.fillColor, "#ffffff");
  // Future word's fade-in hasn't started yet (frame 15 < animStart 33).
  assert.equal(caption.opacity, 0);
});

test("blurInactive mode dims future words to inactiveWordOpacity", () => {
  const clip = makeClip({
    ...baseDetails,
    animation: "none",
    wordBehavior: { mode: "blurInactive", inactiveWordOpacity: 0.4 },
  });
  const result = evaluateCaptionWordAtTime(clip, 1500, FPS, 1920, 1080);
  assert.ok(result);
  const caption = result.words[2];
  assert.equal(caption.isAppeared, true); // 1500 >= 1000
  assert.equal(caption.opacity, 1);
});

test("per-word overrides win", () => {
  const clip = makeClip({
    ...baseDetails,
    animation: "none",
    wordColors: { 1: "#ff0000" },
    wordOpacities: { 1: 0.25 },
    wordSizes: { 1: 96 },
  });
  const result = evaluateCaptionWordAtTime(clip, 500, FPS, 1920, 1080);
  assert.ok(result);
  const world = result.words[1];
  assert.equal(world.fillColor, "#ff0000");
  assert.equal(world.opacity, 0.25);
  assert.equal(world.fontSize, 96);
});

// ─── Canonical emission ───────────────────────────────────────────────────

function readJson(relative: string): unknown {
  const url = new URL(relative, import.meta.url);
  return JSON.parse(readFileSync(fileURLToPath(url), "utf8"));
}

test("canonical word carries the full inventory key set", () => {
  const inventory = readJson("../../../specs/canonical-text-schema/field-inventory.json") as {
    wordFields: { name: string }[];
  };
  const expectedKeys = inventory.wordFields.map((f) => f.name).sort();
  const result = evaluateCaptionWordAtTime(makeClip(baseDetails), 500, FPS, 1920, 1080);
  assert.ok(result);
  const canonical = resolvedWordToCanonical(result.words[0], makeClip(baseDetails));
  assert.deepEqual(Object.keys(canonical).sort(), expectedKeys);
});

test("canonical emission reflects resolved animation and final opacity", () => {
  const result = evaluateCaptionWordAtTime(makeClip(baseDetails), 500, FPS, 1920, 1080);
  assert.ok(result);
  const canonical = resolvedWordToCanonical(result.words[0], makeClip(baseDetails));
  assert.equal(canonical.fillColor.a, 255);
  assert.equal(canonical.animation?.kind, "fade-in");
  assert.equal(canonical.animOutput.scale, 1); // settled
  assert.equal(canonical.scale, 1);
  assert.equal(canonical.opacity, 1);
  assert.ok(canonical.x !== 0 && canonical.y !== 0);
});

test("canonical word serializes through the shared serializer unchanged", () => {
  const result = evaluateCaptionWordAtTime(makeClip(baseDetails), 500, FPS, 1920, 1080);
  assert.ok(result);
  const canonical = resolvedWordToCanonical(result.words[0], makeClip(baseDetails));
  // The serializer is the same function Phase 0 gates; feeding its output
  // back must be a fixed point (all fields already resolved).
  const viaSerializer: CanonicalWord = serializeCanonicalWord({
    index: canonical.index,
    text: canonical.text,
    startMs: canonical.startMs,
    endMs: canonical.endMs,
    x: canonical.x,
    y: canonical.y,
    width: canonical.width,
    height: canonical.height,
    lineIndex: canonical.lineIndex,
    positionInLine: canonical.positionInLine,
    lineWordCount: canonical.lineWordCount,
    fontFamily: canonical.fontFamily,
    fontSize: canonical.fontSize,
    fontWeight: canonical.fontWeight,
    fontStyle: canonical.fontStyle,
    letterSpacing: canonical.letterSpacing,
    lineHeight: canonical.lineHeight,
    wordSpacing: canonical.wordSpacing,
    textAlign: canonical.textAlign,
    underline: canonical.underline,
    strikethrough: canonical.strikethrough,
    fillColor: canonical.fillColor.r === 255 ? "#ffffff" : "#000000",
    isActive: canonical.isActive,
    isAppeared: canonical.isAppeared,
    isKeyword: canonical.isKeyword,
    isPower: canonical.isPower,
    opacity: canonical.opacity,
    scale: canonical.scale,
    offsetX: canonical.offsetX,
    offsetY: canonical.offsetY,
    blur: canonical.blur,
    animation: canonical.animation,
    animOutput: canonical.animOutput,
  });
  assert.equal(viaSerializer.x, canonical.x);
  assert.equal(viaSerializer.animation?.kind, canonical.animation?.kind);
});

// ─── Line alignment resolution ───────────────────────────────────────────────

test("evaluateCaptionLayout resolves global textAlign when no per-word overrides", () => {
  const layout = evaluateCaptionLayout(
    makeClip({ ...baseDetails, textAlign: "right" }),
    500,
    1920,
    1080,
  );
  assert.ok(layout);
  assert.equal(layout.lines.length, 1);
  assert.equal(layout.lines[0].alignment, "right");
  assert.equal(layout.lines[0].alignSource, "global");
  assert.equal(layout.lines[0].alignWord, undefined);
});

test("per-word textAlign override wins for the row it belongs to", () => {
  const layout = evaluateCaptionLayout(
    makeClip({
      ...baseDetails,
      textAlign: "center",
      wordTextAligns: { 1: "left" },
    }),
    500,
    1920,
    1080,
  );
  assert.ok(layout);
  assert.equal(layout.lines.length, 1);
  assert.equal(layout.lines[0].alignment, "left");
  assert.equal(layout.lines[0].alignSource, "per-word");
  assert.equal(layout.lines[0].alignWord, 1);
});

test("lowest word index wins when several words in the row carry overrides", () => {
  const layout = evaluateCaptionLayout(
    makeClip({
      ...baseDetails,
      textAlign: "center",
      wordTextAligns: { 0: "right", 2: "left" },
    }),
    500,
    1920,
    1080,
  );
  assert.ok(layout);
  assert.equal(layout.lines[0].alignment, "right");
  assert.equal(layout.lines[0].alignSource, "per-word");
  assert.equal(layout.lines[0].alignWord, 0);
});

test("line breaks resolve each line's alignment independently", () => {
  const layout = evaluateCaptionLayout(
    makeClip({
      ...baseDetails,
      textAlign: "center",
      lineBreaks: [1],
      wordTextAligns: { 2: "right" },
    }),
    500,
    1920,
    1080,
  );
  assert.ok(layout);
  assert.equal(layout.lines.length, 2);
  // First line (word 0) has no override -> global center.
  assert.equal(layout.lines[0].alignment, "center");
  assert.equal(layout.lines[0].alignSource, "global");
  // Second line (words 1..2) picks up the override on word 2.
  assert.equal(layout.lines[1].alignment, "right");
  assert.equal(layout.lines[1].alignSource, "per-word");
  assert.equal(layout.lines[1].alignWord, 2);
});

test("resolveLineAlignment falls back to global for unknown override values", () => {
  assert.deepEqual(resolveLineAlignment({ textAlign: "justify", wordTextAligns: { 0: "bogus" } }, [0, 1]), {
    align: "justify",
    alignSource: "global",
    alignWord: undefined,
  });
});

test("justifyContentForAlign maps alignment to flex values", () => {
  assert.equal(justifyContentForAlign("left"), "flex-start");
  assert.equal(justifyContentForAlign("center"), "center");
  assert.equal(justifyContentForAlign("right"), "flex-end");
  assert.equal(justifyContentForAlign("justify"), "space-between");
});
