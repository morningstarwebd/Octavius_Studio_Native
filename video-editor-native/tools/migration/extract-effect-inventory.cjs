#!/usr/bin/env node
// extract-effect-inventory.cjs — N6 source-exact effect registry extraction.
//
// Reads frozen `video-editor/src/features/editor/data/video-effects.ts` and
// emits:
//   1. `docs/native/EFFECT_INVENTORY.json` — audit evidence (native == ts).
//   2. `crates/octavius-core/src/effects_registry.rs` — generated Rust data
//      (DO NOT EDIT; re-run this script).
//
// Counts are never invented: the script fails unless the parsed VIDEO_EFFECTS
// list length equals the number of parsed definitions referenced from it.
const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "..", "..", "..");
const SRC = path.join(
  ROOT,
  "video-editor",
  "src",
  "features",
  "editor",
  "data",
  "video-effects.ts"
);
const JSON_OUT = path.join(ROOT, "video-editor-native", "docs", "native", "EFFECT_INVENTORY.json");
const RS_OUT = path.join(
  ROOT,
  "video-editor-native",
  "crates",
  "octavius-core",
  "src",
  "effects_registry.rs"
);

const src = fs.readFileSync(SRC, "utf8");

function balanced(s, i, open, close) {
  let depth = 0;
  let start = -1;
  let instr = null;
  for (let j = i; j < s.length; j++) {
    const ch = s[j];
    if (instr) {
      if (ch === "\\") {
        j++;
        continue;
      }
      // Template interpolation re-enters code mode (braces count again).
      if (instr === "`" && ch === "$" && s[j + 1] === "{") {
        const inner = balanced(s, j + 1, "{", "}");
        j = inner.end;
        continue;
      }
      if (ch === instr) instr = null;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      instr = ch;
      continue;
    }
    if (ch === open) {
      if (depth === 0) start = j;
      depth++;
    } else if (ch === close) {
      depth--;
      if (depth === 0) return { start, end: j, text: s.slice(start + 1, j) };
    }
  }
  throw new Error("unbalanced " + open + close + " at " + i);
}

function strField(body, name) {
  const m = body.match(new RegExp(name + '\\s*:\\s*("([^"\\\\]|\\\\.)*"|\'([^\'\\\\]|\\\\.)*\')'));
  if (!m) return null;
  return JSON.parse(m[1].replace(/^'/, '"').replace(/'$/, '"').replace(/\\'/g, "'"));
}

function numField(body, name) {
  const m = body.match(new RegExp(name + "\\s*:\\s*(-?\\d+(?:\\.\\d+)?)"));
  return m ? Number(m[1]) : null;
}

function boolField(body, name) {
  const m = body.match(new RegExp(name + "\\s*:\\s*(true|false)"));
  return m ? m[1] === "true" : null;
}

