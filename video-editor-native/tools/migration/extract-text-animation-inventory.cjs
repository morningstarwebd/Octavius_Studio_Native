// extract-text-animation-inventory.cjs — N8 source-exact text animation registries.
//
// Frozen sources:
//   panels/animation-gallery-panel.tsx (ANIMATIONS: 12 native text animations)
//   player/animated/presets.ts (PresetName + presets: legacy in/out/loop picker)
//
// Emits:
//   docs/native/TEXT_ANIMATION_INVENTORY.json
//   crates/octavius-core/src/text_animations_registry.rs
const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "../../..");
const GALLERY_TS = path.join(
  ROOT,
  "video-editor/src/features/editor/panels/animation-gallery-panel.tsx"
);
const PRESETS_TS = path.join(
  ROOT,
  "video-editor/src/features/editor/player/animated/presets.ts"
);
const OUT_JSON = path.resolve(
  __dirname,
  "../../docs/native/TEXT_ANIMATION_INVENTORY.json"
);
const OUT_RS = path.resolve(
  __dirname,
  "../../crates/octavius-core/src/text_animations_registry.rs"
);

function stripComments(src) {
  let out = "";
  let quote = null;
  let i = 0;
  while (i < src.length) {
    const c = src[i];
    if (quote) {
      out += c;
      if (c === "\\") {
        out += src[i + 1] || "";
        i += 2;
        continue;
      }
      if (c === quote) quote = null;
      i++;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") {
      quote = c;
      out += c;
      i++;
      continue;
    }
    if (c === "/" && src[i + 1] === "/") {
      i += 2;
      while (i < src.length && src[i] !== "\n") i++;
      out += "\n";
      continue;
    }
    if (c === "/" && src[i + 1] === "*") {
      i += 2;
      while (i < src.length && !(src[i] === "*" && src[i + 1] === "/")) i++;
      i += 2;
      continue;
    }
    out += c;
    i++;
  }
  return out;
}

const gallery = stripComments(fs.readFileSync(GALLERY_TS, "utf8"));
const presets = stripComments(fs.readFileSync(PRESETS_TS, "utf8"));

function balanced(text, i) {
  const open = text[i];
  const close = { "{": "}", "[": "]", "(": ")" }[open];
  let depth = 0;
  let quote = null;
  for (let j = i; j < text.length; j++) {
    const c = text[j];
    if (quote) {
      if (c === "\\") j++;
      else if (c === quote) quote = null;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") quote = c;
    else if (c === open) depth++;
    else if (c === close) {
      depth--;
      if (depth === 0) return j;
    }
  }
  throw new Error("unbalanced");
}

function splitTop(text) {
  const parts = [];
  let depth = 0;
  let quote = null;
  let cur = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      cur += c;
      if (c === "\\") cur += text[++i] || "";
      else if (c === quote) quote = null;
      continue;
    }
    if (c === '"' || c === "'" || c === "`") {
      quote = c;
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
    const end = text.indexOf(c, pos + 1);
    return { value: text.slice(pos + 1, end), next: end + 1 };
  }
  if (c === "[" || c === "{") {
    const end = balanced(text, pos);
    const inner = text.slice(pos + 1, end);
    if (c === "[")
      return { value: splitTop(inner).map((p) => parseValue(p, 0).value), next: end + 1 };
    return { value: parseObject(inner), next: end + 1 };
  }
  if (c === "`") {
    const end = text.indexOf("`", pos + 1);
    return { value: text.slice(pos + 1, end), next: end + 1 };
  }
  if (text.startsWith("true", pos)) return { value: true, next: pos + 4 };
  if (text.startsWith("false", pos)) return { value: false, next: pos + 5 };
  const num = /^-?\d+(?:\.\d+)?/.exec(text.slice(pos));
  if (num) return { value: Number(num[0]), next: pos + num[0].length };
  const bare = /^[A-Za-z_$][A-Za-z0-9_$.]*/.exec(text.slice(pos));
  return { value: bare ? bare[0] : null, next: pos + (bare ? bare[0].length : 0) };
}

function parseObject(body) {
  const obj = {};
  let i = 0;
  while (i < body.length) {
    while (i < body.length && /[\s,]/.test(body[i])) i++;
    if (i >= body.length) break;
    if (body[i] === '"' || body[i] === "'") {
      const q = body[i];
      const end = body.indexOf(q, i + 1);
      const key = body.slice(i + 1, end);
      i = end + 1;
      while (/\s/.test(body[i] || "")) i++;
      if (body[i] !== ":") continue;
      i++;
      const p = parseValue(body, i);
      obj[key] = p.value;
      i = p.next;
      continue;
    }
    const keyMatch = /^[A-Za-z_$][A-Za-z0-9_$]*/.exec(body.slice(i));
    if (!keyMatch) break;
    const key = keyMatch[0];
    i += key.length;
    while (/\s/.test(body[i] || "")) i++;
    if (body[i] !== ":") break;
    i++;
    const p = parseValue(body, i);
    obj[key] = p.value;
    i = p.next;
  }
  return obj;
}

function parseArrayAfter(src, marker) {
  const m = marker.exec(src);
  if (!m) throw new Error("missing " + marker);
  let i = m.index + m[0].length;
  while (/\s/.test(src[i])) i++;
  return parseValue(src, i).value;
}

