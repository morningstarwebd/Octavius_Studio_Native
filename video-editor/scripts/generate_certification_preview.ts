/**
 * Certification preview-reference generator.
 *
 * Evaluates the certification project snapshot through the ACTUAL TS canonical
 * evaluator at the certification key frames and writes preview/frame-*.json
 * into tests/fixtures/certification/typography/preview/.
 *
 * Run from video-editor/: node --import tsx ../native-export-runtime/scripts/generate_certification_preview.ts
 */
import * as fs from "node:fs";
import * as path from "node:path";
import {
  evaluateCaptionWordAtTime,
  resolvedWordToCanonical,
} from "../src/features/editor/render/shared/caption-word-evaluator";
import {
  serializeCanonicalTextFrame,
  serializeCanonicalLayout,
  serializeCanonicalTypography,
} from "../src/features/editor/render/shared/canonical";
import { typographyInputFromDetails } from "../tests/helpers/canonical-parity-utils";

const ROOT = path.resolve(__dirname, "..", "..");
const DIR = path.join(
  ROOT, "native-export-runtime", "tests", "fixtures", "certification", "typography"
);
const snapshot = JSON.parse(
  fs.readFileSync(path.join(DIR, "project.snapshot.json"), "utf-8")
);
const KEY_FRAMES = [0, 8, 19];
const FPS = snapshot.fps;

for (const frame of KEY_FRAMES) {
  const timeMs = (frame / FPS) * 1000;
  const clips = snapshot.clips.map((c: any) => {
    const evalClip = {
      id: c.id,
      type: c.type === "caption" ? "caption" : "text",
      trackId: c.track_id,
      display: c.display,
      trim: c.trim,
      transform: {
        x: c.transform.x, y: c.transform.y,
        scaleX: c.transform.scale_x, scaleY: c.transform.scale_y,
        rotate: c.transform.rotate, opacity: c.transform.opacity,
        flipX: c.transform.flip_x ?? false, flipY: c.transform.flip_y ?? false,
        anchorX: c.transform.anchor_x, anchorY: c.transform.anchor_y,
      },
      details: c.details,
      appliedEffects: [],
    };
    const wordEval = evaluateCaptionWordAtTime(
      evalClip as any, timeMs, FPS, snapshot.width, snapshot.height
    );
    const words = wordEval?.words.map((w: any) => resolvedWordToCanonical(w, evalClip)) ?? [];
    const typoInput = typographyInputFromDetails(evalClip.details, snapshot.width);
    const canonical = {
      ...serializeCanonicalTypography(typoInput),
      canonicalWords: words,
      layout: wordEval ? serializeCanonicalLayout(wordEval.layout) : null,
    };
    return canonical;
  });
  const doc = { frame, timeMs, clips };
  const out = path.join(DIR, "preview", `frame-${String(frame).padStart(3, "0")}.json`);
  fs.mkdirSync(path.dirname(out), { recursive: true });
  fs.writeFileSync(out, JSON.stringify(doc, null, 2) + "\n");
  console.log(`wrote ${path.relative(ROOT, out)} (${clips.reduce((n: number, cf: any) => n + cf.canonicalWords.length, 0)} canonical words)`);
}

