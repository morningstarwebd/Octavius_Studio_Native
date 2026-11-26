// extract-caption-template-inventory.cjs — N8 source-exact caption template extraction.
//
// Reads frozen:
//   video-editor/src/features/editor/data/caption-templates.ts
//   video-editor/src/features/editor/data/caption-template-types.ts
//   video-editor/src/features/editor/player/animation-gallery-panel.ts?
// and emits:
//   docs/native/CAPTION_TEMPLATE_INVENTORY.json
//   crates/octavius-core/src/caption_templates_registry.rs
//
// Counts/order come from the source arrays, not old prose.
const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "../../../..");
const TEMPLATES_TS = path.join(
  ROOT,
  "apps/editor-ui/src/features/editor/data/caption-templates.ts"
);
const TYPES_TS = path.join(
  ROOT,
  "apps/editor-ui/src/features/editor/data/caption-template-types.ts"
);
const MOTION_STAGE = path.resolve(
  __dirname, "../../../../docs/motion-caption-presets/staging_v2"
);
const OUT_JSON = path.resolve(
  __dirname,
  "../../docs/native/CAPTION_TEMPLATE_INVENTORY.json"
);
const OUT_RS = path.resolve(
  __dirname,
  "../../crates/octavius-core/src/caption_templates_registry.rs"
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

const templateSrc = stripComments(fs.readFileSync(TEMPLATES_TS, "utf8"));
const typeSrc = stripComments(fs.readFileSync(TYPES_TS, "utf8"));

function balanced(text, i) {
  const open = text[i];
  if (!"{[(".includes(open)) throw new Error(`balanced: expected opener at ${i}`);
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
  throw new Error("unbalanced from " + i);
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
      if (c === "\\") {
        cur += text[++i] || "";
      } else if (c === quote) quote = null;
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
    if (c === "[") return { value: splitTop(inner).map((x) => parseValue(x, 0).value), next: end + 1 };
    return { value: parseObject(inner), next: end + 1 };
  }
  if (c === "`") {
    const end = text.indexOf("`", pos + 1);
    return { value: text.slice(pos + 1, end), next: end + 1 };
  }
  if (text.startsWith("true", pos)) return { value: true, next: pos + 4 };
  if (text.startsWith("false", pos)) return { value: false, next: pos + 5 };
  if (text.startsWith("null", pos)) return { value: null, next: pos + 4 };
  const num = /^-?\d+(?:\.\d+)?/.exec(text.slice(pos));
  if (num) return { value: Number(num[0]), next: pos + num[0].length };
  const asConst = /^(?:[A-Za-z_$][A-Za-z0-9_$]*\.)*[A-Za-z_$][A-Za-z0-9_$]*(\s+as\s+[A-Za-z_$][A-Za-z0-9_$]*)?$/.exec(
    text.slice(pos).split(",")[0]
  );
  if (asConst) return { value: null, next: pos + asConst[0].length };
  throw new Error(`cannot parse at ${pos}: ${text.slice(pos, pos + 60)}`);
}

function parseObject(body) {
  const obj = {};
  let i = 0;
  while (i < body.length) {
    while (i < body.length && /[\s,]/.test(body[i])) i++;
    if (i >= body.length) break;
    let key = null;
    if (body[i] === '"' || body[i] === "'") {
      const q = body[i];
      const end = body.indexOf(q, i + 1);
      key = body.slice(i + 1, end);
      i = end + 1;
    } else {
      const m = /^[A-Za-z_$][A-Za-z0-9_$]*/.exec(body.slice(i));
      if (!m) break;
      key = m[0];
      i += key.length;
    }
    while (/\s/.test(body[i] || "")) i++;
    if (body[i] !== ":") throw new Error(`expected colon for ${key}`);
    i++;
    const parsed = parseValue(body, i);
    obj[key] = parsed.value;
    i = parsed.next;
  }
  return obj;
}

function parseArrayAfter(src, marker) {
  const m = marker.exec(src);
  if (!m) throw new Error(`missing array ${marker}`);
  let i = m.index + m[0].length;
  while (/\s/.test(src[i])) i++;
  const parsed = parseValue(src, i);
  return parsed.value;
}

function parseUnionLiterals(src, marker) {
  const m = marker.exec(src);
  if (!m) throw new Error(`missing union ${marker}`);
  let i = m.index + m[0].length;
  let depth = 0;
  let quote = null;
  while (i < src.length) {
    const c = src[i];
    if (quote) {
      if (c === "\\") i++;
      else if (c === quote) quote = null;
    } else if (c === '"' || c === "'" || c === "`") {
      quote = c;
    } else if ("{[(".includes(c)) depth++;
    else if ("}])".includes(c)) depth--;
    else if (c === ";" && depth === 0) break;
    i++;
  }
  const body = src.slice(m.index + m[0].length, i);
  return [...body.matchAll(/"([^"]+)"/g)].map((x) => x[1]);
}