function parsePresetEntries(src) {
  const m = /export const presets\s*:\s*Record<PresetName, Animation>\s*=\s*\{/.exec(
    src
  );
  const end = balanced(src, m.index + m[0].length - 1);
  const body = src.slice(m.index + m[0].length, end);
  const out = [];
  let i = 0;
  while (i < body.length) {
    while (i < body.length && /[\s,]/.test(body[i])) i++;
    const key = /^[A-Za-z_$][A-Za-z0-9_$]*/.exec(body.slice(i));
    if (!key) break;
    i += key[0].length;
    while (/\s/.test(body[i] || "")) i++;
    if (body[i] !== ":") break;
    i++;
    while (/\s/.test(body[i] || "")) i++;
    const end2 = balanced(body, i);
    const obj = parseObject(body.slice(i + 1, end2));
    out.push({ key: key[0], ...obj });
    i = end2 + 1;
  }
  return out;
}

const galleryAnimations = parseArrayAfter(
  gallery,
  /export const ANIMATIONS:\s*AnimKind\[\]\s*=\s*/
);
const presetNames = (() => {
  const m = /export type PresetName\s*=\s*/.exec(presets);
  let i = m.index + m[0].length;
  let depth = 0;
  let quote = null;
  while (i < presets.length) {
    const c = presets[i];
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = null;
    } else if (c === '"' || c === "'" || c === "`") quote = c;
    else if ("{[(".includes(c)) depth++;
    else if ("}])".includes(c)) depth--;
    else if (c === ";" && depth === 0) break;
    i++;
  }
  return [...presets.slice(m.index + m[0].length, i).matchAll(/"([^"]+)"/g)].map((x) => x[1]);
})();
const presetEntries = parsePresetEntries(presets);

fs.writeFileSync(
  OUT_JSON,
  JSON.stringify(
    {
      sources: {
        gallery:
          "video-editor/src/features/editor/panels/animation-gallery-panel.tsx",
        presets: "video-editor/src/features/editor/player/animated/presets.ts",
      },
      galleryCount: galleryAnimations.length,
      galleryAnimations,
      presetNameCount: presetNames.length,
      presetEntryCount: presetEntries.length,
      presetNames,
      presetEntries,
    },
    null,
    2
  ) + "\n"
);

const esc = (s) =>
  String(s ?? "")
    .replace(/\\/g, "\\\\")
    .replace(/"/g, '\\"')
    .replace(/\n/g, "\\n");
const optStr = (v) => (v == null ? "None" : `Some("${esc(v)}")`);
const optBool = (v) => (v == null ? "None" : `Some(${v})`);

let rs = `// GENERATED by tools/migration/extract-text-animation-inventory.cjs — DO NOT EDIT.
//
// Text animation registries transcribed from frozen source:
//   * \`ANIMATIONS\` in \`panels/animation-gallery-panel.tsx\`: the 12 native
//     Text-tab gallery animations actually applied through
//     \`animations.{in,loop}\`, \`animDurationMs\`, and \`perWordStaggerMs\`;
//   * \`PresetName\` + \`presets\` in \`player/animated/presets.ts\`: the legacy
//     picker registry retained as the command/action name contract.

pub const TEXT_GALLERY_ANIMATION_COUNT: usize = ${galleryAnimations.length};
pub const TEXT_GALLERY_ANIMATION_KEYS: [&str; ${galleryAnimations.length}] = [
`;
for (const a of galleryAnimations) rs += `    "${esc(a.key)}",\n`;
rs += `];

pub const TEXT_GALLERY_ANIMATIONS: [(&str, &str, &str, &str, f64, f64, Option<&str>, bool); ${galleryAnimations.length}] = [
`;
for (const a of galleryAnimations) {
  rs += `    (
        "${esc(a.key)}",
        "${esc(a.label)}",
        "${esc(a.category)}",
        "${esc(a.keyframe)}",
        ${Number.isInteger(a.defaultDurationMs) ? a.defaultDurationMs + ".0" : a.defaultDurationMs},
        ${Number.isInteger(a.defaultStaggerMs) ? a.defaultStaggerMs + ".0" : a.defaultStaggerMs},
        ${optStr(a.direction)},
        ${a.loop === true},
    ),\n`;
}
rs += `];

pub const TEXT_PRESET_NAMES: [&str; ${presetNames.length}] = [
`;
for (const p of presetNames) rs += `    "${esc(p)}",\n`;
rs += `];

pub const TEXT_LEGACY_PRESET_COUNT: usize = ${presetEntries.length};
pub const TEXT_LEGACY_PRESETS: [(&str, &str, &str, f64); ${presetEntries.length}] = [
`;
for (const p of presetEntries) {
  rs += `    ("${esc(p.key)}", "${esc(p.name)}", "${esc(p.property)}", ${Number.isInteger(p.durationInFrames) ? p.durationInFrames + ".0" : p.durationInFrames}),\n`;
}
rs += `];

pub const TEXT_GALLERY_LOOP_PRESETS: [&str; 2] = ["spin", "flip"];
`;

fs.writeFileSync(OUT_RS, rs);
console.log(
  `gallery=${galleryAnimations.length} preset_names=${presetNames.length} preset_entries=${presetEntries.length}`
);
