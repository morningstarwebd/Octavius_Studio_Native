export const MAIN_CREATIVE = `
  if (u_fadedFilm != 0.0) {
    float fade = u_fadedFilm * 0.001;
    color = color + fade * 0.08;
    color = (color - 0.5) * (1.0 - fade * 0.4) + 0.5;
  }
  
  #endif // end kLumetri

  // ASC CDL - Per-channel SOP + Saturation
  // Only apply when user has explicitly modified parameters (userModified flag)
  // The enabled uniform is now 0 by default, so we just check it directly
  vec3 gradedColor = color;
  
  #ifdef EFFECT_ASCCDL
  if (u_asccdlEnabled > 0.5) {
    gradedColor = color;
    
    // Calculate cumulative mask alpha from all ASC CDL masks (unrolled for WebGL 1 compatibility)
    float totalMaskAlpha = 0.0;
    float px = v_quadCoord.x;
    // Was 1.0 - v_texCoord.y. v_texCoord is the input TEXTURE's coordinate,
    // so on the source pass it is the flip of the quad's, and on an FBO pass it
    // is not — which made the mask move when another effect was inserted ahead
    // of this one. v_quadCoord is the quad's own coordinate, so this is the
    // same value the source pass always produced, on every pass.
    float py = v_quadCoord.y;
    
    // Mask 0
    if (u_asccdlMaskCount > 0 && u_asccdlMaskEnabled[0] > 0.5) {
      float cx0 = u_asccdlMaskCenterX[0] / 100.0;
      float cy0 = u_asccdlMaskCenterY[0] / 100.0;
      float rx0 = u_asccdlMaskRadiusX[0] / 100.0;
      float ry0 = u_asccdlMaskRadiusY[0] / 100.0;
      float mw0 = u_asccdlMaskWidth[0] / 100.0;
      float mh0 = u_asccdlMaskHeight[0] / 100.0;
      float feather0 = u_asccdlMaskFeather[0] / 100.0;
      float opacity0 = u_asccdlMaskOpacity[0] / 100.0;
      float expand0 = u_asccdlMaskExpansion[0] / 100.0;
      bool inv0 = u_asccdlMaskInverted[0] > 0.5;
      int mt0 = int(u_asccdlMaskType[0]);
      
      float ma0 = 0.0;
      if (mt0 == 1) {
        float erx0 = rx0 + expand0;
        float ery0 = ry0 + expand0;
        float dx0 = (px - cx0) / erx0;
        float dy0 = (py - cy0) / ery0;
        float d0 = sqrt(dx0 * dx0 + dy0 * dy0);
        ma0 = 1.0 - smoothstep(1.0 - feather0, 1.0, d0);
      } else {
        float left0 = cx0 - mw0 / 2.0 - expand0;
        float right0 = cx0 + mw0 / 2.0 + expand0;
        float top0 = cy0 - mh0 / 2.0 - expand0;
        float bottom0 = cy0 + mh0 / 2.0 + expand0;
        float dx0 = abs(px - cx0);
        float dy0 = abs(py - cy0);
        float maxD0 = max(abs(px - left0), abs(px - right0));
        maxD0 = max(maxD0, abs(py - top0));
        maxD0 = max(maxD0, abs(py - bottom0));
        float outerD0 = max(dx0, dy0);
        ma0 = 1.0 - smoothstep(outerD0 - feather0, outerD0, maxD0);
      }
      ma0 *= opacity0;
      if (inv0) ma0 = 1.0 - ma0;
      totalMaskAlpha = max(totalMaskAlpha, ma0);
    }
    
    // Mask 1
    if (u_asccdlMaskCount > 1 && u_asccdlMaskEnabled[1] > 0.5) {
      float cx1 = u_asccdlMaskCenterX[1] / 100.0;
      float cy1 = u_asccdlMaskCenterY[1] / 100.0;
      float rx1 = u_asccdlMaskRadiusX[1] / 100.0;
      float ry1 = u_asccdlMaskRadiusY[1] / 100.0;
      float mw1 = u_asccdlMaskWidth[1] / 100.0;
      float mh1 = u_asccdlMaskHeight[1] / 100.0;
      float feather1 = u_asccdlMaskFeather[1] / 100.0;
      float opacity1 = u_asccdlMaskOpacity[1] / 100.0;
      float expand1 = u_asccdlMaskExpansion[1] / 100.0;
      bool inv1 = u_asccdlMaskInverted[1] > 0.5;
      int mt1 = int(u_asccdlMaskType[1]);
      
      float ma1 = 0.0;
      if (mt1 == 1) {
        float erx1 = rx1 + expand1;
        float ery1 = ry1 + expand1;
        float dx1 = (px - cx1) / erx1;
        float dy1 = (py - cy1) / ery1;
        float d1 = sqrt(dx1 * dx1 + dy1 * dy1);
        ma1 = 1.0 - smoothstep(1.0 - feather1, 1.0, d1);
      } else {
        float maxD1 = max(abs(px - (cx1 - mw1 / 2.0 - expand1)), abs(px - (cx1 + mw1 / 2.0 + expand1)));
        maxD1 = max(maxD1, abs(py - (cy1 - mh1 / 2.0 - expand1)));
        maxD1 = max(maxD1, abs(py - (cy1 + mh1 / 2.0 + expand1)));
        float outerD1 = max(abs(px - cx1), abs(py - cy1));
        ma1 = 1.0 - smoothstep(outerD1 - feather1, outerD1, maxD1);
      }
      ma1 *= opacity1;
      if (inv1) ma1 = 1.0 - ma1;
      totalMaskAlpha = max(totalMaskAlpha, ma1);
    }
    
    vec3 c = color;
    
    // Get saturation with safe default (min 0.01 to prevent complete desaturation)
    float sat = max(u_asccdlSaturation, 0.01);
    
    // Step 1: Slope (multiplicative gain) - default to 1.0 if not set
    float slopeR = (u_asccdlSlopeR == 0.0) ? 1.0 : u_asccdlSlopeR;
    float slopeG = (u_asccdlSlopeG == 0.0) ? 1.0 : u_asccdlSlopeG;
    float slopeB = (u_asccdlSlopeB == 0.0) ? 1.0 : u_asccdlSlopeB;
    c.r = c.r * slopeR;
    c.g = c.g * slopeG;
    c.b = c.b * slopeB;
    
    // Step 2: Offset (additive lift)
    c.r = c.r + u_asccdlOffsetR;
    c.g = c.g + u_asccdlOffsetG;
    c.b = c.b + u_asccdlOffsetB;
    
    // Step 3: Power (gamma-style tonal shaping) - default to 1.0, clamp negatives before power
    float powerR = (u_asccdlPowerR == 0.0) ? 1.0 : u_asccdlPowerR;
    float powerG = (u_asccdlPowerG == 0.0) ? 1.0 : u_asccdlPowerG;
    float powerB = (u_asccdlPowerB == 0.0) ? 1.0 : u_asccdlPowerB;
    c = max(c, vec3(0.0));
    c.r = pow(c.r, powerR);
    c.g = pow(c.g, powerG);
    c.b = pow(c.b, powerB);
    
    // Step 4: Saturation - Rec.709 luma separation
    float luma = 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    c = luma + sat * (c - luma);
    
    gradedColor = c;
    
    // Apply mask - blend original and graded based on mask alpha
    // If no masks (maskCount=0), apply grading to entire image
    if (u_asccdlMaskCount > 0) {
      color = mix(color, gradedColor, totalMaskAlpha);
    } else {
      color = gradedColor;
    }
  }
#endif

  // Color Balance (RGB) - three-way color balance with shadows/midtones/highlights
  #ifdef EFFECT_COLORBAL
  if ((u_colorBalanceShadowR != 0.0 || u_colorBalanceShadowG != 0.0 || u_colorBalanceShadowB != 0.0 ||
      u_colorBalanceMidtoneR != 0.0 || u_colorBalanceMidtoneG != 0.0 || u_colorBalanceMidtoneB != 0.0 ||
      u_colorBalanceHighlightR != 0.0 || u_colorBalanceHighlightG != 0.0 || u_colorBalanceHighlightB != 0.0)) {
    
    // Calculate luminance for tonal region determination (Rec.709)
    float luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    
    // Professional tonal masks with proper overlapping transitions
    float shadowMask = 1.0 - smoothstep(0.18, 0.45, luma);
    float highlightMask = smoothstep(0.55, 0.82, luma);
    // Midtone as proper bell curve for true centered tonal region
    float midtoneMask = smoothstep(0.20, 0.45, luma) * (1.0 - smoothstep(0.55, 0.80, luma));
    
    // Normalize masks to prevent tonal energy imbalance
    float totalWeight = shadowMask + midtoneMask + highlightMask + 1e-6;
    shadowMask /= totalWeight;
    midtoneMask /= totalWeight;
    highlightMask /= totalWeight;
    
    // Apply RGB offsets to each tonal region
    vec3 shadowOffset = vec3(u_colorBalanceShadowR, u_colorBalanceShadowG, u_colorBalanceShadowB);
    vec3 midtoneOffset = vec3(u_colorBalanceMidtoneR, u_colorBalanceMidtoneG, u_colorBalanceMidtoneB);
    vec3 highlightOffset = vec3(u_colorBalanceHighlightR, u_colorBalanceHighlightG, u_colorBalanceHighlightB);
    
    // Apply offsets weighted by tonal masks
    color = color + shadowOffset * shadowMask + midtoneOffset * midtoneMask + highlightOffset * highlightMask;
    
    // Final clamp to ensure valid RGB range
    color = clamp(color, 0.0, 1.0);
  }
#endif

  // Visualization modes - applied AFTER all grading as final output transform
  if (u_colorBalanceViewMode == 1) {
    // Monochrome: convert to grayscale (Rec.709)
    float gray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    color.rgb = vec3(gray);
  } else if (u_colorBalanceViewMode == 2) {
    // High Contrast Preview: Extract-style with adjustable threshold and softness
    float gray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    gray = pow(gray, 0.75);
    // Threshold: 0-100 slider maps to 0.0-1.0
    float threshold = u_highContrastThreshold / 100.0;
    // Softness: 0-100 slider maps to 0.0-1.0 range
    float softness = u_highContrastSoftness / 100.0;
    // Calculate bounds with proper clamping to prevent smoothstep edge cases
    float lower = max(0.0, threshold - softness);
    float upper = min(1.0, threshold + softness);
    // Ensure minimum gap to prevent smoothstep(EQUAL, EQUAL, x) undefined behavior
    float gap = upper - lower;
    if (gap < 0.01) {
      float center = clamp(threshold, 0.01, 0.99);
      lower = center - 0.005;
      upper = center + 0.005;
    }
    gray = smoothstep(lower, upper, gray);
    color.rgb = vec3(gray);
  }

  // Standalone Brightness / Contrast / Saturation — one arm per pass, so two
  // same-kind instances each get their own full application instead of the
  // second overwriting the first's uniform.
  #ifdef EFFECT_BRIGHTNESS
    color = clamp(color * u_brightness, 0.0, 1.0);
  #endif
  #ifdef EFFECT_CONTRAST
    color = clamp((color - 0.5) * u_contrast + 0.5, 0.0, 1.0);
  #endif
  #ifdef EFFECT_SATURATION
    float satLum = getLuma(color);
    color = clamp(mix(vec3(satLum), color, u_saturation), 0.0, 1.0);
  #endif

  // Tint - luminance-driven two-color interpolation
  #ifdef EFFECT_TINT
    color = applyTintEffect(color);
  #endif

  // Extract - luminance-threshold masking
  #ifdef EFFECT_EXTRACT
    color = applyExtractEffect(color);
  #endif

  // Unsharp Mask - sharpening effect (applied after blur)
  #ifdef EFFECT_UNSHARP
    color = applyUnsharpMask(v_texCoord);
  #endif

  // Standalone Sharpen - Laplacian kernel (same math as Lumetri sharpen)
  #ifdef EFFECT_SHARPEN
    vec3 sLeft = texture2D(u_texture, v_texCoord - vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 sRight = texture2D(u_texture, v_texCoord + vec2(u_texelSize.x * 2.0, 0.0)).rgb;
    vec3 sTop = texture2D(u_texture, v_texCoord - vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 sBottom = texture2D(u_texture, v_texCoord + vec2(0.0, u_texelSize.y * 2.0)).rgb;
    vec3 sLaplacian = color - (sLeft + sRight + sTop + sBottom) * 0.25;
    float sAmount = u_standaloneSharpenAmount * 0.1;
    color = clamp(color + sLaplacian * sAmount, 0.0, 1.0);
  #endif

  // Vignette - FIXED: proper roundness and feather support + invert
  // NOTE: Should migrate to shared grading/vignette.ts for canonical math
  if (u_vignetteEnabled > 0.5 && u_vignetteAmount != 0.0) {
    // Aspect-corrected distance from center
    vec2 centered = v_texCoord - vec2(0.5);
    // Apply roundness (simplified - would use aspect ratio for full correctness)
    float roundnessFactor = 1.0 + (u_vignetteRoundness / 100.0);
    vec2 adjusted = centered * vec2(1.0, roundnessFactor);
    float dist = length(adjusted) * 2.0; // Normalize to 0-1
    
    // Proper feather band: inner edge = midpoint, outer edge = midpoint + feather
    float innerEdge = u_vignetteMidpoint / 100.0;
    float featherNorm = u_vignetteFeather / 100.0;
    float outerEdge = min(1.0, innerEdge + featherNorm);
    
    // Vignette semantics (corrected — was inverted): effect strength is 0 at
    // the center and ramps to 1 at the outer edge, so positive Amount
    // darkens the frame edges (Premiere behavior) and negative Amount
    // lightens them.
    float vig = smoothstep(innerEdge, outerEdge, dist);
    
    // Invert: flip the vignette (center becomes edge, edge becomes center)
    if (u_vignetteInvert > 0.5) {
      vig = 1.0 - vig;
    }
    
    // Apply with proper direction (negative = lighten)
    float normalizedAmount = u_vignetteAmount / 100.0;
    if (normalizedAmount > 0.0) {
      color = color * (1.0 - vig * normalizedAmount);
    } else {
      color = color + (1.0 - color) * vig * abs(normalizedAmount);
    }
  }
  
  // ===== GLOBAL COLOR GRADING PASS =====
  if (u_globalEnabled > 0.5) {
    // White balance
    color.r += u_globalTemperature * 0.01;
    color.b -= u_globalTemperature * 0.01;
    color.g += u_globalTint * 0.005;
    color = clamp(color, 0.0, 1.0);

    // Exposure
    color.rgb *= pow(2.0, u_globalExposure);

    // Contrast
    color.rgb = (color.rgb - 0.5) * (1.0 + u_globalContrast) + 0.5;

    // Highlights/Shadows/Whites/Blacks
    float gLuma = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    color.rgb += u_globalHighlights * smoothstep(0.5, 1.0, gLuma);
    color.rgb += u_globalShadows * (1.0 - smoothstep(0.0, 0.5, gLuma));
    color.rgb += u_globalWhites * smoothstep(0.8, 1.0, gLuma);
    color.rgb -= u_globalBlacks * (1.0 - smoothstep(0.0, 0.2, gLuma));

    // Saturation
    float gGray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    color.rgb = mix(vec3(gGray), color.rgb, u_globalSaturation);

    // Color Wheels
    float gLumaCW = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
    float gShadowW = 1.0 - smoothstep(0.25, 0.45, gLumaCW);
    float gHighlightW = smoothstep(0.55, 0.75, gLumaCW);
    float gMidtoneW = 1.0 - gShadowW - gHighlightW;
    vec3 gC = color.rgb - vec3(gLumaCW);
    gC += vec3(u_globalShadowsR, u_globalShadowsG, u_globalShadowsB) * gShadowW * 0.01;
    gC += vec3(u_globalMidtonesR, u_globalMidtonesG, u_globalMidtonesB) * gMidtoneW * 0.01;
    gC += vec3(u_globalHighlightsR, u_globalHighlightsG, u_globalHighlightsB) * gHighlightW * 0.01;
    color.rgb = vec3(gLumaCW) + gC;

    // ===== GLOBAL CREATIVE =====
    float gLumCreative = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));

    // Creative Saturation: 0=grayscale, 100=normal, 200=2x
    if (u_globalCreativeSaturation != 100.0) {
      float gCSat = clamp(u_globalCreativeSaturation / 100.0, 0.0, 2.0);
      color.rgb = mix(vec3(gLumCreative), color.rgb, gCSat);
    }

    // Shadow/Highlight Tint with balance
    float gShadowTW = 1.0;
    float gHighlightTW = 1.0;
    if (u_globalTintBalance != 0.0) {
      float gBal = u_globalTintBalance / 100.0;`;
