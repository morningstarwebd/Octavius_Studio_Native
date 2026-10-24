import type { ChainTarget } from "./types";
import type { EffectPassUniforms } from "./uniforms";
import { passKindIndex, getEffectUniforms } from "./uniforms";

export function uploadEffectPassUniforms(
  gl: WebGLRenderingContext,
  loc: (name: string) => WebGLUniformLocation | null,
  p: EffectPassUniforms,
): void {
  const f = (name: string, v: number) => gl.uniform1f(loc(name), v);
  const i = (name: string, v: number) => gl.uniform1i(loc(name), v);

  // Standalone factors (always uploaded: a non-matching arm simply never reads them)
  f("u_brightness", p.brightness);
  f("u_contrast", p.contrast);
  f("u_saturation", p.saturation);

  // Lumetri
  f("u_inputLut", p.inputLut);
  f("u_lumetriTemperature", p.temp);
  f("u_lumetriTint", p.tint);
  f("u_lumetriSaturation", p.sat);
  f("u_lumetriExposure", p.exp);
  f("u_lumetriContrast", p.con);
  f("u_lumetriHighlights", p.high);
  f("u_lumetriShadows", p.shadow);
  f("u_lumetriWhites", p.white);
  f("u_lumetriBlacks", p.black);
  f("u_shadowsR", p.shadowsR); f("u_shadowsG", p.shadowsG); f("u_shadowsB", p.shadowsB);
  f("u_midtonesR", p.midtonesR); f("u_midtonesG", p.midtonesG); f("u_midtonesB", p.midtonesB);
  f("u_highlightsR", p.highlightsR); f("u_highlightsG", p.highlightsG); f("u_highlightsB", p.highlightsB);
  f("u_shadowTintR", p.shadowTintR); f("u_shadowTintG", p.shadowTintG); f("u_shadowTintB", p.shadowTintB);
  f("u_highlightTintR", p.highlightTintR); f("u_highlightTintG", p.highlightTintG); f("u_highlightTintB", p.highlightTintB);
  f("u_tintBalance", p.tintBalance);
  f("u_vibrance", p.vibrance);
  f("u_sharpen", p.sharpen);
  f("u_fadedFilm", p.fadedFilm);
  f("u_creativeSaturation", p.creativeSaturation);

  // RGB curves
  const rc = p.rgbCurveCounts || [0, 0, 0, 0];
  gl.uniform4f(loc("u_rgbCurveCounts"), rc[0] || 0, rc[1] || 0, rc[2] || 0, rc[3] || 0);
  const rcPts = p.rgbCurvePts || [[], [], [], []];
  for (let ch = 0; ch < 4; ch++) {
    const pts = rcPts[ch] || [];
    for (let k = 0; k < 4; k++) {
      const p0 = pts[k * 2] || { x: 0, y: 0 };
      const p1 = pts[k * 2 + 1] || { x: 0, y: 0 };
      gl.uniform4f(loc(`u_rgbCurvePts[${ch * 4 + k}]`), p0.x, p0.y, p1.x, p1.y);
    }
  }

  // Hue/sat curves
  const curvePoints = p.hueSatCurvePoints || [[], [], [], [], []];
  const curveNames = ["u_hueVsSat", "u_hueVsHue", "u_hueVsLuma", "u_lumaVsSat", "u_satVsSat"];
  const curveCountNames = ["u_hueVsSatCount", "u_hueVsHueCount", "u_hueVsLumaCount", "u_lumaVsSatCount", "u_satVsSatCount"];
  for (let c = 0; c < 5; c++) {
    const pts = curvePoints[c] || [];
    i(curveCountNames[c], pts.length);
    for (let k = 0; k < 10; k++) {
      if (k < pts.length) {
        gl.uniform3f(loc(`${curveNames[c]}Points[${k}]`), pts[k].x, pts[k].y, 0);
      } else {
        gl.uniform3f(loc(`${curveNames[c]}Points[${k}]`), 0, 0, 0);
      }
    }
  }
  i("u_hueSatCurvesActive", p.hueSatCurvesActive || 0);
  i("u_hueVsLumaActive", p.hueVsLumaActive || 0);

  // HSL Secondary
  f("u_hslEnabled", p.hslEnabled);
  f("u_hslHueMin", p.hslHueMin); f("u_hslHueMax", p.hslHueMax);
  f("u_hslSatMin", p.hslSatMin); f("u_hslSatMax", p.hslSatMax);
  f("u_hslLumMin", p.hslLumMin); f("u_hslLumMax", p.hslLumMax);
  f("u_hslColorR", p.hslColorR); f("u_hslColorG", p.hslColorG); f("u_hslColorB", p.hslColorB);
  f("u_hslSaturation", p.hslSaturation); f("u_hslContrast", p.hslContrast);
  f("u_hslTemperature", p.hslTemperature); f("u_hslTint", p.hslTint);
  f("u_hslSharpen", p.hslSharpen); f("u_hslShowMask", p.hslShowMask);
  f("u_hslColorOrGray", p.hslColorOrGray);
  gl.uniform3f(loc("u_hslKeyColor"), p.hslKeyColorR, p.hslKeyColorG, p.hslKeyColorB);
  f("u_hslInvert", p.hslInvert); f("u_hslShowMaskOpacity", p.hslShowMaskOpacity);
  f("u_hslDenoise", p.hslDenoise); f("u_hslBlur", p.hslBlur);
  f("u_hslFeather", p.hslFeather);

  // Vignette
  f("u_vignetteEnabled", p.vignetteEnabled);
  f("u_vignetteAmount", p.vignetteAmount);
  f("u_vignetteMidpoint", p.vignetteMidpoint);
  f("u_vignetteRoundness", p.vignetteRoundness);
  f("u_vignetteFeather", p.vignetteFeather);
  f("u_vignetteInvert", p.vignetteInvert ? 1.0 : 0.0);

  // ASC CDL
  f("u_asccdlEnabled", p.asccdlEnabled ? 1.0 : 0.0);
  f("u_asccdlSlopeR", p.asccdlSlopeR); f("u_asccdlSlopeG", p.asccdlSlopeG); f("u_asccdlSlopeB", p.asccdlSlopeB);
  f("u_asccdlOffsetR", p.asccdlOffsetR); f("u_asccdlOffsetG", p.asccdlOffsetG); f("u_asccdlOffsetB", p.asccdlOffsetB);
  f("u_asccdlPowerR", p.asccdlPowerR); f("u_asccdlPowerG", p.asccdlPowerG); f("u_asccdlPowerB", p.asccdlPowerB);
  f("u_asccdlSaturation", p.asccdlSaturation);
  i("u_asccdlMaskCount", p.asccdlMaskCount);
  for (let k = 0; k < 8; k++) {
    f(`u_asccdlMaskEnabled[${k}]`, p.asccdlMaskEnabled[k] ? 1.0 : 0.0);
    const mt = p.asccdlMaskType[k];
    f(`u_asccdlMaskType[${k}]`, mt === "oval" ? 1 : mt === "polygon" ? 2 : 0);
    f(`u_asccdlMaskCenterX[${k}]`, p.asccdlMaskCenterX[k] ?? 50);
    f(`u_asccdlMaskCenterY[${k}]`, p.asccdlMaskCenterY[k] ?? 50);
    f(`u_asccdlMaskRadiusX[${k}]`, p.asccdlMaskRadiusX[k] ?? 25);
    f(`u_asccdlMaskRadiusY[${k}]`, p.asccdlMaskRadiusY[k] ?? 25);
    f(`u_asccdlMaskWidth[${k}]`, p.asccdlMaskWidth[k] ?? 50);
    f(`u_asccdlMaskHeight[${k}]`, p.asccdlMaskHeight[k] ?? 50);
    f(`u_asccdlMaskFeather[${k}]`, p.asccdlMaskFeather[k] ?? 0);
    f(`u_asccdlMaskOpacity[${k}]`, p.asccdlMaskOpacity[k] ?? 100);
    f(`u_asccdlMaskExpansion[${k}]`, p.asccdlMaskExpansion[k] ?? 0);
    f(`u_asccdlMaskInverted[${k}]`, p.asccdlMaskInverted[k] ? 1.0 : 0.0);
  }

  // Color balance
  f("u_colorBalanceShadowR", p.colorBalanceShadowR); f("u_colorBalanceShadowG", p.colorBalanceShadowG); f("u_colorBalanceShadowB", p.colorBalanceShadowB);
  f("u_colorBalanceMidtoneR", p.colorBalanceMidtoneR); f("u_colorBalanceMidtoneG", p.colorBalanceMidtoneG); f("u_colorBalanceMidtoneB", p.colorBalanceMidtoneB);
  f("u_colorBalanceHighlightR", p.colorBalanceHighlightR); f("u_colorBalanceHighlightG", p.colorBalanceHighlightG); f("u_colorBalanceHighlightB", p.colorBalanceHighlightB);
  f("u_colorBalancePreserveLuma", p.colorBalancePreserveLuma ? 1.0 : 0.0);
  i("u_colorBalanceViewMode", p.colorBalanceViewMode);
  f("u_highContrastThreshold", p.highContrastThreshold);
  f("u_highContrastSoftness", p.highContrastSoftness);

  // Tint / extract / blurs / masks / lighting
  f("u_tintEnabled", p.tintEnabled);
  gl.uniform3fv(loc("u_tintBlack"), p.tintBlack);
  gl.uniform3fv(loc("u_tintWhite"), p.tintWhite);
  f("u_tintAmount", p.tintAmount);
  f("u_extractEnabled", p.extractEnabled);
  f("u_extractBlack", p.extractBlack); f("u_extractWhite", p.extractWhite);
  f("u_extractSoftness", p.extractSoftness); f("u_extractInvert", p.extractInvert);
  f("u_cameraBlurEnabled", p.cameraBlurEnabled); f("u_cameraBlurPercent", p.cameraBlurPercent);
  f("u_gaussianBlurEnabled", p.gaussianBlurEnabled); f("u_gaussianBlurRadius", p.gaussianBlurRadius);
  f("u_gaussianBlurDimensions", p.gaussianBlurDimensions); f("u_gaussianBlurRepeatEdge", p.gaussianBlurRepeatEdge);
  f("u_directionalBlurEnabled", p.directionalBlurEnabled); f("u_directionalBlurAngle", p.directionalBlurAngle);
  f("u_directionalBlurLength", p.directionalBlurLength);
  f("u_reduceFlickerEnabled", p.reduceFlickerEnabled); f("u_reduceFlickerSoftness", p.reduceFlickerSoftness);
  f("u_unsharpMaskEnabled", p.unsharpMaskEnabled); f("u_unsharpMaskAmount", p.unsharpMaskAmount);
  f("u_unsharpMaskRadius", p.unsharpMaskRadius); f("u_unsharpMaskThreshold", p.unsharpMaskThreshold);
  f("u_standaloneSharpenEnabled", p.standaloneSharpenEnabled); f("u_standaloneSharpenAmount", p.standaloneSharpenAmount);
  f("u_lightingEnabled", p.lightingEnabled); f("u_lightingIntensity", p.lightingIntensity);
  f("u_lightingAmbient", p.lightingAmbient); f("u_lightingType", p.lightingType);
  f("u_lightingColorR", p.lightingColorR); f("u_lightingColorG", p.lightingColorG); f("u_lightingColorB", p.lightingColorB);
}

