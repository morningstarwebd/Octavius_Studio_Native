#!/usr/bin/env python3
"""Validate every panel spec and the editor topology against their JSON Schemas.

Usage: python docs/10_UI_PORT_ATLAS/gpuui_conversion/schema/validate.py

If the optional `jsonschema` package is installed, full draft 2020-12 validation
runs. Otherwise a built-in structural validator checks the same required fields,
types, enums and recursive element trees so the contract can never silently rot.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PANEL_SCHEMA = json.loads((HERE / "panel-spec.schema.json").read_text(encoding="utf-8"))
TOPO_SCHEMA = json.loads((HERE / "editor-topology.schema.json").read_text(encoding="utf-8"))

KINDS = set(PANEL_SCHEMA["$defs"]["kind"]["enum"])
DOMAINS = set(PANEL_SCHEMA["properties"]["domain"]["enum"])
ELEMENT_REQUIRED = {"id", "kind"}
PANEL_REQUIRED = set(PANEL_SCHEMA["required"])


def structural_validate(doc: dict, schema: dict, label: str) -> list[str]:
    errors: list[str] = []
    for key in schema.get("required", []):
        if key not in doc:
            errors.append(f"{label}: missing required '{key}'")
    for key, spec in schema.get("properties", {}).items():
        if key not in doc:
            continue
        value = doc[key]
        expected = spec.get("type")
        if expected == "string" and not isinstance(value, str):
            errors.append(f"{label}.{key}: expected string")
        elif expected == "boolean" and not isinstance(value, bool):
            errors.append(f"{label}.{key}: expected boolean")
        elif expected == "array" and not isinstance(value, list):
            errors.append(f"{label}.{key}: expected array")
        elif expected == "object" and not isinstance(value, dict):
            errors.append(f"{label}.{key}: expected object")
        if "enum" in spec and value not in spec["enum"]:
            errors.append(f"{label}.{key}: {value!r} not in enum")
    if "domain" in doc and doc["domain"] not in DOMAINS:
        errors.append(f"{label}: unknown domain {doc['domain']!r}")
    return errors


def walk_element(el: dict, label: str) -> list[str]:
    errors: list[str] = []
    if not isinstance(el, dict):
        return [f"{label}: element is not an object"]
    for key in ELEMENT_REQUIRED:
        if key not in el:
            errors.append(f"{label}: element missing '{key}'")
    if el.get("kind") not in KINDS:
        errors.append(f"{label}: unknown kind {el.get('kind')!r}")
    for child in el.get("children", []):
        errors += walk_element(child, f"{label}/{el.get('id', '?')}")
    return errors


def full_validate(doc: dict, schema: dict, label: str) -> list[str] | None:
    try:
        import jsonschema  # type: ignore
    except ImportError:
        return None
    validator = jsonschema.Draft202012Validator(schema)
    return [f"{label}: {e.message}" for e in validator.iter_errors(doc)]


def main() -> int:
    errors: list[str] = []
    used_jsonschema = False

    topology = json.loads((HERE / "editor-topology.json").read_text(encoding="utf-8"))
    result = full_validate(topology, TOPO_SCHEMA, "editor-topology.json")
    errors += result if result is not None else structural_validate(topology, TOPO_SCHEMA, "editor-topology.json")
    used_jsonschema = result is not None

    panel_files = sorted((HERE / "panels").glob("*.json"))
    if not panel_files:
        errors.append("no panel instance files found under panels/")

    for path in panel_files:
        doc = json.loads(path.read_text(encoding="utf-8"))
        label = path.name
        result = full_validate(doc, PANEL_SCHEMA, label)
        used_jsonschema = used_jsonschema or result is not None
        errors += result if result is not None else structural_validate(doc, PANEL_SCHEMA, label)
        errors += walk_element(doc.get("tree", {}), label)

    declared = {Path(s).name for s in topology.get("panel_specs", [])}
    actual = {p.name for p in panel_files}
    missing = declared - actual
    if missing:
        errors.append(f"topology declares specs with no instance: {sorted(missing)}")

    mode = "jsonschema" if used_jsonschema else "structural fallback"
    if errors:
        print(f"FAIL [{mode}] — {len(errors)} problem(s):")
        for error in errors:
            print(f"  - {error}")
        return 1
    print(f"PASS [{mode}] — {len(panel_files)} panel specs + topology validated")
    return 0


if __name__ == "__main__":
    sys.exit(main())
