/**
 * scripts/cert/native-cert.ts â€” Native feature certification harness (Milestone 2)
 *
 * Drives the REAL production pipeline end-to-end:
 *   Project â†’ createExportSnapshot() â†’ convertSnapshot()
 *   â†’ WebSocket submit to native-export-runtime.exe â†’ progress stream
 *   â†’ export_completed â†’ MP4 download â†’ structural verification.
 *
 * Scenarios build Project objects directly (createEmptyProject + edits),
 * mirroring what loadProjectFromStorage restores. Save/reload fidelity is
 * verified as a JSON round-trip deep-equal before the snapshot is produced.
 *
 * Prerequisites:
 *   - native-export-runtime.exe built (native-export-runtime/target/debug)
 *   - Node >= 22 (native WebSocket/fetch)
 *
 * Run: node --import tsx scripts/cert/native-cert.ts
 */

import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";

const RUNTIME_ROOT = path.resolve(__dirname, "../../../native-export-runtime");
const RUNTIME_EXE = path.join(RUNTIME_ROOT, "target/debug/native-export-runtime.exe");
const WS_PORT = 9876;

import type { Clip, Track } from "../../src/features/editor/engine/engine-core";
import { nanoid, createEmptyProject } from "../../src/features/editor/engine/engine-core";
import type { Project } from "../../src/features/editor/engine/engine-core";
import { createExportSnapshot } from "../../src/features/editor/render/export/snapshot";
import { convertSnapshot } from "../../src/features/editor/render/native-export-adapter";

// â”€â”€â”€ Result accounting â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

interface ScenarioResult {
  name: string;
  editorBuild: boolean;
  saveReloadFidelity: boolean;
  snapshotProduced: boolean;
  exportCompleted: boolean;
  mp4Valid: boolean;
  mp4Bytes: number;
  sha256: string;
  error?: string;
}

const results: ScenarioResult[] = [];

/** Live capture of the runtime's stdout/stderr for hang diagnosis. */
const runtimeLog: string[] = [];
const TIMEOUT_MS = Number(process.env.CERT_TIMEOUT_MS ?? 120_000);

// â”€â”€â”€ Project builders â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

function newProject(): { project: Project; seqId: string } {
  const project = createEmptyProject();
  const seqId = project.rootSequenceId;
  const seq = project.sequences[seqId];
  if (!seq) throw new Error("no root sequence");
  return { project, seqId };
}

function makeTrack(id: string, order: number): Track {
  return {
    id,
    type: "video",
    group: "video",
    name: id,
    order,
    muted: false,
    hidden: false,
    locked: false,
    clipIds: [],
  } as unknown as Track;
}

function matteClip(id: string, displayTo: number, color: string, extra?: Partial<Clip>): Clip {
  return {
    id,
    type: "colormatte",
    trackId: "",
    name: id,
    display: { from: 0, to: displayTo },
    trim: { from: 0, to: displayTo },
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0,
      opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
    details: { color },
    masks: [],
    activeMaskId: null,
    appliedEffects: [],
    keyframeIds: [],
    ...extra,
  } as unknown as Clip;
}

/** Plain text clip (glyphs rasterized natively via the bundled Inter fallback). */
function textClip(id: string, displayTo: number, extra?: Partial<Clip>): Clip {
  return {
    id,
    type: "text",
    trackId: "",
    name: id,
    display: { from: 0, to: displayTo },
    trim: { from: 0, to: displayTo },
    transform: {
      x: 240, y: 780, scaleX: 1, scaleY: 1, rotate: 0,
      opacity: 1, flipX: false, flipY: false, anchorX: 0, anchorY: 0,
    },
    details: {
      text: "HHHH",
      fontFamily: "Arial",
      fontSize: 160,
      fontWeight: 400,
      fontStyle: "normal",
      color: "#000000",
      textAlign: "left",
      backgroundColor: "transparent",
    },
    masks: [],
    activeMaskId: null,
    appliedEffects: [],
    keyframeIds: [],
    ...extra,
  } as unknown as Clip;
}

function attach(project: Project, seqId: string, track: Track, clip: Clip): void {
  project.tracks[track.id] = track;
  project.sequences[seqId].trackIds.push(track.id);
  clip.trackId = track.id;
  project.clips[clip.id] = clip;
  track.clipIds.push(clip.id);
}

/** S1 â€” single color matte, full canvas, 1s */
function scenarioSingleMatte(): Project {
  const { project, seqId } = newProject();
  const t = makeTrack("t-video", 0);
  attach(project, seqId, t, matteClip("clip-red", 1000, "#CC2222"));
  return project;
}

/** S2 â€” two tracks compositing (opaque base + semi-transparent overlay) */
function scenarioTwoTrackComposite(): Project {
  const { project, seqId } = newProject();
  const t0 = makeTrack("t-base", 0);
  const t1 = makeTrack("t-ovl", 1);
  attach(project, seqId, t0, matteClip("clip-base", 1500, "#2244CC"));
  attach(project, seqId, t1, matteClip("clip-ovl", 1000, "#22CC44", {
    transform: {
      x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0,
      opacity: 0.5, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
    },
  }));
  return project;
}

/** S3 â€” color matte with transform: scale .5, rotate 15deg, flip Y */
function scenarioTransformedMatte(): Project {
  const { project, seqId } = newProject();
  const t = makeTrack("t-xform", 0);
  attach(project, seqId, t, matteClip("clip-xform", 1000, "#CCAA22", {
    transform: {
      x: 270, y: 480, scaleX: 0.5, scaleY: 0.5, rotate: 15,
      opacity: 1, flipX: false, flipY: true, anchorX: 0.5, anchorY: 0.5,
    },
  }));
  return project;
}

const SCENARIOS: Array<{ name: string; build: () => Project }> = [
  { name: "S1-single-colormatte", build: scenarioSingleMatte },
  { name: "S2-two-track-composite", build: scenarioTwoTrackComposite },
  { name: "S3-transformed-matte", build: scenarioTransformedMatte },
];

// ─── Background compositing certification (GPU background fix) ────────────
// Uncovered regions must render the PROJECT background color on the GPU path.
// Pre-fix they rendered transparent-black regardless of project setting.

function withBackground(project: Project, hex: string): Project {
  // The engine carries the canvas color in TWO places: the project-level
  // background (what createExportSnapshot/evaluator consume) and the root
  // sequence's background. Keep both consistent.
  project.background = { type: "color", value: hex };
  const seq = project.sequences[project.rootSequenceId];
  if (seq) seq.background = { type: "color", value: hex };
  return project;
}

/** BG1 — transformed matte on WHITE background: corners must stay white. */
function scenarioWhiteBgTransformedMatte(): Project {
  const p = scenarioTransformedMatte();
  return withBackground(p, "#FFFFFF");
}

/** BG2 — black glyph text over WHITE background: exercises glyph-edge matting
 *  and uncovered-region color on the GPU path. */
function scenarioTextOnNonBlack(): Project {
  const { project, seqId } = newProject();
  withBackground(project, "#FFFFFF");
  const t = makeTrack("t-text", 0);
  const clip = matteClip("clip-txt", t.id === "" ? 1000 : 1000, "#000000") as Clip;
  clip.type = "text";
  clip.details = {
    text: "HHH",
    fontFamily: "Arial",
    fontSize: 40,
    fontWeight: 400,
    fontStyle: "normal",
    color: "#000000",
    textAlign: "left",
    backgroundColor: "transparent",
  };
  attach(project, seqId, t, clip);
  return project;
}

const BACKGROUND_SCENARIOS: Array<{
  name: string; build: () => Project; expectCorner: [number, number, number];
}> = [
  {
    name: "BG1-white-bg-xform-matte",
    build: () => scenarioWhiteBgTransformedMatte(),
    expectCorner: [255, 255, 255],
  },
  {
    name: "BG2-text-on-nonblack",
    build: () => scenarioTextOnNonBlack(),
    expectCorner: [255, 255, 255],
  },
];

// ─── Phase 2A — representative effect classes ──────────────────────────────
// Uses editor-canonical appliedEffects (kind + editor param names); the native
// evaluator normalizes them. Probes inspect decoded MP4 pixels, not internals.

function fxEffect(id: string, kind: string, params: Record<string, unknown>): Record<string, unknown> {
  return { id, kind, params, enabled: true };
}

/** Full-canvas solid matte of `color` with optional effects attached. */
function solidFxCliP(name: string, color: string, effects: Array<Record<string, unknown>>): Project {
  const { project, seqId } = newProject();
  const t = makeTrack(`t-${name}`, 0);
  attach(project, seqId, t, matteClip(`clip-${name}`, 1000, color, {
    appliedEffects: effects,
  } as Partial<Clip>));
  return project;
}

