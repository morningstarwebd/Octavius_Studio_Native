"use client";

import React, { useCallback } from "react";
import { z } from "zod";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Slider } from "@/components/ui/slider";

/* ── Zod introspection helpers ──────────────────────────────── */

type ZodLike = z.ZodTypeAny;

interface FieldMeta {
  key: string;
  type: "string" | "number" | "boolean" | "array-strings" | "array-objects" | "unknown";
  label: string;
  default: unknown;
  /** number constraints */
  min?: number;
  max?: number;
  step?: number;
  integer?: boolean;
  /** array-of-objects sub-schema */
  objectFields?: FieldMeta[];
}

const COLOR_FIELDS = new Set([
  "color", "colorbackground", "colortext", "colormuted", "coloraxis",
  "colorbar", "colorbaraccent", "colorlabel", "colorvalue", "colorgrid",
  "colorglassborder", "colorglassfill", "backgroundtop", "backgroundbottom",
  "cardcolor", "cardborder", "piececolor", "pieceglow", "accentcolor",
  "bgcolor", "trackcolor", "barcolorstart", "barcolorend", "textcolor",
  "valuecolor", "loadercolor", "titlecolor", "subtitlecolor", "brandaccent",
  "inkcolor", "papercolor", "centercolor", "edgecolor", "dotcolor",
  "curvecolor", "playcolor", "playbuttonglow", "glowcolor", "numbercolor",
  "diamondfrom", "diamondto",
]);

function isColorField(key: string): boolean {
  const k = key.toLowerCase().replace(/[_\-\s]/g, "");
  for (const c of COLOR_FIELDS) {
    if (k.includes(c) || c.includes(k)) return true;
  }
  if (k.includes("color")) return true;
  return false;
}

function unwrap(def: ZodLike): ZodLike {
  // Unwrap ZodDefault, ZodOptional, ZodEffects, etc.
  let cur = def;
  for (let i = 0; i < 5; i++) {
    if ((cur as any)._def?.innerType) cur = (cur as any)._def.innerType;
    else if ((cur as any)._def?.schema) cur = (cur as any)._def.schema;
    else break;
  }
  return cur;
}

function getZodTypeName(def: ZodLike): string {
  return (def as any)._def?.typeName ?? (def as any)._def?.type ?? "unknown";
}

function getDefaultValue(def: ZodLike): unknown {
  const d = (def as any)._def;
  if (d?.defaultValue !== undefined) {
    const dv = d.defaultValue;
    return typeof dv === "function" ? dv() : dv;
  }
  return undefined;
}

function extractObjectFields(schema: ZodLike): FieldMeta[] {
  const inner = unwrap(schema);
  const shape = (inner as any)._def?.shape;
  if (!shape) return [];
  if (typeof shape === "function") {
    try { return extractFieldsFromShape(shape()); } catch { return []; }
  }
  return extractFieldsFromShape(shape);
}

function extractFieldsFromShape(shape: Record<string, ZodLike>): FieldMeta[] {
  const fields: FieldMeta[] = [];
  for (const [key, zodDef] of Object.entries(shape)) {
    fields.push(analyzeField(key, zodDef));
  }
  return fields;
}

function analyzeField(key: string, zodDef: ZodLike): FieldMeta {
  const typeName = getZodTypeName(zodDef);
  const def = getDefaultValue(zodDef);

  // String
  if (typeName === "ZodString") {
    return { key, type: "string", label: humanLabel(key), default: def ?? "" };
  }

  // Number
  if (typeName === "ZodNumber") {
    const innerDef = (zodDef as any)._def;
    const checks = innerDef?.checks ?? [];
    let min: number | undefined;
    let max: number | undefined;
    let integer = false;
    for (const c of checks) {
      if (c.kind === "min" || c.kind === "greaterThan") {
        if (min === undefined || c.value > min) min = c.value;
      }
      if (c.kind === "max" || c.kind === "lessThan") {
        if (max === undefined || c.value < max) max = c.value;
      }
      if (c.kind === "int") integer = true;
    }
    return {
      key,
      type: "number",
      label: humanLabel(key),
      default: def ?? 0,
      min,
      max,
      step: integer ? 1 : (max !== undefined && max <= 10 ? 0.1 : 1),
      integer,
    };
  }

  // Boolean
  if (typeName === "ZodBoolean") {
    return { key, type: "boolean", label: humanLabel(key), default: def ?? false };
  }

  // Array
  if (typeName === "ZodArray") {
    const innerType = (zodDef as any)._def?.type;
    if (innerType) {
      const innerName = getZodTypeName(innerType);
      if (innerName === "ZodString") {
        return { key, type: "array-strings", label: humanLabel(key), default: def ?? [] };
      }
      if (innerName === "ZodObject") {
        const objFields = extractObjectFields(innerType);
        return { key, type: "array-objects", label: humanLabel(key), default: def ?? [], objectFields: objFields };
      }
    }
    return { key, type: "unknown", label: humanLabel(key), default: def ?? [] };
  }

  // Object (inline)
  if (typeName === "ZodObject") {
    const objFields = extractObjectFields(zodDef);
    return { key, type: "array-objects", label: humanLabel(key), default: def ?? {}, objectFields: objFields };
  }

  return { key, type: "unknown", label: humanLabel(key), default: def };
}

