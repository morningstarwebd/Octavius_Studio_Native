// extract-transition-inventory.cjs — N7 source-exact registry extraction.
//
// Reads frozen video-editor/src/features/editor/data/video-transitions.ts
// (VIDEO_TRANSITIONS array = the authoritative registry), resolves direct
// const definitions, shared control consts, and the five factory builders
// (their bodies transcribed verbatim below), and emits:
//   docs/native/TRANSITION_INVENTORY.json  (audit evidence)
//   crates/octavius-core/src/transitions_registry.rs (generated Rust)
//
// Counts are derived from the actual source list, never invented.
const fs = require("fs");
const path = require("path");

// The registry MUST mirror the LIVE panel. It used to be transcribed from a
// frozen `video-editor/` copy that no longer exists in this checkout, so the
// generator silently drifted: the Rust registry declared controls the panel
// did not have (and missed controls the panel did), and every control whose
// type is not a plain number (a SELECT's string, a TOGGLE's bool) was
// DROPPED by `encode_transition_params` and never reached the renderer.
const SRC = path.resolve(
  __dirname,
  "../../../../apps/editor-ui/src/features/editor/data/video-transitions.ts"
);
const OUT_JSON = path.resolve(__dirname, "../../docs/native/TRANSITION_INVENTORY.json");
const OUT_RS = path.resolve(
  __dirname,
  "../../crates/octavius-core/src/transitions_registry.rs"
);

const src = fs.readFileSync(SRC, "utf8");

