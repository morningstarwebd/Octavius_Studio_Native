import type { LumetriColorParams } from "../../engine/lumetri-types";
import type { GpuVideoWrapperProps } from "./types";
import { parseHexColor } from "./textures";

/** Returns a typed view of an optional params object (runtime-equivalent to `value || {}`). */
export function paramsView<T extends object>(value: T | undefined | null): T {
  return (value || {}) as T;
}

/** Type of the per-effect params bag: canonical nested Lumetri schema plus
 *  legacy flat-key fallbacks that old saves may still carry. */
export type EffectParams = Partial<LumetriColorParams> & Record<string, unknown>;

export function buildCssFilter(effects: GpuVideoWrapperProps["effects"]) {
  const filters: string[] = [];
  if (!effects?.length) return "";
  
  for (const e of effects) {
    if (!e.enabled) continue;
    const p: EffectParams = e.params || {};
    
    if (e.kind === "brightness") filters.push(`brightness(${((p.brightness as number | null | undefined) ?? 100)/100})`);
    if (e.kind === "contrast") filters.push(`contrast(${((p.contrast as number | null | undefined) ?? 100)/100})`);
    if (e.kind === "saturation") filters.push(`saturate(${((p.saturation as number | null | undefined) ?? 100)/100})`);
    if (e.kind === "sepia") filters.push(`sepia(${p.amount || 50}%)`);
    if (e.kind === "invert") filters.push(`invert(${p.amount || 100}%)`);
    if (e.kind === "hueRotate") filters.push(`hue-rotate(${p.degrees || 0}deg)`);
    if (e.kind === "color-balance") {
      // Three-way color balance - CSS cannot properly implement, so skip filter
      // GPU shader will handle this properly
    }
    if (e.kind === "tint") {
      // Tint - luminance-driven two-color interpolation requires pixel math
      // GPU shader handles this properly
    }
  }
  
  return filters.join(" ");
}

/** The subset of uniforms that are per-effect-instance rather than
 *  per-frame/global. One of these is computed for EACH enabled effect in the
 *  stack and consumed by one shader pass — see `getEffectUniforms`. */
export type EffectPassUniforms = Pick<ReturnType<typeof makeBaseEffectUniforms>,
  "kind" | "brightness" | "contrast" | "saturation"
  | "temp" | "tint" | "sat" | "exp" | "con" | "high" | "shadow" | "white" | "black"
  | "shadowsR" | "shadowsG" | "shadowsB"
  | "midtonesR" | "midtonesG" | "midtonesB"
  | "highlightsR" | "highlightsG" | "highlightsB"
  | "shadowTintR" | "shadowTintG" | "shadowTintB"
  | "highlightTintR" | "highlightTintG" | "highlightTintB"
  | "vibrance" | "sharpen" | "fadedFilm" | "creativeSaturation" | "tintBalance"
  | "hslEnabled" | "hslHueMin" | "hslHueMax" | "hslSatMin" | "hslSatMax"
  | "hslLumMin" | "hslLumMax" | "hslColorR" | "hslColorG" | "hslColorB"
  | "hslSaturation" | "hslContrast" | "hslTemperature" | "hslTint" | "hslSharpen"
  | "hslShowMask" | "hslColorOrGray" | "hslInvert" | "hslShowMaskOpacity"
  | "hslDenoise" | "hslBlur" | "hslFeather" | "hslKeyColorR" | "hslKeyColorG" | "hslKeyColorB"
  | "vignetteEnabled" | "vignetteAmount" | "vignetteMidpoint" | "vignetteRoundness"
  | "vignetteFeather" | "vignetteInvert"
  | "asccdlEnabled" | "asccdlSlopeR" | "asccdlSlopeG" | "asccdlSlopeB"
  | "asccdlOffsetR" | "asccdlOffsetG" | "asccdlOffsetB"
  | "asccdlPowerR" | "asccdlPowerG" | "asccdlPowerB" | "asccdlSaturation"
  | "asccdlMaskCount" | "asccdlMaskEnabled" | "asccdlMaskType" | "asccdlMaskCenterX"
  | "asccdlMaskCenterY" | "asccdlMaskRadiusX" | "asccdlMaskRadiusY"
  | "asccdlMaskWidth" | "asccdlMaskHeight" | "asccdlMaskFeather"
  | "asccdlMaskOpacity" | "asccdlMaskExpansion" | "asccdlMaskInverted" | "asccdlMaskPoints"
  | "colorBalanceShadowR" | "colorBalanceShadowG" | "colorBalanceShadowB"
  | "colorBalanceMidtoneR" | "colorBalanceMidtoneG" | "colorBalanceMidtoneB"
  | "colorBalanceHighlightR" | "colorBalanceHighlightG" | "colorBalanceHighlightB"
  | "colorBalancePreserveLuma" | "colorBalanceViewMode"
  | "highContrastThreshold" | "highContrastSoftness"
  | "tintEnabled" | "tintBlack" | "tintWhite" | "tintAmount"
  | "extractEnabled" | "extractBlack" | "extractWhite" | "extractSoftness" | "extractInvert"
  | "cameraBlurEnabled" | "cameraBlurPercent"
  | "gaussianBlurEnabled" | "gaussianBlurRadius" | "gaussianBlurDimensions" | "gaussianBlurRepeatEdge"
  | "directionalBlurEnabled" | "directionalBlurAngle" | "directionalBlurLength"
  | "reduceFlickerEnabled" | "reduceFlickerSoftness"
  | "unsharpMaskEnabled" | "unsharpMaskAmount" | "unsharpMaskRadius" | "unsharpMaskThreshold"
  | "standaloneSharpenEnabled" | "standaloneSharpenAmount"
  | "lightingEnabled" | "lightingIntensity" | "lightingAmbient" | "lightingType"
  | "lightingColorR" | "lightingColorG" | "lightingColorB"
  | "inputLut"
  | "rgbCurveCounts" | "rgbCurvePts" | "hueSatCurvePoints"
  | "hueSatCurvesActive" | "hueVsLumaActive"
  | "effectId"
