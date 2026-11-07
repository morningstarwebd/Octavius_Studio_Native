#!/usr/bin/env node
// extract-audio-inventory-v2.cjs — Registry v2 extractor (29 canonical effects).
// Reads apps/editor-ui/src/features/editor/data/audio-effects/{registry,categories/*.ts}
// and emits rust/engine/crates/octavius-core/src/audio_registry.rs deterministically.
// Idempotent: sorted output, no timestamps. Preserves HIDE_LIST, REMOVED_KINDS, presets.
const fs = require("fs");
const path = require("path");
const ROOT = path.resolve(__dirname, "..", "..", "..", "..");
const REGISTRY_TS = path.join(ROOT, "apps/editor-ui/src/features/editor/data/audio-effects/registry.ts");
const CATS_DIR = path.join(ROOT, "apps/editor-ui/src/features/editor/data/audio-effects/categories");
const RS_OUT = path.join(ROOT, "rust/engine/crates/octavius-core/src/audio_registry.rs");
const JSON_OUT = path.join(ROOT, "rust/engine/docs/native/AUDIO_INVENTORY.json");

function balanced(s, i, open, close) {
  let depth = 0, start = -1, instr = null;
  for (let j = i; j < s.length; j++) {
    const ch = s[j];
    if (instr) {
      if (ch === "\\") { j++; continue; }
      if (instr === "`" && ch === "$" && s[j + 1] === "{") { j = balanced(s, j + 1, "{", "}").end; continue; }
      if (ch === instr) instr = null;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") { instr = ch; continue; }
    if (ch === open) { if (depth === 0) start = j; depth++; }
    else if (ch === close) { depth--; if (depth === 0) return { start, end: j, text: s.slice(start + 1, j) }; }
  }
  throw new Error("unbalanced " + open + close + " at " + i);
}
function unq(t) { return t.startsWith("'") ? t.slice(1, -1).replace(/\\'/g, "'") : JSON.parse(t); }
function strField(body, name) {
  const m = body.match(new RegExp(name + '\\s*:\\s*("([^"\\\\]|\\\\.)*"|\'([^\'\\\\]|\\\\.)*\')'));
  if (!m) return null;
  try { return JSON.parse(m[1].replace(/^'/, '"').replace(/'$/, '"').replace(/\\'/g, "'")); }
  catch { return m[1].slice(1, -1); }
}
function numField(body, name) { const m = body.match(new RegExp(name + "\\s*:\\s*(-?\\d+(?:\\.\\d+)?)")); return m ? Number(m[1]) : null; }
function boolField(body, name) { const m = body.match(new RegExp(name + "\\s*:\\s*(true|false)")); return m ? m[1] === "true" : null; }
function defaultField(body) {
  const m = body.match(/default\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/);
  if (!m) return { type: "none", value: null };
  const raw = m[1];
  if (raw === "true" || raw === "false") return { type: "bool", value: raw === "true" };
  if (/^-?\d/.test(raw)) return { type: "num", value: Number(raw) };
  return { type: "str", value: unq(raw) };
}
function parseRequires(body) {
  const m = body.match(/requires\s*:\s*\{/); if (!m) return [];
  const obj = balanced(body, m.index + m[0].length - 1, "{", "}").text;
  const out = []; const re = /([A-Za-z0-9_]+)\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/g; let mm;
  while ((mm = re.exec(obj))) { const raw = mm[2]; let v; if (raw==="true"||raw==="false") v={type:"bool",value:raw==="true"}; else if(/^-?\d/.test(raw)) v={type:"num",value:Number(raw)}; else v={type:"str",value:unq(raw)}; out.push({key:mm[1],value:v}); }
  return out;
}
function parseControl(body) {
  const key = strField(body, "key"), label = strField(body, "label"), type = strField(body, "type");
  if (!key || !label || !type) throw new Error("control missing key/label/type: " + body.slice(0,80));
  const def = defaultField(body); const options = [];
  const om = body.match(/options\s*:\s*\[/);
  if (om) { const arr = balanced(body, om.index + om[0].length - 1, "[", "]").text; const re = /\{\s*label\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*,\s*value\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*\}/g; let mm; while ((mm = re.exec(arr))) options.push({ label: unq(mm[1]), value: unq(mm[2]) }); }
  return { key, label, type, default: def, min: numField(body, "min"), max: numField(body, "max"), step: numField(body, "step"), unit: strField(body, "unit"), options, animatable: boolField(body, "animatable") === true, requires: parseRequires(body), advanced: boolField(body, "advanced") === true };
}
function mkCtl(key, label, type, def, requires, options=[], min=null, max=null, step=null, unit=null, animatable=false, advanced=false) {
  return { key, label, type, default: def, min, max, step, unit, options, animatable, requires, advanced };
}

// --- collect definitions from category files ---
const catFiles = fs.readdirSync(CATS_DIR).filter(f => f.endsWith(".ts")).sort();
const defsByConst = new Map();
for (const f of catFiles) {
  const src = fs.readFileSync(path.join(CATS_DIR, f), "utf8");
  const re = /export const ([A-Z0-9_]+)\s*:\s*AudioEffectDef\s*=\s*\{/g; let m;
  const positions = [];
  while ((m = re.exec(src))) positions.push({ name: m[1], index: m.index });
  // Slice-to-next-definition (v1 approach): never balance whole def, so
  // template literals / ${...} / nested callbacks in buildChain can't break it.
  for (let pi = 0; pi < positions.length; pi++) {
    const { name, index } = positions[pi];
    const endIdx = pi + 1 < positions.length ? positions[pi + 1].index : src.length;
    const body = src.slice(index, endIdx);
    const id = strField(body, "id"), kind = strField(body, "kind"), ename = strField(body, "name"), category = strField(body, "category"), description = strField(body, "description"), implementation = strField(body, "implementation"), status = strField(body, "status");
    if (!id || !kind || !ename || !category || !implementation || !status) throw new Error("missing fields: " + name + " in " + f);
    const cm = body.match(/controls\s*:\s*\[/); if (!cm) throw new Error("missing controls: " + name);
    const arr = balanced(body, cm.index + cm[0].length - 1, "[", "]");
    const controls = [];
    // Special: GRAPHIC_EQ uses ...GEQ30_FREQS.map(...) spread
    if (name === "GRAPHIC_EQ") {
      // GEQ30 arrays defined in eq.ts
      const labels = ["25 Hz","31.5 Hz","40 Hz","50 Hz","63 Hz","80 Hz","100 Hz","125 Hz","160 Hz","200 Hz","250 Hz","315 Hz","400 Hz","500 Hz","630 Hz","800 Hz","1 kHz","1.25 kHz","1.6 kHz","2 kHz","2.5 kHz","3.15 kHz","4 kHz","5 kHz","6.3 kHz","8 kHz","10 kHz","12.5 kHz","16 kHz","20 kHz"];
      for (let i = 0; i < 30; i++) controls.push(mkCtl(`b${i+1}`, labels[i], "range", {type:"num",value:0}, [], [], -24, 24, 0.5, "dB", true));
      controls.push(mkCtl("masterGainDb", "Master Gain", "range", {type:"num",value:0}, [], [], -24, 24, 0.5, "dB", true));
    } else {
      let ci = 0;
      while (ci < arr.text.length) {
        const spread = arr.text.indexOf("...bandControls(", ci);
        const o = arr.text.indexOf("{", ci);
        if (spread >= 0 && (o < 0 || spread < o)) {
          const specText = arr.text.slice(spread);
          const specBrace = specText.indexOf("{");
          const specObj = balanced(specText, specBrace, "{", "}").text;
          const prefix = strField(specObj, "prefix"), label = strField(specObj, "label"), defaultType = strField(specObj, "defaultType"), defaultFreq = numField(specObj, "defaultFreq");
          const types = [...specObj.matchAll(/\{\s*label\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*,\s*value\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')\s*\}/g)].map(x => ({label: unq(x[1]), value: unq(x[2])}));
          const gm = specObj.match(/gainRequires\s*:\s*\{/);
          let gainReq = [];
          if (gm) { const gobj = balanced(specObj, gm.index + gm[0].length - 1, "{", "}").text; gainReq = [...gobj.matchAll(/([A-Za-z0-9_]+)\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/g)].map(x => { const raw=x[2]; if(raw==="true"||raw==="false") return {key:x[1],value:{type:"bool",value:raw==="true"}}; if(/^-?\d/.test(raw)) return {key:x[1],value:{type:"num",value:Number(raw)}}; return {key:x[1],value:{type:"str",value:unq(raw)}}; }); }
          const on = prefix + "Enable";
          const vals = types.map(t => t.value);
          const hasGain = vals.some(v => ["lowshelf","highshelf","peaking"].includes(v));
          const hasQ = vals.some(v => ["peaking","notch","bandpass","highpass","lowpass"].includes(v));
          controls.push(mkCtl(on, label + " On", "toggle", {type:"bool",value:false}, []));
          controls.push(mkCtl(prefix+"Type", label + " Type", "select", {type:"str",value:defaultType}, [{key:on,value:{type:"bool",value:true}}], types.map(t=>({label:t.label,value:t.value})), null,null,null,null,false,true));
          controls.push(mkCtl(prefix+"Freq", label + " Freq", "range", {type:"num",value:defaultFreq}, [{key:on,value:{type:"bool",value:true}}], [], 20,20000,1,"Hz",true));
          if (hasGain) controls.push(mkCtl(prefix+"Gain", label + " Gain", "range", {type:"num",value:0}, [{key:on,value:{type:"bool",value:true}},...gainReq], [], -18,18,0.1,"dB",true));
          if (hasQ) controls.push(mkCtl(prefix+"Q", label + " Resonance (Q)", "range", {type:"num",value:1.0}, [{key:on,value:{type:"bool",value:true}}], [], 0.1,12,0.01,null,true,true));
          ci = arr.text.indexOf(")", spread) + 1; continue;
        }
        if (o < 0) break;
        const c = balanced(arr.text, o, "{", "}");
        controls.push(parseControl(c.text)); ci = c.end + 1;
      }
    }
    defsByConst.set(name, { constName: name, id, kind, name: ename, category, description, implementation, status, controls });
  }
}

// --- registry order, hide/removed, presets from registry.ts ---
const regSrc = fs.readFileSync(REGISTRY_TS, "utf8");
const baseM = regSrc.match(/const AUDIO_EFFECTS_BASE:\s*AudioEffectDef\[\]\s*=\s*\[/);
if (!baseM) throw new Error("AUDIO_EFFECTS_BASE not found");
const openBracket = regSrc.indexOf("[", baseM.index + baseM[0].length - 1);
if (openBracket < 0) throw new Error("AUDIO_EFFECTS_BASE open bracket missing");
const baseClose = regSrc.indexOf("];", openBracket);
if (baseClose < 0) throw new Error("AUDIO_EFFECTS_BASE not terminated");
const order = regSrc.slice(openBracket + 1, baseClose).split(",").map(s => s.trim()).filter(Boolean);
if (order.length !== 29) throw new Error("expected 29 effects, got " + order.length + ": " + order.join(","));
const missingInDefs = order.filter(n => !defsByConst.has(n));
if (missingInDefs.length) throw new Error("registry refs without def: " + missingInDefs.join(","));
const effects = order.map(n => defsByConst.get(n));
function strSet(name) {
  const m = regSrc.match(new RegExp(name + "[^=]*=\\s*new Set\\(\\[([\\s\\S]*?)\\]\\)"));
  if (!m) throw new Error("set not found " + name);
  return [...m[1].matchAll(/"([^"]+)"/g)].map(x => x[1]);
}
const hideList = strSet("AUDIO_EFFECT_HIDE_LIST");
const removedKinds = strSet("AUDIO_EFFECT_REMOVED_KINDS");
const presets = [];
{
  const pm = regSrc.match(/export const AUDIO_RACK_PRESETS:\s*AudioRackPreset\[\]\s*=\s*\[/);
  if (!pm) throw new Error("AUDIO_RACK_PRESETS not found");
  const pOpen = regSrc.indexOf("[", pm.index + pm[0].length - 1);
  const pClose = regSrc.indexOf("];", pOpen);
  if (pClose < 0) throw new Error("AUDIO_RACK_PRESETS not terminated");
  const arr = { text: regSrc.slice(pOpen + 1, pClose) };
  let pi = 0;
  while (pi < arr.text.length) {
    const o = arr.text.indexOf("{", pi); if (o < 0) break;
    const p = balanced(arr.text, o, "{", "}");
    const body = p.text;
    const id = strField(body, "id"), name = strField(body, "name"), description = strField(body, "description");
    if (!id || !name) throw new Error("preset missing id/name");
    const chain = []; const chm = body.match(/chain\s*:\s*\[/);
    if (chm) {
      const charr = balanced(body, chm.index + chm[0].length - 1, "[", "]"); let qi = 0;
      while (qi < charr.text.length) {
        const qo = charr.text.indexOf("{", qi); if (qo < 0) break;
        const q = balanced(charr.text, qo, "{", "}");
        const kind = strField(q.text, "kind"); if (!kind) throw new Error("preset step missing kind in " + id);
        const params = {}; const prm = q.text.match(/params\s*:\s*\{/);
        if (prm) { const pobj = balanced(q.text, prm.index + prm[0].length - 1, "{", "}").text;
          const re = /([A-Za-z0-9_]+)\s*:\s*("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|-?\d+(?:\.\d+)?|true|false)/g; let mm;
          while ((mm = re.exec(pobj))) { const raw = mm[2]; params[mm[1]] = raw==="true"?true:raw==="false"?false:/^-?\d/.test(raw)?Number(raw):unq(raw); } }
        chain.push({ kind, params }); qi = q.end + 1;
      }
    }
    presets.push({ id, name, description: description || "", chain }); pi = p.end + 1;
  }
}
function rsStr(s) { return '"' + s.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n") + '"'; }
function rsNum(v) { return Number.isInteger(v) ? v.toFixed(1) : String(v); }
function rsDef(d) { return d.type === "num" ? `EffectDefault::Num(${rsNum(d.value)})` : d.type === "str" ? `EffectDefault::Str(${rsStr(d.value)})` : d.type === "bool" ? `EffectDefault::Bool(${d.value})` : `EffectDefault::None`; }
let rs = `// GENERATED by tools/migration/extract-audio-inventory-v2.cjs — DO NOT EDIT (run script to regenerate).
//
// Syncs apps/editor-ui/src/features/editor/data/audio-effects/{registry,categories/*.ts}
// (\`AUDIO_EFFECTS\`, ${effects.length} entries, source order preserved).
// \`HIDE_LIST\` mirrors \`AUDIO_EFFECT_HIDE_LIST\`; \`REMOVED_KINDS\` mirrors \`AUDIO_EFFECT_REMOVED_KINDS\`.
// DSP authority is the native runtime rack (\`ner-audio\`).
// Rust-only kinds \`de-click\` and \`gate-expander\` are dispatch aliases only (not frontend defs).
// This file is included by \`audio.rs\`, so doc comments are plain comments.

use super::effects::{EffectControlType, EffectDefault};

/// Mirror of TS \`AudioEffectControl\`.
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
    const t = c.type === "range" ? "Range" : c.type === "color" ? "Color" : c.type === "select" ? "Select" : c.type === "toggle" ? "Toggle" : null;
    if (!t) throw new Error("unknown control type " + c.type + " in " + e.id + "/" + c.key);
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
pub struct AudioRackStep { pub kind: &'static str, pub params: &'static [(&'static str, EffectDefault)] }
/// Rack preset (\`AUDIO_RACK_PRESETS\`, order preserved).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioRackPreset { pub id: &'static str, pub name: &'static str, pub description: &'static str, pub chain: &'static [&'static AudioRackStep] }
`;
function rsParamVal(v) { return typeof v === "boolean" ? `EffectDefault::Bool(${v})` : typeof v === "number" ? `EffectDefault::Num(${rsNum(v)})` : `EffectDefault::Str(${rsStr(v)})`; }
for (const p of presets) {
  rs += "\n";
  p.chain.forEach((s, si) => { const prm = Object.entries(s.params).map(([k,v]) => `(${rsStr(k)}, ${rsParamVal(v)})`).join(", "); rs += `static PRESET_${p.id.toUpperCase().replace(/-/g,"_")}_STEP${si}: AudioRackStep = AudioRackStep { kind: ${rsStr(s.kind)}, params: &[${prm}] };\n`; });
  const steps = p.chain.map((_, si) => `&PRESET_${p.id.toUpperCase().replace(/-/g,"_")}_STEP${si}`).join(", ");
  rs += `static PRESET_${p.id.toUpperCase().replace(/-/g,"_")}: AudioRackPreset = AudioRackPreset { id: ${rsStr(p.id)}, name: ${rsStr(p.name)}, description: ${rsStr(p.description)}, chain: &[${steps}] };\n`;
}
rs += `/// Source-order rack presets (\`AUDIO_RACK_PRESETS\`).
pub static AUDIO_RACK_PRESETS: &[&AudioRackPreset] = &[\n`;
for (const p of presets) rs += `    &PRESET_${p.id.toUpperCase().replace(/-/g,"_")},\n`;
rs += `];\n`;
fs.writeFileSync(RS_OUT, rs);
// Also refresh the frozen audit evidence consumed by octavius-core tests.
const invOut = {
  source: "apps/editor-ui/src/features/editor/data/audio-effects/{registry,categories/*.ts}",
  count: effects.length,
  categories: ["analysis", "cleanup", "creative", "dynamics", "eq", "spatial", "time-pitch", "volume"],
  hideList,
  removedKinds,
  presets,
  effects: effects.map((e) => ({ id: e.id, kind: e.kind, name: e.name, category: e.category, implementation: e.implementation, status: e.status, controls: e.controls })),
};
fs.writeFileSync(JSON_OUT, JSON.stringify(invOut, null, 2) + "\n");
console.log(`audio effects: ${effects.length}, hide: ${hideList.length}, removed: ${removedKinds.length}, presets: ${presets.length}`);
console.log(`wrote ${JSON_OUT}`);
console.log(`wrote ${RS_OUT}`);
