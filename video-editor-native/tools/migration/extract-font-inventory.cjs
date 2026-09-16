// extract-font-inventory.cjs — N8 source-exact font registry extraction.
//
// Reads frozen:
//   video-editor/src/features/editor/data/fonts.ts  (DEFAULT_FONT + FONTS)
//   video-editor/src/features/editor/data/font-definitions.ts (FONT_CATEGORIES + FONT_DEFINITIONS)
// and emits:
//   docs/native/FONT_INVENTORY.json
//   crates/octavius-core/src/fonts_registry.rs
//
// Counts are derived from the actual source arrays, never copied from prose.
const fs = require("fs");
const path = require("path");

const ROOT = path.resolve(__dirname, "../../..");
const FONTS_TS = path.join(ROOT, "video-editor/src/features/editor/data/fonts.ts");
const DEFINITIONS_TS = path.join(
  ROOT,
  "video-editor/src/features/editor/data/font-definitions.ts"
);
const OUT_JSON = path.resolve(__dirname, "../../docs/native/FONT_INVENTORY.json");
const OUT_RS = path.resolve(
  __dirname,
  "../../crates/octavius-core/src/fonts_registry.rs"
);

const fontsSrc = stripComments(fs.readFileSync(FONTS_TS, "utf8"));
const defsSrc = stripComments(fs.readFileSync(DEFINITIONS_TS, "utf8"));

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

function balanced(text, i) {
  const open = text[i];
  if (!"{[(".includes(open)) {
    throw new Error(`balanced: expected opener at ${i}, found ${open}`);
  }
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
  throw new Error("unbalanced from index " + i);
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
    if (c === "[") return { value: parseArray(inner), next: end + 1 };
    return { value: parseObject(inner), next: end + 1 };
  }
  if (c === "`") {
    let out = "";
    let j = pos + 1;
    while (j < text.length) {
      if (text[j] === "\\") {
        out += text[j + 1] || "";
        j += 2;
        continue;
      }
      if (text[j] === "`") return { value: out, next: j + 1 };
      if (text.startsWith("${BASE_THUMBNAIL}", j)) {
        out += "https://ik.imagekit.io/lh/fonts/v2/";
        j += "${BASE_THUMBNAIL}".length;
        continue;
      }
      out += text[j];
      j++;
    }
    throw new Error("unterminated template literal");
  }
  if (text.startsWith("true", pos)) return { value: true, next: pos + 4 };
  if (text.startsWith("false", pos)) return { value: false, next: pos + 5 };
  if (text.startsWith("null", pos)) return { value: null, next: pos + 4 };
  const num = /^-?\d+(?:\.\d+)?/.exec(text.slice(pos));
  if (num) return { value: Number(num[0]), next: pos + num[0].length };
  throw new Error(`cannot parse at ${pos}: ${text.slice(pos, pos + 40)}`);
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

function parseArray(inner) {
  return splitTop(inner).map((p) => parseValue(p.trim(), 0).value);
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
    if (body[i] !== ":") throw new Error(`expected colon for ${key} at ${i}`);
    i++;
    const parsed = parseValue(body, i);
    obj[key] = parsed.value;
    i = parsed.next;
  }
  return obj;
}

function parseNamedDeclaration(src, marker) {
  const m = marker.exec(src);
  if (!m) throw new Error(`missing declaration: ${marker}`);
  let i = m.index + m[0].length;
  while (/\s/.test(src[i])) i++;
  const parsed = parseValue(src, i);
  return parsed.value;
}

const defaultFont = parseNamedDeclaration(
  fontsSrc,
  /export const DEFAULT_FONT\s*=\s*/
);
const fonts = parseNamedDeclaration(fontsSrc, /export const FONTS\s*=\s*/);
const fontCategories = parseNamedDeclaration(
  defsSrc,
  /export const FONT_CATEGORIES\s*=\s*/
);
const fontDefinitions = parseNamedDeclaration(
  defsSrc,
  /export const FONT_DEFINITIONS\s*:\s*FontDefinition\[\]\s*=\s*/
);

const families = [...new Set(fonts.map((f) => f.family))];
const categories = [...new Set(fonts.map((f) => f.category))].sort();
const definitionCategories = [...new Set(fontDefinitions.map((f) => f.category))].sort();