function humanLabel(key: string): string {
  return key
    .replace(/([A-Z])/g, " $1")
    .replace(/[_-]/g, " ")
    .replace(/\b\w/g, (c) => c.toUpperCase())
    .trim();
}

/** Extract all fields from a ZodObject schema */
export function extractFields(schema: ZodLike): FieldMeta[] {
  return extractObjectFields(schema);
}

/* ── Color picker (native input) ────────────────────────────── */

function ColorInput({
  value,
  onChange,
  label,
}: {
  value: string;
  onChange: (v: string) => void;
  label: string;
}) {
  return (
    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
      <input
        type="color"
        value={value || "#000000"}
        onChange={(e) => onChange(e.target.value)}
        style={{
          width: 24,
          height: 24,
          border: "1px solid rgba(255,255,255,0.15)",
          borderRadius: 4,
          padding: 0,
          cursor: "pointer",
          background: "transparent",
          flexShrink: 0,
        }}
      />
      <Input
        value={value}
        onChange={(e) => onChange(e.target.value)}
        style={{
          flex: 1,
          height: 26,
          fontSize: 11,
          fontFamily: "monospace",
          background: "rgba(255,255,255,0.04)",
          border: "1px solid rgba(255,255,255,0.08)",
        }}
      />
    </div>
  );
}

/* ── Number slider with value display ───────────────────────── */

function NumberSlider({
  value,
  onChange,
  field,
}: {
  value: number;
  onChange: (v: number) => void;
  field: FieldMeta;
}) {
  const min = field.min ?? 0;
  const max = field.max ?? 100;
  const step = field.step ?? 1;

  return (
    <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
      <Slider
        min={min}
        max={max}
        step={step}
        value={[value]}
        onValueChange={(vals) => onChange(vals[0])}
        style={{ flex: 1 }}
      />
      <input
        type="number"
        value={value}
        min={min}
        max={max}
        step={step}
        onChange={(e) => {
          const v = parseFloat(e.target.value);
          if (!isNaN(v)) onChange(v);
        }}
        style={{
          width: 52,
          height: 26,
          fontSize: 11,
          fontFamily: "monospace",
          background: "rgba(255,255,255,0.04)",
          border: "1px solid rgba(255,255,255,0.08)",
          borderRadius: 4,
          color: "#e8e0d8",
          padding: "0 4px",
          textAlign: "right",
        }}
      />
    </div>
  );
}

/* ── Object array editor (for data tables) ──────────────────── */

function ObjectArrayEditor({
  value,
  onChange,
  fields,
}: {
  value: Record<string, unknown>[];
  onChange: (v: Record<string, unknown>[]) => void;
  fields: FieldMeta[];
}) {
  const handleItemChange = useCallback(
    (index: number, key: string, newVal: unknown) => {
      const next = [...value];
      next[index] = { ...next[index], [key]: newVal };
      onChange(next);
    },
    [value, onChange],
  );

  const addItem = useCallback(() => {
    const item: Record<string, unknown> = {};
    for (const f of fields) {
      item[f.key] = f.default;
    }
    onChange([...value, item]);
  }, [value, fields, onChange]);

  const removeItem = useCallback(
    (index: number) => {
      onChange(value.filter((_, i) => i !== index));
    },
    [value, onChange],
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
      {value.map((item, idx) => (
        <div
          key={idx}
          style={{
            background: "rgba(255,255,255,0.02)",
            border: "1px solid rgba(255,255,255,0.06)",
            borderRadius: 4,
            padding: 6,
          }}
        >
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", marginBottom: 4 }}>
            <span style={{ fontSize: 9, color: "rgba(255,255,255,0.35)" }}>Item {idx + 1}</span>
            <button
              type="button"
              onClick={() => removeItem(idx)}
              style={{
                fontSize: 9,
                color: "#f87171",
                background: "none",
                border: "none",
                cursor: "pointer",
                padding: 0,
              }}
            >
              Remove
            </button>
          </div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 4 }}>
            {fields.map((f) => (
              <div key={f.key}>
                <span style={{ fontSize: 9, color: "rgba(255,255,255,0.3)" }}>{f.label}</span>
                {f.type === "string" && (
                  <Input
                    value={String(item[f.key] ?? "")}
                    onChange={(e) => handleItemChange(idx, f.key, e.target.value)}
                    style={{ height: 24, fontSize: 10, background: "rgba(255,255,255,0.04)", border: "1px solid rgba(255,255,255,0.08)" }}
                  />
                )}
                {f.type === "number" && (
                  <Input
                    type="number"
                    value={Number(item[f.key] ?? 0)}
                    onChange={(e) => handleItemChange(idx, f.key, parseFloat(e.target.value) || 0)}
                    style={{ height: 24, fontSize: 10, background: "rgba(255,255,255,0.04)", border: "1px solid rgba(255,255,255,0.08)" }}
                  />
                )}
                {f.type === "string" && isColorField(f.key) && (
                  <input
                    type="color"
                    value={String(item[f.key] ?? "#000000")}
                    onChange={(e) => handleItemChange(idx, f.key, e.target.value)}
                    style={{ width: 20, height: 20, border: "none", padding: 0, cursor: "pointer", background: "transparent" }}
                  />
                )}
              </div>
            ))}
          </div>
        </div>
      ))}
      <button
        type="button"
        onClick={addItem}
        style={{
          fontSize: 10,
          color: "#a8e6cf",
          background: "rgba(168,230,207,0.08)",
          border: "1px dashed rgba(168,230,207,0.2)",
          borderRadius: 4,
          padding: "4px 0",
          cursor: "pointer",
        }}
      >
        + Add Item
      </button>
    </div>
  );
}

