// extract-lumetri-inventory.cjs — N9 source-exact Lumetri model extraction.
//
// Frozen authority: apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts
// (defaults and option lists) and .../lumetri-types/validation-helpers.ts
// (clamp bounds). Emits docs/native/LUMETRI_INVENTORY.json and the generated
// Rust raw-JSON registry. Counts and defaults come from source literals and
// clamp calls, not from old prose.
const fs = require("fs");
const path = require("path");

const SRC = path.resolve(
  __dirname,
  "../../../../apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts"
);
const OUT_JSON = path.resolve(__dirname, "../../docs/native/LUMETRI_INVENTORY.json");
const OUT_RS = path.resolve(
  __dirname,
  "../../crates/octavius-core/src/lumetri_registry.rs"
);
const CLAMPS_SRC = path.resolve(
  __dirname,
  "../../../../apps/editor-ui/src/features/editor/engine/lumetri-types/validation-helpers.ts"
);
const src = stripComments(fs.readFileSync(SRC, "utf8"));
const clampSrc = stripComments(fs.readFileSync(CLAMPS_SRC, "utf8"));

function stripComments(text) {
  let out = "";
  let q = null;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) {
      out += c;
      if (c === "\\") {
        i++;
        out += text[i] || "";
      } else if (c === q) q = null;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") {
      q = c;
      out += c;
      continue;
    }
    if (c === "/" && text[i + 1] === "/") {
      while (i < text.length && text[i] !== "\n") i++;
      i--;
      continue;
    }
    if (c === "/" && text[i + 1] === "*") {
      i += 2;
      while (i < text.length && !(text[i] === "*" && text[i + 1] === "/")) i++;
      i++;
      continue;
    }
    out += c;
  }
  return out;
}

function balanced(text, i) {
  const open = text[i];
  const close = { "{": "}", "[": "]", "(": ")" }[open];
  let depth = 0;
  let q = null;
  for (let j = i; j < text.length; j++) {
    const c = text[j];
    if (q) {
      if (c === "\\") j++;
      else if (c === q) q = null;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") q = c;
    else if (c === open) depth++;
    else if (c === close) {
      depth--;
      if (depth === 0) return j;
    }
  }
  throw new Error("unbalanced from " + i);
}

function splitTop(text) {
  const parts = [];
  let depth = 0, q = null, cur = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (q) {
      cur += c;
      if (c === "\\") cur += text[++i] || "";
      else if (c === q) q = null;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") {
      q = c;
      cur += c;
      continue;
    }
    if ("[{(".includes(c)) depth++;
    if ("]})".includes(c)) depth--;
    if (c === "," && depth === 0) {
      if (cur.trim()) parts.push(cur.trim());
      cur = "";
      continue;
    }
    cur += c;
  }
  if (cur.trim()) parts.push(cur.trim());
  return parts;
}

function parseValue(text, pos = 0) {
  while (/\s/.test(text[pos] || "")) pos++;
  const c = text[pos];
  if (c === '"' || c === "'") {
    const e = text.indexOf(c, pos + 1);
    return { value: text.slice(pos + 1, e), next: e + 1 };
  }
  if (c === "`") {
    const e = text.indexOf("`", pos + 1);
    return { value: text.slice(pos + 1, e), next: e + 1 };
  }
  if (c === "[" || c === "{") {
    const e = balanced(text, pos);
    const inner = text.slice(pos + 1, e);
    if (c === "[") return { value: splitTop(inner).map((x) => parseValue(x, 0).value), next: e + 1 };
    return { value: parseObject(inner), next: e + 1 };
  }
  if (text.startsWith("true", pos)) return { value: true, next: pos + 4 };
  if (text.startsWith("false", pos)) return { value: false, next: pos + 5 };
  if (text.startsWith("null", pos)) return { value: null, next: pos + 4 };
  const num = /^-?\d+(?:\.\d+)?/.exec(text.slice(pos));
  if (num) return { value: Number(num[0]), next: pos + num[0].length };
  return { value: null, next: pos };
}