>;

/** The neutral value of every per-instance effect uniform. A pass for an
 *  instance that is NOT of a given kind must leave that kind switched off. */
export function makeBaseEffectUniforms() {
  return {
    effectId: "" as string,
    kind: "" as string,
    inputLut: 0,
    temp: 0, tint: 0, sat: 100, exp: 0, con: 0,
    high: 0, shadow: 0, white: 0, black: 0,
    shadowsR: 0, shadowsG: 0, shadowsB: 0,
    midtonesR: 0, midtonesG: 0, midtonesB: 0,
    highlightsR: 0, highlightsG: 0, highlightsB: 0,
    shadowTintR: 0, shadowTintG: 0, shadowTintB: 0,
    highlightTintR: 0, highlightTintG: 0, highlightTintB: 0,
    vibrance: 0, sharpen: 0, fadedFilm: 0,
    creativeSaturation: 100,
    tintBalance: 0,
    hslEnabled: 0, hslHueMin: 0, hslHueMax: 360,
    hslSatMin: 0, hslSatMax: 100, hslLumMin: 0, hslLumMax: 100,
    hslColorR: 0, hslColorG: 0, hslColorB: 0,
    hslSaturation: 0, hslContrast: 0, hslTemperature: 0, hslTint: 0, hslSharpen: 0,
    hslShowMask: 0, hslColorOrGray: 0, hslInvert: 0, hslShowMaskOpacity: 0.85,
    hslDenoise: 0, hslBlur: 0, hslFeather: 2,
    hslKeyColorR: 1, hslKeyColorG: 0, hslKeyColorB: 1,
    vignetteEnabled: 0, vignetteAmount: 0, vignetteMidpoint: 50,
    vignetteRoundness: 0, vignetteFeather: 50, vignetteInvert: false,
    asccdlEnabled: 0, asccdlSlopeR: 1, asccdlSlopeG: 1, asccdlSlopeB: 1,
    asccdlOffsetR: 0, asccdlOffsetG: 0, asccdlOffsetB: 0,
    asccdlPowerR: 1, asccdlPowerG: 1, asccdlPowerB: 1,
    asccdlSaturation: 1,
    asccdlMaskCount: 0,
    asccdlMaskEnabled: [] as boolean[],
    asccdlMaskType: [] as string[],
    asccdlMaskCenterX: [] as number[],
    asccdlMaskCenterY: [] as number[],
    asccdlMaskRadiusX: [] as number[],
    asccdlMaskRadiusY: [] as number[],
    asccdlMaskWidth: [] as number[],
    asccdlMaskHeight: [] as number[],
    asccdlMaskFeather: [] as number[],
    asccdlMaskOpacity: [] as number[],
    asccdlMaskExpansion: [] as number[],
    asccdlMaskInverted: [] as boolean[],
    asccdlMaskPoints: [] as {x: number; y: number}[][],
    brightness: 1, contrast: 1, saturation: 1,
    colorBalanceShadowR: 0, colorBalanceShadowG: 0, colorBalanceShadowB: 0,
    colorBalanceMidtoneR: 0, colorBalanceMidtoneG: 0, colorBalanceMidtoneB: 0,
    colorBalanceHighlightR: 0, colorBalanceHighlightG: 0, colorBalanceHighlightB: 0,
    colorBalancePreserveLuma: true,
    colorBalanceViewMode: 0,
    highContrastThreshold: 50,
    highContrastSoftness: 20,
    tintEnabled: 0,
    tintBlack: [0, 0, 0] as number[],
    tintWhite: [1, 1, 1] as number[],
    tintAmount: 1,
    extractEnabled: 0,
    extractBlack: 0,
    extractWhite: 255,
    extractSoftness: 0,
    extractInvert: 0,
    cameraBlurEnabled: 0,
    cameraBlurPercent: 0,
    gaussianBlurEnabled: 0,
    gaussianBlurRadius: 0,
    gaussianBlurDimensions: 0,
    gaussianBlurRepeatEdge: 1,
    directionalBlurEnabled: 0,
    directionalBlurAngle: 0,
    directionalBlurLength: 10,
    reduceFlickerEnabled: 0,
    reduceFlickerSoftness: 0,
    unsharpMaskEnabled: 0,
    unsharpMaskAmount: 0,
    unsharpMaskRadius: 1.0,
    unsharpMaskThreshold: 0,
    standaloneSharpenEnabled: 0,
    standaloneSharpenAmount: 0,
    lightingEnabled: 0,
    lightingIntensity: 100,
    lightingAmbient: 30,
    lightingType: 0,
    lightingColorR: 1,
    lightingColorG: 1,
    lightingColorB: 1,
    rgbCurves: {
      master: [] as {x: number; y: number}[],
      red: [] as {x: number; y: number}[],
      green: [] as {x: number; y: number}[],
      blue: [] as {x: number; y: number}[],
    },
    rgbCurveCounts: [0, 0, 0, 0] as number[],
    rgbCurvePts: [[], [], [], []] as { x: number; y: number }[][],
    hueSatCurvePoints: [] as { x: number; y: number }[][],
    hueSatCurvesActive: 0,
    hueVsLumaActive: 0,
    // ── Frame-global grading (NOT per-instance) ──
    globalEnabled: 0,
    globalTemperature: 0, globalTint: 0, globalSaturation: 1,
    globalExposure: 0, globalContrast: 0,
    globalHighlights: 0, globalShadows: 0, globalWhites: 0, globalBlacks: 0,
    globalShadowsR: 0, globalShadowsG: 0, globalShadowsB: 0,
    globalMidtonesR: 0, globalMidtonesG: 0, globalMidtonesB: 0,
    globalHighlightsR: 0, globalHighlightsG: 0, globalHighlightsB: 0,
    globalVigAmount: 0, globalVigMidpoint: 50, globalVigRoundness: 0,
    globalVigFeather: 50, globalVigInvert: 0,
    globalCreativeSaturation: 100, globalVibrance: 0, globalFadedFilm: 0,
    globalSharpen: 0,
    globalShadowTintR: 0, globalShadowTintG: 0, globalShadowTintB: 0,
    globalHighlightTintR: 0, globalHighlightTintG: 0, globalHighlightTintB: 0,
    globalTintBalance: 0,
    globalRgbCurveMaster: 0, globalRgbCurveRed: 0, globalRgbCurveGreen: 0, globalRgbCurveBlue: 0,
    globalHslH: 0, globalHslS: 50, globalHslL: 50,
    globalCorrectionR: 0, globalCorrectionG: 0, globalCorrectionB: 0,
    globalCorrectionTemp: 0, globalCorrectionTint: 0,
    globalCorrectionContrast: 0, globalCorrectionSat: 0,
  };
}

