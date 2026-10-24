export const CURVES_LUT = `
  // FIX: Single point should interpolate from (0,128) -> point -> (255,128), not return constant
  if (count == 1) {
    if (inputX < p0.x) {
      return mix(128.0, p0.y, inputX / (p0.x + 0.001));
    } else {
      return mix(p0.y, 128.0, (inputX - p0.x) / (255.0 - p0.x + 0.001));
    }
  }
  
// Check each interval with division-by-zero protection
  if (count > 1 && inputX >= p0.x && inputX <= p1.x) {
    float denom = max(abs(p1.x - p0.x), 0.001);
    float t = (inputX - p0.x) / denom;
    return mix(p0.y, p1.y, clamp(t, 0.0, 1.0));
  }
  if (count > 2 && inputX >= p1.x && inputX <= p2.x) {
    float denom = max(abs(p2.x - p1.x), 0.001);
    float t = (inputX - p1.x) / denom;
    return mix(p1.y, p2.y, clamp(t, 0.0, 1.0));
  }
  if (count > 3 && inputX >= p2.x && inputX <= p3.x) {
    float denom = max(abs(p3.x - p2.x), 0.001);
    float t = (inputX - p2.x) / denom;
    return mix(p2.y, p3.y, clamp(t, 0.0, 1.0));
  }
  if (count > 4 && inputX >= p3.x && inputX <= p4.x) {
    float denom = max(abs(p4.x - p3.x), 0.001);
    float t = (inputX - p3.x) / denom;
    return mix(p3.y, p4.y, clamp(t, 0.0, 1.0));
  }
  if (count > 5 && inputX >= p4.x && inputX <= p5.x) {
    float denom = max(abs(p5.x - p4.x), 0.001);
    float t = (inputX - p4.x) / denom;
    return mix(p4.y, p5.y, clamp(t, 0.0, 1.0));
  }
  if (count > 6 && inputX >= p5.x && inputX <= p6.x) {
    float denom = max(abs(p6.x - p5.x), 0.001);
    float t = (inputX - p5.x) / denom;
    return mix(p5.y, p6.y, clamp(t, 0.0, 1.0));
  }
  if (count > 7 && inputX >= p6.x && inputX <= p7.x) {
    float denom = max(abs(p7.x - p6.x), 0.001);
    float t = (inputX - p6.x) / denom;
    return mix(p6.y, p7.y, clamp(t, 0.0, 1.0));
  }
  if (count > 8 && inputX >= p7.x && inputX <= p8.x) {
    float denom = max(abs(p8.x - p7.x), 0.001);
    float t = (inputX - p7.x) / denom;
    return mix(p7.y, p8.y, clamp(t, 0.0, 1.0));
  }
  if (count > 9 && inputX >= p8.x && inputX <= p9.x) {
    float denom = max(abs(p9.x - p8.x), 0.001);
    float t = (inputX - p8.x) / denom;
    return mix(p8.y, p9.y, clamp(t, 0.0, 1.0));
  }
  
  // Edge cases - return neutral (128) when input is outside point range
  // This prevents darkening/brightening artifacts for pixels outside defined hue range
  if (inputX < p0.x) return 128.0;
  if (inputX > p9.x) return 128.0;
  return clamp(p9.y, 0.0, 255.0);
}

// FIX: Compute Gaussian hue weight for hue-selective curve application
// Uses circular distance to handle hue wraparound (0=360)
// WebGL 1.0 compatible - unrolled loop
float computeGaussianHueWeight(float pixelHue, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                             vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  if (count == 0) return 0.0;
  
  float maxWeight = 0.0;
  float sigma = 25.0;
  float twoSigmaSq = 2.0 * sigma * sigma;
  
  // Point 0
  if (count > 0) {
    float d = abs(pixelHue - p0.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 1
  if (count > 1) {
    float d = abs(pixelHue - p1.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 2
  if (count > 2) {
    float d = abs(pixelHue - p2.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 3
  if (count > 3) {
    float d = abs(pixelHue - p3.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 4
  if (count > 4) {
    float d = abs(pixelHue - p4.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 5
  if (count > 5) {
    float d = abs(pixelHue - p5.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 6
  if (count > 6) {
    float d = abs(pixelHue - p6.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 7
  if (count > 7) {
    float d = abs(pixelHue - p7.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 8
  if (count > 8) {
    float d = abs(pixelHue - p8.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  // Point 9
  if (count > 9) {
    float d = abs(pixelHue - p9.x);
    d = min(d, 255.0 - d);
    maxWeight = max(maxWeight, exp(-(d * d) / twoSigmaSq));
  }
  
  return maxWeight;
}

// TRUE per-channel RGB curve: anchored at black (0,0) and white (1,1),
// straight segments through points. A point on the diagonal keeps the
// curve diagonal — you bend it by dragging. WebGL1 compliant.
float applyPwlCurve(vec4 c0, vec4 c1, vec4 c2, vec4 c3, float count, float x) {
  if (count < 0.5) return x;
  float px[8]; float py[8];
  px[0]=c0.x; py[0]=c0.y; px[1]=c0.z; py[1]=c0.w;
  px[2]=c1.x; py[2]=c1.y; px[3]=c1.z; py[3]=c1.w;
  px[4]=c2.x; py[4]=c2.y; px[5]=c2.z; py[5]=c2.w;
  px[6]=c3.x; py[6]=c3.y; px[7]=c3.z; py[7]=c3.w;
  int n = int(count);
  // Segment [0,0] -> first point
  if (x <= px[0]) {
    float dx = px[0];
    if (dx < 0.000001) return py[0];
    return mix(0.0, py[0], clamp(x / dx, 0.0, 1.0));
  }
  // Segment last point -> [1,1] (unrolled, WebGL1 requires const index)
  if (n == 1 && x >= px[0]) { float dx = 1.0 - px[0]; if (dx < 0.000001) return py[0]; return mix(py[0], 1.0, clamp((x - px[0]) / dx, 0.0, 1.0)); }
  if (n == 2 && x >= px[1]) { float dx = 1.0 - px[1]; if (dx < 0.000001) return py[1]; return mix(py[1], 1.0, clamp((x - px[1]) / dx, 0.0, 1.0)); }
  if (n == 3 && x >= px[2]) { float dx = 1.0 - px[2]; if (dx < 0.000001) return py[2]; return mix(py[2], 1.0, clamp((x - px[2]) / dx, 0.0, 1.0)); }
  if (n == 4 && x >= px[3]) { float dx = 1.0 - px[3]; if (dx < 0.000001) return py[3]; return mix(py[3], 1.0, clamp((x - px[3]) / dx, 0.0, 1.0)); }
  if (n == 5 && x >= px[4]) { float dx = 1.0 - px[4]; if (dx < 0.000001) return py[4]; return mix(py[4], 1.0, clamp((x - px[4]) / dx, 0.0, 1.0)); }
  if (n == 6 && x >= px[5]) { float dx = 1.0 - px[5]; if (dx < 0.000001) return py[5]; return mix(py[5], 1.0, clamp((x - px[5]) / dx, 0.0, 1.0)); }
  if (n == 7 && x >= px[6]) { float dx = 1.0 - px[6]; if (dx < 0.000001) return py[6]; return mix(py[6], 1.0, clamp((x - px[6]) / dx, 0.0, 1.0)); }
  if (n == 8 && x >= px[7]) { float dx = 1.0 - px[7]; if (dx < 0.000001) return py[7]; return mix(py[7], 1.0, clamp((x - px[7]) / dx, 0.0, 1.0)); }
  // Segments between points
  for (int i = 0; i < 7; i++) {
    if (i >= n - 1) break;
    if (x >= px[i] && x <= px[i+1]) {
      float dx = px[i+1] - px[i];
      float t = dx > 0.000001 ? (x - px[i]) / dx : 0.0;
      return mix(py[i], py[i+1], clamp(t, 0.0, 1.0));
    }
  }
  return clamp(x, 0.0, 1.0);
}

// Apply all Hue/Saturation curves
vec3 applyHueSatCurves(vec3 color) {
  // Early exit: no curves active — skip unnecessary HSL roundtrip
  if (u_hueVsSatCount == 0 && u_hueVsHueCount == 0 &&
      u_hueVsLumaCount == 0 && u_lumaVsSatCount == 0 &&
      u_satVsSatCount == 0) {
    return color;
  }

  vec3 hsl = rgb2hsl(color);
  float hue = hsl.x * 255.0;
  float satIn = hsl.y;
  float luma = hsl.z;
  float hueOut = hsl.x;

  // Skip hue processing for near-black pixels (hue undefined in dark regions)
  if (luma < 0.01) {
    return color;
  }
  
// 0: hueVsSat - S_out = S_in × f(H)
  if (u_hueVsSatCount > 0) {
    float fH = interpolateHueCurve(hue, 
      u_hueVsSatPoints[0], u_hueVsSatPoints[1], u_hueVsSatPoints[2], u_hueVsSatPoints[3], u_hueVsSatPoints[4],
      u_hueVsSatPoints[5], u_hueVsSatPoints[6], u_hueVsSatPoints[7], u_hueVsSatPoints[8], u_hueVsSatPoints[9],
      u_hueVsSatCount);
    // INCREASED: Changed from /128 to /64 for 3x max
    float multiplier = clamp(
      1.0 + ((fH - 128.0) / 64.0),
      0.0,
      3.0
    );
    
    // REDUCE RED INTENSITY: Red is around hue 0-30 or 245-255
    bool isRed = (hue < 30.0) || (hue > 225.0);
    if (isRed) {
      multiplier = mix(1.0, multiplier, 0.3); // Reduce red to 30% of other colors
    }
    
    satIn = clamp(satIn * multiplier, 0.0, 1.0);
  }
  
  // 1: hueVsHue - H_out = H_in + offset
  if (u_hueVsHueCount > 0) {
    float offset = interpolateHueCurve(hue,
      u_hueVsHuePoints[0], u_hueVsHuePoints[1], u_hueVsHuePoints[2], u_hueVsHuePoints[3], u_hueVsHuePoints[4],
      u_hueVsHuePoints[5], u_hueVsHuePoints[6], u_hueVsHuePoints[7], u_hueVsHuePoints[8], u_hueVsHuePoints[9],
      u_hueVsHueCount);
    // INCREASED: Changed from 0.4 to 0.6 for stronger hue shifting
    float hueShift = (offset - 128.0) / 255.0 * 0.6;
    
    // REDUCE RED INTENSITY
    bool isRed = (hue < 30.0) || (hue > 225.0);
    if (isRed) {
      hueShift = hueShift * 0.3; // Reduce red to 30%
    }
    
    hueOut = mod(hueOut + hueShift + 1.0, 1.0);
  }
  
  // 2: hueVsLuma - L_out = L_in + offset
  // FIX: Use linear interpolation (not circular) for luma offsets
  // FIX: Only process if curve has actual non-neutral deviation
  // FIX: Apply hue-selective weighting - only affect pixels near selected hue range
  if (u_hueVsLumaCount > 0 && u_hueVsLumaActive > 0) {
    // FIX: 'hue' is already in 0-255 space (from line 662: hsl.x * 255.0)
    // DO NOT multiply by 255 again - that causes double-scaling and collapses weights to ~0
    float offset = interpolateLinearCurve(hue,
      u_hueVsLumaPoints[0], u_hueVsLumaPoints[1], u_hueVsLumaPoints[2], u_hueVsLumaPoints[3], u_hueVsLumaPoints[4],
      u_hueVsLumaPoints[5], u_hueVsLumaPoints[6], u_hueVsLumaPoints[7], u_hueVsLumaPoints[8], u_hueVsLumaPoints[9],
      u_hueVsLumaCount);
    // Clamp interpolation output to valid range
    offset = clamp(offset, 0.0, 255.0);
    float lumaShift = (offset - 128.0) / 255.0 * 1.0;
    
    // FIX: Compute hue-based influence weight (Gaussian with circular distance)
    // FIX: Use 'hue' directly - already in 0-255 space, not double-scaled
    float hueWeight = computeGaussianHueWeight(hue, 
      u_hueVsLumaPoints[0], u_hueVsLumaPoints[1], u_hueVsLumaPoints[2], u_hueVsLumaPoints[3], u_hueVsLumaPoints[4],
      u_hueVsLumaPoints[5], u_hueVsLumaPoints[6], u_hueVsLumaPoints[7], u_hueVsLumaPoints[8], u_hueVsLumaPoints[9],
      u_hueVsLumaCount);
    
    // Apply weighted offset - only affects pixels near selected hue range
    luma = clamp(luma + lumaShift * hueWeight, 0.0, 1.0);
  }
  
// 3: lumaVsSat - S_out = S_in × f(L)
  if (u_lumaVsSatCount > 0) {
    float fL = interpolateLinearCurve(luma * 255.0,
      u_lumaVsSatPoints[0], u_lumaVsSatPoints[1], u_lumaVsSatPoints[2], u_lumaVsSatPoints[3], u_lumaVsSatPoints[4],
      u_lumaVsSatPoints[5], u_lumaVsSatPoints[6], u_lumaVsSatPoints[7], u_lumaVsSatPoints[8], u_lumaVsSatPoints[9],
      u_lumaVsSatCount);
    // Gentler: ±50% max (y=0 → 50%, y=128 → 100%, y=255 → 150%)
    float multiplier = clamp(
      0.5 + (fL / 255.0) * 1.0,
      0.25,
      1.5
    );
    satIn = clamp(satIn * multiplier, 0.0, 1.0);
  }

  // 4: satVsSat - S_out = S_in × f(S)
  if (u_satVsSatCount > 0) {
    float fS = interpolateLinearCurve(satIn * 255.0,
      u_satVsSatPoints[0], u_satVsSatPoints[1], u_satVsSatPoints[2], u_satVsSatPoints[3], u_satVsSatPoints[4],
      u_satVsSatPoints[5], u_satVsSatPoints[6], u_satVsSatPoints[7], u_satVsSatPoints[8], u_satVsSatPoints[9],
      u_satVsSatCount);
    // Gentler: ±50% max
    float multiplier = clamp(
      0.5 + (fS / 255.0) * 1.0,
      0.25,
      1.5
    );
    satIn = clamp(satIn * multiplier, 0.0, 1.0);
  }
  
  return clamp(hsl2rgb(vec3(hueOut, satIn, luma)), 0.0, 1.0);
}

// Legacy function for compatibility
vec3 applyHueSatCurve(vec3 color) {
  return applyHueSatCurves(color);
}

// ============================================================
// INPUT LUT TRANSFORMS
// Convert LOG footage to Rec.709 display gamma
// ============================================================

// ARRI LogC to Linear
vec3 arriLogcToLinear(vec3 logc) {
  // ARRI LogC3 curve (EI 800)
  float cut = 0.011250;
  float a = 5.555556;
  float b = 0.052272;
  float c = 0.247190;
  float d = 0.385537;
  float e_val = 5.367655;
  float f = 0.092809;
  vec3 linear;
  linear.r = logc.r < cut ? (logc.r - d) / c : (pow(10.0, (logc.r - d) / c) - b) / a;
  linear.g = logc.g < cut ? (logc.g - d) / c : (pow(10.0, (logc.g - d) / c) - b) / a;
  linear.b = logc.b < cut ? (logc.b - d) / c : (pow(10.0, (logc.b - d) / c) - b) / a;
  return max(linear, 0.0);
}

// Linear to Rec.709 Gamma
vec3 linearToRec709(vec3 linear) {
  // Rec.709 transfer function
  vec3 rec709;
  rec709.r = linear.r <= 0.018 ? 4.500 * linear.r : 1.099 * pow(linear.r, 0.45) - 0.099;
  rec709.g = linear.g <= 0.018 ? 4.500 * linear.g : 1.099 * pow(linear.g, 0.45) - 0.099;
  rec709.b = linear.b <= 0.018 ? 4.500 * linear.b : 1.099 * pow(linear.b, 0.45) - 0.099;
  return clamp(rec709, 0.0, 1.0);
}

// ARRI LogC (full pipeline)
vec3 applyArriLogc(vec3 color) {
  vec3 linear = arriLogcToLinear(color);
  return linearToRec709(linear);
}

// ARRI LogC2 Rec.709 (direct conversion with matrix)
vec3 applyArriLogc2(vec3 color) {
  vec3 linear = arriLogcToLinear(color);
  // ARRI Wide Gamut to Rec.709 matrix (approximate)
  vec3 rec709;
  rec709.r = linear.r * 0.6770 + linear.g * 0.2280 + linear.b * 0.0950;
  rec709.g = linear.r * 0.0430 + linear.g * 0.9840 + linear.b * -0.0270;
  rec709.b = linear.r * -0.0110 + linear.g * 0.0640 + linear.b * 0.9470;
  return linearToRec709(max(rec709, 0.0));
}

// Sony S-Log to Linear
vec3 slogToLinear(vec3 slog) {
  // S-Log2 curve
  float a = 0.432699;
  float b = 0.037584;
  float c = 0.616596;
  float d = 0.030001;
  float e_val = 0.167756;
  vec3 linear;
  linear.r = slog.r < c ? (slog.r - d) / a : pow(10.0, (slog.r - e_val) / b);
  linear.g = slog.g < c ? (slog.g - d) / a : pow(10.0, (slog.g - e_val) / b);
  linear.b = slog.b < c ? (slog.b - d) / a : pow(10.0, (slog.b - e_val) / b);
  return max(linear, 0.0);
}

// Sony S-Log to Linear (S-Log2 variant)
vec3 slog2ToLinear(vec3 slog) {
  // S-Log2 optimized for highlights
  float a = 0.432699;
  float b = 0.037584;
  float c = 0.616596;`;