function parseObject(body) {
  const out = {};
  let i = 0;
  while (i < body.length) {
    while (i < body.length && /[\s,]/.test(body[i])) i++;
    if (i >= body.length) break;
    let key;
    if (body[i] === '"' || body[i] === "'") {
      const q = body[i];
      const e = body.indexOf(q, i + 1);
      key = body.slice(i + 1, e);
      i = e + 1;
    } else {
      const m = /^[A-Za-z_$][A-Za-z0-9_$]*/.exec(body.slice(i));
      if (!m) break;
      key = m[0];
      i += key.length;
    }
    while (/\s/.test(body[i] || "")) i++;
    if (body[i] !== ":") break;
    i++;
    const p = parseValue(body, i);
    out[key] = p.value;
    i = p.next;
  }
  return out;
}

function parseLiteral(marker) {
  const m = marker.exec(src);
  if (!m) throw new Error(`missing ${marker}`);
  let i = m.index + m[0].length;
  return parseValue(src, i).value;
}

const defaults = parseLiteral(/export const LUMETRI_DEFAULTS\s*:\s*LumetriColorParams\s*=\s*/);
const inputLuts = parseLiteral(/export const INPUT_LUT_OPTIONS\s*=\s*/);
const looks = parseLiteral(/export const CREATIVE_LOOK_OPTIONS\s*=\s*/);
const spaces = parseLiteral(/export const COLOR_SPACE_OPTIONS\s*=\s*/);
const clamps = [...clampSrc.matchAll(
  /result\.([A-Za-z0-9_.\[\]]+)\s*=\s*clampLumetriValue\([^,]+,\s*(-?\d+(?:\.\d+)?),\s*(-?\d+(?:\.\d+)?)\)/g
)].map((m) => ({ path: m[1], min: Number(m[2]), max: Number(m[3]) }));

const inventory = {
  source: "apps/editor-ui/src/features/editor/engine/lumetri-types/model.ts",
  moduleCount: Object.keys(defaults).length,
  modules: Object.keys(defaults),
  inputLutOptionCount: inputLuts.length,
  creativeLookOptionCount: looks.length,
  colorSpaceOptionCount: spaces.length,
  clampCount: clamps.length,
  defaults,
  inputLutOptions: inputLuts,
  creativeLookOptions: looks,
  colorSpaceOptions: spaces,
  clamps,
};
fs.writeFileSync(OUT_JSON, JSON.stringify(inventory, null, 2) + "\n");

const esc = (s) => String(s ?? "").replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n");
let rs = `// GENERATED by tools/migration/extract-lumetri-inventory.cjs — DO NOT EDIT.
//
// Source-exact Lumetri model from lumetri-types.ts: ${inventory.moduleCount} modules,
// ${inputLuts.length} input LUT options, ${looks.length} creative looks,
// ${spaces.length} color spaces and ${clamps.length} clamp bounds. Raw JSON is
// parsed by \`lumetri\` so no default is reconstructed by hand.

pub const LUMETRI_MODULE_COUNT: usize = ${inventory.moduleCount};
pub const LUMETRI_MODULES: [&str; ${inventory.moduleCount}] = [
`;
for (const k of inventory.modules) rs += `    "${esc(k)}",\n`;
rs += `];

pub const LUMETRI_INPUT_LUT_OPTION_COUNT: usize = ${inputLuts.length};
pub const LUMETRI_CREATIVE_LOOK_OPTION_COUNT: usize = ${looks.length};
pub const LUMETRI_COLOR_SPACE_OPTION_COUNT: usize = ${spaces.length};
pub const LUMETRI_CLAMP_COUNT: usize = ${clamps.length};

pub const LUMETRI_DEFAULTS_JSON: &str = r##"${JSON.stringify(defaults)}"##;
pub const LUMETRI_INPUT_LUT_OPTIONS_JSON: &str = r##"${JSON.stringify(inputLuts)}"##;
pub const LUMETRI_CREATIVE_LOOK_OPTIONS_JSON: &str = r##"${JSON.stringify(looks)}"##;
pub const LUMETRI_COLOR_SPACE_OPTIONS_JSON: &str = r##"${JSON.stringify(spaces)}"##;
pub const LUMETRI_CLAMPS_JSON: &str = r##"${JSON.stringify(clamps)}"##;
`;
fs.writeFileSync(OUT_RS, rs);
console.log(`lumetri_modules=${inventory.moduleCount} luts=${inputLuts.length} looks=${looks.length} spaces=${spaces.length} clamps=${clamps.length}`);
