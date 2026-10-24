import type { ChainTarget } from "./types";


/** Reusable ping-pong render targets for the effect chain.
 *
 *  Allocated once per (context, size) and reused every frame — a multi-pass
 *  chain must NOT allocate a texture per pass per frame, which is the obvious
 *  way to make duplicate effects expensive (fix 5b). Keyed on the context so a
 *  re-init (which creates a new context) discards stale handles. */
export const chainTargetCacheRef: { current: { gl: WebGLRenderingContext | null; size: string; targets: ChainTarget[] } } =
  { current: { gl: null, size: "", targets: [] } };

export function getChainTargets(
  gl: WebGLRenderingContext,
  width: number,
  height: number,
  count: number,
): ChainTarget[] {
  const cache = chainTargetCacheRef.current;
  const size = `${width}x${height}`;
  if (cache.gl !== gl || cache.size !== size || cache.targets.length < count) {
    // Drop the previous generation (different context or canvas size).
    for (const t of cache.targets) {
      gl.deleteFramebuffer(t.framebuffer);
      gl.deleteTexture(t.texture);
    }
    const targets: ChainTarget[] = [];
    for (let i = 0; i < count; i++) {
      const texture = gl.createTexture();
      if (!texture) throw new Error("effect chain: could not allocate render target texture");
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      const framebuffer = gl.createFramebuffer();
      if (!framebuffer) throw new Error("effect chain: could not allocate render target framebuffer");
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
      const status = gl.checkFramebufferStatus(gl.FRAMEBUFFER);
      if (status !== gl.FRAMEBUFFER_COMPLETE) {
        throw new Error(`effect chain: render target incomplete (0x${status.toString(16)})`);
      }
      targets.push({ framebuffer, texture });
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    cache.gl = gl;
    cache.size = size;
    cache.targets = targets;
  }
  return cache.targets;
}

/** Upload one effect instance's own uniforms for its pass.
 *
 *  Every value here comes from THAT instance's `EffectPassUniforms`, which was
 *  built from that instance's params alone. Nothing is inherited from a sibling
 *  instance, which is what makes "change instance N" affect only instance N. */

