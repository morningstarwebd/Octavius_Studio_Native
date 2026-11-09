// Part 2 of the split module (mechanical; logic unchanged).
import type { FieldMeta } from "./part_01";
import { FieldRow } from "./part_01";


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
