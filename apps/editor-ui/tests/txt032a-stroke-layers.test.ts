// TXT-032A (N1 investigation): browser-surface stroke layer selection.
// Pins the TS dock/player resolver behaviour against CONTRACT.md:46
// (first eligible layer) using the real calculateTextStyles export.
// Native library + export surfaces are covered by probe evidence
// (TXT-030/TXT-031: blue first-layer 0px) — see TXT-032A report.
import assert from "node:assert/strict";
import { test } from "node:test";
import { calculateTextStyles } from "../src/features/editor/player/styles/part_01";

const grid = (layers: unknown[]) =>
  ({
    text: "I",
    color: "#FF0000",
    fontFamily: "Inter",
    fontSize: 80,
    fontWeight: 700,
    fontStyle: "italic",
    letterSpacing: "2px",
    wordBehavior: { mode: "plain" },
    effects: { stroke: { enabled: true, layers } },
    borderWidth: 0,
    borderColor: "transparent",
  }) as never;

test("browser resolver selects FIRST eligible stroke layer (blue 3px)", () => {
  const style = calculateTextStyles(
    grid([
      { color: "#0000FF", width: 3, opacity: 1 },
      { color: "#FFFF00", width: 6, opacity: 1 },
    ]),
  ) as Record<string, unknown>;
  const stroke = String(style.WebkitTextStroke ?? "");
  assert.match(stroke, /^3px/, `width must be first layer (3px), got: ${stroke}`);
  assert.ok(
    stroke.includes("0, 0, 255") || stroke.includes("#0000FF") || stroke.includes("#0000ff"),
    `color must be first layer (blue), got: ${stroke}`,
  );
});

test("browser resolver skips disabled first layer (first ELIGIBLE wins)", () => {
  const style = calculateTextStyles(
    grid([
      { color: "#0000FF", width: 3, opacity: 1, enabled: false },
      { color: "#FFFF00", width: 6, opacity: 1 },
    ]),
  ) as Record<string, unknown>;
  const stroke = String(style.WebkitTextStroke ?? "");
  assert.match(stroke, /^6px/, `disabled layer must be skipped: ${stroke}`);
});

test("browser selection is authored-order based, not width based", () => {
  const style = calculateTextStyles(
    grid([
      { color: "#FFFF00", width: 6, opacity: 1 },
      { color: "#0000FF", width: 3, opacity: 1 },
    ]),
  ) as Record<string, unknown>;
  const stroke = String(style.WebkitTextStroke ?? "");
  assert.match(stroke, /^6px/, `first authored (yellow 6px) must win regardless of width: ${stroke}`);
});