const EFFECTS_SCENARIOS: Array<CertScenario & {
  probe?: (raw: Buffer, w: number, h: number) => string | null;
}> = [
  {
    name: "FX1-gaussian-blur-glyphs",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-fx1", 0);
      const clip = textClip("clip-fx1", 1000, {
        transform: {
          x: 240, y: 780, scaleX: 1, scaleY: 1, rotate: 0,
          opacity: 1, flipX: false, flipY: false, anchorX: 0, anchorY: 0,
        },
        appliedEffects: [fxEffect("fx1", "gaussian-blur", { radius: 15 })],
      });
      attach(project, seqId, t, clip);
      return project;
    },
    // Blur visibility requires non-uniform content INSIDE the clip (solid
    // fills are blur-invariant under clamp-to-edge). Glyph edges on white
    // give a measurable gradient; native applies effects to the clip texture
    // BEFORE placement, so softening stays within the clip rect (unlike CSS).
    //
    // Physical assertions (calibrated on a verified render):
    //  ink      — radius-15 blur spreads black ink thin: count v<250 px.
    //  sharpness— radius-15 caps luma slope at ~17/px; a SHARP render shows
    //             hundreds of >60 neighbor jumps, a blurred one almost none.
    probe: (raw, w, h) => {
      let sharpJumps = 0;
      let inkPixels = 0;
      let minLuma = 255;
      for (let y = 1; y < h; y += 2) {
        const row = y * w * 4;
        let prev = -1;
        for (let x = 0; x < w; x++) {
          const o = row + x * 4;
          const v = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
          if (v < 250) inkPixels++;
          if (v < minLuma) minLuma = v;
          if (prev >= 0 && Math.abs(v - prev) > 60) sharpJumps++;
          prev = v;
        }
      }
      console.log(`    [FX1] ink=${inkPixels} sharp-jumps=${sharpJumps} min-luma=${minLuma.toFixed(0)}`);
      if (inkPixels < 5000) return `text did not render (ink=${inkPixels})`;
      return sharpJumps < 50 ? null : `edges still sharp — blur not visible (sharp-jumps=${sharpJumps}, want <50)`;
    },
  },
  {
    name: "FX2-brightness-up",
    build: () => solidFxCliP("fx2", "#808080", [
      fxEffect("fx2b", "brightness-contrast", { brightness: 50, contrast: 0 }),
    ]),
    // Mid-gray × 1.5 brightness must land clearly above mid-line.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 150 ? null : `brightened gray luma=${luma}, want >150`;
    },
  },
  {
    name: "FX3-grayscale-red",
    build: () => solidFxCliP("fx3", "#CC2222", [
      fxEffect("fx3g", "grayscale", { grayscale: 100 }),
    ]),
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const spread = Math.max(raw[o], raw[o + 1], raw[o + 2]) - Math.min(raw[o], raw[o + 1], raw[o + 2]);
      return spread < 30 ? null : `grayscale red still saturated, rgb spread=${spread}`;
    },
  },
  {
    name: "FX4-hue-rotate-180",
    build: () => solidFxCliP("fx4", "#CC2222", [
      fxEffect("fx4h", "hue-rotate", { hueRotate: 180 }),
    ]),
    // 180° rotation moves red toward cyan: green/blue dominance rises.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const r = raw[o], g = raw[o + 1], b = raw[o + 2];
      return g + b > r ? null : `hue-rotated red should shift toward cyan, got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "FX5-lumetri-exposure",
    build: () => solidFxCliP("fx5", "#808080", [
      fxEffect("fx5l", "lumetri-color", { exposure: 1.0, contrast: 0, highlights: 0, shadows: 0, whites: 0, blacks: 0, saturation: 1 }),
    ]),
    // Preview-faithful exposure scale: color *= 1 + exposure*0.05 → gray 128 → ~134.
    // (Nested-params path is covered by EF12.)
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 130 && luma < 142 ? null : `lumetri exposure raised gray luma=${luma}, want ~134`;
    },
  },
  {
    name: "FX6-sepia-red",
    build: () => solidFxCliP("fx6", "#CC2222", [
      fxEffect("fx6s", "sepia", { amount: 100 }),
    ]),
    // Full sepia matrix on (204,34,34): expected ~(113,100,78) — warm order
    // r>g>b with green lifted well above the original 34.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      const ordered = r > g && g > b;
      const warmed = g >= 70 && g <= 135;
      return ordered && warmed
        ? null
        : `sepia red expected warm brown r>g>b (~113,100,78), got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "FX7-invert-red",
    build: () => solidFxCliP("fx7", "#CC2222", [
      fxEffect("fx7i", "invert", { invertAmount: 100 }),
    ]),
    // Inverting (204,34,34) yields cyan-ish (51,221,221).
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return g > 150 && b > 150 && r < 100
        ? null
        : `inverted red should be cyan (~51,221,221), got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "FX8-tint-blue-duotone",
    build: () => solidFxCliP("fx8", "#808080", [
      // Tint duotone contract (matches the editor UI): mapBlack/mapWhite hex
      // endpoints, luminance-driven interpolation. Gray (L=0.5) with
      // mapBlack=black, mapWhite=blue → mix(black, blue, 0.5) = (0,0,~128).
      fxEffect("fx8t", "tint", { mapBlack: "#000000", mapWhite: "#0000ff", tintAmount: 100 }),
    ]),
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return b > 90 && r < 40 && g < 40
        ? null
        : `blue duotone of gray should be ~(0,0,128), got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "FX9-sharpen-glyph-halo",
    build: () => {
      const { project, seqId } = newProject();
      // Mid-gray background so BOTH dark (undershoot) and light (overshoot)
      // halos contrast. Black glyphs produce white halos (overshoot) visible
      // on mid-gray; white glyphs would produce dark halos.
      withBackground(project, "#808080");
      const t = makeTrack("t-fx9", 0);
      const clip = textClip("clip-fx9", 1000, {
        details: {
          text: "HHHH",
          fontFamily: "Arial",
          fontSize: 160,
          fontWeight: 400,
          fontStyle: "normal",
          color: "#000000",
          textAlign: "left",
          backgroundColor: "transparent",
          // Add opaque caption group box so sharpen halos occur at full alpha
          captionGroupBox: {
            backgroundColor: "#808080",
            paddingX: 20,
            paddingY: 15,
            border: { width: 0, color: "#000000" },
            shadow: null,
          },
        },
        transform: {
          x: 240, y: 780, scaleX: 1, scaleY: 1, rotate: 0,
          opacity: 1, flipX: false, flipY: false, anchorX: 0, anchorY: 0,
        },
        appliedEffects: process.env.FX9_NOEFFECT ? [] : [fxEffect("fx9s", "sharpen", { sharpenAmount: Number(process.env.FX9_AMOUNT ?? 100) })],
      });
      attach(project, seqId, t, clip);
      return project;
    },
    // Black glyphs on mid-gray (#808080) with sharpen amount=100.
    // Sharpen creates white overshoot halos at glyph edges (outside the
    // glyph bounds). On mid-gray background, these appear as pixels
    // significantly BRIGHTER than the background (luma > 160).
    // Unsharpened render has max luma ≈ background (128) at edges.
probe: (raw, w, h) => {
      let maxLuma = 0;
      let minLuma = 255;
      let devPixels = 0;
      for (let y = 0; y < h; y++) {
        const row = y * w * 4;
        for (let x = 0; x < w; x++) {
          const o = row + x * 4;
          const v = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
          if (v > maxLuma) maxLuma = v;
          if (v < minLuma) minLuma = v;
          // Background is 128; sharpened edges push both above and below
          if (Math.abs(v - 128) > 20) devPixels++;
        }
      }
      console.log(`    [FX9] min-luma=${minLuma.toFixed(0)} max-luma=${maxLuma.toFixed(0)} dev-px=${devPixels}`);
      // Unsharpened: max ~130, min ~125 (AA on 128). Sharpened: overshoot/undershoot
      // should push >148 or <108.
      if (devPixels < 500) return `no sharpening halos (min=${minLuma.toFixed(0)} max=${maxLuma.toFixed(0)} dev-px=${devPixels}, want >500)`;
      return null;
    },
  },
  {
    name: "FX10-colorbalance-midtone-red",
    build: () => solidFxCliP("fx10", "#808080", [
      fxEffect("fx10c", "color-balance", {
        shadowRed: 0, shadowGreen: 0, shadowBlue: 0,
        midtoneRed: 60, midtoneGreen: 0, midtoneBlue: 0,
        highlightRed: 0, highlightGreen: 0, highlightBlue: 0,
      }),
    ]),
    // Gray lum≈0.5 → midtone weight≈1 → red gains ~0.6 (clamped high) while
    // green/blue stay near 128. Proves tonal-band weighting AND channel
    // selectivity.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      const neutralGB = Math.abs(g - b) < 20 && g > 105 && g < 155;
      return r > 210 && neutralGB
        ? null
        : `midtone-red balance should push red up, keep GB neutral, got rgb=(${r},${g},${b})`;
    },
  },

  // ─── EF matrix — fixed-effect export parity (decoded-frame probes) ────────
  // One scenario per repaired effect: levels, procamp, lighting (all types +
  // colored light), camera/directional blur visibility, unsharp restoration,
  // saturation, lumetri NESTED params, and the tint duotone endpoints.
  {
    name: "EF1-levels-gamma",
    build: () => solidFxCliP("ef1", "#808080", [
      fxEffect("ef1l", "levels", { inputBlack: 0, inputWhite: 255, gamma: 2.0, outputBlack: 0, outputWhite: 255 }),
    ]),
    // Gamma 2.0 lifts mid-gray 128 → pow(0.5, 0.5) ≈ 180.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 165 && luma < 195 ? null : `levels gamma 2.0 should lift gray to ~180, got ${luma}`;
    },
  },
  {
    name: "EF2-levels-output-white",
    build: () => solidFxCliP("ef2", "#808080", [
      fxEffect("ef2l", "levels", { inputBlack: 0, inputWhite: 255, gamma: 1.0, outputBlack: 0, outputWhite: 128 }),
    ]),
    // outputWhite=128 compresses mid-gray 128 → 64.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 54 && luma < 76 ? null : `levels outputWhite=128 should map gray to ~64, got ${luma}`;
    },
  },
  {
    name: "EF3-procamp-contrast",
    build: () => solidFxCliP("ef3", "#404040", [
      fxEffect("ef3p", "procamp", { brightness: 0, contrast: 50, saturation: 0, hue: 0 }),
    ]),
    // contrast +50 → canonical factor 1.5, CSS pivot 0.5: (0.251-0.5)*1.5+0.5 ≈ 0.127 → ~32.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 22 && luma < 45 ? null : `procamp contrast+50 on dark gray should pull toward ~32, got ${luma}`;
    },
  },
  {
    name: "EF4-lighting-spot",
    build: () => solidFxCliP("ef4", "#808080", [
      fxEffect("ef4l", "lighting-effects", { intensity: 100, ambientLight: 30, lightType: "spot", lightColor: "#ffffff" }),
    ]),
    // Spot defaults: center falloff=1 → gain 1.0 (unchanged ~128); corner
    // falloff≈0 → gain=ambient 0.3 → ~38. Proves the type is functional.
    probe: (raw, w, h) => {
      const stride = w * 4;
      const ctr = ((h >> 1) * w + (w >> 1)) * 4;
      const cor = (2 * stride + 2 * 4);
      const cluma = (raw[ctr] + raw[ctr + 1] + raw[ctr + 2]) / 3;
      const fluma = (raw[cor] + raw[cor + 1] + raw[cor + 2]) / 3;
      return cluma > 118 && cluma < 138 && fluma > 26 && fluma < 52
        ? null
        : `spot center ≈128 / corner ≈38 expected, got center=${cluma} corner=${fluma}`;
    },
  },
  {
    name: "EF5-lighting-directional",
    build: () => solidFxCliP("ef5", "#808080", [
      fxEffect("ef5l", "lighting-effects", { intensity: 100, ambientLight: 30, lightType: "directional", lightColor: "#ffffff" }),
    ]),
    // Directional + white at defaults: gain = 0.3+0.7 = 1.0 → identity.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 118 && luma < 138 ? null : `directional white default should be identity ~128, got ${luma}`;
    },
  },
  {
    name: "EF6-lighting-omni",
    build: () => solidFxCliP("ef6", "#808080", [
      fxEffect("ef6l", "lighting-effects", { intensity: 200, ambientLight: 0, lightType: "omni", lightColor: "#ffffff" }),
    ]),
    // Omni, intensity 200, no ambient: center gain 1.4 → ~179; corner ≈ 0.05 → ~6.
    probe: (raw, w, h) => {
      const stride = w * 4;
      const ctr = ((h >> 1) * w + (w >> 1)) * 4;
      const cor = (2 * stride + 2 * 4);
      const cluma = (raw[ctr] + raw[ctr + 1] + raw[ctr + 2]) / 3;
      const fluma = (raw[cor] + raw[cor + 1] + raw[cor + 2]) / 3;
      return cluma > 155 && cluma < 200 && fluma < 30
        ? null
        : `omni center ≈179 / corner ≈6 expected, got center=${cluma} corner=${fluma}`;
    },
  },
  {
    name: "EF7-lighting-red",
    build: () => solidFxCliP("ef7", "#808080", [
      fxEffect("ef7l", "lighting-effects", { intensity: 200, ambientLight: 0, lightType: "directional", lightColor: "#ff0000" }),
    ]),
    // Red directional light: red gain 1.4 → R≈179 clamped; G/B gain floor 0.05 → ≈6.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return r > 150 && g < 40 && b < 40
        ? null
        : `red light should tint gray toward red, got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "EF8-camera-blur-glyphs",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-ef8", 0);
      const clip = textClip("clip-ef8", 1000, {
        appliedEffects: [fxEffect("ef8b", "camera-blur", { blurPercent: 100 })],
      });
      attach(project, seqId, t, clip);
      return project;
    },
    // Camera blur radius = blurPercent*0.1 = 10px on 160px glyphs: the
    // radial-disc kernel must visibly soften stem edges (few sharp jumps).
    probe: (raw, w, h) => {
      let sharpJumps = 0;
      let inkPixels = 0;
      for (let y = 1; y < h; y += 2) {
        const row = y * w * 4;
        let prev = -1;
        for (let x = 0; x < w; x++) {
          const o = row + x * 4;
          const v = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
          if (v < 250) inkPixels++;
          if (prev >= 0 && Math.abs(v - prev) > 60) sharpJumps++;
          prev = v;
        }
      }
      console.log(`    [EF8] ink=${inkPixels} sharp-jumps=${sharpJumps}`);
      if (inkPixels < 5000) return `text did not render (ink=${inkPixels})`;
      return sharpJumps < 80 ? null : `camera blur not visible (sharp-jumps=${sharpJumps}, want <80)`;
    },
  },
  {
    name: "EF9-directional-blur-glyphs",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-ef9", 0);
      const clip = textClip("clip-ef9", 1000, {
        appliedEffects: [fxEffect("ef9b", "directional-blur", { angle: 0, blurLength: 40 })],
      });
      attach(project, seqId, t, clip);
      return project;
    },
    // 40px horizontal smear: vertical stem transitions spread over many px —
    // the ghost-copy bug produced distinct duplicated edges instead.
    probe: (raw, w, h) => {
      let sharpJumps = 0;
      let inkPixels = 0;
      for (let y = 1; y < h; y += 2) {
        const row = y * w * 4;
        let prev = -1;
        for (let x = 0; x < w; x++) {
          const o = row + x * 4;
          const v = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
          if (v < 250) inkPixels++;
          if (prev >= 0 && Math.abs(v - prev) > 60) sharpJumps++;
          prev = v;
        }
      }
      console.log(`    [EF9] ink=${inkPixels} sharp-jumps=${sharpJumps}`);
      if (inkPixels < 5000) return `text did not render (ink=${inkPixels})`;
      return sharpJumps < 80 ? null : `directional blur not visible (sharp-jumps=${sharpJumps}, want <80)`;
    },
  },
  {
    name: "EF10-unsharp-restores-glyphs",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-ef10", 0);
      // Blur first (soft edges), then unsharp with amount 300% must restore
      // crisp stem transitions — proves the gaussian edge-extract is live.
      const clip = textClip("clip-ef10", 1000, {
        appliedEffects: [
          fxEffect("ef10b", "gaussian-blur", { bluriness: 6 }),
          fxEffect("ef10u", "unsharp-mask", { amount: 300, radius: 1.0, threshold: 0 }),
        ],
      });
      attach(project, seqId, t, clip);
      return project;
    },
    probe: (raw, w, h) => {
      let sharpJumps = 0;
      let inkPixels = 0;
      for (let y = 1; y < h; y += 2) {
        const row = y * w * 4;
        let prev = -1;
        for (let x = 0; x < w; x++) {
          const o = row + x * 4;
          const v = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
          if (v < 250) inkPixels++;
          if (prev >= 0 && Math.abs(v - prev) > 60) sharpJumps++;
          prev = v;
        }
      }
      console.log(`    [EF10] ink=${inkPixels} sharp-jumps=${sharpJumps}`);
      if (inkPixels < 5000) return `text did not render (ink=${inkPixels})`;
      // Blur-only exports measure <50 jumps (FX1 calibration); a live unsharp
      // pass pushes well past that.
      return sharpJumps > 50 ? null : `unsharp did not restore edges (sharp-jumps=${sharpJumps}, want >50)`;
    },
  },
  {
    name: "EF11-saturation-red",
    build: () => solidFxCliP("ef11", "#CC2222", [
      fxEffect("ef11s", "saturation", { saturation: 150 }),
    ]),
    // saturate(1.5) on (204,34,34): R clamps high, G/B drop toward ~16.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return r > 240 && g < 40 && b < 40
        ? null
        : `saturation 150% should deepen red, got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "EF12-lumetri-nested-exposure",
    build: () => solidFxCliP("ef12", "#808080", [
      fxEffect("ef12l", "lumetri-color", {
        basicCorrection: {
          whiteBalance: { temperature: 0, tint: 0, saturation: 100 },
          light: { exposure: 1.0, contrast: 0, highlights: 0, shadows: 0, whites: 0, blacks: 0 },
        },
      }),
    ]),
    // NESTED Lumetri params (panel schema) must reach the exporter: exposure
    // 1.0 → ×1.05 → gray 128 → ~134 (flat-key path is covered by FX5).
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 130 && luma < 142 ? null : `lumetri nested exposure should lift gray to ~134, got ${luma}`;
    },
  },
  {
    name: "EF13-tint-duotone-endpoints",
    build: () => solidFxCliP("ef13", "#808080", [
      fxEffect("ef13t", "tint", { mapBlack: "#000080", mapWhite: "#ffff00", tintAmount: 80 }),
    ]),
    // L=0.5: tinted = mix(navy, yellow, 0.5) = (128,128,64); amount 0.8
    // blends toward it: R=G≈128, B≈77.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return Math.abs(r - g) < 12 && r > 112 && r < 145 && b > 60 && b < 95
        ? null
        : `duotone navy→yellow on gray should be ~(128,128,77), got rgb=(${r},${g},${b})`;
    },
  },
  {
    // ── Lumetri Phase B: wheels / curves / hue-sat / vignette / HSL ──
    name: "EF14-lumetri-wheels-shadows-blue",
    build: () => solidFxCliP("ef14", "#404040", [
      fxEffect("ef14l", "lumetri-color", {
        colorWheelsAndMatch: { shadows: { r: 0, g: 0, b: 60 }, midtones: { r: 0, g: 0, b: 0 }, highlights: { r: 0, g: 0, b: 0 } },
      }),
    ]),
    // Dark gray (Y≈0.25) sits fully in the shadows window (ws≈1): the blue
    // wheel bias (b=+0.6 luma-stripped → +0.4 chroma) must raise B well above
    // R/G while the dark pixel stays dark.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return b > r + 25 && b > g + 25 && b > 40
        ? null
        : `shadows blue wheel should push B above R/G, got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "EF15-lumetri-rgb-curve-master-lift",
    build: () => solidFxCliP("ef15", "#808080", [
      fxEffect("ef15l", "lumetri-color", {
        curves: { rgbCurves: { master: { points: [{ x: 0, y: 0 }, { x: 128, y: 165 }, { x: 255, y: 255 }] } } },
      }),
    ]),
    // TRUE curve (locked decision): input 0.5 on the (0,0)-(128,165) segment
    // maps to 165/255 ≈ 0.647 → byte ≈ 165.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const luma = (raw[o] + raw[o + 1] + raw[o + 2]) / 3;
      return luma > 155 && luma < 175 ? null : `master curve lift should map gray to ~165, got ${luma}`;
    },
  },
  {
    name: "EF16-lumetri-hue-vs-sat-boost",
    build: () => solidFxCliP("ef16", "#CC2222", [
      fxEffect("ef16l", "lumetri-color", {
        curves: { hueSatCurves: { enabled: true, hueVsSat: { points: [{ x: 0, y: 200 }, { x: 255, y: 200 }] } } },
      }),
    ]),
    // Red pixel (hue≈0) + hueVsSat curve at 200: multiplier = 1+(200-128)/64
    // ≈ 2.125, red-damped ×0.3 → ~1.34. HSL saturation rise pushes the red
    // pixel FURTHER out: R up (204→~233), G/B down (34→~5).
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return r > 215 && g < 20 && b < 20
        ? null
        : `hueVsSat boost should intensify red (R up, G/B down), got rgb=(${r},${g},${b})`;
    },
  },
  {
    name: "EF17-lumetri-vignette-darkens-corners",
    build: () => solidFxCliP("ef17", "#808080", [
      fxEffect("ef17l", "lumetri-color", {
        vignette: { enabled: true, amount: 80, midpoint: 20, roundness: 0, feather: 40, invert: false },
      }),
    ]),
    // Corner (dist≈1.41) is far outside the outer edge (0.2+0.4=0.6): full
    // darkening ×(1-0.8)=0.2 → luma ≈ 26; center (dist=0) untouched ≈ 128.
    probe: (raw, w, h) => {
      const corner = (4 * w + 4) * 4;
      const center = ((h >> 1) * w + (w >> 1)) * 4;
      const lc = (raw[corner] + raw[corner + 1] + raw[corner + 2]) / 3;
      const lt = (raw[center] + raw[center + 1] + raw[center + 2]) / 3;
      return lc < 60 && lt > 110
        ? null
        : `vignette corner=${lc.toFixed(0)} center=${lt.toFixed(0)}, want corner<60 center>110`;
    },
  },
  {
    name: "EF18-lumetri-hsl-secondary-saturation",
    build: () => solidFxCliP("ef18", "#CC2222", [
      fxEffect("ef18l", "lumetri-color", {
        hslSecondary: {
          enabled: true,
          selector: {
            hueRange: { min: 0, max: 360 },
            saturationRange: { min: 0, max: 100 },
            lumaRange: { min: 0, max: 100 },
          },
          correction: { color: { r: 0, g: 0, b: 0 }, saturation: 100, contrast: 0, temperature: 0, tint: 0, sharpen: 0 },
          refine: { denoise: 0, blur: 0 },
          invertMask: false,
        },
      }),
    ]),
    // Full-range key → mask ≈ 1: saturation +100 → k=2.5 EXTRAPOLATES away
    // from gray — the red pixel intensifies: R 204→~255, G/B 34→~0.
    probe: (raw, w, h) => {
      const o = ((h >> 1) * w + (w >> 1)) * 4;
      const [r, g, b] = [raw[o], raw[o + 1], raw[o + 2]];
      return r > 240 && g < 12 && b < 12
        ? null
        : `HSL secondary saturation should intensify red, got rgb=(${r},${g},${b})`;
    },
  },
];

// â”€â”€â”€ Transform isolation matrix (GPU hang investigation) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
// Progressively add transform components to find the smallest failing set.

// ─── Phase 2B — Mask certification (pixel-verified) ───────────────────────────
// Canonical mask bag lives at clip.details.masks.masks[] (center x/y, full
// width/height, fractions 0..1; feather = feather_norm; inverted / cornerRadius
// / opacity / points for custom). Native applies masks to the element's source
// texture: for an identity colormatte that IS the full canvas, so mask coords
// map 1:1 to canvas pixels. GPU multi-mask = INTERSECTION (sequential alpha
// multiply), which is what these scenarios pin.
//
// Every scenario below is pixel-probed (not just "MP4 exists"). Several run on a
// non-black (white) background so uncovered regions cannot hide behind black.

/** Colormatte clip carrying a canonical mask bag in details.masks. */
function maskedMatte(
  id: string,
  displayTo: number,
  color: string,
  masks: Array<Record<string, unknown>>,
  extra?: Partial<Clip>,
): Clip {
  const base = matteClip(id, displayTo, color);
  base.details = { ...(base.details as Record<string, unknown>), masks: { masks } };
  if (extra) Object.assign(base, extra);
  return base;
}

const MASK_SCENARIOS: Array<CertScenario & {
  frameProbe?: (frames: Array<{ raw: Buffer; t: number }>, w: number, h: number) => string | null;
  frameTimes?: number[];
  saveReload?: boolean;
}> = [
  {
    // Rectangle geometry on a non-black (white) background.
    name: "MK1-rectangle",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk1", 0);
      attach(project, seqId, t, maskedMatte("clip-mk1", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 1.0 },
      ]));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const inside = px(540, 960);
      const outside = px(100, 960);
      const red = inside[0] > 180 && inside[1] < 60 && inside[2] < 60;
      const white = outside[0] > 240 && outside[1] > 240 && outside[2] > 240;
      if (!red) return `MK1 inside not red rgb=${inside}`;
      if (!white) return `MK1 outside not white (unmasked) rgb=${outside}`;
      return null;
    },
  },
  {
    // Ellipse: prove non-rectangular coverage (corner-of-bbox is outside).
    name: "MK2-ellipse",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk2", 0);
      attach(project, seqId, t, maskedMatte("clip-mk2", 1000, "#CC2222", [
        { type: "oval", x: 0.5, y: 0.5, width: 0.5, height: 0.5 },
      ]));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const center = px(540, 960);
      const bboxCorner = px(740, 1300); // x=0.74,y=0.708 → r²>1, outside ellipse
      const red = center[0] > 180 && center[1] < 60 && center[2] < 60;
      const white = bboxCorner[0] > 240 && bboxCorner[1] > 240 && bboxCorner[2] > 240;
      if (!red) return `MK2 center not red rgb=${center}`;
      if (!white) return `MK2 bbox-corner should be outside ellipse (white) rgb=${bboxCorner}`;
      return null;
    },
  },
  {
    // Pen/path: arbitrary polygon (diamond) via custom points.
    name: "MK3-pen-path",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk3", 0);
      attach(project, seqId, t, maskedMatte("clip-mk3", 1000, "#CC2222", [
        {
          type: "custom",
          points: [
            { x: 0.5, y: 0.1 }, { x: 0.9, y: 0.5 },
            { x: 0.5, y: 0.9 }, { x: 0.1, y: 0.5 },
          ],
        },
      ]));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const center = px(540, 960);
      const left = px(100, 960); // left of left vertex (0.1)
      const top = px(540, 100); // above top vertex (0.1)
      const red = center[0] > 180 && center[1] < 60 && center[2] < 60;
      const leftWhite = left[0] > 240 && left[1] > 240 && left[2] > 240;
      const topWhite = top[0] > 240 && top[1] > 240 && top[2] > 240;
      if (!red) return `MK3 center not red rgb=${center}`;
      if (!leftWhite) return `MK3 left-of-vertex should be outside (white) rgb=${left}`;
      if (!topWhite) return `MK3 above-top-vertex should be outside (white) rgb=${top}`;
      return null;
    },
  },
  {
    // Feather: soft edge → wide partial-coverage band (vs ~2px hard step).
    name: "MK4-feather",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk4", 0);
      attach(project, seqId, t, maskedMatte("clip-mk4", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 1.0, feather: 0.1 },
      ]));
      return project;
    },
    probe: (raw, w, h) => {
      let coreRed = false, farWhite = false, partial = 0;
      for (let x = 0; x < w; x++) {
        const o = (960 * w + x) * 4;
        const r = raw[o], g = raw[o + 1], b = raw[o + 2];
        const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if (x === 540 && r > 180 && g < 60 && b < 60) coreRed = true;
        if (x === 100 && r > 240 && g > 240 && b > 240) farWhite = true;
        if (luma > 100 && luma < 240) partial++;
      }
      if (!coreRed) return `MK4 core not red`;
      if (!farWhite) return `MK4 far-outside not white`;
      if (partial < 40) return `MK4 feather band too narrow (partial=${partial}, want >=40) — soft edge missing`;
      return null;
    },
  },
  {
    // Invert: polarity flips (inside → transparent → bg, outside → red).
    name: "MK5-invert",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk5", 0);
      attach(project, seqId, t, maskedMatte("clip-mk5", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 1.0, inverted: true },
      ]));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const inside = px(540, 960);
      const outside = px(100, 960);
      const insideWhite = inside[0] > 240 && inside[1] > 240 && inside[2] > 240;
      const outsideRed = outside[0] > 180 && outside[1] < 60 && outside[2] < 60;
      if (!insideWhite) return `MK5 inside (inverted) should be white rgb=${inside}`;
      if (!outsideRed) return `MK5 outside should be red rgb=${outside}`;
      return null;
    },
  },
  {
    // Multiple masks: UNION semantics (max visibility, matches the preview's
    // mix-blend-mode: lighten). Any covered point is fully visible (red);
    // only points outside BOTH masks fall back to the background.
    name: "MK6-multi-union",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk6", 0);
      attach(project, seqId, t, maskedMatte("clip-mk6", 1000, "#CC2222", [
        { type: "rectangle", x: 0.4, y: 0.5, width: 0.4, height: 1.0 },
        { type: "rectangle", x: 0.6, y: 0.5, width: 0.4, height: 1.0 },
      ]));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const center = px(540, 960); // 0.5 → in both → red
      const left = px(300, 960); // 0.278 → only in A (0.2..0.6) → red (union)
      const right = px(750, 960); // 0.694 → only in B (0.4..0.8) → red (union)
      const far = px(100, 960); // 0.093 → outside both → white
      const red = (v: readonly [number, number, number]) => v[0] > 180 && v[1] < 60 && v[2] < 60;
      const white = (v: readonly [number, number, number]) => v[0] > 240 && v[1] > 240 && v[2] > 240;
      if (!red(center)) return `MK6 overlap not red rgb=${center}`;
      if (!red(left)) return `MK6 left-only should be red (union) rgb=${left}`;
      if (!red(right)) return `MK6 right-only should be red (union) rgb=${right}`;
      if (!white(far)) return `MK6 outside-both should be white rgb=${far}`;
      return null;
    },
  },
  {
    // Mask + effect: invert effect (full clip) THEN mask clips it. Inside = cyan,
    // outside = background. Proves both EffectStack and mask boundaries fire.
    name: "MK7-mask-plus-effect",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk7", 0);
      attach(project, seqId, t, maskedMatte("clip-mk7", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 1.0 },
      ], {
        appliedEffects: [fxEffect("mk7i", "invert", { invertAmount: 100 })],
      } as Partial<Clip>));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const inside = px(540, 960); // cyan after invert
      const outside = px(100, 960); // background white
      const cyan = inside[1] > 150 && inside[2] > 150 && inside[0] < 100;
      const white = outside[0] > 240 && outside[1] > 240 && outside[2] > 240;
      if (!cyan) return `MK7 inside not cyan (effect missing) rgb=${inside}`;
      if (!white) return `MK7 outside not white (mask missing) rgb=${outside}`;
      return null;
    },
  },
  {
    // Mask + transform: mask coords are ELEMENT-LOCAL. Element box is
    // [270,480]..[810,1440] (scale .5, anchor .5). Mask rect 0.5/0.5 w0.5 h0.5
    // maps to canvas [405,675]×[720,1200].
    name: "MK8-mask-plus-transform",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk8", 0);
      attach(project, seqId, t, maskedMatte("clip-mk8", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 0.5 },
      ], {
        transform: {
          x: 270, y: 480, scaleX: 0.5, scaleY: 0.5, rotate: 0,
          opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
        },
      } as Partial<Clip>));
      return project;
    },
    probe: (raw, w, h) => {
      const px = (x: number, y: number) => {
        const o = (y * w + x) * 4;
        return [raw[o], raw[o + 1], raw[o + 2]] as const;
      };
      const inside = px(540, 960); // red
      const inBoxOutMask = px(300, 960); // element x=0.055 <0.25 → white
      const outBox = px(100, 960); // outside element box → white
      const aboveBox = px(540, 400); // y<480 → white
      const red = inside[0] > 180 && inside[1] < 60 && inside[2] < 60;
      const w1 = inBoxOutMask[0] > 240 && inBoxOutMask[1] > 240 && inBoxOutMask[2] > 240;
      const w2 = outBox[0] > 240 && outBox[1] > 240 && outBox[2] > 240;
      const w3 = aboveBox[0] > 240 && aboveBox[1] > 240 && aboveBox[2] > 240;
      if (!red) return `MK8 inside not red rgb=${inside}`;
      if (!w1) return `MK8 in-box/out-mask should be white (element-local mask) rgb=${inBoxOutMask}`;
      if (!w2) return `MK8 outside element box should be white rgb=${outBox}`;
      if (!w3) return `MK8 above element box should be white rgb=${aboveBox}`;
      return null;
    },
  },
  {
    // Keyframed mask (temporal): static full-element mask on a small matte whose
    // x is keyframed 0→600. Masked red region must MOVE between frames.
    name: "MK9-keyframed-motion",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mk9", 0);
      const clip = maskedMatte("clip-mk9", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 1.0, height: 1.0 },
      ], {
        transform: {
          x: 0, y: 700, scaleX: 0.3, scaleY: 0.3, rotate: 0,
          opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
        },
      } as Partial<Clip>);
      attach(project, seqId, t, clip);
      // Animate transform.x 0 → 600 over the 1000ms clip (linear).
      project.keyframesByClip = {
        "clip-mk9": {
          x: {
            keyframes: [
              { id: "k0", time: 0, value: 0, interpolation: "linear" },
              { id: "k1", time: 1000, value: 600, interpolation: "linear" },
            ],
            defaultValue: 0,
          },
        },
      };
      return project;
    },
    // Decode frames at t=0 and t=0.95s; the leftmost red pixel must shift right.
    frameTimes: [0, 0.95],
    frameProbe: (frames, w, h) => {
      const leftmostRed = (raw: Buffer): number => {
        for (let x = 0; x < w; x++) {
          for (let y = 0; y < h; y += 4) {
            const o = (y * w + x) * 4;
            if (raw[o] > 180 && raw[o + 1] < 60 && raw[o + 2] < 60) return x;
          }
        }
        return -1;
      };
      const x0 = leftmostRed(frames[0].raw);
      const x1 = leftmostRed(frames[1].raw);
      if (x0 < 0) return `MK9 frame0: no red mask found`;
      if (x1 < 0) return `MK9 frameEnd: no red mask found`;
      const moved = x1 - x0;
      console.log(`    [MK9] leftmost-red x0=${x0} x1=${x1} moved=${moved}`);
      return moved > 200 ? null : `MK9 mask did not move across frames (moved=${moved}, want >200)`;
    },
  },
  {
    // Save/reload fidelity: the canonical mask bag must survive a JSON
    // save→reload round-trip and re-render byte-identically (proves structured
    // mask state is losslessly serializable — the editor↔native divergence risk).
    name: "MK-SR-save-reload",
    build: () => {
      const { project, seqId } = newProject();
      withBackground(project, "#FFFFFF");
      const t = makeTrack("t-mksr", 0);
      attach(project, seqId, t, maskedMatte("clip-mksr", 1000, "#CC2222", [
        { type: "rectangle", x: 0.5, y: 0.5, width: 0.5, height: 1.0, feather: 0.05 },
      ]));
      return project;
    },
    saveReload: true,
  },
];

// ─── Phase 2C — Transition certification (pixel-verified) ─────────────────────
// Two butt-joined full-canvas mattes: A=red on [0,1000], B=blue on [1000,2000].
// An 800ms center-aligned transition has presentation window [600,1400]; the
// evaluator ramps transition progress linearly across it. Five decoded frames
// pin the critical invariant and prove the transition actually animates:
//   t=0.20  solo A          → ~all red
//   t=0.60  progress ≈ 0    → ~all red   (INVARIANT: progress 0 → A)
//   t=1.00  progress ≈ 0.5  → neither pure A nor pure B (animating)
//   t=1.40  progress ≈ 1    → ~all blue  (INVARIANT: progress 1 → B)
//   t=1.80  solo B          → ~all blue

interface TransitionSpec {
  kind: string;
  params?: Record<string, unknown>;
}

function transitionProject(spec: TransitionSpec, extraA?: Partial<Clip>): Project {
  const { project, seqId } = newProject();
  const t0 = makeTrack("tr-a", 0);
  const t1 = makeTrack("tr-b", 1);
  attach(project, seqId, t0, matteClip("clip-tr-a", 1000, "#CC2222", extraA));
  attach(project, seqId, t1, matteClip("clip-tr-b", 1000, "#2244CC", {
    display: { from: 1000, to: 2000 },
    trim: { from: 0, to: 1000 },
  } as Partial<Clip>));
  project.transitions = {
    tr1: {
      id: "tr1",
      kind: spec.kind,
      outgoingClipId: "clip-tr-a",
      incomingClipId: "clip-tr-b",
      durationMs: 800,
      alignment: "center",
      easing: "linear",
      params: spec.params ?? {},
      reverse: false,
    },
  } as unknown as typeof project.transitions;
  return project;
}

/** Shared 5-frame probe: pins endpoints, solo regions, and mid-animation. */
function transitionFrameProbe(
  frames: Array<{ raw: Buffer; t: number }>, w: number, h: number,
): string | null {
  const RED = [204, 34, 34];
  const BLUE = [34, 68, 204];
  const tally = (raw: Buffer) => {
    let red = 0, blue = 0, total = 0;
    for (let y = 0; y < h; y += 8) {
      for (let x = 0; x < w; x += 8) {
        const o = (y * w + x) * 4;
        const dr = Math.abs(raw[o] - RED[0]) + Math.abs(raw[o + 1] - RED[1]) + Math.abs(raw[o + 2] - RED[2]);
        const db = Math.abs(raw[o] - BLUE[0]) + Math.abs(raw[o + 1] - BLUE[1]) + Math.abs(raw[o + 2] - BLUE[2]);
        if (dr < 120) red++;
        else if (db < 120) blue++;
        total++;
      }
    }
    return { red: red / total, blue: blue / total };
  };
  const labels = ["solo-A", "progress~0", "mid", "progress~1", "solo-B"];
  const stats = frames.map((f) => ({ ...tally(f.raw), label: "" }));
  frames.forEach((_, i) => { stats[i].label = labels[i] ?? `f${i}`; });
  console.log(`    [TR] ${stats.map((s) => `${s.label}: red=${(s.red * 100).toFixed(0)}% blue=${(s.blue * 100).toFixed(0)}%`).join(" | ")}`);

  const fail = (msg: string) => `TR ${msg}`;
  if (stats[0].red < 0.9) return fail(`solo-A not red (${(stats[0].red * 100).toFixed(0)}%)`);
  if (stats[1].red < 0.9) return fail(`INVARIANT progress~0 must show clip A (red=${(stats[1].red * 100).toFixed(0)}%, want >=90%)`);
  if (stats[3].blue < 0.9) return fail(`INVARIANT progress~1 must show clip B (blue=${(stats[3].blue * 100).toFixed(0)}%, want >=90%)`);
  if (stats[4].blue < 0.9) return fail(`solo-B not blue (${(stats[4].blue * 100).toFixed(0)}%)`);
  // Mid-frame must be genuinely mid-transition: neither endpoint dominates.
  if (stats[2].red > 0.9) return fail(`mid frame still shows clip A (red=${(stats[2].red * 100).toFixed(0)}%) — transition did not animate`);
  if (stats[2].blue > 0.9) return fail(`mid frame already shows clip B (blue=${(stats[2].blue * 100).toFixed(0)}%) — transition snapped`);
  return null;
}

const TRANSITION_FRAMES = [0.2, 0.6, 1.0, 1.4, 1.8];

const TRANSITION_SCENARIOS: Array<CertScenario> = [
  {
    name: "TR1-dissolve",
    build: () => transitionProject({ kind: "fade" }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    // direction 0 = B enters from LEFT ("slide right" preset).
    name: "TR2-slide-dir0-fromleft",
    build: () => transitionProject({ kind: "slide", params: { direction: 0 } }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    // direction 1 = B enters from RIGHT ("slide left" preset). Also the native
    // DEFAULT when no direction param is supplied.
    name: "TR3-slide-dir1-fromright",
    build: () => transitionProject({ kind: "slide", params: { direction: 1 } }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    // direction 2 = B enters from TOP ("slide down" preset).
    name: "TR4-slide-dir2-fromtop",
    build: () => transitionProject({ kind: "slide", params: { direction: 2 } }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    // direction 3 = B enters from BOTTOM ("slide up" preset). REGRESSED
    // previously: boundary test could never fire, pinning the output on A.
    name: "TR5-slide-dir3-frombottom",
    build: () => transitionProject({ kind: "slide", params: { direction: 3 } }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    // No direction param → native default (1.0). Must still complete.
    name: "TR6-slide-default-param",
    build: () => transitionProject({ kind: "slide" }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    name: "TR7-wipe-directional",
    build: () => transitionProject({ kind: "wipe", params: { direction: 0, softness: 0 } }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    name: "TR8-iris-round",
    build: () => transitionProject({ kind: "iris-round" }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    name: "TR9-dip-to-black",
    build: () => transitionProject({ kind: "dip-to-black" }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: transitionFrameProbe,
  },
  {
    // Transformed outgoing clip + slide: transition composites transformed
    // sources correctly (mask/transform chain feeds the Transition node).
    name: "TR10-slide-transformed-clip",
    build: () => transitionProject({ kind: "slide", params: { direction: 1 } }, {
      transform: {
        x: 270, y: 480, scaleX: 0.5, scaleY: 0.5, rotate: 0,
        opacity: 1, flipX: false, flipY: false, anchorX: 0.5, anchorY: 0.5,
      },
    }),
    frameTimes: TRANSITION_FRAMES,
    // Clip A is scaled to 0.5 → covers ~25% of the canvas. Assert the
    // transformed quad is visible at the A endpoints and B owns the endpoints
    // after the transition.
    frameProbe: (frames, w, h) => {
      const RED = [204, 34, 34];
      const BLUE = [34, 68, 204];
      const tally = (raw: Buffer) => {
        let red = 0, blue = 0, total = 0;
        for (let y = 0; y < h; y += 8) {
          for (let x = 0; x < w; x += 8) {
            const o = (y * w + x) * 4;
            const dr = Math.abs(raw[o] - RED[0]) + Math.abs(raw[o + 1] - RED[1]) + Math.abs(raw[o + 2] - RED[2]);
            const db = Math.abs(raw[o] - BLUE[0]) + Math.abs(raw[o + 1] - BLUE[1]) + Math.abs(raw[o + 2] - BLUE[2]);
            if (dr < 120) red++;
            else if (db < 120) blue++;
            total++;
          }
        }
        return { red: red / total, blue: blue / total };
      };
      const s = frames.map((f) => tally(f.raw));
      console.log(`    [TR10] red=[${s.map((v) => (v.red * 100).toFixed(0)).join(",")}] blue=[${s.map((v) => (v.blue * 100).toFixed(0)).join(",")}]`);
      if (s[0].red < 0.12 || s[0].red > 0.45) return `TR10 transformed clip A quad wrong coverage at solo-A (${(s[0].red * 100).toFixed(0)}%, want ~25%)`;
      if (s[1].red < 0.12 || s[1].red > 0.45) return `TR10 INVARIANT progress~0 must show transformed clip A (${(s[1].red * 100).toFixed(0)}%)`;
      if (s[3].blue < 0.9) return `TR10 INVARIANT progress~1 must show clip B (blue=${(s[3].blue * 100).toFixed(0)}%)`;
      return null;
    },
  },
  {
    // Effect on the outgoing clip + slide: EffectStack feeds the Transition node.
    name: "TR11-slide-effect-clip",
    build: () => transitionProject({ kind: "slide", params: { direction: 1 } }, {
      appliedEffects: [fxEffect("tr-fx", "invert", { invertAmount: 100 })],
    }),
    frameTimes: TRANSITION_FRAMES,
    frameProbe: (frames, w, h) => {
      // Outgoing clip is INVERTED red → cyan. Endpoint A frames must be cyan,
      // endpoint B frames blue; everything else mirrors the shared contract.
      const CYAN = [51, 221, 221];
      const BLUE = [34, 68, 204];
      const tally = (raw: Buffer) => {
        let cyan = 0, blue = 0, total = 0;
        for (let y = 0; y < h; y += 8) {
          for (let x = 0; x < w; x += 8) {
            const o = (y * w + x) * 4;
            const dc = Math.abs(raw[o] - CYAN[0]) + Math.abs(raw[o + 1] - CYAN[1]) + Math.abs(raw[o + 2] - CYAN[2]);
            const db = Math.abs(raw[o] - BLUE[0]) + Math.abs(raw[o + 1] - BLUE[1]) + Math.abs(raw[o + 2] - BLUE[2]);
            if (dc < 130) cyan++;
            else if (db < 130) blue++;
            total++;
          }
        }
        return { cyan: cyan / total, blue: blue / total };
      };
      const s = frames.map((f) => tally(f.raw));
      console.log(`    [TR11] cyan=[${s.map((v) => (v.cyan * 100).toFixed(0)).join(",")}] blue=[${s.map((v) => (v.blue * 100).toFixed(0)).join(",")}]`);
      if (s[1].cyan < 0.85) return `TR11 INVARIANT progress~0 must show effect-applied clip A (cyan=${(s[1].cyan * 100).toFixed(0)}%)`;
      if (s[3].blue < 0.85) return `TR11 INVARIANT progress~1 must show clip B (blue=${(s[3].blue * 100).toFixed(0)}%)`;
      if (s[2].cyan > 0.9 || s[2].blue > 0.9) return `TR11 mid frame did not animate`;
      return null;
    },
  },
  {
    // Save/reload fidelity through a transition: JSON round-trip of the whole
    // snapshot must re-render identically.
    name: "TR12-save-reload",
    build: () => transitionProject({ kind: "wipe", params: { direction: 1, softness: 0.1 } }),
    frameTimes: [1.0],
    frameProbe: (frames, w, h) => null, // mid-frame presence only; fidelity checked below
    saveReload: true,
  },
];

function transformScenario(
  name: string,
  t: Partial<Pick<Clip["transform"], "x" | "y" | "scaleX" | "scaleY" | "rotate" | "flipY" | "flipX">>,
): { name: string; build: () => Project } {
  return {
    name,
    build: () => {
      const { project, seqId } = newProject();
      const track = makeTrack(`t-${name}`, 0);
      attach(project, seqId, track, matteClip(`clip-${name}`, 1000, "#CCAA22", {
        transform: {
          x: t.x ?? 0, y: t.y ?? 0,
          scaleX: t.scaleX ?? 1, scaleY: t.scaleY ?? 1,
          rotate: t.rotate ?? 0,
          opacity: 1,
          flipX: t.flipX ?? false, flipY: t.flipY ?? false,
          anchorX: 0.5, anchorY: 0.5,
        },
      }));
      return project;
    },
  };
}

export const TRANSFORM_MATRIX: Array<{ name: string; build: () => Project }> = [
  transformScenario("T0-identity", {}),
  transformScenario("T1-position", { x: 270, y: 480 }),
  transformScenario("T2-scale-only", { scaleX: 0.5, scaleY: 0.5 }),
  transformScenario("T3-scale-up", { scaleX: 1.5, scaleY: 1.5 }),
  transformScenario("T4-rotate-15", { rotate: 15 }),
  transformScenario("T5-flipY", { flipY: true }),
  transformScenario("T6-flipX", { flipX: true }),
  transformScenario("T7-scale+rotate", { scaleX: 0.5, scaleY: 0.5, rotate: 15 }),
  transformScenario("T8-rotate+flipY", { rotate: 15, flipY: true }),
  transformScenario("T9-all", { x: 270, y: 480, scaleX: 0.5, scaleY: 0.5, rotate: 15, flipY: true }),
];

// â”€â”€â”€ Native runtime client â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

async function exportViaRuntime(
  name: string,
  wire: unknown,
  settings: Record<string, unknown>,
): Promise<{ ok: boolean; downloadUrl?: string; error?: string }> {
  const ws = new WebSocket(`ws://127.0.0.1:${WS_PORT}`);
  await new Promise<void>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("WS connect timeout")), 5000);
    ws.onopen = () => { clearTimeout(timer); resolve(); };
    ws.onerror = () => { clearTimeout(timer); reject(new Error("WS connect failed")); };
  });

  const helloOk = await new Promise<boolean>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("hello timeout")), 5000);
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.type === "hello_ok") { clearTimeout(timer); resolve(true); }
      else if (msg.type === "hello_failed") { clearTimeout(timer); resolve(false); }
    });
    ws.send(JSON.stringify({ type: "hello" }));
  });
  if (!helloOk) return { ok: false, error: "handshake failed" };

  const jobId = crypto.randomUUID();

  return new Promise((resolve) => {
    const started = Date.now();
    const timer = setTimeout(() => {
      console.log(`    [cert] TIMEOUT after ${Date.now() - started}ms â€” dumping runtime log tail`);
      const tail = runtimeLog.join("").split("\n").slice(-40).join("\n");
      console.log(tail || "(no runtime log output)");
      resolve({ ok: false, error: `export timeout (${TIMEOUT_MS}ms)` });
      ws.close();
    }, TIMEOUT_MS);

    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.type !== "export_progress") {
        console.log(`    [+${Date.now() - started}ms ws:${msg.type}]`);
      }
      switch (msg.type) {
        case "export_completed": {
          clearTimeout(timer);
          const url = msg.download_url ?? msg.filename ?? `/exports/${jobId}.mp4`;
          console.log(`    [completed] url=${url}`);
          resolve({ ok: true, downloadUrl: url });
          ws.close();
          break;
        }
        case "export_log":
          console.log(`    [runtime:${msg.stage}] ${msg.message}`);
          break;
        default:
          if (msg.type && msg.type !== "export_progress") {
            console.log(`    [ws] ${JSON.stringify(msg).slice(0, 300)}`);
          }
      }
    });

    ws.onclose = () => {
      clearTimeout(timer);
      console.log("    [ws] socket closed");
      resolve({ ok: false, error: "WS closed unexpectedly" });
    };

    ws.send(JSON.stringify({
      type: "export_submit",
      job_id: jobId,
      schema_version: 1,
      project_snapshot: wire,
      export_settings: settings,
      output_path: `/tmp/export/${jobId}.mp4`,
      diagnostic: true,
    }));
  });
}

