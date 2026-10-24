export const VERTEX_SHADER = `
precision highp float;
attribute vec2 a_position;
attribute vec2 a_texCoord;
uniform float u_flipY;
varying vec2 v_texCoord;
// The quad's OWN coordinate, never flipped. Effects that need a stable
// position-in-the-output must use this: v_texCoord is the INPUT TEXTURE's
// coordinate, so it flips meaning between the source pass and an FBO pass
// (that is what u_flipY compensates). Anything reading a pass-independent
// position — the ASC CDL mask maths is the live case — would otherwise move
// depending on how many effects sit earlier in the chain.
varying vec2 v_quadCoord;

void main() {
  gl_Position = vec4(a_position, 0.0, 1.0);
  v_quadCoord = a_texCoord;
  // ── WHY THE FLIP IS A UNIFORM AND NOT A CONSTANT ──────────────────────────
  // The flip compensates the SOURCE texture's orientation, not the quad's, so
  // it is correct only while sampling that source.
  //
  // The DOM video is uploaded with UNPACK_FLIP_Y_WEBGL left at its default
  // (false), so the video's TOP row lands at v=0 — the opposite of the GL
  // convention this quad assumes, and the flip is what corrects it.
  //
  // A ping-pong FBO needs no correction: it is written through this same
  // vertex shader, so its rows are already stored pre-flipped, and sampling it
  // with v=a_texCoord.y reproduces the source's orientation exactly.
  //
  // Baking the flip into the shader therefore applied it ONCE PER PASS, and
  // orientation alternated with the effect count — one effect looked right,
  // adding a second turned the clip upside down, a third turned it back. The
  // flip must happen exactly once, when sampling the DOM source.
  float y = u_flipY > 0.5 ? 1.0 - a_texCoord.y : a_texCoord.y;
  v_texCoord = vec2(a_texCoord.x, y);
}

`;
