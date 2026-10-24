export const COLOR_SPACE = `
      total += weight;
    }
  }
  return (color / max(total, 0.001)).rgb;
}

// Directional Blur helper
// Blurs image along a direction without stretching
// B(x,y) = weighted average of pixels along direction θ
vec3 applyDirectionalBlur(vec2 uv) {
  float blurLen = u_directionalBlurLength;
  if (blurLen < 0.001) return texture2D(u_texture, uv).rgb;
  // Convert angle to radians and compute direction vector
  float angleRad = u_directionalBlurAngle * 3.14159265 / 180.0;
  vec2 dir = vec2(cos(angleRad), sin(angleRad));
  // Fixed number of samples for consistent quality
  int numSamples = 20;
  float totalWeight = 0.0;
  vec4 color = vec4(0.0);
  for (int i = -20; i <= 20; i++) {
    if (i < -numSamples || i > numSamples) continue;
    float fi = float(i);
    // Step size: spread samples evenly across blur length
    float stepPixels = blurLen / float(numSamples);
    // Current sample offset in pixels
    float sampleOffset = fi * stepPixels;
    // Convert pixel offset to UV space
    vec2 offset = dir * sampleOffset * u_texelSize;
    // Calculate sample position
    vec2 sampleUV = uv + offset;
    // SKIP samples outside image bounds - don't clamp to edge
    // This prevents stretching at edges
    if (sampleUV.x < 0.0 || sampleUV.x > 1.0 || sampleUV.y < 0.0 || sampleUV.y > 1.0) continue;
    // Gaussian-like weight: center pixel has highest weight
    float weight = 1.0 - abs(fi) / float(numSamples + 1);
    color += texture2D(u_texture, sampleUV) * weight;
    totalWeight += weight;
  }
  // If no valid samples (shouldn't happen unless blurLen is huge), return original
  if (totalWeight < 0.001) return texture2D(u_texture, uv).rgb;
  return (color / totalWeight).rgb;
}

// Reduce Interlace Flicker helper
vec3 applyReduceFlicker(vec2 uv) {
  float radius = u_reduceFlickerSoftness * 0.02;
  if (radius < 0.001) return texture2D(u_texture, uv).rgb;
  vec4 color = texture2D(u_texture, uv);
  vec4 above = texture2D(u_texture, uv + vec2(0.0, u_texelSize.y * radius));
  vec4 below = texture2D(u_texture, uv - vec2(0.0, u_texelSize.y * radius));
  return mix(color.rgb, (above.rgb + below.rgb) * 0.5, 0.5);
}

// Unsharp Mask helper
// Core equation: Output = Original + Amount × (Original − GaussianBlur(Original))
// if |Original - Blur| > Threshold: apply sharpening
vec3 applyUnsharpMask(vec2 uv) {
  vec4 original = texture2D(u_texture, uv);
  // Radius = Gaussian blur sigma for edge extraction (0.1-64 pixels)
  // Larger radius = broader edge detection
  float sigma = max(0.1, u_unsharpMaskRadius);
  // Kernel size: 3σ captures 99.7% of Gaussian distribution
  int kernelSize = int(clamp(ceil(sigma * 3.0), 1.0, 16.0));
  // Step 1: Create blurred version using Gaussian blur
  // Blurred = GaussianBlur(Original, Radius)
  vec4 blurred = vec4(0.0);
  float totalWeight = 0.0;
  for (int x = -16; x <= 16; x++) {
    for (int y = -16; y <= 16; y++) {
      if (float(x) > float(kernelSize) || float(-x) > float(kernelSize) || float(y) > float(kernelSize) || float(-y) > float(kernelSize)) continue;
      // Gaussian weight: G(x,y) = e^(-(x² + y²)/(2σ²))
      float dist2 = float(x * x + y * y);
      float weight = exp(-dist2 / (2.0 * sigma * sigma));
      vec2 offset = vec2(float(x), float(y)) * u_texelSize;
      blurred += texture2D(u_texture, uv + offset) * weight;
      totalWeight += weight;
    }
  }
  blurred /= max(totalWeight, 0.001);
  // Step 2: Edge Difference = Original - Blurred
  // Flat areas cancel out, only edges remain
  vec3 edgeMask = original.rgb - blurred.rgb;
  // Step 3: Threshold evaluation
  // if |Original - Blurred| > Threshold: sharpen, else: ignore
  // Threshold prevents sharpening noise and small differences
  float thresholdNorm = u_unsharpMaskThreshold / 255.0;
  vec3 absDiff = abs(edgeMask);
  float maxDiff = max(absDiff.r, max(absDiff.g, absDiff.b));
  // Hard threshold: sharpen only if difference exceeds threshold
  float thresholdMask = step(thresholdNorm, maxDiff);
  // Step 4: Apply sharpening
  // Output = Original + Amount × EdgeMask
  // Amount 0-500, divide by 100 to get 0-5x multiplier
  float amountScale = u_unsharpMaskAmount * 0.01;
  vec3 sharpened = original.rgb + edgeMask * amountScale * thresholdMask;
  return clamp(sharpened, 0.0, 1.0);
}

// Tint helper: apply luminance-driven two-color interpolation
// F = (1 - A) * P + A * [(1 - L) * Bm + L * Wm]
vec3 applyTintEffect(vec3 color) {
  // Rec.601 luminance (matches Premiere Pro)
  float L = dot(color, vec3(0.299, 0.587, 0.114));
  // Two-color interpolation based on luminance
  vec3 tinted = mix(u_tintBlack, u_tintWhite, L);
  // Blend with original using amount
  return mix(color, tinted, u_tintAmount);
}

// Vignette
uniform float u_vignetteEnabled;
uniform float u_vignetteAmount;
uniform float u_vignetteMidpoint;
uniform float u_vignetteRoundness;
uniform float u_vignetteFeather;
uniform float u_vignetteInvert;

// ASC CDL
uniform float u_asccdlEnabled;
uniform float u_asccdlSlopeR;
uniform float u_asccdlSlopeG;
uniform float u_asccdlSlopeB;
uniform float u_asccdlOffsetR;
uniform float u_asccdlOffsetG;
uniform float u_asccdlOffsetB;
uniform float u_asccdlPowerR;
uniform float u_asccdlPowerG;
uniform float u_asccdlPowerB;
uniform float u_asccdlSaturation;

// ASC CDL Mask Uniforms
uniform int u_asccdlMaskCount;
uniform float u_asccdlMaskEnabled[8];
uniform float u_asccdlMaskType[8]; // 0=rect, 1=oval, 2=polygon
uniform float u_asccdlMaskCenterX[8];
uniform float u_asccdlMaskCenterY[8];
uniform float u_asccdlMaskRadiusX[8];
uniform float u_asccdlMaskRadiusY[8];
uniform float u_asccdlMaskWidth[8];
uniform float u_asccdlMaskHeight[8];
uniform float u_asccdlMaskFeather[8];
uniform float u_asccdlMaskOpacity[8];
uniform float u_asccdlMaskExpansion[8];
uniform float u_asccdlMaskInverted[8];

float getLuma(vec3 c) {
  return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

float applyCurve(float value, float curveValue) {
  float deviation = curveValue * 0.004;
  return value + deviation * (value - 0.5) * 2.0;
}

// RGB to HSL conversion
vec3 rgb2hsl(vec3 c) {
  // Defensive clamp: out-of-range inputs cause extreme saturation values
  // (denominator approaches 0 when maxC+minC > 2.0 or < 0.0)
  c = clamp(c, 0.0, 1.0);
  float maxC = max(max(c.r, c.g), c.b);
  float minC = min(min(c.r, c.g), c.b);
  float l = (maxC + minC) / 2.0;
  float h = 0.0;
  float s = 0.0;
  
  if (maxC != minC) {
    float d = maxC - minC;
    float denominator = l > 0.5 ? (2.0 - maxC - minC) : (maxC + minC);
    s = d / max(denominator, 0.00001);
    
    if (maxC == c.r) {
      h = (c.g - c.b) / d + (c.g < c.b ? 6.0 : 0.0);
    } else if (maxC == c.g) {
      h = (c.b - c.r) / d + 2.0;
    } else {
      h = (c.r - c.g) / d + 4.0;
    }
    h /= 6.0;
  }
  
  return vec3(h, s, l);
}

// HSL to RGB conversion
float hue2rgb(float p, float q, float t) {
  if (t < 0.0) t += 1.0;
  if (t > 1.0) t -= 1.0;
  if (t < 1.0/6.0) return p + (q - p) * 6.0 * t;
  if (t < 1.0/2.0) return q;
  if (t < 2.0/3.0) return p + (q - p) * (2.0/3.0 - t) * 6.0;
  return p;
}

vec3 hsl2rgb(vec3 c) {
  if (c.y == 0.0) {
    return vec3(c.z);
  }
  
  float q = c.z < 0.5 ? c.z * (1.0 + c.y) : c.z + c.y - c.z * c.y;
  float p = 2.0 * c.z - q;
  
  return vec3(
    hue2rgb(p, q, c.x + 1.0/3.0),
    hue2rgb(p, q, c.x),
    hue2rgb(p, q, c.x - 1.0/3.0)
  );
}

// Linear interpolation
float lerp(float a, float b, float t) {
  return a + (b - a) * t;
}

// Interpolate for hue-based curves (circular piecewise)
// FIXED: Uses proper circular interpolation between adjacent points
// WebGL 1.0 compatible - fully unrolled
float interpolateHueCurveFixed(float inputX, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                            vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  if (count == 0) return 128.0;
  if (count == 1) return p0.y;
  
  // Check each adjacent pair - unrolled for WebGL 1.0
  // Pair 0-1
  if (count > 1) {
    // Handle wraparound case (points far apart on hue circle)
    if (p1.x < p0.x || abs(p1.x - p0.x) > 200.0) {
      // Wraparound: input is either at end (near 255) or beginning (near 0)
      if (inputX >= p0.x || inputX <= p1.x) {
        float t = (inputX >= p0.x) ? (inputX - p0.x) / (255.0 - p0.x + p1.x + 0.001) : (inputX + 255.0 - p0.x) / (255.0 - p0.x + p1.x + 0.001);
        return lerp(p0.y, p1.y, t);
      }
    } else {
      // Normal case - input between p0 and p1
      if (inputX >= p0.x && inputX <= p1.x) {
        return lerp(p0.y, p1.y, (inputX - p0.x) / (p1.x - p0.x + 0.001));
      }
    }
  }
  
  // Pair 1-2
  if (count > 2) {
    if (p2.x < p1.x || abs(p2.x - p1.x) > 200.0) {
      if (inputX >= p1.x || inputX <= p2.x) {
        float t = (inputX >= p1.x) ? (inputX - p1.x) / (255.0 - p1.x + p2.x + 0.001) : (inputX + 255.0 - p1.x) / (255.0 - p1.x + p2.x + 0.001);
        return lerp(p1.y, p2.y, t);
      }
    } else {
      if (inputX >= p1.x && inputX <= p2.x) {
        return lerp(p1.y, p2.y, (inputX - p1.x) / (p2.x - p1.x + 0.001));
      }
    }
  }
  
  // Pair 2-3
  if (count > 3) {
    if (p3.x < p2.x || abs(p3.x - p2.x) > 200.0) {
      if (inputX >= p2.x || inputX <= p3.x) {
        float t = (inputX >= p2.x) ? (inputX - p2.x) / (255.0 - p2.x + p3.x + 0.001) : (inputX + 255.0 - p2.x) / (255.0 - p2.x + p3.x + 0.001);
        return lerp(p2.y, p3.y, t);
      }
    } else {
      if (inputX >= p2.x && inputX <= p3.x) {
        return lerp(p2.y, p3.y, (inputX - p2.x) / (p3.x - p2.x + 0.001));
      }
    }
  }
  
  // Pair 3-4
  if (count > 4) {
    if (p4.x < p3.x || abs(p4.x - p3.x) > 200.0) {
      if (inputX >= p3.x || inputX <= p4.x) {
        float t = (inputX >= p3.x) ? (inputX - p3.x) / (255.0 - p3.x + p4.x + 0.001) : (inputX + 255.0 - p3.x) / (255.0 - p3.x + p4.x + 0.001);
        return lerp(p3.y, p4.y, t);
      }
    } else {
      if (inputX >= p3.x && inputX <= p4.x) {
        return lerp(p3.y, p4.y, (inputX - p3.x) / (p4.x - p3.x + 0.001));
      }
    }
  }
  
  // Pair 4-5
  if (count > 5) {
    if (p5.x < p4.x || abs(p5.x - p4.x) > 200.0) {
      if (inputX >= p4.x || inputX <= p5.x) {
        float t = (inputX >= p4.x) ? (inputX - p4.x) / (255.0 - p4.x + p5.x + 0.001) : (inputX + 255.0 - p4.x) / (255.0 - p4.x + p5.x + 0.001);
        return lerp(p4.y, p5.y, t);
      }
    } else {
      if (inputX >= p4.x && inputX <= p5.x) {
        return lerp(p4.y, p5.y, (inputX - p4.x) / (p5.x - p4.x + 0.001));
      }
    }
  }
  
  // Pair 5-6
  if (count > 6) {
    if (p6.x < p5.x || abs(p6.x - p5.x) > 200.0) {
      if (inputX >= p5.x || inputX <= p6.x) {
        float t = (inputX >= p5.x) ? (inputX - p5.x) / (255.0 - p5.x + p6.x + 0.001) : (inputX + 255.0 - p5.x) / (255.0 - p5.x + p6.x + 0.001);
        return lerp(p5.y, p6.y, t);
      }
    } else {
      if (inputX >= p5.x && inputX <= p6.x) {
        return lerp(p5.y, p6.y, (inputX - p5.x) / (p6.x - p5.x + 0.001));
      }
    }
  }
  
  // Pair 6-7
  if (count > 7) {
    if (p7.x < p6.x || abs(p7.x - p6.x) > 200.0) {
      if (inputX >= p6.x || inputX <= p7.x) {
        float t = (inputX >= p6.x) ? (inputX - p6.x) / (255.0 - p6.x + p7.x + 0.001) : (inputX + 255.0 - p6.x) / (255.0 - p6.x + p7.x + 0.001);
        return lerp(p6.y, p7.y, t);
      }
    } else {
      if (inputX >= p6.x && inputX <= p7.x) {
        return lerp(p6.y, p7.y, (inputX - p6.x) / (p7.x - p6.x + 0.001));
      }
    }
  }
  
  // Pair 7-8
  if (count > 8) {
    if (p8.x < p7.x || abs(p8.x - p7.x) > 200.0) {
      if (inputX >= p7.x || inputX <= p8.x) {
        float t = (inputX >= p7.x) ? (inputX - p7.x) / (255.0 - p7.x + p8.x + 0.001) : (inputX + 255.0 - p7.x) / (255.0 - p7.x + p8.x + 0.001);
        return lerp(p7.y, p8.y, t);
      }
    } else {
      if (inputX >= p7.x && inputX <= p8.x) {
        return lerp(p7.y, p8.y, (inputX - p7.x) / (p8.x - p7.x + 0.001));
      }
    }
  }
  
  // Pair 8-9
  if (count > 9) {
    if (p9.x < p8.x || abs(p9.x - p8.x) > 200.0) {
      if (inputX >= p8.x || inputX <= p9.x) {
        float t = (inputX >= p8.x) ? (inputX - p8.x) / (255.0 - p8.x + p9.x + 0.001) : (inputX + 255.0 - p8.x) / (255.0 - p8.x + p9.x + 0.001);
        return lerp(p8.y, p9.y, t);
      }
    } else {
      if (inputX >= p8.x && inputX <= p9.x) {
        return lerp(p8.y, p9.y, (inputX - p8.x) / (p9.x - p8.x + 0.001));
      }
    }
  }
  
// Edge cases - handle wraparound (red at both 0 and 255)
  // If near beginning (0-10) also check last points
  if (inputX < 10.0) {
    if (count > 0) {
      float t = (inputX + 10.0) / 10.0;
      return mix(p9.y, p0.y, t);
    }
  }
  // If near end (245-255) also check first points  
  if (inputX > 245.0 && count > 0) {
    float t = (inputX - 245.0) / 10.0;
    return mix(p9.y, p0.y, t);
  }
  // Edge cases - return neutral (128) when input is outside point range
  if (inputX < p0.x) return 128.0;
  if (inputX > p9.x) return 128.0;
  return clamp(p9.y, 0.0, 255.0);
}

// Legacy wrapper - uses new fixed interpolation
float interpolateHueCurve(float inputX, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                        vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  return interpolateHueCurveFixed(inputX, p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, count);
}

// Interpolate for non-circular curves (luma/sat based) - WebGL 1 compatible
float interpolateLinearCurve(float inputX, vec3 p0, vec3 p1, vec3 p2, vec3 p3, vec3 p4,
                             vec3 p5, vec3 p6, vec3 p7, vec3 p8, vec3 p9, int count) {
  if (count == 0) return 128.0;`;