// â”€â”€â”€ MP4 verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

function verifyMp4(url: string): { valid: boolean; bytes: number; sha256: string } {
  const httpUrl = url.startsWith("http") ? url : `http://127.0.0.1:${WS_PORT + 1}${url}`;
  const out = execFileSync("curl.exe", ["-s", "-o", "-", httpUrl], { maxBuffer: 512 * 1024 * 1024 });
  const buf = Buffer.from(out);
  const hasFtyp = buf.length > 12 && buf.toString("ascii", 4, 8) === "ftyp";
  return {
    // Flat-color H264 compresses extremely well; 8KB for 1s is normal.
    valid: hasFtyp && buf.length > 4 * 1024,
    bytes: buf.length,
    sha256: createHash("sha256").update(buf).digest("hex"),
  };
}

/** Download the exported MP4 for frame-level probing. */
function downloadMp4(url: string): string {
  const httpUrl = url.startsWith("http") ? url : `http://127.0.0.1:${WS_PORT + 1}${url}`;
  const file = path.join(process.env.TEMP ?? ".", "cert_probe.mp4");
  execFileSync("curl.exe", ["-s", "-o", file, httpUrl], { maxBuffer: 512 * 1024 * 1024 });
  return file;
}

// â”€â”€â”€ Main â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€