/** Frame-global grading is NOT per-instance: upload it only on the pass that
 *  will apply it (the last one), and switch it off everywhere else. */
export function uploadGlobalGradingUniforms(
  gl: WebGLRenderingContext,
  loc: (name: string) => WebGLUniformLocation | null,
  u: ReturnType<typeof getEffectUniforms>,
  enabled: boolean,
): void {
  const f = (name: string, v: number) => gl.uniform1f(loc(name), enabled ? v : (name === "u_globalSaturation" ? 1 : name === "u_globalCreativeSaturation" ? 100 : 0));
  gl.uniform1f(loc("u_globalEnabled"), enabled && u.globalEnabled ? 1 : 0);
  f("u_globalTemperature", u.globalTemperature); f("u_globalTint", u.globalTint);
  f("u_globalSaturation", u.globalSaturation);
  f("u_globalExposure", u.globalExposure); f("u_globalContrast", u.globalContrast);
  f("u_globalHighlights", u.globalHighlights); f("u_globalShadows", u.globalShadows);
  f("u_globalWhites", u.globalWhites); f("u_globalBlacks", u.globalBlacks);
  f("u_globalShadowsR", u.globalShadowsR); f("u_globalShadowsG", u.globalShadowsG); f("u_globalShadowsB", u.globalShadowsB);
  f("u_globalMidtonesR", u.globalMidtonesR); f("u_globalMidtonesG", u.globalMidtonesG); f("u_globalMidtonesB", u.globalMidtonesB);
  f("u_globalHighlightsR", u.globalHighlightsR); f("u_globalHighlightsG", u.globalHighlightsG); f("u_globalHighlightsB", u.globalHighlightsB);
  f("u_globalVigAmount", u.globalVigAmount); f("u_globalVigMidpoint", u.globalVigMidpoint);
  f("u_globalVigRoundness", u.globalVigRoundness); f("u_globalVigFeather", u.globalVigFeather);
  f("u_globalVigInvert", u.globalVigInvert);
  f("u_globalCreativeSaturation", u.globalCreativeSaturation);
  f("u_globalVibrance", u.globalVibrance); f("u_globalFadedFilm", u.globalFadedFilm);
  f("u_globalSharpen", u.globalSharpen);
  f("u_globalShadowTintR", u.globalShadowTintR); f("u_globalShadowTintG", u.globalShadowTintG); f("u_globalShadowTintB", u.globalShadowTintB);
  f("u_globalHighlightTintR", u.globalHighlightTintR); f("u_globalHighlightTintG", u.globalHighlightTintG); f("u_globalHighlightTintB", u.globalHighlightTintB);
  f("u_globalTintBalance", u.globalTintBalance);
  f("u_globalRgbCurveMaster", u.globalRgbCurveMaster); f("u_globalRgbCurveRed", u.globalRgbCurveRed);
  f("u_globalRgbCurveGreen", u.globalRgbCurveGreen); f("u_globalRgbCurveBlue", u.globalRgbCurveBlue);
  f("u_globalHslH", u.globalHslH); f("u_globalHslS", u.globalHslS); f("u_globalHslL", u.globalHslL);
  f("u_globalCorrectionR", u.globalCorrectionR); f("u_globalCorrectionG", u.globalCorrectionG); f("u_globalCorrectionB", u.globalCorrectionB);
  f("u_globalCorrectionTemp", u.globalCorrectionTemp); f("u_globalCorrectionTint", u.globalCorrectionTint);
  f("u_globalCorrectionContrast", u.globalCorrectionContrast); f("u_globalCorrectionSat", u.globalCorrectionSat);
}

// ============================================
// MAIN COMPONENT
// ============================================

