/**
 * transitions/uniform-names.ts — THE canonical control-key → shader-uniform
 * name mapping.
 *
 * The GLSL library names its uniforms `u_<name>`; the transition control
 * keys do not carry the prefix, and a few do not match at all:
 *
 *   control `softness`      → uniform `u_softness`
 *   control `blurAmount`    → uniform `u_blur`
 *   control `splitDirection`→ uniform `u_splitDir`
 *   control `dipColor`      → uniforms `u_dipColor_r` / `_g` / `_b`
 *
 * The retired adapter looked the RAW control key up in the program:
 * `gl.getUniformLocation(program, "softness")` is `null` for a shader that
 * declares `u_softness`. A null location is not a successful write — the
 * write was SKIPPED and the shader kept its default uniform. So every
 * transition's softness and direction never reached the GPU, and the browser
 * preview always drew the shader's default (a left-to-right wipe, whatever
 * the registry default said).
 *
 * This module is the single place that knows the mapping. The native WGSL
 * path uses hand-written per-kind structs and does not go through it, but it
 * consumes the SAME canonical VALUES (see `transitions/params.ts`).
 */

/**
 * Control key → uniform name, for the keys that are not simply `u_` + key.
 */
const UNIFORM_NAME_BY_CONTROL: Readonly<Record<string, string>> = {
	// The GLSL calls the blur amount "u_blur".
	blurAmount: "u_blur",
	// The GLSL calls the split direction "u_splitDir".
	splitDirection: "u_splitDir",
	// A colour control expands into three channel uniforms. Both colour
	// controls in the registry drive the same shader channels.
	dipColorR: "u_dipColor_r",
	dipColorG: "u_dipColor_g",
	dipColorB: "u_dipColor_b",
	colorR: "u_dipColor_r",
	colorG: "u_dipColor_g",
	colorB: "u_dipColor_b",
};

/**
 * The shader uniform name a control key is written to.
 *
 * The rule is `u_` + the control key; the table above holds the
 * exceptions. A key that already starts with `u_` is used as it is (the
 * registry has one such control, `u_exposure`).
 */
export function transitionUniformName(key: string): string {
	const mapped = UNIFORM_NAME_BY_CONTROL[key];
	if (mapped) return mapped;
	if (key.startsWith("u_")) return key;
	return `u_${key}`;
}