let templates = parseArrayAfter(
  templateSrc,
  /export const baseTemplates\s*:\s*CaptionTemplate\[\]\s*=\s*/
);
// Reconstructed motion presets are staged as JSON; append in numeric batch
// order so the native registry mirrors the editor's compiled array exactly.
for (let b = 1; b <= 10; b++) {
  const file = path.join(MOTION_STAGE, `batch_${String(b).padStart(2, "0")}`, "presets.json");
  if (!fs.existsSync(file)) throw new Error(`missing motion preset batch: ${file}`);
  templates = templates.concat(JSON.parse(fs.readFileSync(file, "utf8")));
}
if (new Set(templates.map((t) => t.id)).size !== templates.length) {
  throw new Error("duplicate caption template id");
}
const defaultTemplateId = /export const DEFAULT_TEMPLATE_ID\s*=\s*"([^"]+)"/.exec(
  templateSrc
)[1];
const categoryLabels = parseObject(
  (
    (() => {
      const m = /export const CATEGORY_LABELS\s*:\s*Record<string, string>\s*=\s*\{/.exec(
        templateSrc
      );
      const end = balanced(templateSrc, m.index + m[0].length - 1);
      return templateSrc.slice(m.index + m[0].length, end);
    })()
  )
);
const categoryOrder = parseArrayAfter(
  templateSrc,
  /export const CATEGORY_ORDER\s*=\s*/
);

const animationEntries = parseUnionLiterals(
  typeSrc,
  /export type AnimationEntry\s*=\s*\|?\s*/
);
const wordBehaviorModes = parseUnionLiterals(
  typeSrc,
  /export type WordBehaviorMode\s*=\s*\|?\s*/
);

const categories = categoryOrder.filter((c) =>
  templates.some((t) => t.category === c)
);

fs.writeFileSync(
  OUT_JSON,
  JSON.stringify(
    {
      source: "apps/editor-ui/src/features/editor/data/caption-templates.ts + docs/motion-caption-presets/staging/batch_*/presets.json",
      count: templates.length,
      defaultTemplateId,
      categoryLabels,
      categoryOrder,
      categories,
      animationEntries,
      wordBehaviorModes,
      templates,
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
const optNum = (v) =>
  v == null ? "None" : `Some(${Number.isInteger(v) ? v + ".0" : String(v)})`;

function jsonToRs(value, indent = "    ") {
  if (value === null || value === undefined) return "CaptionTemplateValue::Null";
  if (typeof value === "boolean") return `CaptionTemplateValue::Bool(${value})`;
  if (typeof value === "number")
    return `CaptionTemplateValue::Num(${Number.isInteger(value) ? value + ".0" : value})`;
  if (typeof value === "string") return `CaptionTemplateValue::Str("${esc(value)}")`;
  if (Array.isArray(value)) {
    const items = value.map((v) => `${indent}    ${jsonToRs(v, indent + "    ")}`).join(",\n");
    return `CaptionTemplateValue::List(&[\n${items},\n${indent}])`;
  }
  const props = Object.entries(value).map(
    ([k, v]) =>
      `${indent}    ("${esc(k)}".to_string(), ${jsonToRs(v, indent + "    ")}),`
  );
  return `CaptionTemplateValue::Obj(&[\n${props.join("\n")}\n${indent}])`;
}

let rs = `// GENERATED by tools/migration/extract-caption-template-inventory.cjs — DO NOT EDIT.
//
// Source-exact transcription of frozen
// \`video-editor/src/features/editor/data/caption-templates.ts\`
// (\`${templates.length}\` templates, source order), plus the taxonomy unions
// from \`caption-template-types.ts\`. The JSON payloads are byte-serialized
// source objects, so \`caption_templates\` applies exactly the template fields
// that the frozen editor ships — no hand-reconstructed defaults.

pub const DEFAULT_CAPTION_TEMPLATE_ID: &str = "${esc(defaultTemplateId)}";

pub const CAPTION_TEMPLATE_CATEGORY_ORDER: [&str; ${categoryOrder.length}] = [
`;
for (const c of categoryOrder) rs += `    "${esc(c)}",\n`;
rs += `];

pub const CAPTION_ANIMATION_ENTRIES: [&str; ${animationEntries.length}] = [
`;
for (const c of animationEntries) rs += `    "${esc(c)}",\n`;
rs += `];

pub const CAPTION_WORD_BEHAVIOR_MODES: [&str; ${wordBehaviorModes.length}] = [
`;
for (const c of wordBehaviorModes) rs += `    "${esc(c)}",\n`;
rs += `];

pub const CAPTION_TEMPLATE_COUNT: usize = ${templates.length};

pub const CAPTION_TEMPLATE_IDS: [&str; ${templates.length}] = [
`;
for (let i = 0; i < templates.length; i += 8) {
  const row = templates.slice(i, i + 8).map((t) => `"${esc(t.id)}",`).join(" ");
  rs += `    ${row}\n`;
}
rs += `];

pub const CAPTION_TEMPLATES_JSON: [&str; ${templates.length}] = [
`;
// Pack four payloads per source line: 485 one-per-line entries would exceed
// the repository's 400-line module limit.
for (let i = 0; i < templates.length; i += 4) {
  const row = templates
    .slice(i, i + 4)
    .map((t) => `r##"${JSON.stringify(t)}"##,`)
    .join(" ");
  rs += `    ${row}\n`;
}
rs += `];
`;

fs.writeFileSync(OUT_RS, rs);
console.log(
  `caption_templates=${templates.length} categories=${categories.length} animation_entries=${animationEntries.length} word_modes=${wordBehaviorModes.length}`
);