function defaultField(body) {
  const m = body.match(/default\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/);
  if (!m) return { type: "none", value: null };
  const raw = m[1];
  if (raw === "true" || raw === "false") return { type: "bool", value: raw === "true" };
  if (/^-?\d/.test(raw)) return { type: "num", value: Number(raw) };
  const unq = raw.startsWith("'")
    ? raw.slice(1, -1).replace(/\\'/g, "'")
    : JSON.parse(raw);
  return { type: "str", value: unq };
}

// Parse one `{...}` control object body.
function parseControl(body) {
  const key = strField(body, "key");
  const label = strField(body, "label");
  const type = strField(body, "type");
  if (!key || !label || !type) throw new Error("control missing key/label/type: " + body.slice(0, 80));
  const def = defaultField(body);
  const options = [];
  const om = body.match(/options\s*:\s*\[/);
  if (om) {
    const arr = balanced(body, om.index + om[0].length - 1, "[", "]").text;
    const re = /\{\s*label\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*,\s*value\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*\}/g;
    let mm;
    while ((mm = re.exec(arr))) {
      const q = (t) =>
        t.startsWith("'") ? t.slice(1, -1).replace(/\\'/g, "'") : JSON.parse(t);
      options.push({ label: q(mm[1]), value: q(mm[2]) });
    }
  }
  return {
    key,
    label,
    type,
    default: def,
    min: numField(body, "min"),
    max: numField(body, "max"),
    step: numField(body, "step"),
    unit: strField(body, "unit"),
    options,
    animatable: boolField(body, "animatable") === true,
  };
}

// All `const NAME: VideoEffectDef = {...}` definitions. Only the entry head
// (id/kind/name/category/description) and the `controls` array are parsed —
// `buildFilter` bodies (regex literals, template interpolations) are skipped
// by slicing each entry at the next definition / registry start.
const defPositions = [];
{
  const defRe = /const\s+([A-Z0-9_]+)\s*:\s*VideoEffectDef\s*=\s*\{/g;
  let dm;
  while ((dm = defRe.exec(src))) defPositions.push({ name: dm[1], index: dm.index });
}
const regStartM = src.match(/export const VIDEO_EFFECTS:\s*VideoEffectDef\[\]\s*=\s*\[/);
if (!regStartM) throw new Error("VIDEO_EFFECTS registry not found");
const defs = [];
for (let di = 0; di < defPositions.length; di++) {
  const { name, index } = defPositions[di];
  const end = di + 1 < defPositions.length ? defPositions[di + 1].index : regStartM.index;
  const slice = src.slice(index, end);
  const id = strField(slice, "id");
  const kind = strField(slice, "kind");
  const ename = strField(slice, "name");
  const category = strField(slice, "category");
  const description = strField(slice, "description");
  if (!id || !kind || !ename || !category)
    throw new Error("definition missing fields: " + name);
  const cm = slice.match(/controls\s*:\s*\[/);
  if (!cm) throw new Error("definition missing controls: " + name);
  const arr = balanced(slice, cm.index + cm[0].length - 1, "[", "]");
  const controls = [];
  let ci = 0;
  while (ci < arr.text.length) {
    const o = arr.text.indexOf("{", ci);
    if (o < 0) break;
    const c = balanced(arr.text, o, "{", "}");
    controls.push(parseControl(c.text));
    ci = c.end + 1;
  }
  defs.push({ constName: name, id, kind, name: ename, category, description, controls });
}

// Registered order from `VIDEO_EFFECTS: VideoEffectDef[] = [...]`.
const regArr = balanced(src, regStartM.index + regStartM[0].length - 1, "[", "]").text;
const order = regArr.split(",").map((s) => s.trim()).filter(Boolean);
if (order.length !== defs.length)
  throw new Error(`registry count ${order.length} != definitions ${defs.length}`);
const byConst = new Map(defs.map((d) => [d.constName, d]));
const effects = order.map((n) => {
  const d = byConst.get(n);
  if (!d) throw new Error("registry references unknown definition: " + n);
  return d;
});

// Disabled categories (product decision, still rendered).
const disM = src.match(/export const DISABLED_EFFECT_CATEGORIES[\s\S]*?\[([\s\S]*?)\]\);/);
const disabledCats = disM
  ? [...disM[1].matchAll(/"([^"]+)"/g)].map((m) => m[1])
  : [];
for (const e of effects) e.disabledCategory = disabledCats.includes(e.category);

fs.writeFileSync(JSON_OUT, JSON.stringify({ source: "video-effects.ts", count: effects.length, disabledCategories: disabledCats, effects }, null, 2));

function rsStr(s) {
  return '"' + s.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n") + '"';
}

function rsNum(v) {
  return Number.isInteger(v) ? v.toFixed(1) : String(v);
}

let rs = `//! GENERATED by tools/migration/extract-effect-inventory.cjs — DO NOT EDIT.
//!
//! Source-exact transcription of frozen
//! \`video-editor/src/features/editor/data/video-effects.ts\`
//! (\`VIDEO_EFFECTS\`, ${effects.length} entries, order preserved).
//! \`disabledCategory\` mirrors \`DISABLED_EFFECT_CATEGORIES\` (grayed out in
//! the Effects panel per product decision, still applied + rendered by the
//! engine — the gate lives in the panel, never the reducer).

use super::effects::{EffectControl, EffectControlType, EffectDefault, VideoEffectDef};

`;
for (const e of effects) {
  const cname = "CTL_" + e.constName;
  rs += `static ${cname}: &[EffectControl] = &[\n`;
  for (const c of e.controls) {
    const def =
      c.default.type === "num"
        ? `EffectDefault::Num(${rsNum(c.default.value)})`
        : c.default.type === "str"
          ? `EffectDefault::Str(${rsStr(c.default.value)})`
          : c.default.type === "bool"
            ? `EffectDefault::Bool(${c.default.value})`
            : `EffectDefault::None`;
    const t =
      c.type === "range" ? "Range" : c.type === "color" ? "Color" : c.type === "select" ? "Select" : "Toggle";
    const opt = (v) => (v === null || v === undefined ? "None" : `Some(${rsNum(v)})`);
    rs += `    EffectControl { key: ${rsStr(c.key)}, label: ${rsStr(c.label)}, kind: EffectControlType::${t}, default: ${def}, min: ${opt(c.min)}, max: ${opt(c.max)}, step: ${opt(c.step)}, unit: ${c.unit === null ? "None" : `Some(${rsStr(c.unit)})`}, options: &[${c.options.map((o) => `(${rsStr(o.label)}, ${rsStr(o.value)})`).join(", ")}], animatable: ${c.animatable} },\n`;
  }
  rs += `];\n`;
  rs += `static DEF_${e.constName}: VideoEffectDef = VideoEffectDef { id: ${rsStr(e.id)}, kind: ${rsStr(e.kind)}, name: ${rsStr(e.name)}, category: ${rsStr(e.category)}, description: ${rsStr(e.description || "")}, disabled_category: ${e.disabledCategory}, controls: ${cname} };\n\n`;
}
rs += `/// Source-order registry (\`VIDEO_EFFECTS\`).\npub static VIDEO_EFFECTS: &[&VideoEffectDef] = &[\n`;
for (const e of effects) rs += `    &DEF_${e.constName},\n`;
rs += `];\n`;
fs.writeFileSync(RS_OUT, rs);

console.log(`effects: ${effects.length}, disabledCats: ${disabledCats.join(",")}`);
console.log(`wrote ${JSON_OUT}`);
console.log(`wrote ${RS_OUT}`);
