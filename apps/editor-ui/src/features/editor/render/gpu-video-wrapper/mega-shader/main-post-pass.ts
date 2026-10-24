export const MAIN_POST_PASS = `
      if (gBal < 0.0) {
        gShadowTW = 1.0 + abs(gBal);
        gHighlightTW = 1.0 - abs(gBal) * 0.5;
      } else {
        gHighlightTW = 1.0 + abs(gBal);
        gShadowTW = 1.0 - abs(gBal) * 0.5;
      }
    }

    if (u_globalShadowTintR != 0.0 || u_globalShadowTintG != 0.0 || u_globalShadowTintB != 0.0) {
      float gSTMask = (1.0 - gLumCreative) * 0.9 * gShadowTW;
      vec3 gSTintColor = vec3(
        -u_globalShadowTintR * 0.004 + u_globalShadowTintB * 0.002,
        u_globalShadowTintR * 0.004 - u_globalShadowTintG * 0.004,
        u_globalShadowTintG * 0.004 - u_globalShadowTintB * 0.002
      );
      color.rgb += gSTintColor * gSTMask;
    }

    if (u_globalHighlightTintR != 0.0 || u_globalHighlightTintG != 0.0 || u_globalHighlightTintB != 0.0) {
      float gHTMask = gLumCreative * 0.9 * gHighlightTW;
      vec3 gHTintColor = vec3(
        -u_globalHighlightTintR * 0.004 + u_globalHighlightTintB * 0.002,
        u_globalHighlightTintR * 0.004 - u_globalHighlightTintG * 0.004,
        u_globalHighlightTintG * 0.004 - u_globalHighlightTintB * 0.002
      );
      color.rgb += gHTintColor * gHTMask;
    }

    // Vibrance
    if (u_globalVibrance != 0.0) {
      float gPixelSat = abs(color.r - gLumCreative) + abs(color.g - gLumCreative) + abs(color.b - gLumCreative);
      float gVibAmount = u_globalVibrance * 0.01;
      float gSelBoost = gVibAmount * (1.0 - clamp(gPixelSat * 2.0, 0.0, 1.0));
      color.rgb += (color.rgb - vec3(gLumCreative)) * gSelBoost;
    }

    // Faded Film
    if (u_globalFadedFilm != 0.0) {
      float gFade = u_globalFadedFilm * 0.001;
      color.rgb += gFade * 0.08;
      color.rgb = (color.rgb - 0.5) * (1.0 - gFade * 0.4) + 0.5;
    }

    // Global Sharpen
    if (u_globalSharpen > 0.0) {
      vec3 gLeft = texture2D(u_texture, v_texCoord - vec2(u_texelSize.x * 2.0, 0.0)).rgb;
      vec3 gRight = texture2D(u_texture, v_texCoord + vec2(u_texelSize.x * 2.0, 0.0)).rgb;
      vec3 gTop = texture2D(u_texture, v_texCoord - vec2(0.0, u_texelSize.y * 2.0)).rgb;
      vec3 gBottom = texture2D(u_texture, v_texCoord + vec2(0.0, u_texelSize.y * 2.0)).rgb;
      vec3 gLap = color.rgb - (gLeft + gRight + gTop + gBottom) * 0.25;
      color.rgb = clamp(color.rgb + gLap * u_globalSharpen * 0.1, 0.0, 1.0);
    }

    // ===== GLOBAL RGB CURVES =====
    if (u_globalRgbCurveMaster != 0.0) {
      color.r = applyCurve(color.r, u_globalRgbCurveMaster);
      color.g = applyCurve(color.g, u_globalRgbCurveMaster);
      color.b = applyCurve(color.b, u_globalRgbCurveMaster);
    }
    if (u_globalRgbCurveRed != 0.0) {
      float gEff = u_globalRgbCurveRed * 0.01;
      color.r += gEff * (1.0 - color.r);
      color.g -= gEff * 0.3 * color.r;
      color.b -= gEff * 0.3 * color.r;
    }
    if (u_globalRgbCurveGreen != 0.0) {
      float gEff = u_globalRgbCurveGreen * 0.01;
      color.g += gEff * (1.0 - color.g);
      color.r -= gEff * 0.3 * color.g;
      color.b -= gEff * 0.3 * color.g;
    }
    if (u_globalRgbCurveBlue != 0.0) {
      float gEff = u_globalRgbCurveBlue * 0.01;
      color.b += gEff * (1.0 - color.b);
      color.r -= gEff * 0.3 * color.b;
      color.g -= gEff * 0.3 * color.b;
    }


    // ===== RANGE-BASED HSL SECONDARY (Lumetri per-clip) =====
    // Builds a per-pixel mask from the H/S/L key range, then blends
    // the correction in only where the mask is non-zero. Mirrors
    // the implementation in the standalone ColorGradingPipeline
    // shader so the per-clip u_hsl* uniforms actually do something.
    // u_hslEnabled gates the whole block; the legacy single-target
    // path below remains as a fallback for clips still using the
    // simplified grading surface.
    // The HSL block always runs while the effect is enabled. The old
    // "any non-default uniform" gating meant the block silently
    // skipped when the user just opened the panel with default
    // ranges, which made the mask preview and corrections look
    // broken. With full default ranges the mask is 1.0 everywhere
    // (corrections apply globally) and Show Mask renders a flat
    // color/gray/colored plate, which is the expected Premiere/Resolve
    // behaviour.
    #ifdef EFFECT_LUMETRI
  if (u_hslEnabled > 0.5) {
      // Convert current pixel to HSL (h in 0..1, s and l in 0..1)
      float gCmax2 = max(max(color.r, color.g), color.b);
      float gCmin2 = min(min(color.r, color.g), color.b);
      float gCDelta2 = gCmax2 - gCmin2;
      float gPixH = 0.0;
      if (gCDelta2 > 0.001) {
        if (gCmax2 == color.r) gPixH = mod((color.g - color.b) / gCDelta2, 6.0);
        else if (gCmax2 == color.g) gPixH = (color.b - color.r) / gCDelta2 + 2.0;
        else gPixH = (color.r - color.g) / gCDelta2 + 4.0;
        gPixH /= 6.0;
        if (gPixH < 0.0) gPixH += 1.0;
      }
      float gPixL = (gCmax2 + gCmin2) * 0.5;
      float gPixS = gCDelta2 > 0.001 ? gCDelta2 / (1.0 - abs(2.0 * gPixL - 1.0)) : 0.0;
      // Rec.709 luma for the L slider (matches Premiere behavior)
      float gRecLuma = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));

      // Hue mask: boundary-feathered window with wraparound support.
      // Feather is proportional to the range width (u_hslFeather percent of
      // the width, minimum 0.005 of full range) so narrow user-picked ranges
      // still produce a usable mask. The old formula had the
      // feathers inside the range which ate the inside and made
      // the mask drop to 0 at the exact range bounds.
      // u_hslFeather is the canonical hslSecondary.refine.feather field:
      // 2 (the default) is the 2 % that used to be hard-coded here.
      float gFeatherPct = u_hslFeather * 0.01;
      float gHMn = u_hslHueMin / 360.0;
      float gHMx = u_hslHueMax / 360.0;
      float gHWidth = abs(gHMx - gHMn);
      if (gHWidth > 0.999) gHWidth = 1.0;
      float gHFeather = max(0.005, gHWidth * gFeatherPct);
      float gHueMask;
      if (gHMx >= gHMn) {
        gHueMask = smoothstep(gHMn - gHFeather, gHMn, gPixH) *
                    (1.0 - smoothstep(gHMx, gHMx + gHFeather, gPixH));
      } else {
        // Wraparound: pixel is selected if it is at or above gHMn
        // OR at or below gHMx. Each side gets its own feather.
        gHueMask = max(
          smoothstep(gHMn - gHFeather, gHMn, gPixH),
          1.0 - smoothstep(gHMx, gHMx + gHFeather, gPixH)
        );
      }
      // Saturation mask: same boundary-feathered window.
      float gSMn = u_hslSatMin / 100.0;
      float gSMx = u_hslSatMax / 100.0;
      float gSWidth = abs(gSMx - gSMn);
      if (gSWidth > 0.999) gSWidth = 1.0;
      float gSFeather = max(0.005, gSWidth * gFeatherPct);
      float gSatMask = smoothstep(gSMn - gSFeather, gSMn, gPixS) *
                        (1.0 - smoothstep(gSMx, gSMx + gSFeather, gPixS));
      // Luma mask: same boundary-feathered window (Rec.709 luma).
      float gLMn = u_hslLumMin / 100.0;
      float gLMx = u_hslLumMax / 100.0;
      float gLWidth = abs(gLMx - gLMn);
      if (gLWidth > 0.999) gLWidth = 1.0;
      float gLFeather = max(0.005, gLWidth * gFeatherPct);
      float gLumMask = smoothstep(gLMn - gLFeather, gLMn, gRecLuma) *
                        (1.0 - smoothstep(gLMx, gLMx + gLFeather, gRecLuma));

      float gMask = gHueMask * gSatMask * gLumMask;

      // Refine: Denoise + Blur. Both are 0-100 sliders mapped to
      // 0-25 px box-blur radii, so a small slider movement already
      // produces a visible effect on the mask. gHSLCleanedMask does
      // a real (2r+1)^2 box average which kills single-pixel noise
      // and softens the selection edge into the surrounding image.
      // Denoise is added on top of Blur so users can pre-clean and
      // then feather in one pass.
      float gDenoiseR = floor(u_hslDenoise * 0.25); // 0..25 px
      float gBlurR    = floor(u_hslBlur    * 0.25); // 0..25 px
      float gTotalR   = min(gDenoiseR + gBlurR, 25.0);
      if (gTotalR > 0.5) {
        gMask = gHSLCleanedMask(v_texCoord, gTotalR);
      }

      // Optional inversion. Matches the panel's Invert checkbox.
      float gEffectiveMask = u_hslInvert > 0.5 ? (1.0 - gMask) : gMask;

      // Show Mask branch: render the mask instead of correction.
      // u_hslColorOrGray encodes the preview mode as 0/1/2 so we
      // can keep a single float uniform and still distinguish the
      // three Premiere/Resolve-style previews.
      if (u_hslShowMask > 0.5) {
        if (u_hslColorOrGray > 1.5) {
          // Colored: tint the masked area with the Set/Add key
          // color so the user sees the literal colour they picked
          // (or the first Add colour as a fallback). Unselected
          // pixels go to a dark plate. Brightness of the tint
          // scales with the mask so partial selections show up as
          // a partial tint instead of a hard rectangle.
          vec3 gKeyTint = u_hslKeyColor;
          color.rgb = mix(vec3(0.05), gKeyTint, gEffectiveMask * u_hslShowMaskOpacity);
        } else if (u_hslColorOrGray > 0.5) {
          // Gray: pure mask as grayscale, blended over the original
          // so the user can still see the image behind.
          color.rgb = mix(color.rgb, vec3(gEffectiveMask), u_hslShowMaskOpacity);
        } else {
          // Color: unselected pixels go to a dark plate, selected
          // pixels keep their original color. Standard Premiere/
          // Resolve mask preview.
          color.rgb = mix(vec3(0.05), color.rgb, gEffectiveMask * u_hslShowMaskOpacity);
        }
      } else if (gMask > 0.001) {
        // Apply correction: color wheel, saturation, contrast
        vec3 gOriginal = color.rgb;
        vec3 gCorrected = gOriginal;
        // Color wheel: hue rotation driven by (R-G) channel diff
        if (u_hslColorR != 0.0 || u_hslColorG != 0.0 || u_hslColorB != 0.0) {
          float gHueShift = (u_hslColorR - u_hslColorG) * 0.005;
          float gH = fract(gPixH + gHueShift + 1.0);
          float gHslS2 = gPixS;
          float gHslL2 = gPixL;
          float gQ2 = gHslL2 < 0.5 ? gHslL2 * (1.0 + gHslS2) : gHslL2 + gHslS2 - gHslL2 * gHslS2;
          float gP2 = 2.0 * gHslL2 - gQ2;
          float gRmod = gH + 1.0/3.0; if (gRmod > 1.0) gRmod -= 1.0; if (gRmod < 0.0) gRmod += 1.0;
          float gGmod = gH; if (gGmod > 1.0) gGmod -= 1.0; if (gGmod < 0.0) gGmod += 1.0;
          float gBmod = gH - 1.0/3.0; if (gBmod > 1.0) gBmod -= 1.0; if (gBmod < 0.0) gBmod += 1.0;
          float gRout, gGout, gBout;
          if (gRmod < 1.0/6.0) gRout = gP2 + (gQ2 - gP2) * 6.0 * gRmod;
          else if (gRmod < 1.0/2.0) gRout = gQ2;
          else if (gRmod < 2.0/3.0) gRout = gP2 + (gQ2 - gP2) * (2.0/3.0 - gRmod) * 6.0;
          else gRout = gP2;
          if (gGmod < 1.0/6.0) gGout = gP2 + (gQ2 - gP2) * 6.0 * gGmod;
          else if (gGmod < 1.0/2.0) gGout = gQ2;
          else if (gGmod < 2.0/3.0) gGout = gP2 + (gQ2 - gP2) * (2.0/3.0 - gGmod) * 6.0;
          else gGout = gP2;
          if (gBmod < 1.0/6.0) gBout = gP2 + (gQ2 - gP2) * 6.0 * gBmod;
          else if (gBmod < 1.0/2.0) gBout = gQ2;
          else if (gBmod < 2.0/3.0) gBout = gP2 + (gQ2 - gP2) * (2.0/3.0 - gBmod) * 6.0;
          else gBout = gP2;
          gCorrected = vec3(gRout, gGout, gBout);
        }
        // Saturation: blend toward luma.
        if (u_hslSaturation != 0.0) {
          float gSatGray = dot(gCorrected, vec3(0.2126, 0.7152, 0.0722));
          float gSatK = 1.0 + u_hslSaturation * 0.015;
          gCorrected = mix(vec3(gSatGray), gCorrected, gSatK);
        }
        // Contrast with pivot at 0.5.
        if (u_hslContrast != 0.0) {
          gCorrected = (gCorrected - 0.5) * (1.0 + u_hslContrast * 0.015) + 0.5;
        }
        // Temperature: warm/cool shift. Positive = warmer, negative = cooler.
        if (u_hslTemperature != 0.0) {
          float gTempK = u_hslTemperature * 0.008;
          gCorrected.r += gTempK * (1.0 - gCorrected.r);
          gCorrected.b -= gTempK * (1.0 - gCorrected.b);
        }
        // Tint: green <-> magenta.
        if (u_hslTint != 0.0) {
          float gTintK = u_hslTint * 0.006;
          gCorrected.g -= gTintK * (1.0 - gCorrected.g);
          gCorrected.r += gTintK * 0.5 * (1.0 - gCorrected.r);
          gCorrected.b += gTintK * 0.5 * (1.0 - gCorrected.b);
        }
        // Sharpen: unsharp mask on the corrected pixel. 3x3 box blur
        // against the source texture at v_texCoord then add the
        // high-frequency difference back. Kept cheap because it runs
        // after the mask and only on masked pixels.
        if (u_hslSharpen > 0.5) {
          vec2 gShPx = u_texelSize;
          vec3 gShBlur = vec3(0.0);
          gShBlur += texture2D(u_texture, v_texCoord + vec2(-gShPx.x, -gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( 0.0,   -gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( gShPx.x, -gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2(-gShPx.x,  0.0  )).rgb;
          gShBlur += texture2D(u_texture, v_texCoord).rgb * 4.0;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( gShPx.x,  0.0  )).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2(-gShPx.x,  gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( 0.0,    gShPx.y)).rgb;
          gShBlur += texture2D(u_texture, v_texCoord + vec2( gShPx.x,  gShPx.y)).rgb;
          gShBlur /= 12.0;
          float gShAmount = u_hslSharpen * 0.01;
          gCorrected += (gCorrected - gShBlur) * gShAmount;
          gCorrected = clamp(gCorrected, 0.0, 1.0);
        }
        // Final composite: lerp by mask.
        color.rgb = mix(gOriginal, gCorrected, gEffectiveMask);
      }
    }
#endif

    // ===== GLOBAL HSL SECONDARY CORRECTION =====
    if (u_globalCorrectionR != 0.0 || u_globalCorrectionG != 0.0 || u_globalCorrectionB != 0.0 ||
        u_globalCorrectionTemp != 0.0 || u_globalCorrectionTint != 0.0 ||
        u_globalCorrectionContrast != 0.0 || u_globalCorrectionSat != 0.0) {
      // HSL key-based selection (simplified: apply to all pixels weighted by hue proximity)
      float gHslH = u_globalHslH / 360.0;
      float gHslS = u_globalHslS / 100.0;
      float gHslL = u_globalHslL / 100.0;

      // Convert current pixel to HSL-like
      float gCmax = max(max(color.r, color.g), color.b);
      float gCmin = min(min(color.r, color.g), color.b);
      float gCDelta = gCmax - gCmin;
      float gPixH = 0.0;
      if (gCDelta > 0.001) {
        if (gCmax == color.r) gPixH = mod((color.g - color.b) / gCDelta, 6.0);
        else if (gCmax == color.g) gPixH = (color.b - color.r) / gCDelta + 2.0;
        else gPixH = (color.r - color.g) / gCDelta + 4.0;
        gPixH /= 6.0;
        if (gPixH < 0.0) gPixH += 1.0;
      }
      float gPixL = (gCmax + gCmin) * 0.5;
      float gPixS = gCDelta > 0.001 ? gCDelta / (1.0 - abs(2.0 * gPixL - 1.0)) : 0.0;

      // Proximity weight based on hue distance
      float gHueDist = abs(gPixH - gHslH);
      if (gHueDist > 0.5) gHueDist = 1.0 - gHueDist;
      float gHueWeight = 1.0 - smoothstep(0.0, 0.15, gHueDist);

      // Saturation/Luminance range weights
      float gSatWeight = 1.0 - smoothstep(0.0, 0.3, abs(gPixS - gHslS));
      float gLumWeight = 1.0 - smoothstep(0.0, 0.3, abs(gPixL - gHslL));

      float gMaskWeight = gHueWeight * gSatWeight * gLumWeight;

      if (gMaskWeight > 0.01) {
        // Apply color correction
        color.r += (u_globalCorrectionR * 0.01 + u_globalCorrectionTemp * 0.0008) * gMaskWeight;
        color.g += (u_globalCorrectionG * 0.01 + u_globalCorrectionTint * 0.0006) * gMaskWeight;
        color.b += (u_globalCorrectionB * 0.01 - u_globalCorrectionTemp * 0.001) * gMaskWeight;

        // Contrast
        if (u_globalCorrectionContrast != 0.0) {
          color.rgb = mix(color.rgb, (color.rgb - 0.5) * (1.0 + u_globalCorrectionContrast * 0.04) + 0.5, gMaskWeight);
        }

        // Saturation
        if (u_globalCorrectionSat != 0.0) {
          float gCorrGray = dot(color.rgb, vec3(0.2126, 0.7152, 0.0722));
          float gCorrSatFactor = 1.0 + u_globalCorrectionSat * 0.01;
          color.rgb = mix(color.rgb, mix(vec3(gCorrGray), color.rgb, gCorrSatFactor), gMaskWeight);
        }
      }
    }

    // Global Vignette
    if (u_globalVigAmount != 0.0) {
      vec2 gCentered = v_texCoord - vec2(0.5);
      float gRoundF = 1.0 + (u_globalVigRoundness / 100.0);
      vec2 gAdjusted = gCentered * vec2(1.0, gRoundF);
      float gDist = length(gAdjusted) * 2.0;
      float gInner = u_globalVigMidpoint / 100.0;
      float gFeatherN = u_globalVigFeather / 100.0;
      float gOuter = min(1.0, gInner + gFeatherN);
      // Same corrected semantics as the per-clip vignette: darkens edges.
      float gVig = smoothstep(gInner, gOuter, gDist);
      if (u_globalVigInvert > 0.5) gVig = 1.0 - gVig;
      float gNormAmt = u_globalVigAmount / 100.0;
      if (gNormAmt > 0.0) {
        color.rgb *= (1.0 - gVig * gNormAmt);
      } else {
        color.rgb = color.rgb + (1.0 - color.rgb) * gVig * abs(gNormAmt);
      }
    }
  }

  color = clamp(color, 0.0, 1.0);
  gl_FragColor = vec4(color, texColor.a);
}`;
