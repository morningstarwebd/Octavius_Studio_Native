import {
  generateLUTFromUI,
  createIdentityLUT,
  validateLUT,
  createCurveTextureData,
  DEFAULT_LUT_CONFIG
} from "@/lib/curves/curve-lut";
import { webglTracker } from "../webgl-tracker";
import type { CurvesParams } from "../../engine/lumetri-types";

export function generateCurveTextureData(
  points: { x: number; y: number }[],
  isCircular: boolean = false,
  size: number = 512
): Float32Array {
  if (!points || points.length === 0) {
    return createIdentityLUT(size);
  }
  
  const lut = generateLUTFromUI(points, {
    size,
    isCircular
  });
  
  return validateLUT(lut);
}

/**
 * Create WebGL texture from LUT data
 */
export function createLUTTexture(
  gl: WebGLRenderingContext,
  data: Float32Array,
  width: number = 512,
  height: number = 1
): WebGLTexture | null {
  const texture = gl.createTexture();
  if (!texture) return null;
  webglTracker.trackCreate("textures", "gpu-wrapper");
  
  gl.bindTexture(gl.TEXTURE_2D, texture);
  
  // Use RGBA16F for precision (if available)
  const ext = gl.getExtension('OES_texture_float');
  const halfFloatExt = gl.getExtension('OES_texture_half_float');
  
  if (ext || halfFloatExt) {
    // Use float texture
    gl.texImage2D(
      gl.TEXTURE_2D, 
      0, 
      gl.RGBA, 
      width, 
      height, 
      0, 
      gl.RGBA, 
      halfFloatExt ? halfFloatExt.HALF_FLOAT_OES : gl.FLOAT, 
      data
    );
  } else {
    // Fallback to unsigned byte (lower precision)
    const byteData = new Uint8Array(data.length * 4);
    for (let i = 0; i < data.length; i++) {
      byteData[i * 4 + 0] = Math.round(Math.max(0, Math.min(1, data[i])) * 255);
      byteData[i * 4 + 1] = 0;
      byteData[i * 4 + 2] = 0;
      byteData[i * 4 + 3] = 255;
    }
    gl.texImage2D(
      gl.TEXTURE_2D, 
      0, 
      gl.RGBA, 
      width, 
      height, 
      0, 
      gl.RGBA, 
      gl.UNSIGNED_BYTE, 
      byteData
    );
  }
  
  // Linear filtering for smooth interpolation
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  
  return texture;
}

// Tolerant hex parser for the HSL Secondary "Set" / "Add" colour
// swatch. Accepts "#rgb", "#rrggbb", "rgb(r,g,b)" and falls back
// to a neutral mid-magenta when the value is missing or unparsable
// so the shader always has a valid vec3 to read.
export function parseHexColor(input: string | null | undefined): { r: number; g: number; b: number } {
  if (!input || typeof input !== "string") return { r: 1, g: 0, b: 1 };
  const s = input.trim();
  if (s.startsWith("#")) {
    let hex = s.slice(1);
    if (hex.length === 3) {
      hex = hex.split("").map((c) => c + c).join("");
    }
    if (hex.length === 6 && /^[0-9a-fA-F]{6}$/.test(hex)) {
      return {
        r: parseInt(hex.slice(0, 2), 16) / 255,
        g: parseInt(hex.slice(2, 4), 16) / 255,
        b: parseInt(hex.slice(4, 6), 16) / 255,
      };
    }
    return { r: 1, g: 0, b: 1 };
  }
  const m = s.match(/^rgba?\(([^)]+)\)$/i);
  if (m) {
    const parts = m[1].split(",").map((p) => parseFloat(p.trim()));
    if (parts.length >= 3 && parts.every((n) => Number.isFinite(n))) {
      return {
        r: Math.min(1, Math.max(0, parts[0] / 255)),
        g: Math.min(1, Math.max(0, parts[1] / 255)),
        b: Math.min(1, Math.max(0, parts[2] / 255)),
      };
    }
  }
  return { r: 1, g: 0, b: 1 };
}