/** The effect kinds the WebGL path renders. Anything else is either CSS-only
 *  (`buildCssFilter`) or handled by a dedicated component. */
export const GPU_EFFECT_KINDS = new Set([
  "lumetri-color",
  "asc-cdl",
  "brightness",
  "contrast",
  "saturation",
  "color-balance",
  "tint",
  "extract",
  "sharpen",
  "camera-blur",
  "gaussian-blur",
  "directional-blur",
  "reduce-interlace-flicker",
  "unsharp-mask",
  "lighting-effects",
]);

/** Compute the per-instance uniforms for ONE effect.
 *
 *  This is the multi-pass replacement for the old "one slot per kind"
 *  accumulator. The contract (parity with the native/export path
 *  `render_effect_stack` in native-export-runtime/crates/gpu/src/executor.rs):
 *
 *    - every ENABLED effect instance produces exactly one `EffectPassUniforms`,
 *      in authored stack order;
 *    - a pass carries ONLY its own instance's parameters — it starts from the
 *      neutral base and never inherits a sibling's state, so two same-kind
 *      instances can no longer overwrite each other;
 *    - `kind` travels with the pass so the fragment shader can select the arm
 *      for this instance instead of guessing from a shared scalar.
 */
export function getOneEffectUniforms(e: NonNullable<GpuVideoWrapperProps["effects"]>[number]): EffectPassUniforms {
  const r = makeBaseEffectUniforms();
  r.effectId = String(e.id ?? "");
  r.kind = e.kind;
  if (!e.enabled) return r;
  const p: EffectParams = e.params || {};

  if (e.kind === "lumetri-color") {
      const basic = paramsView(p.basicCorrection?.light);
      const wb = paramsView(p.basicCorrection?.whiteBalance);
      const wheels = paramsView(p.colorWheelsAndMatch);
      const creative = paramsView(p.creative?.adjustments);
      const hsl = paramsView(p.hslSecondary);
      const hslCorr = paramsView(hsl.correction);
      const vignette = paramsView(p.vignette);
      
      // White balance - use nullish coalescing to handle 0 correctly
      r.temp = wb.temperature ?? 0;
      r.tint = wb.tint ?? 0;
      r.sat = wb.saturation === undefined ? 100 : Number(wb.saturation);
      
      // Basic corrections
      r.exp = basic.exposure || 0;
      r.con = (basic.contrast || 0) / 100;
      r.high = basic.highlights || 0;
      r.shadow = basic.shadows || 0;
      r.white = basic.whites || 0;
      r.black = basic.blacks || 0;

      // Input LUT
      const lutMap: Record<string, number> = {
        "none": 0,
        "arri-logc": 1,
        "arri-logc2-rec709": 2,
        "sony-slog": 3,
        "sony-slog2": 4,
        "canon-clog": 5,
        "canon-clog3": 6,
        "red-log": 7,
        "red-log3g10": 8,
        "panasonic-vlog": 9,
        "fuji-flog": 10,
        "dji-dlog": 11,
      };
      r.inputLut = lutMap[p.basicCorrection?.inputLut ?? "none"] || 0;

      // Color wheels (shadows, midtones, highlights)
      r.shadowsR = wheels.shadows?.r || 0;
      r.shadowsG = wheels.shadows?.g || 0;
      r.shadowsB = wheels.shadows?.b || 0;
      r.midtonesR = wheels.midtones?.r || 0;
      r.midtonesG = wheels.midtones?.g || 0;
      r.midtonesB = wheels.midtones?.b || 0;
      r.highlightsR = wheels.highlights?.r || 0;
      r.highlightsG = wheels.highlights?.g || 0;
      r.highlightsB = wheels.highlights?.b || 0;
      
      // Creative - support BOTH nested and flattened param paths
      r.vibrance = creative.vibrance ?? (p["creative.adjustments.vibrance"] as number | undefined) ?? 0;
      r.sharpen = Number(creative.sharpen ?? (p["creative.adjustments.sharpen"] as number | undefined) ?? 0);
      r.fadedFilm = creative.fadedFilm ?? (p["creative.adjustments.fadedFilm"] as number | undefined) ?? 0;
      r.creativeSaturation = Number(creative.saturation ?? (p["creative.adjustments.saturation"] as number | undefined) ?? 100);
      
      // Shadow and Highlight tint - check nested object first (not flat keys)
      const creativeObj = paramsView(p.creative);
      const shadowTintR = creativeObj.shadowTint?.r ?? (p["creative.shadowTint.r"] as number | undefined) ?? 0;
      const shadowTintG = creativeObj.shadowTint?.g ?? (p["creative.shadowTint.g"] as number | undefined) ?? 0;
      const shadowTintB = creativeObj.shadowTint?.b ?? (p["creative.shadowTint.b"] as number | undefined) ?? 0;
      const highlightTintR = creativeObj.highlightTint?.r ?? (p["creative.highlightTint.r"] as number | undefined) ?? 0;
      const highlightTintG = creativeObj.highlightTint?.g ?? (p["creative.highlightTint.g"] as number | undefined) ?? 0;
      const highlightTintB = creativeObj.highlightTint?.b ?? (p["creative.highlightTint.b"] as number | undefined) ?? 0;
      
      r.shadowTintR = shadowTintR;
      r.shadowTintG = shadowTintG;
      r.shadowTintB = shadowTintB;
      r.highlightTintR = highlightTintR;
      r.highlightTintG = highlightTintG;
      r.highlightTintB = highlightTintB;
      r.tintBalance = creativeObj.tintBalance ?? (p["creative.tintBalance"] as number | undefined) ?? 0;
      
// RGB Curves - read from points array
      const curves = paramsView(p.curves);
      const rgbCurves = paramsView(curves.rgbCurves);
      
      // Helper to calculate curve influence based on points
      // TRUE RGB curves (locked decision): per-channel piecewise-linear
      // through the actual control points. Points arrive in 0..255 UI space;
      // normalize to 0..1, sort by x, cap 8 per channel (matches the native
      // WGSL/CPU contract exactly).
      const normCurve = (points: {x?: number; y?: number}[] | undefined) => {
        if (!points || !Array.isArray(points) || points.length === 0) return [] as { x: number; y: number }[];
        return points
          .filter(p => p && typeof p === "object" && p.x !== undefined && p.y !== undefined)
          .map(p => ({ x: (p.x ?? 0) / 255, y: (p.y ?? 128) / 255 }))
          .sort((a, b) => a.x - b.x)
          .slice(0, 8);
      };
      const mcPts = normCurve(rgbCurves.master?.points);
      const rcPts = normCurve(rgbCurves.red?.points);
      const gcPts = normCurve(rgbCurves.green?.points);
      const bcPts = normCurve(rgbCurves.blue?.points);
      r.rgbCurveCounts = [mcPts.length, rcPts.length, gcPts.length, bcPts.length];
      r.rgbCurvePts = [mcPts, rcPts, gcPts, bcPts];
      
      // Hue vs Saturation Curves - extract points from all 5 curve types
      // 0: hueVsSat, 1: hueVsHue, 2: hueVsLuma, 3: lumaVsSat, 4: satVsSat
      const hueSatCurvePoints: { x: number; y: number }[][] = [[], [], [], [], []];
      const hueSatCurves = curves.hueSatCurves;
      
      // FIX: Compute whether curves actually deviate from neutral (y=128)
      // Only trigger grading pipeline if curves have real modifications
      let hueSatCurvesActive = 0;

      if (hueSatCurves?.enabled) {
        const curveKeys = ['hueVsSat', 'hueVsHue', 'hueVsLuma', 'lumaVsSat', 'satVsSat'];

        for (let curveIdx = 0; curveIdx < 5; curveIdx++) {
          const key = curveKeys[curveIdx] as keyof typeof hueSatCurves;
          const curveData = (hueSatCurves as any)[key];

          if (curveData && curveData.points && Array.isArray(curveData.points)) {
            const points = curveData.points as { x?: number; y?: number }[];
            // FIX: Mark active if ANY points exist (not just non-neutral).
            // A 3-point kernel at y=128 has all-neutral points, but the curve
            // still needs processing. Without this, the entire grading pipeline
            // (temperature, tint, exposure, etc.) gets skipped.
            if (points.length > 0) hueSatCurvesActive = 1;
            
            // Sort points by x coordinate for proper interpolation
            const sortedPoints = [...points]
              .filter(p => p.x !== undefined && p.y !== undefined)
              .sort((a, b) => (a.x ?? 0) - (b.x ?? 0));
            
            hueSatCurvePoints[curveIdx] = sortedPoints.map(p => ({
              x: p.x ?? 0,
              y: p.y ?? 128
            }));
          }
        }
      }
      
      r.hueSatCurvePoints = hueSatCurvePoints;
      r.hueSatCurvesActive = hueSatCurvesActive;
      
      // FIX: Compute per-curve active flag for Hue vs Luma specifically
      // Mark active if points exist (same logic as hueSatCurvesActive)
      let hueVsLumaActive = 0;
      if (hueSatCurvePoints[2] && hueSatCurvePoints[2].length > 0) {
        hueVsLumaActive = 1;
      }
      r.hueVsLumaActive = hueVsLumaActive;
      
      // HSL Secondary — the panel's checkbox displays `true` as the fallback
      // and only persists on explicit toggle, so absent means enabled (the
      // panel convention `enabled !== false`, see color-grading-pipeline).
      r.hslEnabled = hsl.enabled !== false ? 1 : 0;
      r.hslHueMin = hsl.selector?.hueRange?.min ?? 0;
      r.hslHueMax = hsl.selector?.hueRange?.max ?? 360;
      r.hslSatMin = hsl.selector?.saturationRange?.min ?? 0;
      r.hslSatMax = hsl.selector?.saturationRange?.max ?? 100;
      r.hslLumMin = hsl.selector?.lumaRange?.min ?? 0;
      r.hslLumMax = hsl.selector?.lumaRange?.max ?? 100;
      r.hslColorR = hslCorr.color?.r ?? 0;
      r.hslColorG = hslCorr.color?.g ?? 0;
      r.hslColorB = hslCorr.color?.b ?? 0;
      r.hslSaturation = hslCorr.saturation ?? 0;
      r.hslContrast = hslCorr.contrast ?? 0;
      r.hslTemperature = hslCorr.temperature ?? 0;
      r.hslTint = hslCorr.tint ?? 0;
      r.hslSharpen = hslCorr.sharpen ?? 0;
      // Default the mask preview to ON and Gray if the stored params
      // are missing those fields. Old saves / legacy defaults had
      // showMask=false which made the entire HSL block look broken
      // because the user never saw a mask. The HSL defaults file
      // also defaults to true, so this is just defense-in-depth.
      const gShowMask = hslCorr.showMask === undefined ? true : !!hslCorr.showMask;
      const gColorOrGray = hslCorr.colorOrGray === "colored" ? 2 : hslCorr.colorOrGray === "gray" ? 1 : 1;
      r.hslShowMask = gShowMask ? 1 : 0;
      r.hslColorOrGray = gColorOrGray;
      r.hslInvert = hslCorr.invertMask ? 1 : 0;
      r.hslShowMaskOpacity = 1.0;
      r.hslDenoise = hsl.refine?.denoise ?? 0;
      r.hslBlur = hsl.refine?.blur ?? 0;
      // Feather is a percentage of the key range width. The default (2) is
      // the value the shader used to hard-code, so the shipped look is
      // unchanged; old saves without the field fall back to the same number.
      r.hslFeather = hsl.refine?.feather ?? 2;
      // The Colored preview tints the mask with the actual Set key
      // colour (or the most recent Add colour as a fallback).
      // We parse the CSS hex string once on the JS side so the
      // shader can read it as a plain vec3 in linear space.
      const gKeyHex: string = (hsl.key?.setColor as string) || (hsl.key?.addColors?.[0] as string) || "";
      const gKeyRgb = parseHexColor(gKeyHex);
      r.hslKeyColorR = gKeyRgb.r;
      r.hslKeyColorG = gKeyRgb.g;
      r.hslKeyColorB = gKeyRgb.b;
      
      // Vignette — same panel convention: `enabled !== false` means enabled.
      // The checkbox fallback shows true but never persists until toggled,
      // so absent must not disable the section.
      r.vignetteEnabled = vignette.enabled !== false ? 1 : 0;
      r.vignetteAmount = vignette.amount || 0;
      r.vignetteMidpoint = vignette.midpoint || 50;
      r.vignetteRoundness = vignette.roundness || 0;
      r.vignetteFeather = vignette.feather || 50;
      r.vignetteInvert = vignette.invert || false;
  } else if (e.kind === "asc-cdl") {
      // Enable ASC CDL grading whenever the effect is active
      // Default params (sat=1, slopes=1, offsets=0, powers=1) produce identity transform = no visual change
      // This ensures the grading pipeline activates correctly when ASC CDL is applied
      r.asccdlEnabled = e.enabled ? 1 : 0;
      
      // Neutralize lumetri saturation (r.sat) so it doesn't desaturate
      // when ASC CDL is applied without Lumetri - lumetri sat runs BEFORE ASC CDL
      r.sat = 100;
      
      // Use explicit defaults - if ANY param is 0 or undefined, use safe default
      r.asccdlSlopeR = (p.slopeR !== undefined && p.slopeR !== 0) ? (p.slopeR as number) : 1.0;
      r.asccdlSlopeG = (p.slopeG !== undefined && p.slopeG !== 0) ? (p.slopeG as number) : 1.0;
      r.asccdlSlopeB = (p.slopeB !== undefined && p.slopeB !== 0) ? (p.slopeB as number) : 1.0;
      r.asccdlOffsetR = (p.offsetR as number | null | undefined) ?? 0;
      r.asccdlOffsetG = (p.offsetG as number | null | undefined) ?? 0;
      r.asccdlOffsetB = (p.offsetB as number | null | undefined) ?? 0;
      r.asccdlPowerR = (p.powerR !== undefined && p.powerR !== 0) ? (p.powerR as number) : 1.0;
      r.asccdlPowerG = (p.powerG !== undefined && p.powerG !== 0) ? (p.powerG as number) : 1.0;
      r.asccdlPowerB = (p.powerB !== undefined && p.powerB !== 0) ? (p.powerB as number) : 1.0;
      
      // Saturation: ensure minimum of 0.01 to prevent complete desaturation
      r.asccdlSaturation = (p.saturation !== undefined && p.saturation !== null) 
        ? Math.max(p.saturation as number, 0.01) 
        : 1.0;
      
      // Compile ASC CDL masks. `effectMasks` is canonical; `cdlMasks` is the
      // legacy key kept as a fallback for pre-migration projects.
      const cdlMasks = ((p.effectMasks ?? p.cdlMasks) as { masks: any[]; activeMaskId: string | null } | undefined);
      // A stack containing a matte entry is rasterized by the DOM mask surface
      // (`MaskedAbsoluteFill`). Compile no shader masks for it: a matte has no
      // geometry the shader could evaluate, and mixing the two would apply the
      // remaining geometry twice.
      const hasMatteMask = !!cdlMasks?.masks?.some((m) => !!m.matteSetId);
      if (cdlMasks?.masks?.length && !hasMatteMask) {
        r.asccdlMaskCount = cdlMasks.masks.length;
        r.asccdlMaskEnabled = [];
        r.asccdlMaskType = [];
        r.asccdlMaskCenterX = [];
        r.asccdlMaskCenterY = [];
        r.asccdlMaskRadiusX = [];
        r.asccdlMaskRadiusY = [];
        r.asccdlMaskWidth = [];
        r.asccdlMaskHeight = [];
        r.asccdlMaskFeather = [];
        r.asccdlMaskOpacity = [];
        r.asccdlMaskExpansion = [];
        r.asccdlMaskInverted = [];
        r.asccdlMaskPoints = [];
        
        for (const m of cdlMasks.masks) {
          r.asccdlMaskEnabled.push(m.enabled !== false);
          r.asccdlMaskType.push(m.type || "rectangle");
          r.asccdlMaskCenterX.push(m.centerX ?? 50);
          r.asccdlMaskCenterY.push(m.centerY ?? 50);
          r.asccdlMaskRadiusX.push(m.radiusX ?? 25);
          r.asccdlMaskRadiusY.push(m.radiusY ?? 25);
          r.asccdlMaskWidth.push(m.width ?? 50);
          r.asccdlMaskHeight.push(m.height ?? 50);
          r.asccdlMaskFeather.push(m.feather ?? 0);
          r.asccdlMaskOpacity.push(m.opacity ?? 100);
          r.asccdlMaskExpansion.push(m.expansion ?? 0);
          r.asccdlMaskInverted.push(m.inverted ?? false);
          r.asccdlMaskPoints.push(m.points || []);
        }
      } else {
        r.asccdlMaskCount = 0;
      }
    } else if (e.kind === "brightness") {
      r.brightness = ((p.brightness as number | null | undefined) ?? 100) / 100;
    } else if (e.kind === "contrast") {
      r.contrast = ((p.contrast as number | null | undefined) ?? 100) / 100;
    } else if (e.kind === "saturation") {
      r.saturation = ((p.saturation as number | null | undefined) ?? 100) / 100;
    } else if (e.kind === "color-balance") {
      // Color Balance (RGB) - three-way color balance with shadows/midtones/highlights
      // Slider range: -100 to +100, normalized to -1.0 to +1.0
      const COLOR_BALANCE_SCALE = 1.0;
      r.colorBalanceShadowR = ((p.shadowRed as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceShadowG = ((p.shadowGreen as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceShadowB = ((p.shadowBlue as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceMidtoneR = ((p.midtoneRed as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceMidtoneG = ((p.midtoneGreen as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceMidtoneB = ((p.midtoneBlue as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceHighlightR = ((p.highlightRed as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceHighlightG = ((p.highlightGreen as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalanceHighlightB = ((p.highlightBlue as number | undefined) || 0) / 100 * COLOR_BALANCE_SCALE;
      r.colorBalancePreserveLuma = p.preserveLuminosity !== false;
      // View mode: 0=color, 1=monochrome, 2=highContrast
      const viewModeMap: Record<string, number> = { color: 0, monochrome: 1, highContrast: 2 };
      r.colorBalanceViewMode = viewModeMap[p.viewMode as string] ?? 0;
      // High Contrast settings
      r.highContrastThreshold = ((p.highContrastThreshold as number | null | undefined) ?? 50);
      r.highContrastSoftness = ((p.highContrastSoftness as number | null | undefined) ?? 20);
    } else if (e.kind === "tint") {
      // Tint: luminance-driven two-color interpolation
      const mapBlack = (p.mapBlack as string) ?? "#000000";
      const mapWhite = (p.mapWhite as string) ?? "#ffffff";
      const amount = ((p.tintAmount as number) ?? 100) / 100;
      // Parse hex to normalized RGB (0..1)
      const parseHex = (hex: string) => {
        const h = hex.replace("#", "");
        return [
          parseInt(h.slice(0, 2), 16) / 255,
          parseInt(h.slice(2, 4), 16) / 255,
          parseInt(h.slice(4, 6), 16) / 255,
        ];
      };
      r.tintEnabled = 1;
      r.tintBlack = parseHex(mapBlack);
      r.tintWhite = parseHex(mapWhite);
      r.tintAmount = Math.max(0, Math.min(1, amount));
    } else if (e.kind === "extract") {
      // Extract: luminance-threshold masking
      r.extractEnabled = 1;
      r.extractBlack = (p.blackInput as number) ?? 0;
      r.extractWhite = (p.whiteInput as number) ?? 255;
      r.extractSoftness = (p.softness as number) ?? 0;
      r.extractInvert = (p.invert as boolean) ? 1 : 0;
    } else if (e.kind === "sharpen") {
      // Standalone Sharpen: Laplacian kernel
      r.standaloneSharpenEnabled = 1;
      r.standaloneSharpenAmount = Math.max(0, Math.min(100, (p.sharpenAmount as number) ?? 0));
    } else if (e.kind === "camera-blur") {
      r.cameraBlurEnabled = 1;
      r.cameraBlurPercent = Math.max(0, Math.min(100, (p.blurPercent as number) ?? 0));
    } else if (e.kind === "gaussian-blur") {
      r.gaussianBlurEnabled = 1;
      r.gaussianBlurRadius = Math.max(0, Math.min(100, (p.bluriness as number) ?? 0));
      // Map dimensions: "both" -> 0, "horizontal" -> 1, "vertical" -> 2
      const dims = (p.dimensions as string) ?? "both";
      r.gaussianBlurDimensions = dims === "horizontal" ? 1 : dims === "vertical" ? 2 : 0;
      // Repeat edge pixels: clamp UV to [0,1] when enabled
      r.gaussianBlurRepeatEdge = (p.repeatEdgePixels as boolean) !== false ? 1 : 0;
      console.log("[GaussianBlur] params:", { bluriness: p.bluriness, dimensions: dims, repeatEdgePixels: p.repeatEdgePixels, uniforms: { radius: r.gaussianBlurRadius, dims: r.gaussianBlurDimensions, repeat: r.gaussianBlurRepeatEdge } });
    } else if (e.kind === "directional-blur") {
      r.directionalBlurEnabled = 1;
      r.directionalBlurAngle = (p.angle as number) ?? 0;
      r.directionalBlurLength = Math.max(0, Math.min(200, (p.blurLength as number) ?? 10));
    } else if (e.kind === "reduce-interlace-flicker") {
      r.reduceFlickerEnabled = 1;
      r.reduceFlickerSoftness = Math.max(0, Math.min(100, (p.softness as number) ?? 0));
    } else if (e.kind === "unsharp-mask") {
      r.unsharpMaskEnabled = 1;
      r.unsharpMaskAmount = Math.max(0, Math.min(500, (p.amount as number) ?? 0));
      r.unsharpMaskRadius = Math.max(0.1, Math.min(500, (p.radius as number) ?? 1.0));
      r.unsharpMaskThreshold = Math.max(0, Math.min(255, (p.threshold as number) ?? 0));
    } else if (e.kind === "lighting-effects") {
      r.lightingEnabled = 1;
      r.lightingIntensity = Math.max(0, Math.min(300, (p.intensity as number) ?? 100));
      r.lightingAmbient = Math.max(0, Math.min(100, (p.ambientLight as number) ?? 30));
      const lightType = (p.lightType as string) ?? "spot";
      r.lightingType = lightType === "directional" ? 1 : lightType === "omni" ? 2 : 0;
      // Light color arrives as a hex string ("#rrggbb").
      const lightHex = String((p.lightColor as string) ?? "#ffffff").replace("#", "");
      if (/^[0-9a-fA-F]{6}$/.test(lightHex)) {
        r.lightingColorR = parseInt(lightHex.slice(0, 2), 16) / 255;
        r.lightingColorG = parseInt(lightHex.slice(2, 4), 16) / 255;
        r.lightingColorB = parseInt(lightHex.slice(4, 6), 16) / 255;
      }
  }

  return r;
}

/** Per-instance pass list in authored stack order. This is what the render
 *  loop consumes: one entry -> one full-screen pass. */
export function getEffectPasses(
  effects: GpuVideoWrapperProps["effects"],
): EffectPassUniforms[] {
  if (!effects?.length) return [];
  const passes: EffectPassUniforms[] = [];
  for (const e of effects) {
    if (!e.enabled) continue;
    if (!GPU_EFFECT_KINDS.has(e.kind)) continue;
    passes.push(getOneEffectUniforms(e));
  }
  return passes;
}

export function getEffectUniforms(
  effects: GpuVideoWrapperProps["effects"],
  globalGrading?: GpuVideoWrapperProps["globalGrading"]
) {
  const r = makeBaseEffectUniforms();
  // The per-instance passes travel alongside the frame-global uniforms; the
  // render loop applies each pass in order. See getEffectPasses.
  const passes = getEffectPasses(effects);

  // Global grading uniforms
  if (globalGrading?.enabled) {
    const p = globalGrading.params || {};
    const wb = (p as any).whiteBalance || {};
    const light = (p as any).light || {};
    const wheels = (p as any).colorWheelsAndMatch || {};
    const vig = (p as any).vignette || {};
    const adj = (p as any).adjustments || {};
    const tint = (p as any).tint || {};
    const shadowTint = tint.shadowTint || {};
    const highlightTint = tint.highlightTint || {};
    const rgbCurves = (p as any).rgbCurves || {};
    const key = (p as any).key || {};
    const hsl = key.hsl || {};
    const correction = (p as any).correction || {};
    const correctionColor = correction.color || {};

    r.globalEnabled = 1;
    r.globalTemperature = wb.temperature ?? 0;
    r.globalTint = wb.tint ?? 0;
    r.globalSaturation = (wb.saturation ?? 100) / 100;
    r.globalExposure = light.exposure ?? 0;
    r.globalContrast = (light.contrast ?? 0) / 100;
    r.globalHighlights = (light.highlights ?? 0) / 100;
    r.globalShadows = (light.shadows ?? 0) / 100;
    r.globalWhites = (light.whites ?? 0) / 100;
    r.globalBlacks = (light.blacks ?? 0) / 100;
    r.globalShadowsR = wheels.shadows?.r ?? 0;
    r.globalShadowsG = wheels.shadows?.g ?? 0;
    r.globalShadowsB = wheels.shadows?.b ?? 0;
    r.globalMidtonesR = wheels.midtones?.r ?? 0;
    r.globalMidtonesG = wheels.midtones?.g ?? 0;
    r.globalMidtonesB = wheels.midtones?.b ?? 0;
    r.globalHighlightsR = wheels.highlights?.r ?? 0;
    r.globalHighlightsG = wheels.highlights?.g ?? 0;
    r.globalHighlightsB = wheels.highlights?.b ?? 0;
    r.globalVigAmount = vig.amount ?? 0;
    r.globalVigMidpoint = vig.midpoint ?? 50;
    r.globalVigRoundness = vig.roundness ?? 0;
    r.globalVigFeather = vig.feather ?? 50;
    r.globalVigInvert = vig.invert ? 1 : 0;

    // Creative
    r.globalCreativeSaturation = adj.saturation ?? 100;
    r.globalVibrance = adj.vibrance ?? 0;
    r.globalFadedFilm = adj.fadedFilm ?? 0;
    r.globalSharpen = adj.sharpen ?? 0;
    r.globalShadowTintR = shadowTint.r ?? 0;
    r.globalShadowTintG = shadowTint.g ?? 0;
    r.globalShadowTintB = shadowTint.b ?? 0;
    r.globalHighlightTintR = highlightTint.r ?? 0;
    r.globalHighlightTintG = highlightTint.g ?? 0;
    r.globalHighlightTintB = highlightTint.b ?? 0;
    r.globalTintBalance = tint.balance ?? 0;

    // RGB Curves (convert point arrays to scalar strength)
    const getCurveScalar = (points: unknown): number => {
      if (!Array.isArray(points) || points.length < 2) return 0;
      let sumOffset = 0;
      for (const pt of points) {
        if (typeof pt === "object" && pt && "x" in pt && "y" in pt) {
          sumOffset += ((pt as {x: number; y: number}).y - (pt as {x: number; y: number}).x);
        }
      }
      return (-sumOffset / points.length) * 0.8;
    };
    r.globalRgbCurveMaster = getCurveScalar(rgbCurves.master);
    r.globalRgbCurveRed = getCurveScalar(rgbCurves.red);
    r.globalRgbCurveGreen = getCurveScalar(rgbCurves.green);
    r.globalRgbCurveBlue = getCurveScalar(rgbCurves.blue);

    // HSL Secondary
    r.globalHslH = hsl.h ?? 0;
    r.globalHslS = hsl.s ?? 50;
    r.globalHslL = hsl.l ?? 50;
    r.globalCorrectionR = correctionColor.r ?? 0;
    r.globalCorrectionG = correctionColor.g ?? 0;
    r.globalCorrectionB = correctionColor.b ?? 0;
    r.globalCorrectionTemp = correction.temperature ?? 0;
    r.globalCorrectionTint = correction.tint ?? 0;
    r.globalCorrectionContrast = correction.contrast ?? 0;
    r.globalCorrectionSat = correction.saturation ?? 0;
  }

  return { ...r, passes, effectCount: passes.length };
}

// ============================================
// MULTI-PASS EFFECT CHAIN HELPERS
// ============================================

/** Shader `u_passKind` values. MUST stay in sync with the GLSL comment block
 *  above `uniform float u_passKind;` and with `PASS_KIND_NAMES` below. */
export const PASS_KIND: Record<string, number> = {
  "lumetri-color": 0,
  "asc-cdl": 1,
  "brightness": 2,
  "contrast": 3,
  "saturation": 4,
  "gaussian-blur": 5,
  "reduce-interlace-flicker": 6,
  "unsharp-mask": 7,
  "color-balance": 8,
  "tint": 9,
  "extract": 10,
  "sharpen": 11,
  "camera-blur": 12,
  "directional-blur": 13,
  "lighting-effects": 14,
};

/** Compile-time gate for the per-kind effect program. Each effect kind is built
 *  into its own WebGL program with exactly one arm active (via `#ifdef
 *  EFFECT_<NAME>` in the fragment shader). This avoids the D3D11/ANGLE link
 *  failure that the old single mega-program hit: a program containing all 15
 *  dynamic `if (kX …)` arms exceeded the translator's complexity budget and
 *  failed to link with an empty info log, non-deterministically. */
export const EFFECT_DEFINE: Record<string, string> = {
  "lumetri-color": "#define EFFECT_LUMETRI\n",
  "asc-cdl": "#define EFFECT_ASCCDL\n",
  "brightness": "#define EFFECT_BRIGHTNESS\n",
  "contrast": "#define EFFECT_CONTRAST\n",
  "saturation": "#define EFFECT_SATURATION\n",
  "color-balance": "#define EFFECT_COLORBAL\n",
  "tint": "#define EFFECT_TINT\n",
  "extract": "#define EFFECT_EXTRACT\n",
  "sharpen": "#define EFFECT_SHARPEN\n",
  "camera-blur": "#define EFFECT_CAMBLUR\n",
  "gaussian-blur": "#define EFFECT_GAUSSIAN\n",
  "directional-blur": "#define EFFECT_DIRBLUR\n",
  "reduce-interlace-flicker": "#define EFFECT_REDUCEFLK\n",
  "unsharp-mask": "#define EFFECT_UNSHARP\n",
  "lighting-effects": "#define EFFECT_LIGHTING\n",
};

export function passKindIndex(kind: string): number {
  return PASS_KIND[kind] ?? -1;
}

/**
 * The vertical-flip decision for a given effect-chain pass.
 *
 * The flip compensates the DOM-source upload ONLY. The DOM video is uploaded
 * with `UNPACK_FLIP_Y_WEBGL` at its default (false), so its top row lands at
 * texture `v = 0`; a ping-pong FBO, by contrast, is written through this same
 * vertex shader, so its rows are already stored pre-flipped and need no further
 * correction. Pass 0 is the only pass that samples the raw DOM source (every
 * later pass samples a chain target), so the flip must be `1` exactly there and
 * `0` everywhere else.
 *
 * Baking the flip as a constant applied every pass made orientation alternate
 * with the effect count — one effect looked right, adding a second turned the
 * clip upside down, a third turned it back. This helper is the single source
 * of truth for that decision so the contract is unit-testable
 * (`effect-chain-flip-parity.test.ts`) without a GL context.
 */
export function flipYForPass(passIndex: number): 0 | 1 {
  return passIndex === 0 ? 1 : 0;
}

/**
 * Flip decision keyed on EXECUTED passes, not loop iterations.
 *
 * The render loop below skips passes whose program failed to build. The old
 * code keyed the flip (and the ping-pong advance) on the loop index `i`,
 * so a skipped pass shifted parity for every later pass AND advanced the
 * ping-pong targets onto an unwritten framebuffer — the next pass then
 * sampled garbage with the wrong orientation. With 2+ effects this reads
 * exactly as "adding effect N flips the video".
 *
 * `executedIndex` counts only passes that actually drew (pass 0 samples the
 * DOM source and owns the one flip; every later executed pass samples a
 * chain FBO and must not re-flip). Equivalent to `flipYForPass` when no
 * pass is skipped, and testable without a GL context.
 */
export function flipYForExecutedPass(executedIndex: number): 0 | 1 {
  return executedIndex === 0 ? 1 : 0;
}


