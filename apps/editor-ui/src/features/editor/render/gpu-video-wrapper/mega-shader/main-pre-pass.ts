export const MAIN_PRE_PASS = `
void main() {
  vec2 safeUV = clamp(v_texCoord, 0.001, 0.999);
  vec4 texColor = texture2D(u_texture, safeUV);
  vec3 color = texColor.rgb;
  
if (u_effectCount <= 0.0 && u_globalEnabled <= 0.5) {
    gl_FragColor = texColor;
    return;
  }
  
  // Only process other effects if any is non-zero
  bool needsGrading = (
    // Global grading enabled
    u_globalEnabled > 0.5 ||
    // Input LUT (a lumetri arm — gated on the pass kind below, but listed
    // here so the whole-pass early-out still fires)
    u_inputLut > 0.5 ||
    // Trigger grading whenever ASC CDL is enabled (identity transform at defaults = no visual change, but correct pipeline activation)
    u_asccdlEnabled > 0.5 ||
    u_lumetriTemperature != 0.0 || u_lumetriTint != 0.0 ||
    u_lumetriExposure != 0.0 || u_lumetriContrast != 0.0 || u_lumetriHighlights != 0.0 ||
    u_lumetriShadows != 0.0 || u_lumetriWhites != 0.0 || u_lumetriBlacks != 0.0 ||
    u_shadowsR != 0.0 || u_shadowsG != 0.0 || u_shadowsB != 0.0 ||
    u_midtonesR != 0.0 || u_midtonesG != 0.0 || u_midtonesB != 0.0 ||
    u_highlightsR != 0.0 || u_highlightsG != 0.0 || u_highlightsB != 0.0 ||
    u_shadowTintR != 0.0 || u_shadowTintG != 0.0 || u_shadowTintB != 0.0 ||
    u_highlightTintR != 0.0 || u_highlightTintG != 0.0 || u_highlightTintB != 0.0 ||
    u_vibrance != 0.0 || u_sharpen != 0.0 || u_fadedFilm != 0.0 || u_creativeSaturation != 100.0 ||
    u_vignetteEnabled > 0.5 || u_lumetriSaturation != 100.0 ||
    u_rgbCurveCounts.x > 0.5 || u_rgbCurveCounts.y > 0.5 || u_rgbCurveCounts.z > 0.5 || u_rgbCurveCounts.w > 0.5 ||
    u_hueSatCurvesActive > 0 ||
    // Color Balance (RGB) - three-way color balance
    u_colorBalanceShadowR != 0.0 || u_colorBalanceShadowG != 0.0 || u_colorBalanceShadowB != 0.0 ||
    u_colorBalanceMidtoneR != 0.0 || u_colorBalanceMidtoneG != 0.0 || u_colorBalanceMidtoneB != 0.0 ||
    u_colorBalanceHighlightR != 0.0 || u_colorBalanceHighlightG != 0.0 || u_colorBalanceHighlightB != 0.0 ||
    u_colorBalanceViewMode != 0 ||
    u_highContrastThreshold != 50.0 || u_highContrastSoftness != 20.0 ||
    // Tint effect
    u_tintEnabled > 0.5 ||
    // HSL Secondary (per-clip Lumetri)
    u_hslEnabled > 0.5 ||
    // Global HSL Secondary correction
    u_globalCorrectionR != 0.0 || u_globalCorrectionG != 0.0 || u_globalCorrectionB != 0.0 ||
    u_globalCorrectionTemp != 0.0 || u_globalCorrectionTint != 0.0 ||
    u_globalCorrectionContrast != 0.0 || u_globalCorrectionSat != 0.0 ||
    // Extract effect
    u_extractEnabled > 0.5 ||
    // Standalone Sharpen effect
    u_standaloneSharpenEnabled > 0.5 ||
    // Blur effects
    u_cameraBlurEnabled > 0.5 ||
    u_gaussianBlurEnabled > 0.5 ||
    u_directionalBlurEnabled > 0.5 ||
    u_reduceFlickerEnabled > 0.5 ||
    u_unsharpMaskEnabled > 0.5 ||
    // Lighting Effects
    u_brightness != 1.0 || u_contrast != 1.0 || u_saturation != 1.0 ||
    u_lightingEnabled > 0.5
  );
  
  // Early return when no effects need grading - preserves original image at defaults
  if (!needsGrading) {
    gl_FragColor = texColor;
    return;
  }

  // ── Per-pass arm selection ──────────────────────────────────────────────
  // u_passKind names the ONE effect instance this pass is responsible for.
  // Anything that is not this pass's kind must stay inert, otherwise a chain of
  // N passes would re-apply the same effect N times.
  bool kLumetri    = u_passKind < 0.5;
  bool kAscCdl     = u_passKind > 0.5 && u_passKind < 1.5;
  bool kBrightness = u_passKind > 1.5 && u_passKind < 2.5;
  bool kContrast   = u_passKind > 2.5 && u_passKind < 3.5;
  bool kSaturation = u_passKind > 3.5 && u_passKind < 4.5;
  bool kGaussian   = u_passKind > 4.5 && u_passKind < 5.5;
  bool kReduceFlk  = u_passKind > 5.5 && u_passKind < 6.5;
  bool kUnsharp    = u_passKind > 6.5 && u_passKind < 7.5;
  bool kColorBal   = u_passKind > 7.5 && u_passKind < 8.5;
  bool kTint       = u_passKind > 8.5 && u_passKind < 9.5;
  bool kExtract    = u_passKind > 9.5 && u_passKind < 10.5;
  bool kSharpen    = u_passKind > 10.5 && u_passKind < 11.5;
  bool kCamBlur    = u_passKind > 11.5 && u_passKind < 12.5;
  bool kDirBlur    = u_passKind > 12.5 && u_passKind < 13.5;
  bool kLighting   = u_passKind > 13.5 && u_passKind < 14.5;
  // A pass with no per-instance arm (identity / global-grading-only) runs none
  // of the per-effect blocks but still applies global grading.
  bool kNone       = u_hasPassKind < 0.5;

  // ===== INPUT LUT (applied first - converts LOG to Rec.709) =====
  #ifdef EFFECT_LUMETRI
  if (u_inputLut > 0.5) {
    color = applyInputLut(color, u_inputLut);
  }
#endif

  // ===== BLUR EFFECTS (applied FIRST to original texture) =====
  // Blur must come before color grading so grading is applied to blurred result

  // Camera Blur
  #ifdef EFFECT_CAMBLUR
    color = applyCameraBlur(v_texCoord);
  #endif

  // Gaussian Blur
  #ifdef EFFECT_GAUSSIAN
    color = applyGaussianBlur(v_texCoord);
  #endif

  // Directional Blur
  #ifdef EFFECT_DIRBLUR
    color = applyDirectionalBlur(v_texCoord);
  #endif

  // Reduce Interlace Flicker
  #ifdef EFFECT_REDUCEFLK
    color = applyReduceFlicker(v_texCoord);
  #endif

  // ===== LIGHTING EFFECTS =====
  // Identical math to the native WGSL lighting-effects arm: spatial falloff
  // per light type, gain tinted by the light color, ambient floor 0.05.
  #ifdef EFFECT_LIGHTING
    float intensity = u_lightingIntensity / 100.0;
    float ambient = u_lightingAmbient / 100.0;
    vec3 lightRgb = vec3(u_lightingColorR, u_lightingColorG, u_lightingColorB);
    float d = length(v_texCoord - vec2(0.5)) * 1.41421356;
    float falloff = 1.0;
    if (u_lightingType < 0.5) {
      // Spot: full light inside r=0.25, fading to 0 at r=0.85.
      falloff = 1.0 - smoothstep(0.25, 0.85, d);
    } else if (u_lightingType > 1.5) {
      // Omni: soft radial glow.
      falloff = exp(-d * d * 4.0);
    }
    vec3 gain = vec3(ambient) + intensity * 0.7 * falloff * lightRgb;
    gain = max(gain, vec3(0.05));
    color = clamp(color * gain, 0.0, 1.0);
  #endif

  // ===== COLOR GRADING EFFECTS (applied to blurred result) =====
  // This entire block is the lumetri-color arm: it must only run on the pass
  // whose u_passKind names lumetri. Otherwise a chain of N passes would apply
  // the same Lumetri grade N times.
  float lum = getLuma(color);
  #ifdef EFFECT_LUMETRI

  // White balance
  if (u_lumetriTemperature != 0.0) {
    color.r = color.r + u_lumetriTemperature * 0.0008;
    color.b = color.b - u_lumetriTemperature * 0.001;
    color = clamp(color, 0.0, 1.0);
  }
  
  if (u_lumetriTint != 0.0) {
    // Green-Magenta axis (opponent color space)
    // Positive tint → green shift: boost G, reduce R and B
    // Negative tint → magenta shift: reduce G, boost R and B
    float tintShift = u_lumetriTint * 0.0004;
    color.r -= tintShift;
    color.g += tintShift * 2.0;
    color.b -= tintShift;
    // Clamp immediately — green can overflow above 1.0 on white/near-white
    // pixels, causing precision artifacts in downstream operations
    color = clamp(color, 0.0, 1.0);
  }
  
  // Basic corrections
  if (u_lumetriExposure != 0.0) {
    color = color * (1.0 + u_lumetriExposure * 0.05);
  }
  
  if (u_lumetriContrast != 0.0) {
    color = (color - 0.5) * (1.0 + u_lumetriContrast * 0.04) + 0.5;
  }
  
  // Saturation: 0=grayscale, 100=normal, 200=2x saturated
  float satFactor = u_lumetriSaturation / 100.0;
  color = mix(vec3(lum), color, satFactor);
  
  // RGB Curves - TRUE per-channel piecewise-linear (locked decision):
  // master maps every channel, then R/G/B map their own channel.
  if (u_rgbCurveCounts.x > 0.5) {
    color.r = applyPwlCurve(u_rgbCurvePts[0], u_rgbCurvePts[1], u_rgbCurvePts[2], u_rgbCurvePts[3], u_rgbCurveCounts.x, color.r);
    color.g = applyPwlCurve(u_rgbCurvePts[0], u_rgbCurvePts[1], u_rgbCurvePts[2], u_rgbCurvePts[3], u_rgbCurveCounts.x, color.g);
    color.b = applyPwlCurve(u_rgbCurvePts[0], u_rgbCurvePts[1], u_rgbCurvePts[2], u_rgbCurvePts[3], u_rgbCurveCounts.x, color.b);
  }
  if (u_rgbCurveCounts.y > 0.5) {
    color.r = applyPwlCurve(u_rgbCurvePts[4], u_rgbCurvePts[5], u_rgbCurvePts[6], u_rgbCurvePts[7], u_rgbCurveCounts.y, color.r);
  }
  if (u_rgbCurveCounts.z > 0.5) {
    color.g = applyPwlCurve(u_rgbCurvePts[8], u_rgbCurvePts[9], u_rgbCurvePts[10], u_rgbCurvePts[11], u_rgbCurveCounts.z, color.g);
  }
  if (u_rgbCurveCounts.w > 0.5) {
    color.b = applyPwlCurve(u_rgbCurvePts[12], u_rgbCurvePts[13], u_rgbCurvePts[14], u_rgbCurvePts[15], u_rgbCurveCounts.w, color.b);
  }
  
  // Hue vs Saturation Curves (all 5 types)
  color = applyHueSatCurves(color);
   
  // Sharpen - apply BEFORE tints
  if (u_sharpen > 0.0) {
    vec3 left = texture2D(u_texture, v_texCoord - vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 right = texture2D(u_texture, v_texCoord + vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 top = texture2D(u_texture, v_texCoord - vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 bottom = texture2D(u_texture, v_texCoord + vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 laplacian = color - (left + right + top + bottom) * 0.25;
    float sharpenAmount = u_sharpen * 0.1;
    color = clamp(color + laplacian * sharpenAmount, 0.0, 1.0);
  }
  
  // Color wheels - Premiere-style physics with luma-preserving chroma bias
  if (u_shadowsR != 0.0 || u_shadowsG != 0.0 || u_shadowsB != 0.0 ||
      u_midtonesR != 0.0 || u_midtonesG != 0.0 || u_midtonesB != 0.0 ||
      u_highlightsR != 0.0 || u_highlightsG != 0.0 || u_highlightsB != 0.0) {
    
    // 1) Compute luma (Rec.709)
    float Y = dot(color, vec3(0.2126, 0.7152, 0.0722));
    
    // 2) Chroma decomposition: C = RGB - Y
    vec3 C = color - vec3(Y);
    
    // 3) Weight functions (Premiere-accurate): smooth, overlapping windows
    // Shadows: 0.0-0.45, fades 0.25-0.45
    float ws = 1.0 - smoothstep(0.25, 0.45, Y);
    // Highlights: 0.55-1.0, starts 0.55-0.75
    float wh = smoothstep(0.55, 0.75, Y);
    // Midtones: the remaining (overlap gap)
    float wm = 1.0 - ws - wh;
    wm = max(wm, 0.0);
    
    // 4) Normalize weights (critical for stability)
    float weightSum = ws + wm + wh + 1e-6;
    ws /= weightSum;
    wm /= weightSum;
    wh /= weightSum;
    
    // 5) Build bias vectors from wheel values
    vec3 biasS = vec3(u_shadowsR, u_shadowsG, u_shadowsB) * 0.01;
    vec3 biasM = vec3(u_midtonesR, u_midtonesG, u_midtonesB) * 0.01;
    vec3 biasH = vec3(u_highlightsR, u_highlightsG, u_highlightsB) * 0.01;
    
    // 6) Luma-preserving projection (energy conservation)
    float yS = dot(biasS, vec3(0.2126, 0.7152, 0.0722));
    float yM = dot(biasM, vec3(0.2126, 0.7152, 0.0722));
    float yH = dot(biasH, vec3(0.2126, 0.7152, 0.0722));
    biasS -= yS * vec3(1.0);
    biasM -= yM * vec3(1.0);
    biasH -= yH * vec3(1.0);
    
    // Clamp to prevent extreme values
    biasS = clamp(biasS, -0.5, 0.5);
    biasM = clamp(biasM, -0.5, 0.5);
    biasH = clamp(biasH, -0.5, 0.5);
    
    // 7) Apply weighted chroma bias
    vec3 C2 = C + ws * biasS + wm * biasM + wh * biasH;
    
    // 8) Recombine: RGB = Y + C'
    color = vec3(Y) + C2;
    
    // 9) Soft clip to prevent harsh clipping
    color = clamp(color, 0.0, 1.0);
  }
  
  // Tonal range
  // Blacks: only deepest shadows (0.0 - 0.2 luminance)
  float blackMask = 1.0 - smoothstep(0.0, 0.2, lum);
  if (u_lumetriBlacks != 0.0) {
    color = color + vec3(u_lumetriBlacks * 0.01) * blackMask;
  }
  
  // Shadows: dark areas (0.0 - 0.5 luminance) - multiply for proper effect
  float shadowMask = 1.0 - smoothstep(0.0, 0.5, lum);
  if (u_lumetriShadows != 0.0) {
    color = color * (1.0 + u_lumetriShadows * 0.03 * shadowMask);
  }
  
  // Highlights: bright areas (0.4 - 1.0 luminance)
  float highlightMask = smoothstep(0.4, 1.0, lum);
  if (u_lumetriHighlights != 0.0) {
    color = color * (1.0 + u_lumetriHighlights * 0.005 * highlightMask);
  }
  
  // Whites: brightest areas only (0.8 - 1.0 luminance)
  float whiteMask = smoothstep(0.8, 1.0, lum);
  if (u_lumetriWhites != 0.0) {
    color = color + vec3(u_lumetriWhites * 0.01) * whiteMask;
  }
  
  // ============================================
  // CREATIVE - FIXED
  // ============================================
  
  // 1. Saturation (Creative): 0=grayscale, 100=normal, 200=2x
  float csatInput = u_creativeSaturation;
  if (csatInput != 100.0) {
    float csat = clamp(csatInput / 100.0, 0.0, 2.0);
    color = mix(vec3(lum), color, csat);
  }
  
  // Shadow/Highlight tint with tintBalance
  // tintBalance: -100 = all shadow, +100 = all highlight, 0 = equal
  float shadowWeight = 1.0;
  float highlightWeight = 1.0;
  if (u_tintBalance != 0.0) {
    float balance = u_tintBalance / 100.0; // -1 to 1
    if (balance < 0.0) {
      shadowWeight = 1.0 + abs(balance);
      highlightWeight = 1.0 - abs(balance) * 0.5;
    } else {
      highlightWeight = 1.0 + abs(balance);
      shadowWeight = 1.0 - abs(balance) * 0.5;
    }
  }
  
  // FIXED: Include ALL three channels (R, G, B) in tint construction
  // Using proper opponent-space conversion like main color wheels
  if (u_shadowTintR != 0.0 || u_shadowTintG != 0.0 || u_shadowTintB != 0.0) {
    float shadowMask = (1.0 - lum) * 0.9 * shadowWeight;
    // Full 3-channel opponent-space tint: R→red axis, G→green axis, B→blue axis
    vec3 tintColor = vec3(
      -u_shadowTintR * 0.004 + u_shadowTintB * 0.002,  // Red + Blue contribution
      u_shadowTintR * 0.004 - u_shadowTintG * 0.004,     // Red - Green contribution
      u_shadowTintG * 0.004 - u_shadowTintB * 0.002      // Green - Blue contribution
    );
    color = color + tintColor * shadowMask;
  }
  
  if (u_highlightTintR != 0.0 || u_highlightTintG != 0.0 || u_highlightTintB != 0.0) {
    float highlightMask = lum * 0.9 * highlightWeight;
    // Full 3-channel opponent-space tint for highlights
    vec3 tintColor = vec3(
      -u_highlightTintR * 0.004 + u_highlightTintB * 0.002,
      u_highlightTintR * 0.004 - u_highlightTintG * 0.004,
      u_highlightTintG * 0.004 - u_highlightTintB * 0.002
    );
    color = color + tintColor * highlightMask;
  }
  
  // 2. Vibrance - FIXED: stronger selective saturation boost
  // Vibrance boosts muted colors more, saturated colors less
  if (u_vibrance != 0.0) {
    float pixelSat = abs(color.r - lum) + abs(color.g - lum) + abs(color.b - lum);
    float vibranceAmount = u_vibrance * 0.01;  // 10x stronger
    float selectiveBoost = vibranceAmount * (1.0 - clamp(pixelSat * 2.0, 0.0, 1.0));
    color = color + (color - vec3(lum)) * selectiveBoost;
  }
  
  // 3. Faded Film - FIXED: lift blacks + reduce contrast`;