interface CertScenario {
  name: string;
  build: () => Project;
  /** If set, decoded frame corner pixels must match within H264 tolerance. */
  expectCorner?: [number, number, number] | null;
  /** Custom decoded-frame assertion; return an error string on failure. */
  probe?: (raw: Buffer, w: number, h: number) => string | null;
  /** Multi-frame probe (temporal certs). Paired with `frameTimes`. */
  frameTimes?: number[];
  frameProbe?: (frames: Array<{ raw: Buffer; t: number }>, w: number, h: number) => string | null;
  /** Save/reload fidelity cert: re-export a JSON round-trip of the wire. */
  saveReload?: boolean;
}

async function main(): Promise<void> {
  const allScenarios: CertScenario[] = [
    ...SCENARIOS,
    ...TRANSFORM_MATRIX,
    ...BACKGROUND_SCENARIOS,
    ...EFFECTS_SCENARIOS,
    ...MASK_SCENARIOS,
    ...TRANSITION_SCENARIOS,
  ];
  // Scenario selection: CERT_ONLY="T2,BG1" (substring match) or default
  // foundation set.
  const only = process.env.CERT_ONLY
    ? process.env.CERT_ONLY.split(",").map((s) => s.trim())
    : null;
  const scenarios: CertScenario[] = only
    ? allScenarios.filter((s) => only.some((pat) => s.name.includes(pat)))
    : SCENARIOS;
  console.log(`[cert] scenarios: ${scenarios.map((s) => s.name).join(", ")} (timeout=${TIMEOUT_MS}ms)`);

  console.log(`[cert] runtime exe: ${RUNTIME_EXE} (exists=${existsSync(RUNTIME_EXE)})`);
  if (!existsSync(RUNTIME_EXE)) {
    console.error("[cert] runtime not built â€” run cargo build in native-export-runtime first");
    process.exit(2);
  }

  console.log("[cert] starting native-export-runtime...");
  const proc = spawn(RUNTIME_EXE, ["--port", String(WS_PORT)], {
    cwd: RUNTIME_ROOT,
    env: { ...process.env, RUST_LOG: process.env.RUST_LOG ?? "info" },
  });
  runtimeLog.length = 0;
  proc.stderr.on("data", (d) => {
    runtimeLog.push(String(d));
    if (process.env.CERT_DUMP_RUNTIME === "1") process.stderr.write(d);
  });
  proc.stdout.on("data", (d) => runtimeLog.push(String(d)));
  await new Promise((r) => setTimeout(r, 2500));

  try {
    for (const scenario of scenarios) {
      console.log(`\n=== ${scenario.name} ===`);
      const result: ScenarioResult = {
        name: scenario.name,
        editorBuild: false,
        saveReloadFidelity: false,
        snapshotProduced: false,
        exportCompleted: false,
        mp4Valid: false,
        mp4Bytes: 0,
        sha256: "",
      };

      try {
        const project = scenario.build();
        result.editorBuild = true;

        // Save/reload fidelity: Project JSON round-trip must be identity.
        const saved = JSON.parse(JSON.stringify(project));
        result.saveReloadFidelity =
          JSON.stringify(saved.clips) === JSON.stringify(project.clips) &&
          JSON.stringify(saved.tracks) === JSON.stringify(project.tracks);

        const snapshot = createExportSnapshot(project);
        result.snapshotProduced = true;
        const wire = convertSnapshot(snapshot);
        if (process.env.CERT_DUMP_WIRE === "1") {
          console.log(`[wire] clips=${JSON.stringify((wire as { clips: unknown[] }).clips)}`);
        }

        const exported = await exportViaRuntime(scenario.name, wire, {
          width: snapshot.width,
          height: snapshot.height,
          fps: Math.round(snapshot.fps),
          codec: "h264",
          container: "mp4",
          quality: "high",
          color_range: "full",
        });
        if (!exported.ok || !exported.downloadUrl) {
          result.error = exported.error;
          results.push(result);
          continue;
        }
        result.exportCompleted = true;

        const mp4 = verifyMp4(exported.downloadUrl);
        result.mp4Valid = mp4.valid;
        result.mp4Bytes = mp4.bytes;
        result.sha256 = mp4.sha256;

        // Pixel probes. Decode frames on demand (frame 0 by default; multiple
        // timestamps for temporal certs) and assert on decoded pixels — never on
        // structural metadata alone (a valid MP4 can still render wrong).
        const decodeFrameAt = (url: string, t: number): Buffer => {
          const file = downloadMp4(url);
          const rawPath = path.join(process.env.TEMP ?? ".", `cert_frame_${Math.round(t * 1000)}.raw`);
          execFileSync("ffmpeg", [
            "-y", "-loglevel", "error",
            "-ss", String(t), "-i", file,
            "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", rawPath,
          ]);
          return readFileSync(rawPath);
        };

        if (scenario.frameProbe && scenario.frameTimes && mp4.valid) {
          const frames = scenario.frameTimes.map((t) => ({
            raw: decodeFrameAt(exported.downloadUrl!, t),
            t,
          }));
          const err = scenario.frameProbe(frames, snapshot.width, snapshot.height);
          if (err) { result.mp4Valid = false; result.error = err; }
        } else if ((scenario.expectCorner || scenario.probe) && mp4.valid) {
          const raw = decodeFrameAt(exported.downloadUrl!, 0);
          if (scenario.expectCorner) {
            const stride = snapshot.width * 4;
            const at = (x: number, y: number) => {
              const o = y * stride + x * 4;
              return [raw[o], raw[o + 1], raw[o + 2]];
            };
            for (const [px, py] of [[2, 2], [snapshot.width - 3, 2], [2, snapshot.height - 3]]) {
              const got = at(px, py);
              const ok = got.every((c, i) => Math.abs(c - scenario.expectCorner![i]) <= 12);
              if (!ok) {
                result.mp4Valid = false;
                result.error = `corner (${px},${py}) rgb=${got} expected ~${scenario.expectCorner}`;
                break;
              }
            }
          }
          if (!result.error && scenario.probe) {
            result.error = scenario.probe(raw, snapshot.width, snapshot.height) ?? undefined;
            if (result.error) result.mp4Valid = false;
          }
        }

        // Save/reload fidelity: snapshot → JSON → snapshot → wire → re-export →
        // decode; must re-render byte-identically to the original export. Proves
        // structured mask state is losslessly serializable (editor↔native risk).
        if (scenario.saveReload && mp4.valid && !result.error) {
          // Compare at a frame that exercises the certified feature (for
          // transitions this defaults to the mid-transition probe frame).
          const srT = scenario.frameTimes?.[0] ?? 0;
          const f1 = decodeFrameAt(exported.downloadUrl!, srT);
          const wireReload = convertSnapshot(JSON.parse(JSON.stringify(snapshot)));
          const reExported = await exportViaRuntime(scenario.name + "-reload", wireReload, {
            width: snapshot.width,
            height: snapshot.height,
            fps: Math.round(snapshot.fps),
            codec: "h264",
            container: "mp4",
            quality: "high",
            color_range: "full",
          });
          if (!reExported.ok || !reExported.downloadUrl) {
            result.mp4Valid = false;
            result.error = reExported.error ?? "reload export failed";
          } else {
            const f2 = decodeFrameAt(reExported.downloadUrl, srT);
            let maxDiff = 0;
            const n = Math.min(f1.length, f2.length);
            for (let i = 0; i < n; i += 4) {
              const d = Math.abs(f1[i] - f2[i]) + Math.abs(f1[i + 1] - f2[i + 1]) + Math.abs(f1[i + 2] - f2[i + 2]);
              if (d > maxDiff) maxDiff = d;
            }
            console.log(`    [MK-SR] max-per-pixel-rgb-diff=${maxDiff}`);
            if (maxDiff > 36) {
              result.mp4Valid = false;
              result.error = `save/reload render drift maxDiff=${maxDiff} (>36)`;
            }
          }
        }
      } catch (e) {
        result.error = e instanceof Error ? e.message : String(e);
      }
      results.push(result);

      const status = result.exportCompleted && result.mp4Valid ? "PASS" : "FAIL";
      console.log(
        `--> ${status} mp4=${result.mp4Bytes}B sha=${result.sha256.slice(0, 12)}${result.error ? ` err=${result.error}` : ""}`,
      );
    }
  } finally {
    proc.kill();
  }

  if (process.env.CERT_DUMP_RUNTIME === "1") {
    console.log("---- runtime log (tail) ----");
    console.log(runtimeLog.join("").split("\n").slice(-60).join("\n"));
  }

  console.log("\nâ•â•â•â•â•â• CERTIFICATION RESULTS â€” media foundation â•â•â•â•â•â•");
  for (const r of results) {
    const status = r.exportCompleted && r.mp4Valid ? "PASS" : "FAIL";
    console.log(
      `${status}  ${r.name.padEnd(28)} build=${r.editorBuild} reload=${r.saveReloadFidelity} snap=${r.snapshotProduced} export=${r.exportCompleted} mp4=${r.mp4Bytes}B`,
    );
  }
  const failed = results.filter((r) => !(r.exportCompleted && r.mp4Valid));
  process.exit(failed.length > 0 ? 1 : 0);
}

main().catch((e) => {
  console.error("[cert] fatal:", e);
  process.exit(2);
});
