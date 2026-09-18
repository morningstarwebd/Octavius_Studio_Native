/**
 * canonical-schema.test.ts — Phase 0 gate for the Canonical Text Evaluation contract.
 *
 * Verifies that the TypeScript serializer (render/shared/canonical.ts) emits
 * Canonical JSON that is:
 *  1. Conformant to specs/canonical-text-schema/canonical.schema.json, and
 *  2. Key-for-key identical to field-inventory.json (the machine-verified
 *     contract the Rust serializer must also satisfy).
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import {
  serializeCanonicalWord,
  serializeCanonicalTypography,
  serializeCanonicalLayout,
  serializeCanonicalTextFrame,
  SCHEMA_VERSION,
  parseColor,
  type CanonicalWordInput,
  type CanonicalTypographyInput,
} from "../src/features/editor/render/shared/canonical";

function readJson(relative: string): unknown {
  const url = new URL(relative, import.meta.url);
  return JSON.parse(readFileSync(fileURLToPath(url), "utf8"));
}

const schema = readJson("../../../specs/canonical-text-schema/canonical.schema.json") as Record<
  string,
  unknown
>;
const inventory = readJson("../../../specs/canonical-text-schema/field-inventory.json") as {
  typographyFields: { name: string; type: string; source: string; default: unknown }[];
  wordFields: { name: string; type: string; source: string; default: unknown }[];
  layoutFields: { name: string; type: string; source: string; default: unknown }[];
};

type SchemaNode = Record<string, unknown> & { $ref?: string };

// ─── Minimal JSON-Schema (draft-07 subset) validator ────────────────────────
// Supports exactly the constructs used by canonical.schema.json: $ref, type
// (single or array), enum, required/properties/additionalProperties, items,
// anyOf, and numeric bounds. Fails loudly on anything else.

function resolveRef(ref: string, root: Record<string, unknown>): SchemaNode {
  const path = ref.replace(/^#\/\$defs\//, "");
  let node: unknown = root.$defs as unknown;
  for (const segment of path.split("/")) {
    node = (node as Record<string, unknown>)[segment];
  }
  if (node === undefined || typeof node !== "object") {
    throw new Error(`Cannot resolve $ref "${ref}"`);
  }
  return node as SchemaNode;
}

function isTypeMatch(value: unknown, type: string): boolean {
  switch (type) {
    case "string":
      return typeof value === "string";
    case "number":
      return typeof value === "number";
    case "integer":
      return typeof value === "number" && Number.isInteger(value);
    case "boolean":
      return typeof value === "boolean";
    case "object":
      return value !== null && typeof value === "object" && !Array.isArray(value);
    case "array":
      return Array.isArray(value);
    case "null":
      return value === null;
    default:
      throw new Error(`Unsupported schema type "${type}"`);
  }
}

function validateAgainst(
  value: unknown,
  node: SchemaNode,
  root: Record<string, unknown>,
  where: string
): void {
  if (node.$ref !== undefined) {
    return validateAgainst(value, resolveRef(node.$ref, root), root, where);
  }
  if (node.anyOf !== undefined) {
    const branches = node.anyOf as unknown[];
    let ok = false;
    for (const branch of branches) {
      try {
        validateAgainst(value, branch as SchemaNode, root, where);
        ok = true;
        break;
      } catch {
        // try next branch
      }
    }
    if (!ok) {
      throw new Error(`${where}: failed anyOf`);
    }
    return;
  }
  if (node.type !== undefined) {
    const types = Array.isArray(node.type) ? node.type : [node.type];
    if (!types.some((t) => isTypeMatch(value, t))) {
      throw new Error(`${where}: expected type ${types.join("|")}, got ${describe(value)}`);
    }
    if (typeof value === "number") {
      if (node.minimum !== undefined && value < (node.minimum as number)) {
        throw new Error(`${where}: ${value} < minimum ${node.minimum}`);
      }
      if (node.maximum !== undefined && value > (node.maximum as number)) {
        throw new Error(`${where}: ${value} > maximum ${node.maximum}`);
      }
    }
  }
  if (node.enum !== undefined && !(node.enum as unknown[]).includes(value)) {
    throw new Error(
      `${where}: value ${describe(value)} not in enum ${JSON.stringify(node.enum)}`
    );
  }
  if (node.type !== undefined) {
    const types = Array.isArray(node.type) ? node.type : [node.type];
    if (types.includes("object") && typeof value === "object" && value !== null) {
      assertObject(value as Record<string, unknown>, node, root, where);
    }
    if (types.includes("array") && Array.isArray(value)) {
      if (node.items !== undefined) {
        const items = node.items as SchemaNode;
        (value as unknown[]).forEach((item, i) =>
          validateAgainst(item, items, root, `${where}[${i}]`)
        );
      }
    }
  }
}

function assertObject(
  value: Record<string, unknown>,
  node: SchemaNode,
  root: Record<string, unknown>,
  where: string
): void {
  const props = (node.properties ?? {}) as Record<string, SchemaNode>;
  if (node.required !== undefined) {
    for (const key of node.required as string[]) {
      if (!(key in value)) {
        throw new Error(`${where}: missing required property "${key}"`);
      }
    }
  }
  for (const [key, child] of Object.entries(props)) {
    if (key in value) {
      validateAgainst(value[key], child, root, `${where}.${key}`);
    }
  }
  if (node.additionalProperties === false) {
    for (const key of Object.keys(value)) {
      if (!(key in props)) {
        throw new Error(`${where}: unexpected property "${key}"`);
      }
    }
  }
}

function describe(value: unknown): string {
  if (value === null) return "null";
  return typeof value === "object" ? JSON.stringify(value) : String(value);
}

// ─── Sample data ────────────────────────────────────────────────────────────

function sampleWordInput(): CanonicalWordInput {
  return {
    index: 3,
    text: "Hello",
    startMs: 1000,
    endMs: 2500,
    x: 120,
    y: 640,
    width: 340,
    height: 72,
    lineIndex: 1,
    positionInLine: 2,
    lineWordCount: 5,
    fontFamily: "Inter",
    fontSize: 60,
    fontWeight: 700,
    fontStyle: "italic",
    letterSpacing: 1.5,
    lineHeight: 72,
    wordSpacing: 0,
    textAlign: "center",
    underline: false,
    strikethrough: true,
    fillColor: "#ffc832",
    fillGradient: {
      angle: 90,
      stops: [
        { position: 0, color: { r: 255, g: 255, b: 255, a: 255 } },
        { position: 1, color: { r: 0, g: 0, b: 0, a: 255 } },
      ],
    },
    stroke: { width: 2, color: { r: 0, g: 0, b: 0, a: 255 } },
    shadow: { x: 2, y: 2, blur: 4, color: { r: 0, g: 0, b: 0, a: 180 } },
    glow: null,
    backgroundColor: "#00000080",
    backgroundOpacity: 0.5,
    borderRadius: 8,
    padding: 12,
    border: null,
    opacity: 0.9,
    rotationDeg: 5,
    scale: 1.1,
    offsetX: 3,
    offsetY: -2,
    skewXDeg: 0,
    skewYDeg: 0,
    anchorX: 0.5,
    anchorY: 0.5,
    blur: 0,
    isActive: true,
    isAppeared: true,
    isKeyword: false,
    isPower: false,
    highlight: null,
    reveal: { progress: 0.5, direction: "left-to-right" },
    blendMode: "normal",
    clipOpacity: 1,
    clipTransform: {
      x: 0,
      y: 0,
      scaleX: 1,
      scaleY: 1,
      rotate: 0,
      anchorX: 0.5,
      anchorY: 0.5,
      flipX: false,
      flipY: false,
    },
    animation: {
      kind: "fade-in",
      name: null,
      phase: "in",
      progress: 0.6,
      easing: "ease-out",
      delayMs: 0,
      durationMs: 500,
      order: 2,
    },
    animOutput: { opacity: 0.8, offsetX: 0, offsetY: 12, scale: 1, rotationDeg: 0, blur: 0 },
  };
}

function sampleTypographyInput(): CanonicalTypographyInput {
  return {
    fontFamily: "Inter",
    fontSize: 60,
    fontWeight: 700,
    fontStyle: "normal",
    letterSpacing: 0,
    lineHeight: 72,
    wordSpacing: 0,
    textAlign: "center",
    writingMode: "horizontal-tb",
    textTransform: "none",
    wordBreak: "normal",
    maxWidth: 0,
    color: "#ffffff",
    underline: false,
    strikethrough: false,
    backgroundColor: null,
    backgroundOpacity: 0,
    borderRadius: 0,
    padding: 0,
    border: null,
    boxShadow: null,
    stroke: null,
    glow: null,
    textGradient: null,
    backgroundGradient: null,
  };
}

function sampleLayoutInput() {
  return {
    version: 1,
    boxWidth: 1920,
    boxHeight: 144,
    baseline: 115.2,
    contentBounds: { x0: 0, y0: 0, x1: 1920, y1: 144 },
    pivot: { x: 960, y: 72 },
    lineMetrics: [
      { lineIndex: 0, height: 144, width: 600, startX: 660, startY: 0, wordCount: 2 },
    ],
    lineCount: 1,
    wordCount: 2,
    layoutHash: "0".repeat(64),
  };
}

// ─── Tests ──────────────────────────────────────────────────────────────────

test("canonical schema parses and exposes the expected $defs", () => {
  const defs = (schema.$defs as Record<string, unknown>);
  for (const name of [
    "CanonicalWord",
    "CanonicalTypography",
    "CanonicalLayout",
    "Transform2D",
    "AnimationMeta",
    "AnimOutput",
  ]) {
    assert.ok(defs[name], `missing $defs/${name}`);
  }
});

test("serialized word matches inventory wordFields exactly", () => {
  const word = serializeCanonicalWord(sampleWordInput());
  const actual = new Set(Object.keys(word));
  const expected = new Set(inventory.wordFields.map((f) => f.name));

  const missing = [...expected].filter((k) => !actual.has(k));
  const extra = [...actual].filter((k) => !expected.has(k));
  assert.deepEqual(
    { missing, extra },
    { missing: [], extra: [] },
    "CanonicalWord emitted keys must match field-inventory.json wordFields exactly"
  );
});

test("serialized typography matches inventory typographyFields exactly", () => {
  const typo = serializeCanonicalTypography(sampleTypographyInput());
  const actual = new Set(Object.keys(typo));
  const expected = new Set(inventory.typographyFields.map((f) => f.name));

  const missing = [...expected].filter((k) => !actual.has(k));
  const extra = [...actual].filter((k) => !expected.has(k));
  assert.deepEqual(
    { missing, extra },
    { missing: [], extra: [] },
    "CanonicalTypography emitted keys must match field-inventory.json typographyFields exactly"
  );
});

test("serialized layout matches inventory layoutFields exactly", () => {
  const layout = serializeCanonicalLayout(sampleLayoutInput());
  const actual = new Set(Object.keys(layout));
  const expected = new Set(inventory.layoutFields.map((f) => f.name));

  const missing = [...expected].filter((k) => !actual.has(k));
  const extra = [...actual].filter((k) => !expected.has(k));
  assert.deepEqual(
    { missing, extra },
    { missing: [], extra: [] },
    "CanonicalLayout emitted keys must match field-inventory.json layoutFields exactly"
  );
});

test("serialized word validates against $defs/CanonicalWord", () => {
  const word = serializeCanonicalWord(sampleWordInput());
  assert.doesNotThrow(() =>
    validateAgainst(word, resolveRef("#/$defs/CanonicalWord", schema), schema, "CanonicalWord")
  );
});

test("serialized typography validates against $defs/CanonicalTypography", () => {
  const typo = serializeCanonicalTypography(sampleTypographyInput());
  assert.doesNotThrow(() =>
    validateAgainst(
      typo,
      resolveRef("#/$defs/CanonicalTypography", schema),
      schema,
      "CanonicalTypography"
    )
  );
});

test("full frame validates against root schema and carries schemaVersion", () => {
  const word = serializeCanonicalWord(sampleWordInput());
  const typo = serializeCanonicalTypography(sampleTypographyInput());
  const layout = serializeCanonicalLayout(sampleLayoutInput());
  const frame = serializeCanonicalTextFrame(typo, [word], layout);

  assert.doesNotThrow(() =>
    validateAgainst(frame, schema as SchemaNode, schema, "CanonicalTextFrame")
  );
  assert.equal(frame.schemaVersion.schemaMajor, SCHEMA_VERSION.schemaMajor);
  assert.equal(frame.schemaVersion.schemaMinor, SCHEMA_VERSION.schemaMinor);
  assert.equal(frame.schemaVersion.schemaPatch, SCHEMA_VERSION.schemaPatch);
  assert.equal(frame.layout.layoutHash.length, 64, "layoutHash should be a 64-char SHA-256 hex digest");
});

test("default emission applies frozen resolved defaults", () => {
  const word = serializeCanonicalWord({
    ...sampleWordInput(),
    stroke: undefined,
    shadow: undefined,
    opacity: undefined,
    scale: undefined,
    anchorX: undefined,
    anchorY: undefined,
    blendMode: undefined,
    animOutput: undefined,
  });
  assert.equal(word.opacity, 1);
  assert.equal(word.scale, 1);
  assert.equal(word.anchorX, 0.5);
  assert.equal(word.anchorY, 0.5);
  assert.equal(word.stroke, null);
  assert.equal(word.shadow, null);
  assert.equal(word.blendMode, "normal");
  assert.deepEqual(word.animOutput, {
    opacity: 1,
    offsetX: 0,
    offsetY: 0,
    scale: 1,
    rotationDeg: 0,
    blur: 0,
  });
});

test("parseColor resolves hex and rgba strings to canonical RGBA", () => {
  assert.deepEqual(parseColor("#ffc832"), { r: 255, g: 200, b: 50, a: 255 });
  assert.deepEqual(parseColor("#abc"), { r: 170, g: 187, b: 204, a: 255 });
  assert.deepEqual(parseColor("#00000080"), { r: 0, g: 0, b: 0, a: 128 });
  assert.deepEqual(parseColor("rgba(10, 20, 30, 0.5)"), { r: 10, g: 20, b: 30, a: 128 });
});