function balanced(s, i) {
  // s[i] must be '{' or '['; returns end index of matching closer.
  const open = s[i];
  const close = open === "{" ? "}" : open === "[" ? "]" : open === "(" ? ")" : null;
  if (!close) throw new Error("balanced: not an opener at " + i + " (" + open + ")");
  let depth = 0;
  let q = null;
  for (let j = i; j < s.length; j++) {
    const c = s[j];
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

function field(body, name) {
  const re = new RegExp("(?:^|[,{\\s])" + name + "\\s*:");
  const m = re.exec(body);
  if (!m) return null;
  let j = m.index + m[0].length;
  while (/\s/.test(body[j])) j++;
  if (body[j] === '"' || body[j] === "'") {
    const closeIdx = body.indexOf(body[j], j + 1);
    return body.slice(j + 1, closeIdx);
  }
  if (body[j] === "-" || /[0-9]/.test(body[j])) {
    const mm = /^-?[0-9.]+/.exec(body.slice(j));
    return Number(mm[0]);
  }
  if (body.startsWith("true", j)) return true;
  if (body.startsWith("false", j)) return false;
  return null;
}

function parseInlineControl(text) {
  // text is the object body (no braces)
  const opts = [];
  const om = /options\s*:\s*\[/.exec(text);
  if (om) {
    const arrEnd = balanced(text, om.index + om[0].length - 1);
    const arr = text.slice(om.index + om[0].length, arrEnd);
    const re = /\{\s*label\s*:\s*"([^"]*)"\s*,\s*value\s*:\s*"([^"]*)"\s*\}/g;
    let m;
    while ((m = re.exec(arr))) opts.push({ label: m[1], value: m[2] });
  }
  return {
    key: field(text, "key"),
    label: field(text, "label"),
    type: field(text, "type"),
    default: field(text, "default"),
    min: field(text, "min"),
    max: field(text, "max"),
    step: field(text, "step"),
    unit: field(text, "unit"),
    options: opts,
  };
}

function parseControlsArray(body) {
  const cm = /controls\s*:\s*\[/.exec(body);
  if (!cm) return [];
  const start = cm.index + cm[0].length - 1;
  const end = balanced(body, start);
  const arr = body.slice(start + 1, end);
  const out = [];
  let i = 0;
  while (i < arr.length) {
    while (i < arr.length && /[\s,]/.test(arr[i])) i++;
    if (i >= arr.length) break;
    if (arr[i] === "{") {
      const e = balanced(arr, i);
      out.push(parseInlineControl(arr.slice(i + 1, e)));
      i = e + 1;
    } else if (arr[i] === ".") {
      const next = arr.indexOf("{", i);
      const inner = arr.slice(i, next).includes("extraControls") ? "EXTRAS" : null;
      if (inner === "EXTRAS") {
        const e = balanced(arr, next);
        const extra = arr.slice(next + 1, e);
        for (const c of parseControlList(extra)) out.push(c);
        i = e + 1;
      } else {
        i = next;
      }
    } else {
      const m = /^[A-Za-z0-9_]+/.exec(arr.slice(i));
      out.push(SHARED_CONTROLS[m[0]]());
      i += m[0].length;
    }
  }
  return out;
}

function parseControlList(text) {
  // text is array contents without outer brackets
  const out = [];
  let i = 0;
  while (i < text.length) {
    while (i < text.length && /[\s,]/.test(text[i])) i++;
    if (i >= text.length) break;
    if (text[i] === "{") {
      const e = balanced(text, i);
      out.push(parseInlineControl(text.slice(i + 1, e)));
      i = e + 1;
    } else break;
  }
  return out;
}

const durationControl = () => ({
  key: "duration", label: "Duration", type: "range", default: 0.5,
  min: 0.1, max: 5, step: 0.05, unit: "s", options: [],
});
const directionControl = () => ({
  key: "direction", label: "Direction", type: "select", default: "from-right",
  min: null, max: null, step: null, unit: null,
  options: [
    { label: "From Left", value: "from-left" },
    { label: "From Right", value: "from-right" },
    { label: "From Top", value: "from-top" },
    { label: "From Bottom", value: "from-bottom" },
  ],
});
const easingControl = () => ({
  key: "easing", label: "Easing", type: "select", default: "ease-in-out",
  min: null, max: null, step: null, unit: null,
  options: [
    { label: "Linear", value: "linear" },
    { label: "Ease In", value: "ease-in" },
    { label: "Ease Out", value: "ease-out" },
    { label: "Ease In Out", value: "ease-in-out" },
    { label: "Spring", value: "spring" },
  ],
});
const softnessControl = () => ({
  key: "softness", label: "Softness", type: "range", default: 0,
  min: 0, max: 100, step: 1, unit: "%", options: [],
});
const SHARED_CONTROLS = { durationControl, directionControl, easingControl, softnessFactor: softnessControl };

// Factory templates (transcribed verbatim from the TS source).
const FACTORIES = {
  makeFilmImpactAnimation: (id, kind, name, desc) => ({
    id, kind, name, category: "film-impact-animation", description: desc,
    defaultDuration: 0.5,
    controls: [durationControl(), easingControl(),
      { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", options: [] }],
  }),
  makeFilmImpactDistortion: (id, kind, name, desc, extras = []) => ({
    id, kind, name, category: "film-impact-distortions", description: desc,
    defaultDuration: 0.5,
    controls: [durationControl(),
      { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", options: [] },
      ...extras],
  }),
  makeFilmImpactEssential: (id, kind, name, desc, extras = []) => ({
    id, kind, name, category: "film-impact-essentials", description: desc,
    defaultDuration: 0.5,
    controls: [durationControl(), easingControl(), ...extras],
  }),
  makeFilmImpactTransformer: (id, kind, name, desc, extras = []) => ({
    id, kind, name, category: "film-impact-transformers", description: desc,
    defaultDuration: 0.5,
    controls: [durationControl(), easingControl(),
      { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", options: [] },
      ...extras],
  }),
  makeImmersive: (id, kind, name, desc) => ({
    id, kind, name, category: "immersive-video", description: desc,
    defaultDuration: 0.75,
    controls: [durationControl(),
      { key: "intensity", label: "Intensity", type: "range", default: 50, min: 0, max: 100, step: 1, unit: "%", options: [] }],
  }),
};

const defs = {}; // constName -> def
const defRe = /const\s+([A-Z0-9_]+)\s*:\s*VideoTransitionDef\s*=\s*/g;
let m;
while ((m = defRe.exec(src))) {
  const name = m[1];
  let j = m.index + m[0].length;
  while (/\s/.test(src[j])) j++;
  if (src[j] === "{") {
    const e = balanced(src, j);
    const body = src.slice(j + 1, e);
    defs[name] = {
      id: field(body, "id"), kind: field(body, "kind"), name: field(body, "name"),
      category: field(body, "category"), description: field(body, "description"),
      defaultDuration: field(body, "defaultDuration"),
      hasDirection: field(body, "hasDirection") === true,
      controls: parseControlsArray(body),
    };
  } else {
    const call = /([A-Za-z]+)\s*\(/.exec(src.slice(j));
    const fn = FACTORIES[call[1]];
    if (!fn) throw new Error("unknown factory " + call[1] + " for " + name);
    const argsStart = j + call[0].length - 1;
    const argsEnd = balanced(src, argsStart);
    const argsRaw = src.slice(argsStart + 1, argsEnd);
    // split top-level commas
    const args = [];
    let depth = 0, q = null, cur = "";
    for (let k = 0; k < argsRaw.length; k++) {
      const c = argsRaw[k];
      if (q) { cur += c; if (c === "\\") { cur += argsRaw[++k]; continue; } if (c === q) q = null; continue; }
      if (c === '"' || c === "'") { q = c; cur += c; continue; }
      if ("[({".includes(c)) depth++;
      if ("])}".includes(c)) depth--;
      if (c === "," && depth === 0) { args.push(cur.trim()); cur = ""; continue; }
      cur += c;
    }
    if (cur.trim()) args.push(cur.trim());
    const strs = args.slice(0, 4).map((a) => a.slice(1, -1));
    let extras = [];
    if (args[4]) {
      const ex = args[4];
      const inner = ex.slice(ex.indexOf("[") + 1, ex.lastIndexOf("]"));
      extras = parseControlList(inner);
    }
    defs[name] = fn(strs[0], strs[1], strs[2], strs[3], extras);
  }
}

const regM = /export const VIDEO_TRANSITIONS\s*:\s*VideoTransitionDef\[\]\s*=\s*\[/.exec(src);
const regEnd = balanced(src, regM.index + regM[0].length - 1);
const regArr = src.slice(regM.index + regM[0].length, regEnd);
const order = regArr.split(/[\s,]+/).filter(Boolean);
const registry = order.map((n) => {
  if (!defs[n]) throw new Error("registry entry not parsed: " + n);
  return { constName: n, ...defs[n] };
});

const disabledCats = ["film-impact-smart-tools", "film-impact-transformers"];
for (const t of registry) t.disabled = disabledCats.includes(t.category);

fs.writeFileSync(
  OUT_JSON,
  JSON.stringify({ count: registry.length, disabledCategories: disabledCats, transitions: registry }, null, 2)
);

const esc = (s) => String(s ?? "").replace(/\\/g, "\\\\").replace(/"/g, '\\"');
const num = (v) => (v === null || v === undefined ? "None" : `Some(${Number.isInteger(v) ? v + ".0" : v})`);
function rsControl(c) {
  const t = { range: "Range", color: "Color", select: "Select", toggle: "Toggle" }[c.type];
  const def =
    typeof c.default === "number" ? `TransitionDefault::Num(${Number.isInteger(c.default) ? c.default + ".0" : c.default})`
    : typeof c.default === "boolean" ? `TransitionDefault::Bool(${c.default})`
    : c.default === null || c.default === undefined ? "TransitionDefault::Num(0.0)"
    : `TransitionDefault::Str("${esc(c.default)}")`;
  const opts = c.options.map((o) => `("${esc(o.label)}", "${esc(o.value)}")`).join(", ");
  const unit = c.unit ? `Some("${esc(c.unit)}")` : "None";
  return `TransitionControl { key: "${esc(c.key)}", label: "${esc(c.label)}", kind: TransitionControlType::${t}, default: ${def}, min: ${num(c.min)}, max: ${num(c.max)}, step: ${num(c.step)}, unit: ${unit}, options: &[${opts}] }`;
}

let rs = `//! GENERATED by tools/migration/extract-transition-inventory.cjs — DO NOT EDIT.
//!
//! Source-exact transcription of frozen
//! \`video-editor/src/features/editor/data/video-transitions.ts\`
//! (\`VIDEO_TRANSITIONS\`, ${registry.length} entries, source order).
//! \`disabled\` mirrors \`DISABLED_TRANSITION_CATEGORIES\`
//! (film-impact-smart-tools + film-impact-transformers — panel-grayed per
//! product decision, still renderable by the engine).

use super::transitions::{TransitionControl, TransitionControlType, TransitionDefault, VideoTransitionDef};

`;
for (const t of registry) {
  rs += `static CTL_${t.constName}: &[TransitionControl] = &[\n`;
  for (const c of t.controls) rs += `    ${rsControl(c)},\n`;
  rs += `];\n`;
  rs += `pub static T_${t.constName}: VideoTransitionDef = VideoTransitionDef { id: "${esc(t.id)}", kind: "${esc(t.kind)}", name: "${esc(t.name)}", category: "${esc(t.category)}", description: "${esc(t.description)}", default_duration_s: ${num(t.defaultDuration)}, has_direction: ${t.hasDirection ? "true" : "false"}, disabled: ${t.disabled}, controls: CTL_${t.constName} };\n\n`;
}
rs += `/// Source-order registry (TS \`VIDEO_TRANSITIONS\`).\npub static VIDEO_TRANSITIONS: &[&VideoTransitionDef] = &[\n`;
for (const t of registry) rs += `    &T_${t.constName},\n`;
rs += `];\n`;
fs.writeFileSync(OUT_RS, rs);

console.log("transitions:", registry.length);
console.log("disabled:", registry.filter((t) => t.disabled).length);
console.log("kinds:", registry.map((t) => t.kind).join(","));
