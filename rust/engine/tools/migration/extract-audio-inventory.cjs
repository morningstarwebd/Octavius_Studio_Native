#!/usr/bin/env node
// extract-audio-inventory.cjs — N10 source-exact audio registry extraction.
//
// Reads frozen `video-editor/src/features/editor/data/audio-effects.ts` and
// emits:
//   1. `docs/native/AUDIO_INVENTORY.json` — audit evidence (native == ts).
//   2. `crates/octavius-core/src/audio_registry.rs` — generated Rust data
//      (DO NOT EDIT; re-run this script).
//
// Counts are never invented: the script fails unless the parsed AUDIO_EFFECTS
// list length equals the number of parsed definitions referenced from it.
// UI gates transcribed verbatim: AUDIO_EFFECT_HIDE_LIST (filter-only) and
// AUDIO_EFFECT_REMOVED_KINDS (add-menu gate; registry keeps all defs so old
// projects still render/export).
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
  "audio-effects.ts"
);
const JSON_OUT = path.join(ROOT, "video-editor-native", "docs", "native", "AUDIO_INVENTORY.json");
const RS_OUT = path.join(
  ROOT,
  "video-editor-native",
  "crates",
  "octavius-core",
  "src",
  "audio_registry.rs"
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

function unq(t) {
  return t.startsWith("'") ? t.slice(1, -1).replace(/\\'/g, "'") : JSON.parse(t);
}

function mkCtl(key, label, type, def, requires, options = [], min = null, max = null, step = null, unit = null, animatable = false) {
  return { key, label, type, default: def, min, max, step, unit, options, animatable, requires, advanced: false };
}

function parseRequires(body) {  const m = body.match(/requires\s*:\s*\{/);
  if (!m) return [];
  const obj = balanced(body, m.index + m[0].length - 1, "{", "}").text;
  const out = [];
  const re = /([A-Za-z0-9_]+)\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/g;
  let mm;
  while ((mm = re.exec(obj))) {
    const raw = mm[2];
    let v;
    if (raw === "true" || raw === "false") v = { type: "bool", value: raw === "true" };
    else if (/^-?\d/.test(raw)) v = { type: "num", value: Number(raw) };
    else v = { type: "str", value: raw.startsWith("'") ? raw.slice(1, -1) : JSON.parse(raw) };
    out.push({ key: mm[1], value: v });
  }
  return out;
}

function parseGainRequires(obj) {
  const out = [];
  const re = /([A-Za-z0-9_]+)\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/g;
  let mm;
  while ((mm = re.exec(obj))) {
    const raw = mm[2];
    let v;
    if (raw === "true" || raw === "false") v = { type: "bool", value: raw === "true" };
    else if (/^-?\d/.test(raw)) v = { type: "num", value: Number(raw) };
    else v = { type: "str", value: unq(raw) };
    out.push({ key: mm[1], value: v });
  }
  return out;
}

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
    requires: parseRequires(body),
    advanced: boolField(body, "advanced") === true,
  };
}

const defPositions = [];
{
  const defRe = /const\s+([A-Z0-9_]+)\s*:\s*AudioEffectDef\s*=\s*\{/g;
  let dm;
  while ((dm = defRe.exec(src))) defPositions.push({ name: dm[1], index: dm.index });
}
const regStartM = src.match(/export const AUDIO_EFFECTS:\s*AudioEffectDef\[\]\s*=\s*\[/);
if (!regStartM) throw new Error("AUDIO_EFFECTS registry not found");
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
  const implementation = strField(slice, "implementation");
  const status = strField(slice, "status");
  if (!id || !kind || !ename || !category || !implementation || !status)
    throw new Error("definition missing fields: " + name);
  const cm = slice.match(/controls\s*:\s*\[/);
  if (!cm) throw new Error("definition missing controls: " + name);
  const arr = balanced(slice, cm.index + cm[0].length - 1, "[", "]");
  const controls = [];
  let ci = 0;
  while (ci < arr.text.length) {
    const spread = arr.text.indexOf("...bandControls(", ci);
    const o = arr.text.indexOf("{", ci);
    if (spread >= 0 && (o < 0 || spread < o)) {
      // Generated band controls — expand with a faithful port of TS
      // `bandControls(spec)` (audio-effects.ts:364), the single declared
      // topology == generated-defaults source.
      const specObj = balanced(arr.text, arr.text.indexOf("{", spread), "{", "}").text;
      const prefix = strField(specObj, "prefix");
      const label = strField(specObj, "label");
      const defaultType = strField(specObj, "defaultType");
      const defaultFreq = numField(specObj, "defaultFreq");
      const types = [...specObj.matchAll(/\{\s*label\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*,\s*value\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*\}/g)]
        .map((m) => ({ label: unq(m[1]), value: unq(m[2]) }));
      const gm = specObj.match(/gainRequires\s*:\s*\{/);
      const gainReq = gm
        ? parseGainRequires(balanced(specObj, gm.index + gm[0].length - 1, "{", "}").text)
        : [];
      if (!prefix || !label || !defaultType || defaultFreq === null || types.length === 0)
        throw new Error("bandControls spec unparsable: " + specObj.slice(0, 120));
      const on = `${prefix}Enable`;
      const vals = types.map((t) => t.value);
      const hasGain = vals.some((v) => ["lowshelf", "highshelf", "peaking"].includes(v));
      const hasQ = vals.some((v) => ["peaking", "notch", "bandpass", "highpass", "lowpass"].includes(v));
      controls.push(mkCtl(`${prefix}Enable`, `${label} On`, "toggle", { type: "bool", value: false }, []));
      controls.push({ ...mkCtl(`${prefix}Type`, `${label} Type`, "select", { type: "str", value: defaultType }, [{ key: on, value: { type: "bool", value: true } }], types.map((t) => ({ label: t.label, value: t.value }))), advanced: true });
      controls.push(mkCtl(`${prefix}Freq`, `${label} Freq`, "range", { type: "num", value: defaultFreq }, [{ key: on, value: { type: "bool", value: true } }], [], 20, 20000, 1, "Hz", true));
      if (hasGain)
        controls.push(mkCtl(`${prefix}Gain`, `${label} Gain`, "range", { type: "num", value: 0 }, [{ key: on, value: { type: "bool", value: true } }, ...gainReq], [], -18, 18, 0.1, "dB", true));
      if (hasQ) {
        const q = mkCtl(`${prefix}Q`, `${label} Resonance (Q)`, "range", { type: "num", value: 1.0 }, [{ key: on, value: { type: "bool", value: true } }], [], 0.1, 12, 0.01, null, true);
        q.advanced = true;
        controls.push(q);
      }
      ci = arr.text.indexOf(")", spread) + 1;
      continue;
    }
    if (o < 0) break;
    const c = balanced(arr.text, o, "{", "}");
    controls.push(parseControl(c.text));
    ci = c.end + 1;
  }
  defs.push({ constName: name, id, kind, name: ename, category, description, implementation, status, controls });
}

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

function strSet(name) {
  const m = src.match(new RegExp("export const " + name + "[\\s\\S]*?\\(([^)]*)\\)"));
  const m2 = src.match(new RegExp("export const " + name + "[^=]*=\\s*new Set\\(\\[([\\s\\S]*?)\\]\\)"));
  const body = m2 ? m2[1] : null;
  if (!body) throw new Error("set not found: " + name);
  return [...body.matchAll(/"([^"]+)"/g)].map((x) => x[1]);
}
const hideList = strSet("AUDIO_EFFECT_HIDE_LIST");
const removedKinds = strSet("AUDIO_EFFECT_REMOVED_KINDS");

// Rack presets (verbatim id/name/description/chain; params are flat
// number|string|boolean literals).
const presets = [];
{
  const pm = src.match(/export const AUDIO_RACK_PRESETS:\s*AudioRackPreset\[\]\s*=\s*\[/);
  if (!pm) throw new Error("AUDIO_RACK_PRESETS not found");
  const arr = balanced(src, pm.index + pm[0].length - 1, "[", "]");
  let pi = 0;
  while (pi < arr.text.length) {
    const o = arr.text.indexOf("{", pi);
    if (o < 0) break;
    const p = balanced(arr.text, o, "{", "}");
    const body = p.text;
    const id = strField(body, "id");
    const name = strField(body, "name");
    const description = strField(body, "description");
    if (!id || !name) throw new Error("preset missing id/name");
    const chain = [];
    const chm = body.match(/chain\s*:\s*\[/);
    if (chm) {
      const charr = balanced(body, chm.index + chm[0].length - 1, "[", "]");
      let qi = 0;
      while (qi < charr.text.length) {
        const qo = charr.text.indexOf("{", qi);
        if (qo < 0) break;
        const q = balanced(charr.text, qo, "{", "}");
        const kind = strField(q.text, "kind");
        if (!kind) throw new Error("preset step missing kind in " + id);
        const params = {};
        const prm = q.text.match(/params\s*:\s*\{/);
        if (prm) {
          const pobj = balanced(q.text, prm.index + prm[0].length - 1, "{", "}").text;
          const re = /([A-Za-z0-9_]+)\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/g;
          let mm;
          while ((mm = re.exec(pobj))) {
            const raw = mm[2];
            params[mm[1]] = raw === "true" ? true : raw === "false" ? false : /^-?\d/.test(raw) ? Number(raw) : unq(raw);
          }
        }
        chain.push({ kind, params });
        qi = q.end + 1;
      }
    }
    presets.push({ id, name, description: description || "", chain });
    pi = p.end + 1;
  }
}

const categories = [...new Set(effects.map((e) => e.category))];
const statuses = [...new Set(effects.map((e) => e.status))];
fs.writeFileSync(
  JSON_OUT,
  JSON.stringify({ source: "audio-effects.ts", count: effects.length, categories, statuses, hideList, removedKinds, presets, effects }, null, 2)
);

function rsStr(s) {
  return '"' + s.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n") + '"';
}
function rsNum(v) {
  return Number.isInteger(v) ? v.toFixed(1) : String(v);
}
function rsDef(d) {
  return d.type === "num"
    ? `EffectDefault::Num(${rsNum(d.value)})`
    : d.type === "str"
      ? `EffectDefault::Str(${rsStr(d.value)})`
      : d.type === "bool"
        ? `EffectDefault::Bool(${d.value})`
        : `EffectDefault::None`;
}

let rs = `// GENERATED by tools/migration/extract-audio-inventory.cjs — DO NOT EDIT.
//
// Source-exact transcription of frozen
// \`video-editor/src/features/editor/data/audio-effects.ts\`
// (\`AUDIO_EFFECTS\`, ${effects.length} entries, order preserved).
// \`HIDE_LIST\` mirrors \`AUDIO_EFFECT_HIDE_LIST\` (pure UI filtering);
// \`REMOVED_KINDS\` mirrors \`AUDIO_EFFECT_REMOVED_KINDS\` (add-menu gate —
// the registry keeps all defs so existing projects still render/export).
// DSP authority is the native runtime rack (\`ner-audio\`), the same role
// the TS graph-compiler plays for the web build.
//
// This file is included by \`audio.rs\`, so its doc comments are plain
// comments (inner \`//!\` docs would be illegal post-include).

use super::effects::{EffectControlType, EffectDefault};

/// Mirror of TS \`AudioEffectControl\` = \`EffectControl\` + visibility
/// contract (\`requires\`) + panel disclosure flag (\`advanced\`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEffectControl {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: EffectControlType,
    pub default: EffectDefault,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub unit: Option<&'static str>,
    pub options: &'static [(&'static str, &'static str)],
    pub animatable: bool,
    pub requires: &'static [(&'static str, EffectDefault)],
    pub advanced: bool,
}

/// Mirror of TS \`AudioEffectDef\` (data side only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioEffectDef {
    pub id: &'static str,
    pub kind: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub implementation: &'static str,
    pub status: &'static str,
    pub controls: &'static [AudioEffectControl],
}

`;
for (const e of effects) {
  const cname = "CTL_" + e.constName;
  rs += `static ${cname}: &[AudioEffectControl] = &[\n`;
  for (const c of e.controls) {
    const t =
      c.type === "range" ? "Range" : c.type === "color" ? "Color" : c.type === "select" ? "Select" : c.type === "toggle" ? "Toggle" : null;
    if (!t) throw new Error(`unknown control type ${c.type} in ${e.id}/${c.key}`);
    const opt = (v) => (v === null || v === undefined ? "None" : `Some(${rsNum(v)})`);
    const req = c.requires.map((r) => `(${rsStr(r.key)}, ${rsDef(r.value)})`).join(", ");
    rs += `    AudioEffectControl { key: ${rsStr(c.key)}, label: ${rsStr(c.label)}, kind: EffectControlType::${t}, default: ${rsDef(c.default)}, min: ${opt(c.min)}, max: ${opt(c.max)}, step: ${opt(c.step)}, unit: ${c.unit === null ? "None" : `Some(${rsStr(c.unit)})`}, options: &[${c.options.map((o) => `(${rsStr(o.label)}, ${rsStr(o.value)})`).join(", ")}], animatable: ${c.animatable}, requires: &[${req}], advanced: ${c.advanced} },\n`;
  }
  rs += `];\n`;
  rs += `static DEF_${e.constName}: AudioEffectDef = AudioEffectDef { id: ${rsStr(e.id)}, kind: ${rsStr(e.kind)}, name: ${rsStr(e.name)}, category: ${rsStr(e.category)}, description: ${rsStr(e.description || "")}, implementation: ${rsStr(e.implementation)}, status: ${rsStr(e.status)}, controls: ${cname} };\n\n`;
}
rs += `/// Source-order registry (\`AUDIO_EFFECTS\`).
pub static AUDIO_EFFECTS: &[&AudioEffectDef] = &[\n`;
for (const e of effects) rs += `    &DEF_${e.constName},\n`;
rs += `];\n`;
rs += `/// Pure UI filter (\`AUDIO_EFFECT_HIDE_LIST\`).
pub static AUDIO_EFFECT_HIDE_LIST: &[&str] = &[${hideList.map((k) => rsStr(k)).join(", ")}];\n`;
rs += `/// Add-menu gate (\`AUDIO_EFFECT_REMOVED_KINDS\`).
pub static AUDIO_EFFECT_REMOVED_KINDS: &[&str] = &[${removedKinds.map((k) => rsStr(k)).join(", ")}];\n`;
rs += `/// Rack preset step: effect kind + flat override params.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioRackStep {
    pub kind: &'static str,
    pub params: &'static [(&'static str, EffectDefault)],
}
/// Rack preset (\`AUDIO_RACK_PRESETS\`, order preserved).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioRackPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub chain: &'static [&'static AudioRackStep],
}
`;
function rsParamVal(v) {
  return typeof v === "boolean" ? `EffectDefault::Bool(${v})`
    : typeof v === "number" ? `EffectDefault::Num(${rsNum(v)})`
      : `EffectDefault::Str(${rsStr(v)})`;
}
for (const p of presets) {
  rs += `\n`;
  p.chain.forEach((s, si) => {
    const prm = Object.entries(s.params).map(([k, v]) => `(${rsStr(k)}, ${rsParamVal(v)})`).join(", ");
    rs += `static PRESET_${p.id.toUpperCase().replace(/-/g, "_")}_STEP${si}: AudioRackStep = AudioRackStep { kind: ${rsStr(s.kind)}, params: &[${prm}] };\n`;
  });
  const steps = p.chain.map((_, si) => `&PRESET_${p.id.toUpperCase().replace(/-/g, "_")}_STEP${si}`).join(", ");
  rs += `static PRESET_${p.id.toUpperCase().replace(/-/g, "_")}: AudioRackPreset = AudioRackPreset { id: ${rsStr(p.id)}, name: ${rsStr(p.name)}, description: ${rsStr(p.description)}, chain: &[${steps}] };\n`;
}
rs += `/// Source-order rack presets (\`AUDIO_RACK_PRESETS\`).
pub static AUDIO_RACK_PRESETS: &[&AudioRackPreset] = &[\n`;
for (const p of presets) rs += `    &PRESET_${p.id.toUpperCase().replace(/-/g, "_")},\n`;
rs += `];\n`;
fs.writeFileSync(RS_OUT, rs);

console.log(`audio effects: ${effects.length}, categories: ${categories.join(",")}, hide: ${hideList.length}, removed: ${removedKinds.length}, presets: ${presets.length}`);
console.log(`wrote ${JSON_OUT}`);
console.log(`wrote ${RS_OUT}`);
