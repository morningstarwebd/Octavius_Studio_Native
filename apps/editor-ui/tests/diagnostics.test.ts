/**
 * Tests for diagnostic formatting.
 * Run with: node --import tsx --test tests/diagnostics.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  diagnosticTitle,
  formatDiagnostic,
  formatDiagnostics,
  summarizeDiagnostics,
} from "../src/features/editor/media/diagnostics";
import type { ImportDiagnostic } from "../src/features/editor/media/types";

test("diagnosticTitle returns a known title", () => {
  assert.equal(diagnosticTitle("UNSUPPORTED_CODEC"), "Unsupported codec");
  assert.equal(diagnosticTitle("MISSING_DECODER"), "Missing decoder");
});

test("diagnosticTitle falls back for unknown codes", () => {
  assert.equal(diagnosticTitle("NOPE" as never), "Import issue");
});

test("formatDiagnostic appends container and codec", () => {
  const diagnostic: ImportDiagnostic = {
    code: "UNSUPPORTED_CODEC",
    severity: "error",
    message: "Nope",
    container: "mxf",
    codec: "cineform",
  };
  const out = formatDiagnostic(diagnostic);
  assert.match(out, /Nope \[mxf\] \(cineform\)/);
});

test("formatDiagnostic appends the meta suggestion", () => {
  const diagnostic: ImportDiagnostic = { code: "CORRUPT_MEDIA", severity: "error", message: "Broken" };
  assert.match(formatDiagnostic(diagnostic), /Broken — /);
});

test("summarizeDiagnostics joins lines and returns null when empty", () => {
  assert.equal(summarizeDiagnostics([]), null);
  const text = summarizeDiagnostics([
    { code: "OK", severity: "info", message: "One" },
    { code: "EMPTY_FILE", severity: "error", message: "Two" },
  ]);
  assert.ok(text && text.includes("One") && text.includes("Two"));
});

test("formatDiagnostics maps every entry", () => {
  const out = formatDiagnostics([{ code: "OK", severity: "info", message: "A" }]);
  assert.deepEqual(out, ["A"]);
});
