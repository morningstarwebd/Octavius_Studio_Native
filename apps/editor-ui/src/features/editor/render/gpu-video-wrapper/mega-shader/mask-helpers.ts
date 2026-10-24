export const MASK_HELPERS = `
  float d = 0.030001;
  float e_val = 0.167756;
  vec3 linear;
  linear.r = slog.r < c ? (slog.r - d) / a : pow(10.0, (slog.r - e_val) / b) * 1.0;
  linear.g = slog.g < c ? (slog.g - d) / a : pow(10.0, (slog.g - e_val) / b) * 1.0;
  linear.b = slog.b < c ? (slog.b - d) / a : pow(10.0, (slog.b - e_val) / b) * 1.0;
  return max(linear, 0.0);
}

// Sony S-Log pipeline
vec3 applySonySlog(vec3 color) {
  return linearToRec709(slogToLinear(color));
}

vec3 applySonySlog2(vec3 color) {
  return linearToRec709(slog2ToLinear(color));
}

// Canon C-Log to Linear
vec3 clogToLinear(vec3 clog) {
  // Canon C-Log curve
  float cut = 0.0398;
  float a = 0.4531;
  float b = 0.0731;
  float c = 0.3333;
  vec3 linear;
  linear.r = clog.r < cut ? (clog.r - 0.0731) / 0.4531 : (pow(10.0, (clog.r - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.g = clog.g < cut ? (clog.g - 0.0731) / 0.4531 : (pow(10.0, (clog.g - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.b = clog.b < cut ? (clog.b - 0.0731) / 0.4531 : (pow(10.0, (clog.b - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  return max(linear, 0.0);
}

// Canon C-Log3 to Linear
vec3 clog3ToLinear(vec3 clog) {
  // C-Log3 with expanded highlight range
  float cut = 0.014;
  float a = 0.4531;
  float b = 0.0731;
  vec3 linear;
  linear.r = clog.r < cut ? (clog.r - 0.0731) / 0.4531 : (pow(10.0, (clog.r - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.g = clog.g < cut ? (clog.g - 0.0731) / 0.4531 : (pow(10.0, (clog.g - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  linear.b = clog.b < cut ? (clog.b - 0.0731) / 0.4531 : (pow(10.0, (clog.b - 0.0731) / 0.4531) - 0.037584) / 10.1596;
  // C-Log3 has better highlight handling
  linear = linear * 1.1;
  return max(linear, 0.0);
}

// Canon C-Log pipeline
vec3 applyCanonClog(vec3 color) {
  return linearToRec709(clogToLinear(color));
}

vec3 applyCanonClog3(vec3 color) {
  return linearToRec709(clog3ToLinear(color));
}

// RED Log to Linear
vec3 redLogToLinear(vec3 redlog) {
  // REDLogFilm curve
  float a = 0.0;
  float b = 1.0;
  float c = 0.0;
  float d = 1.0;
  vec3 linear;
  linear.r = pow(10.0, (redlog.r - 0.0) / 0.6) - 0.0;
  linear.g = pow(10.0, (redlog.g - 0.0) / 0.6) - 0.0;
  linear.b = pow(10.0, (redlog.b - 0.0) / 0.6) - 0.0;
  return max(linear, 0.0);
}

// RED Log3G10 to Linear
vec3 redLog3g10ToLinear(vec3 redlog) {
  // RED Log3G10 - 10 stops of dynamic range
  float a = 0.0;
  float b = 1.0;
  float c = 0.0;
  float d = 1.0;
  vec3 linear;
  linear.r = pow(10.0, (redlog.r - 0.0) / 0.6) - 0.0;
  linear.g = pow(10.0, (redlog.g - 0.0) / 0.6) - 0.0;
  linear.b = pow(10.0, (redlog.b - 0.0) / 0.6) - 0.0;
  // Log3G10 has better shadow handling
  linear = linear * 0.9;
  return max(linear, 0.0);
}

// RED pipelines
vec3 applyRedLog(vec3 color) {
  return linearToRec709(redLogToLinear(color));
}

vec3 applyRedLog3g10(vec3 color) {
  return linearToRec709(redLog3g10ToLinear(color));
}

// Panasonic V-Log to Linear
vec3 vlogToLinear(vec3 vlog) {
  // V-Log curve (similar to Cineon)
  float cut = 0.01;
  float a = 0.241514;
  float b = 0.088621;
  float c = 0.528242;
  float d = 0.078462;
  float e_val = 0.161290;
  vec3 linear;
  linear.r = vlog.r < cut ? (vlog.r - d) / a : pow(10.0, (vlog.r - e_val) / b);
  linear.g = vlog.g < cut ? (vlog.g - d) / a : pow(10.0, (vlog.g - e_val) / b);
  linear.b = vlog.b < cut ? (vlog.b - d) / a : pow(10.0, (vlog.b - e_val) / b);
  return max(linear, 0.0);
}

// Panasonic V-Log pipeline
vec3 applyPanasonicVlog(vec3 color) {
  // V-Log often has a slight green tint, compensate
  vec3 linear = vlogToLinear(color);
  linear.g = linear.g * 0.98; // Slight green reduction
  return linearToRec709(linear);
}

// Fuji F-Log to Linear
vec3 flogToLinear(vec3 flog) {
  // F-Log curve (filmic response)
  float cut = 0.01;
  float a = 0.313280;
  float b = 0.078462;
  float c = 0.528242;
  float d = 0.078462;
  float e_val = 0.161290;
  vec3 linear;
  linear.r = flog.r < cut ? (flog.r - d) / a : pow(10.0, (flog.r - e_val) / b);
  linear.g = flog.g < cut ? (flog.g - d) / a : pow(10.0, (flog.g - e_val) / b);
  linear.b = flog.b < cut ? (flog.b - d) / a : pow(10.0, (flog.b - e_val) / b);
  return max(linear, 0.0);
}

// Fuji F-Log pipeline
vec3 applyFujiFlog(vec3 color) {
  // F-Log has rich greens/blues, preserve them
  vec3 linear = flogToLinear(color);
  return linearToRec709(linear);
}

// DJI D-Log to Linear
vec3 dlogToLinear(vec3 dlog) {
  // D-Log curve (drone footage)
  float cut = 0.01;
  float a = 0.241514;
  float b = 0.088621;
  float c = 0.528242;
  float d = 0.078462;
  float e_val = 0.161290;
  vec3 linear;
  linear.r = dlog.r < cut ? (dlog.r - d) / a : pow(10.0, (dlog.r - e_val) / b);
  linear.g = dlog.g < cut ? (dlog.g - d) / a : pow(10.0, (dlog.g - e_val) / b);
  linear.b = dlog.b < cut ? (dlog.b - d) / a : pow(10.0, (dlog.b - e_val) / b);
  return max(linear, 0.0);
}

// DJI D-Log pipeline
vec3 applyDjiDlog(vec3 color) {
  // D-Log often needs contrast boost
  vec3 linear = dlogToLinear(color);
  return linearToRec709(linear);
}

// Master LUT apply function
vec3 applyInputLut(vec3 color, float lutId) {
  if (lutId < 0.5) return color; // None
  if (lutId < 1.5) return applyArriLogc(color); // ARRI LogC
  if (lutId < 2.5) return applyArriLogc2(color); // ARRI LogC2 Rec.709
  if (lutId < 3.5) return applySonySlog(color); // Sony S-Log
  if (lutId < 4.5) return applySonySlog2(color); // Sony S-Log2
  if (lutId < 5.5) return applyCanonClog(color); // Canon C-Log
  if (lutId < 6.5) return applyCanonClog3(color); // Canon C-Log3
  if (lutId < 7.5) return applyRedLog(color); // RED Log
  if (lutId < 8.5) return applyRedLog3g10(color); // RED Log3G10
  if (lutId < 9.5) return applyPanasonicVlog(color); // Panasonic V-Log
  if (lutId < 10.5) return applyFujiFlog(color); // Fuji F-Log
  if (lutId < 11.5) return applyDjiDlog(color); // DJI D-Log
  return color;
}

// ===== HSL mask helpers (FRAGMENT SHADER global scope) =====
// These MUST live in the fragment shader so the Refine pass
// (denoise + blur) can re-evaluate the mask at neighbour UVs.
// They mirror the inline mask computation below so the cleaned
// mask has the same shape as the raw mask.

// Re-evaluates the HSL key mask at an arbitrary uv.
float gHSLKeyMask(vec2 uv) {
  vec3 c = texture2D(u_texture, uv).rgb;
  float cmax = max(max(c.r, c.g), c.b);
  float cmin = min(min(c.r, c.g), c.b);
  float dlt = cmax - cmin;
  float pH = 0.0;
  if (dlt > 0.001) {
    if (cmax == c.r) pH = mod((c.g - c.b) / dlt, 6.0);
    else if (cmax == c.g) pH = (c.b - c.r) / dlt + 2.0;
    else pH = (c.r - c.g) / dlt + 4.0;
    pH /= 6.0;
    if (pH < 0.0) pH += 1.0;
  }
  float pL = (cmax + cmin) * 0.5;
  float pS = dlt > 0.001 ? dlt / (1.0 - abs(2.0 * pL - 1.0)) : 0.0;
  float pY = dot(c, vec3(0.2126, 0.7152, 0.0722));
  // Boundary-feathered window for each axis. The mask is 1 INSIDE
  // [min, max] and ramps to 0 OUTSIDE, with the feather positioned
  // at the boundary. The old formula positioned the feathers INSIDE
  // the range, which made the mask drop to 0 at the exact range
  // bounds and gave an essentially zero mask for any narrow user-
  // picked range. Feather is proportional to the range width
  // (u_hslFeather percent of the width, minimum 0.005 of the full
  // range) so tight ranges still produce a usable mask and wide
  // ranges get a visible soft edge.
  float featherPct = u_hslFeather * 0.01;
  float hMn = u_hslHueMin / 360.0;
  float hMx = u_hslHueMax / 360.0;
  float hWidth = abs(hMx - hMn);
  if (hWidth > 0.999) hWidth = 1.0; // full range = no feather
  float hFeather = max(0.005, hWidth * featherPct);
  float hMask;
  if (hMx >= hMn) {
    hMask = smoothstep(hMn - hFeather, hMn, pH) *
            (1.0 - smoothstep(hMx, hMx + hFeather, pH));
  } else {
    // Wraparound: pixel is selected if pH <= hMx (below upper) OR
    // pH >= hMn (above lower). Each side gets its own feather.
    hMask = max(
      smoothstep(hMn - hFeather, hMn, pH),
      1.0 - smoothstep(hMx, hMx + hFeather, pH)
    );
  }
  float sMn = u_hslSatMin / 100.0;
  float sMx = u_hslSatMax / 100.0;
  float sWidth = abs(sMx - sMn);
  if (sWidth > 0.999) sWidth = 1.0;
  float sFeather = max(0.005, sWidth * featherPct);
  float sMask = smoothstep(sMn - sFeather, sMn, pS) *
                (1.0 - smoothstep(sMx, sMx + sFeather, pS));
  float lMn = u_hslLumMin / 100.0;
  float lMx = u_hslLumMax / 100.0;
  float lWidth = abs(lMx - lMn);
  if (lWidth > 0.999) lWidth = 1.0;
  float lFeather = max(0.005, lWidth * featherPct);
  float lMask = smoothstep(lMn - lFeather, lMn, pY) *
                (1.0 - smoothstep(lMx, lMx + lFeather, pY));
  return hMask * sMask * lMask;
}

// Box-blur the key mask at uv. radius is the half-width in pixels.
// Returns the unblurred mask when radius < 0.5. The maximum radius
// is 25 px; values above that are clamped so we can unroll a fixed
// inner loop (GLSL ES 1.0 requires a constant loop bound).
float gHSLCleanedMask(vec2 uv, float radius) {
  if (radius < 0.5) return gHSLKeyMask(uv);
  float r = min(floor(radius), 25.0);
  vec2 px = u_texelSize;
  float sum = 0.0;
  float count = 0.0;
  for (int dy = -25; dy <= 25; dy++) {
    if (float(dy) < -r || float(dy) > r) continue;
    for (int dx = -25; dx <= 25; dx++) {
      if (float(dx) < -r || float(dx) > r) continue;
      sum += gHSLKeyMask(uv + vec2(float(dx), float(dy)) * px);
      count += 1.0;
    }
  }
  return count > 0.0 ? sum / count : gHSLKeyMask(uv);
}
`;
