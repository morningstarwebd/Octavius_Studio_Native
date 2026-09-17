/**
 * Caption template suite: applies every preset template through the real
 * details-patch builder, runs the full canonical stack (layout + evaluator +
 * canonical serialization), and checks in a per-template snapshot JSON that the
 * Rust export pipeline independently verifies.
 *
 * Run: node --import tsx --test tests/caption-template-suite.test.ts
 */

import { describe, it } from "node:test";
import * as assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import {
  evaluateCaptionWordAtTime,
  resolvedWordToCanonical,
} from "../src/features/editor/render/shared/caption-word-evaluator";
import type { EvaluableClip } from "../src/features/editor/render/shared/evaluation-input";
import {
  serializeCanonicalTypography,
  serializeCanonicalLayout,
  serializeCanonicalTextFrame,
} from "../src/features/editor/render/shared/canonical";
import {
  typographyInputFromDetails,
} from "./helpers/canonical-parity-utils";
import { templates } from "../src/features/editor/data/caption-templates";
import { buildTemplateDetailsPatch } from "../src/features/editor/data/caption-template-apply";

const REPO_ROOT = path.resolve(__dirname, "../../..");
const SNAPSHOT_PATH = path.join(
  REPO_ROOT,
  "specs/canonical-text-schema/caption-template-suite.json",
);

const FPS = 30;
const CANVAS_WIDTH = 1920;
const CANVAS_HEIGHT = 1080;
const SAMPLE_TIMES = [1000, 1900];
const DISPLAY = { from: 0, to: 2000 };
const TRIM = { from: 0, to: 2000 };

// A real caption clip carries a per-word breakdown with start/end timing.
// The template patch (buildTemplateDetailsPatch) never touches this array;
// it comes from the caption source. Seeding it lets break-mode templates
// (which split on the keyword/power word) resolve to multiple lines.
const SEED_WORDS = [
  { word: "Your", start: 1000, end: 2000, is_keyword: false, is_power: false },
  { word: "Text", start: 1000, end: 2000, is_keyword: true, is_power: true },
  { word: "Here", start: 1000, end: 2000, is_keyword: false, is_power: false },
];

interface SuiteSample {
  timeMs: number;
  frame: number;
  wordCount: number;
  canonicalFrame: ReturnType<typeof serializeCanonicalTextFrame>;
}

interface SuiteEntry {
  templateId: string;
  name: string;
  category: string;
  details: Record<string, unknown>;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  canvasWidth: number;
  canvasHeight: number;
  fps: number;
  samples: SuiteSample[];
}

function buildClip(details: Record<string, unknown>): EvaluableClip {
  return {
    id: "clip_template_" + details.appliedTemplateId,
    type: "caption",
    trackId: "t0",
    display: DISPLAY,
    trim: TRIM,
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1,
      rotate: 0, opacity: 1,
      flipX: false, flipY: false,
      anchorX: 0.5, anchorY: 0.5,
    },
    details,
    appliedEffects: [],
  };
}

function buildSuiteEntry(templateId: string): SuiteEntry {
  const template = templates.find((t) => t.id === templateId);
  assert.ok(template, `template ${templateId} not found`);
  const details = {
    ...buildTemplateDetailsPatch(template, SEED_WORDS),
    appliedTemplateId: template.id,
    words: SEED_WORDS,
  };
  const clip = buildClip(details);
  const samples: SuiteSample[] = [];
  for (const timeMs of SAMPLE_TIMES) {
    const wordEval = evaluateCaptionWordAtTime(
      clip, timeMs, FPS, CANVAS_WIDTH, CANVAS_HEIGHT,
    );
    if (!wordEval || wordEval.words.length === 0) continue;
    const canonicalWords = wordEval.words.map((w) => resolvedWordToCanonical(w, clip));
    const canonicalTypography = serializeCanonicalTypography(
      typographyInputFromDetails(details, CANVAS_WIDTH),
    );
    const canonicalLayout = serializeCanonicalLayout(wordEval.layout);
    samples.push({
      timeMs,
      frame: Math.round((timeMs / 1000) * FPS),
      wordCount: wordEval.words.length,
      canonicalFrame: serializeCanonicalTextFrame(
        canonicalTypography, canonicalWords, canonicalLayout,
      ),
    });
  }
  return {
    templateId: template.id,
    name: template.name,
    category: template.category,
    details,
    display: DISPLAY,
    trim: TRIM,
    canvasWidth: CANVAS_WIDTH,
    canvasHeight: CANVAS_HEIGHT,
    fps: FPS,
    samples,
  };
}

describe("caption template suite", () => {
  it("resolves canonical frames for every template", () => {
    assert.ok(templates.length > 0, "expected templates to be defined");
    const entries: SuiteEntry[] = templates.map((t) => buildSuiteEntry(t.id));
    for (const entry of entries) {
      assert.ok(
        entry.samples.length > 0,
        `template ${entry.templateId} resolved zero samples`,
      );
      for (const sample of entry.samples) {
        assert.ok(sample.wordCount > 0, `template ${entry.templateId} has empty word list`);
        assert.ok(
          sample.canonicalFrame.canonicalWords.length === sample.wordCount,
          `template ${entry.templateId} word count mismatch`,
        );
        for (const w of sample.canonicalFrame.canonicalWords) {
          assert.ok(w.text.length > 0, `template ${entry.templateId} has empty word text`);
        }
      }
    }
  });

  it("writes the checked-in snapshot", () => {
    const entries: SuiteEntry[] = templates.map((t) => buildSuiteEntry(t.id));
    const snapshot = {
      schemaVersion: { schemaMajor: 1, schemaMinor: 0, schemaPatch: 0 },
      templateCount: entries.length,
      templates: entries,
    };
    fs.mkdirSync(path.dirname(SNAPSHOT_PATH), { recursive: true });
    fs.writeFileSync(SNAPSHOT_PATH, JSON.stringify(snapshot, null, 2) + "\n", "utf-8");
    console.log(`caption-template-suite: wrote ${entries.length} template entries to ${SNAPSHOT_PATH}`);
  });
});