fs.writeFileSync(
  OUT_JSON,
  JSON.stringify(
    {
      source: {
        fonts: "video-editor/src/features/editor/data/fonts.ts",
        definitions: "video-editor/src/features/editor/data/font-definitions.ts",
      },
      count: fonts.length,
      familyCount: families.length,
      categories,
      defaultFont,
      fonts,
      definitionCount: fontDefinitions.length,
      fontCategories,
      definitionCategories,
      definitions: fontDefinitions,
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

let rs = `// GENERATED by tools/migration/extract-font-inventory.cjs — DO NOT EDIT.
//
// Source-exact transcription of:
//   * frozen \`video-editor/src/features/editor/data/fonts.ts\`
//     (\`DEFAULT_FONT\` + \`FONTS\`, ${fonts.length} rows, source order);
//   * frozen \`video-editor/src/features/editor/data/font-definitions.ts\`
//     (\`FONT_CATEGORIES\` + \`FONT_DEFINITIONS\`, ${fontDefinitions.length} rows).
//
// This file is included by \`fonts.rs\` after its public registry types are
// declared, so it intentionally contains no imports.

pub const DEFAULT_FONT: FontDefinitionEntry = FontDefinitionEntry {
    id: "${esc(defaultFont.id)}",
    family: "${esc(defaultFont.family)}",
    full_name: "${esc(defaultFont.fullName)}",
    post_script_name: Some("${esc(defaultFont.postScriptName)}"),
    preview: Some("${esc(defaultFont.preview)}"),
    style: "${esc(defaultFont.style)}",
    url: Some("${esc(defaultFont.url)}"),
    category: "${esc(defaultFont.category)}",
};

pub const FONT_ROWS: [FontDefEntry; ${fonts.length}] = [
`;

for (const f of fonts) {
  rs += `    FontDefEntry {
        id: "${esc(f.id)}",
        family: "${esc(f.family)}",
        full_name: "${esc(f.fullName)}",
        post_script_name: "${esc(f.postScriptName)}",
        preview: "${esc(f.preview)}",
        style: "${esc(f.style)}",
        url: "${esc(f.url)}",
        category: "${esc(f.category)}",
    },
`;
}

rs += `];

pub const FONT_CATEGORIES: [FontCategoryDef; ${fontCategories.length}] = [
`;
for (const c of fontCategories) {
  rs += `    FontCategoryDef { id: "${esc(c.id)}", name: "${esc(c.name)}" },\n`;
}

rs += `];

pub const FONT_DEFINITIONS: [FontDefinitionEntry; ${fontDefinitions.length}] = [
`;
for (const f of fontDefinitions) {
  rs += `    FontDefinitionEntry {
        id: "${esc(f.id)}",
        family: "${esc(f.name)}",
        full_name: "${esc(f.name)}",
        post_script_name: ${optStr(f.postScriptName)},
        preview: ${optStr(f.thumbnail)},
        style: "",
        url: ${optStr(f.url)},
        category: "${esc(f.category)}",
    },
`;
}

rs += `];

pub const FONT_FAMILIES: [FontFamilyDef; ${families.length}] = [
`;
for (const family of families) {
  const faces = fonts.filter((f) => f.family === family);
  rs += `    FontFamilyDef {
        family: "${esc(family)}",
        category: "${esc(faces[0].category)}",
        faces: &[
`;
  for (const face of faces) {
        rs += `            FontFaceDef {
                id: "${esc(face.id)}",
                family: "${esc(face.family)}",
                full_name: "${esc(face.fullName)}",
                post_script_name: "${esc(face.postScriptName)}",
                preview: "${esc(face.preview)}",
                style: "${esc(face.style)}",
                url: "${esc(face.url)}",
                category: "${esc(face.category)}",
            },
`;
  }
  rs += "        ],\n    },\n";
}

rs += `];
`;

fs.mkdirSync(path.dirname(OUT_RS), { recursive: true });
fs.writeFileSync(OUT_RS, rs);

console.log(
  `fonts=${fonts.length} families=${families.length} categories=${categories.length}; definitions=${fontDefinitions.length}`
);
