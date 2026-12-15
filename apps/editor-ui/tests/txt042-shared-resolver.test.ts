/**
 * TXT-042 — shared text-style resolver foundation (red-first).
 *
 * One canonical resolution for absent/explicit/legacy/conflicting/
 * malformed text-style properties, consumed by calculateTextStyles
 * (dock + cards) and the dock container. Canonical defaults align
 * with Rust authoritative resolution (word_resolve color #FFFFFF;
 * dock/factory center align; dock fontSize fallback 64).
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { resolveSharedTextStyle } from "../src/features/editor/player/styles/text-style-defaults";
import { calculateTextStyles } from "../src/features/editor/player/styles";

test("absent details resolve to canonical defaults", () => {
  const r = resolveSharedTextStyle({});
  assert.equal(r.fontFamily, "Inter");
  assert.equal(r.fontWeight, "normal");
  assert.equal(r.fontStyle, "normal");
  assert.equal(r.textDecoration, "none");
  assert.equal(r.letterSpacing, "normal");
  assert.equal(r.wordSpacing, "normal");
  assert.equal(r.lineHeight, "normal");
  assert.equal(r.textTransform, "none");
  assert.equal(r.textAlign, "center");
  assert.equal(r.color, "#FFFFFF");
  assert.equal(r.fontSize, 64);
  assert.equal(r.direction, "ltr");
  assert.equal(r.writingMode, "horizontal-tb");
});

test("explicit values pass through unchanged", () => {
  const r = resolveSharedTextStyle({
    fontFamily: "Roboto", fontWeight: "700", fontStyle: "italic",
    textDecoration: "underline", letterSpacing: "2px", wordSpacing: "4px",
    lineHeight: "1.4", textTransform: "uppercase", textAlign: "right",
    color: "#FF0000", fontSize: 96, direction: "rtl", writingMode: "vertical-rl",
  } as any);
  assert.equal(r.fontFamily, "Roboto");
  assert.equal(r.fontWeight, "700");
  assert.equal(r.fontStyle, "italic");
  assert.equal(r.textDecoration, "underline");
  assert.equal(r.letterSpacing, "2px");
  assert.equal(r.wordSpacing, "4px");
  assert.equal(r.lineHeight, "1.4");
  assert.equal(r.textTransform, "uppercase");
  assert.equal(r.textAlign, "right");
  assert.equal(r.color, "#FF0000");
  assert.equal(r.fontSize, 96);
  assert.equal(r.direction, "rtl");
  assert.equal(r.writingMode, "vertical-rl");
});

test("legacy aliases resolve when canonical key absent (Rust precedence)", () => {
  assert.equal(resolveSharedTextStyle({ fillColor: "#00FF00" } as any).color, "#00FF00");
  assert.equal(resolveSharedTextStyle({ textColor: "#0000FF" } as any).color, "#0000FF");
  assert.equal(resolveSharedTextStyle({ font_family: "serif" } as any).fontFamily, "serif");
});

test("canonical key wins over legacy alias on conflict", () => {
  const r = resolveSharedTextStyle({ color: "#FF0000", fillColor: "#00FF00", fontFamily: "Inter", font_family: "serif" } as any);
  assert.equal(r.color, "#FF0000");
  assert.equal(r.fontFamily, "Inter");
});

test("malformed values fall back to defaults, never throw", () => {
  const r = resolveSharedTextStyle({
    fontSize: "abc", fontFamily: "", fontStyle: 123, color: "", fontWeight: null,
  } as any);
  assert.equal(r.fontSize, 64);
  assert.equal(r.fontFamily, "Inter");
  assert.equal(r.fontStyle, "normal");
  assert.equal(r.color, "#FFFFFF");
  assert.equal(r.fontWeight, "normal");
  assert.equal(resolveSharedTextStyle({ fontSize: 0 } as any).fontSize, 64);
  assert.equal(resolveSharedTextStyle({ fontSize: -5 } as any).fontSize, 64);
  assert.equal(resolveSharedTextStyle({ fontSize: Number.NaN } as any).fontSize, 64);
  assert.equal(resolveSharedTextStyle({ fontSize: "72" } as any).fontSize, 72);
  assert.equal(resolveSharedTextStyle({ fontWeight: 700 } as any).fontWeight, 700);
  assert.equal(resolveSharedTextStyle({ letterSpacing: 2 } as any).letterSpacing, 2);
  assert.equal(resolveSharedTextStyle(null as any).color, "#FFFFFF");
  assert.equal(resolveSharedTextStyle(undefined as any).fontSize, 64);
});

test("calculateTextStyles consumes shared defaults (absent color/align/size)", () => {
  const s = calculateTextStyles({} as any, true) as any;
  assert.equal(s.color, "#FFFFFF");
  assert.equal(s.textAlign, "center");
  assert.equal(s.fontSize, 64);
  assert.equal(s.fontFamily, "Inter");
  assert.equal(s.fontStyle, "normal");
});

test("calculateTextStyles preserves explicit + legacy values", () => {
  const s = calculateTextStyles({ color: "#FF0000", textAlign: "right", fontSize: 96, fontStyle: "italic" } as any, true) as any;
  assert.equal(s.color, "#FF0000");
  assert.equal(s.textAlign, "right");
  assert.equal(s.fontSize, 96);
  assert.equal(s.fontStyle, "italic");
  const legacy = calculateTextStyles({ fillColor: "#123456" } as any, true) as any;
  assert.equal(legacy.color, "#123456");
});
