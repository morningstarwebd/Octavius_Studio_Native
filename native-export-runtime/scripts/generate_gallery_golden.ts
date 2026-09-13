/**
 * TS→JSON golden generator for the gallery animation engine.
 *
 * Imports the ACTUAL preview math (`computeFrameBasedStyle` +
 * `resolveGalleryAnimation`) and evaluates the verification grid
 *
 *     {name} × {progress} × {isReverse} × {impact} × {variability}
 *
 * to a committed JSON fixture consumed by
 * `crates/evaluation/tests/gallery_golden_test.rs`.
 *
 * Run once after changing either implementation:
 *   cd video-editor && node --import tsx ../native-export-runtime/scripts/generate_gallery_golden.ts
 */
import { writeFileSync, mkdirSync } from "node:fs";
import { resolve } from "node:path";
import {
  computeFrameBasedStyle,
  resolveGalleryAnimation,
} from "../../video-editor/src/features/editor/player/animated/css-keyframes.js";

const NAMES = [
  "fadeIn", "fadeOut", "slideUp", "slideDown", "slideLeft", "slideRight",
  "popUp", "popDown", "zoomIn", "zoomOut", "typewriter", "rotation",
  "flipEntry", "spin", "flip", "scaleIn", "scaleOut",
  "slideInRight", "slideOutRight", "slideInLeft", "slideOutLeft",
  "slideInTop", "slideOutTop", "slideInBottom", "slideOutBottom",
  "typeWriterIn", "typeWriterOut", "popIn", "popOut",
  "rotateIn", "rotateOut", "flipIn", "flipOut",
];

const PROGRESS = Array.from({ length: 41 }, (_, i) => +(i * 0.025).toFixed(4));
const REVERSE = [false, true];
const IMPACT = [0, 0.5, 1];
const VARIABILITY = [0, 0.5, 1];

function parseTransform(transform?: string) {
  const out = { tx: 0, ty: 0, scale: 1, rotateDeg: 0 };
  if (!transform) return out;
  let m = transform.match(/translateX\((-?[\d.]+)px\)/);
  if (m) out.tx = parseFloat(m[1]);
  m = transform.match(/translateY\((-?[\d.]+)px\)/);
  if (m) out.ty = parseFloat(m[1]);
  m = transform.match(/(?:^| )scale\((-?[\d.]+)\)/);
  if (m) out.scale = parseFloat(m[1]);
  m = transform.match(/rotate\((-?[\d.]+)deg\)/);
  if (m) out.rotateDeg = parseFloat(m[1]);
  return out;
}

function parseClipPath(clipPath?: string): number | null {
  if (!clipPath) return null;
  const m = clipPath.match(/inset\(0 (-?[\d.]+)% 0 0\)/);
  if (!m) return null;
  return 1 - parseFloat(m[1]) / 100;
}

const entries: unknown[] = [];
for (const name of NAMES) {
  const resolved = resolveGalleryAnimation(name);
  if (!resolved) throw new Error(`unresolvable name: ${name}`);
  for (const progress of PROGRESS) {
    for (const isReverse of REVERSE) {
      for (const impactLevel of IMPACT) {
        for (const motionVariability of VARIABILITY) {
          const s = computeFrameBasedStyle(
            resolved as never,
            progress,
            isReverse,
            impactLevel,
            motionVariability
          );
          const t = parseTransform(s.transform as string | undefined);
          const revealX = parseClipPath(s.clipPath as string | undefined);
          entries.push({
            n: name,
            p: progress,
            r: isReverse ? 1 : 0,
            i: impactLevel,
            v: motionVariability,
            o: typeof s.opacity === "number" ? +s.opacity.toFixed(12) : null,
            tx: +t.tx.toFixed(12),
            ty: +t.ty.toFixed(12),
            sc: +t.scale.toFixed(12),
            rd: +t.rotateDeg.toFixed(12),
            rx: revealX === null ? null : +revealX.toFixed(12),
          });
        }
      }
    }
  }
}

const outDir = resolve(import.meta.dirname!, "../tests/fixtures/gallery");
mkdirSync(outDir, { recursive: true });
const file = resolve(outDir, "gallery_golden.json");
writeFileSync(file, JSON.stringify({ generated_from: "css-keyframes.ts computeFrameBasedStyle", count: entries.length, entries }));
console.log(`wrote ${entries.length} goldens -> ${file}`);