/* ── String array editor ────────────────────────────────────── */

function StringArrayEditor({
  value,
  onChange,
}: {
  value: string[];
  onChange: (v: string[]) => void;
}) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
      {value.map((item, idx) => (
        <div key={idx} style={{ display: "flex", alignItems: "center", gap: 4 }}>
          <Input
            value={item}
            onChange={(e) => {
              const next = [...value];
              next[idx] = e.target.value;
              onChange(next);
            }}
            style={{
              flex: 1,
              height: 24,
              fontSize: 10,
              background: "rgba(255,255,255,0.04)",
              border: "1px solid rgba(255,255,255,0.08)",
            }}
          />
          <button
            type="button"
            onClick={() => onChange(value.filter((_, i) => i !== idx))}
            style={{ fontSize: 10, color: "#f87171", background: "none", border: "none", cursor: "pointer", padding: 0, flexShrink: 0 }}
          >
            ×
          </button>
        </div>
      ))}
      <button
        type="button"
        onClick={() => onChange([...value, ""])}
        style={{
          fontSize: 10,
          color: "#a8e6cf",
          background: "rgba(168,230,207,0.08)",
          border: "1px dashed rgba(168,230,207,0.2)",
          borderRadius: 4,
          padding: "3px 0",
          cursor: "pointer",
        }}
      >
        + Add Item
      </button>
    </div>
  );
}

/* ── Single field renderer ──────────────────────────────────── */

function FieldRow({
  field,
  value,
  onChange,
}: {
  field: FieldMeta;
  value: unknown;
  onChange: (v: unknown) => void;
}) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 3 }}>
      <label style={{ fontSize: 10, color: "rgba(255,255,255,0.45)", fontWeight: 500 }}>
        {field.label}
      </label>

      {field.type === "string" && !isColorField(field.key) && (
        <Input
          value={String(value ?? "")}
          onChange={(e) => onChange(e.target.value)}
          style={{
            height: 26,
            fontSize: 11,
            background: "rgba(255,255,255,0.04)",
            border: "1px solid rgba(255,255,255,0.08)",
          }}
        />
      )}

      {field.type === "string" && isColorField(field.key) && (
        <ColorInput value={String(value ?? "#000000")} onChange={onChange} label={field.label} />
      )}

      {field.type === "number" && (
        <NumberSlider value={Number(value ?? 0)} onChange={onChange} field={field} />
      )}

      {field.type === "boolean" && (
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
          <Switch checked={!!value} onCheckedChange={onChange} />
          <span style={{ fontSize: 10, color: "rgba(255,255,255,0.3)" }}>{value ? "On" : "Off"}</span>
        </div>
      )}

      {field.type === "array-strings" && (
        <StringArrayEditor value={(value as string[]) ?? []} onChange={onChange} />
      )}

      {field.type === "array-objects" && field.objectFields && (
        <ObjectArrayEditor
          value={(value as Record<string, unknown>[]) ?? []}
          onChange={onChange}
          fields={field.objectFields}
        />
      )}
    </div>
  );
}

/* ── Main editor ────────────────────────────────────────────── */

export interface PresetParamEditorProps {
  fields: FieldMeta[];
  values: Record<string, unknown>;
  onChange: (key: string, value: unknown) => void;
}

export function PresetParamEditor({ fields, values, onChange }: PresetParamEditorProps) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      {fields.map((field) => (
        <FieldRow
          key={field.key}
          field={field}
          value={values[field.key] ?? field.default}
          onChange={(v) => onChange(field.key, v)}
        />
      ))}
    </div>
  );
}

export type { FieldMeta };
