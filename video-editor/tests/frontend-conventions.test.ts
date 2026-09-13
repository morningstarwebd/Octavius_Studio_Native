/**
 * Frontend convention gate.
 *
 * Locks in the interaction/motion rules established by the 2026 frontend
 * audit so regressions fail CI instead of quietly shipping. Run with:
 *   node --import tsx --test tests/frontend-conventions.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const SRC = join(dirname(fileURLToPath(import.meta.url)), "..", "src");

function* walk(dir: string): Generator<string> {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    const st = statSync(full);
    if (st.isDirectory()) yield* walk(full);
    else if (/\.(tsx|ts|css)$/.test(entry)) yield full;
  }
}

const files = [...walk(SRC)];

function violations(pattern: RegExp): string[] {
  const hits: string[] = [];
  for (const file of files) {
    const content = readFileSync(file, "utf8");
    const lines = content.split("\n");
    for (let i = 0; i < lines.length; i++) {
      if (pattern.test(lines[i])) {
        hits.push(`${file.replace(SRC, "src")}:${i + 1}`);
      }
    }
  }
  return hits;
}

test("conventions: no transition-all (animating every property is the #1 'jumping UI' source)", () => {
  assert.deepEqual(
    violations(/\btransition-all\b/),
    [],
    "Use transition-colors / transition-[...] with explicit properties instead.",
  );
});

test("conventions: no inline `transition: all` styles", () => {
  assert.deepEqual(
    violations(/transition:\s*["'`]?\s*all\b/),
    [],
    "List the animatable properties explicitly (border-color, box-shadow, ...).",
  );
});

test("conventions: no window.alert / window.prompt / window.confirm (they freeze the main thread)", () => {
  assert.deepEqual(
    violations(/window\.(alert|prompt)\(|(?<![.\w"'`(])confirm\((?!\))/),
    [],
    "Use showEditorNotice / promptEditorText / confirmEditor from features/editor/editor-notice.tsx.",
  );
});
