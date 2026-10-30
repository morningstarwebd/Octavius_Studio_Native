"""Audit tool: diff frozen TS VIDEO_EFFECTS against native effects_registry.rs.

Read-only. Writes tools/audit/effect_registry_diff.json.
Run:  python tools/audit/compare_effect_registry.py

Both sides use two declaration styles (single-line and multi-line), so the
extractor uses balanced-bracket scanning rather than a lazy regex - a naive
`(.*?)\\n\\];` regex silently over-captures single-line arrays and produces
false "extra control" differences.
"""
import re
import json
import os
import pathlib

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = pathlib.Path(HERE).resolve().parents[3]
TS_DIR = REPO / "apps" / "editor-ui" / "src" / "features" / "editor" / "data" / "video-effects"
RS_DIR = REPO / "rust" / "engine" / "crates" / "octavius-core" / "src" / "effects_registry"


def read_all(files):
    return "\n".join(pathlib.Path(f).read_text(encoding="utf-8") for f in files)


# Definitions are modularised: TS lives in `video-effects/categories/*.ts` plus
# `base-catalog.ts`, Rust in one file per family under `effects_registry/`.
TS_FILES = [TS_DIR / "base-catalog.ts"] + sorted((TS_DIR / "categories").glob("*.ts"))
RS_FILES = sorted(RS_DIR.glob("*.rs")) + sorted(RS_DIR.glob("*/*.rs"))
TS_CATALOG = TS_DIR / "base-catalog.ts"
TS_CONSTANTS = TS_DIR / "constants.ts"
RS_MOD = RS_DIR / "mod.rs"

STR = r'("(?:[^"\\]|\\.)*"|\'[^\']*\'|[^,\n]+)'


def field(body, key, rust=False):
    m = re.search(r'\b' + key + r':\s*' + STR, body)
    if not m:
        return None
    v = m.group(1).strip()
    return v.strip('"') if rust else v.strip().strip('"\'')


def num(v, rust=False):
    if v is None or v == "None":
        return None
    v = v.strip()
    if rust:
        v = re.sub(r'^Some\(', '', v).rstrip(')')
        v = re.sub(r'f64$', '', v.strip()).rstrip('.')
    try:
        return float(v)
    except ValueError:
        return None


def balanced(src, open_idx, opener="[", closer="]"):
    """Text inside the balanced opener/closer starting at open_idx."""
    depth = 0
    for i in range(open_idx, len(src)):
        if src[i] == opener:
            depth += 1
        elif src[i] == closer:
            depth -= 1
            if depth == 0:
                return src[open_idx + 1:i]
    return None


def split_args(s):
    """Split a macro argument list on top-level commas."""
    args, cur, depth, quote = [], "", 0, None
    for ch in s:
        if quote:
            cur += ch
            if ch == quote:
                quote = None
            continue
        if ch in "\"'":
            quote = ch
            cur += ch
        elif ch in "([{":
            depth += 1
            cur += ch
        elif ch in ")]}":
            depth -= 1
            cur += ch
        elif ch == "," and depth == 0:
            args.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        args.append(cur.strip())
    return args


def rust_controls(src, ctl_name):
    """Controls of one `static CTL_X: &[EffectControl]` array.

    Entries are either struct literals or `rng!(...)` / `easing_ctl!()`
    macro calls; all three are read, in source order.
    """
    m = re.search(r'static ' + ctl_name + r': &\[EffectControl\] = &\[', src)
    if not m:
        return []
    arr = balanced(src, src.index("[", m.end() - 1))
    if not arr:
        return []
    events = []
    for om in re.finditer(r'EffectControl \{', arr):
        body = balanced(arr, arr.index("{", om.end() - 1), "{", "}")
        if body is not None:
            events.append((om.start(), "literal", body))
    for om in re.finditer(r'\brng!\(', arr):
        body = balanced(arr, om.end() - 1, "(", ")")
        if body is not None:
            events.append((om.start(), "rng", body))
    for om in re.finditer(r'\beasing_ctl!\(\)', arr):
        events.append((om.start(), "easing", ""))
    events.sort()

    out = []
    for _, shape, body in events:
        if shape == "easing":
            out.append({"key": "easing", "label": "Easing", "kind": "Select",
                        "default": "linear", "min": None, "max": None, "step": None})
            continue
        if shape == "rng":
            a = split_args(body)
            if len(a) < 8:
                continue
            out.append({"key": a[0].strip('"'), "label": a[1].strip('"'),
                        "kind": "Range", "default": a[2], "min": a[3],
                        "max": a[4], "step": a[5]})
            continue
        def g(k, cb=body):
            mm = re.search(r'\b' + k + r':\s*(.+?),?\n', cb)
            return mm.group(1).strip() if mm else None
        kind = (g("kind") or "").rsplit("::", 1)[-1].strip()
        out.append({"key": (g("key") or "").strip('"'),
                    "label": (g("label") or "").strip('"'),
                    "kind": kind, "default": g("default"),
                    "min": g("min"), "max": g("max"), "step": g("step")})
    return out


def iter_structs(text, header):
    """Yield the body of every `header ... { ... }` with balanced braces."""
    out = []
    for m in re.finditer(re.escape(header), text):
        brace = text.find("{", m.end() - 1)
        if brace < 0:
            continue
        body = balanced(text, brace, "{", "}")
        if body is not None:
            out.append(body)
    return out


def ts_const_literals(src):
    """Named literal constants a control default may reference.

    `GAUSSIAN_BLUR_REPEAT_EDGE_DEFAULT = true` is not a control value the Rust
    registry can mirror by name, so the audit resolves it to its literal.
    """
    out = {}
    for m in re.finditer(r'export const ([A-Z_0-9]+)(?::[^=;\n]+)? = ([^;\n]+);', src):
        value = m.group(2).strip()
        if re.fullmatch(r'true|false|-?\d+(\.\d+)?|"[^"]*"|\'[^\']*\'', value):
            out[m.group(1)] = value.strip().strip("\"'")
    return out


def main():
    ts_src = read_all(TS_FILES)
    rs_src = read_all(RS_FILES)
    ts_literals = ts_const_literals(ts_src)

    # ---------------- TypeScript ----------------
    ts_defs = {}
    for m in re.finditer(r'const ([A-Z_0-9]+): VideoEffectDef = \{', ts_src):
        name = m.group(1)
        body = balanced(ts_src, ts_src.index("{", m.end() - 1), "{", "}")
        if body is None:
            continue
        ctrls = []
        cm = re.search(r'controls:\s*\[', body)
        if cm:
            arr = balanced(body, body.index("[", cm.end() - 1))
            if arr:
                for cb in iter_structs(arr, "{"):
                    k = re.search(r'key:\s*"([^"]+)"', cb)
                    if not k:
                        continue
                    default = field(cb, "default")
                    if default in ts_literals:
                        default = ts_literals[default]
                    ctrls.append({"key": k.group(1), "label": field(cb, "label"),
                                  "type": field(cb, "type"), "default": default,
                                  "min": field(cb, "min"), "max": field(cb, "max"),
                                  "step": field(cb, "step")})
        ts_defs[name] = {"id": field(body, "id"), "kind": field(body, "kind"),
                         "name": field(body, "name"), "category": field(body, "category"),
                         "controls": ctrls}

    ts_order_src = TS_CATALOG.read_text(encoding="utf-8")
    ts_order_m = re.search(r'export const VIDEO_EFFECTS_BASE: VideoEffectDef\[\] = \[', ts_order_src)
    ts_order_body = balanced(ts_order_src, ts_order_src.index("[", ts_order_m.end() - 1))
    # Strip `// Section` comments first: replacing newlines before splitting on
    # commas would glue each comment to the next const and drop it.
    ts_order_body = re.sub(r"//[^\n]*", "", ts_order_body)
    ts_order = [t.strip() for t in ts_order_body.replace("\n", " ").split(",") if t.strip()]

    # ---------------- Rust ----------------
    rs_defs = {}
    for m in re.finditer(r'static (DEF_[A-Z_0-9]+): VideoEffectDef = VideoEffectDef \{', rs_src):
        name = m.group(1)
        body = balanced(rs_src, rs_src.index("{", m.end() - 1), "{", "}")
        if body is None:
            continue
        ctrls = []
        ref = re.search(r'controls:\s*(CTL_[A-Z_0-9]+)', body)
        if ref:
            ctrls = rust_controls(rs_src, ref.group(1))
        rs_defs[name] = {"id": field(body, "id", True), "kind": field(body, "kind", True),
                         "name": field(body, "name", True),
                         "category": field(body, "category", True),
                         "disabled_category": field(body, "disabled_category", True),
                         "controls": ctrls}

    rs_order_src = RS_MOD.read_text(encoding="utf-8")
    ro = re.search(r'pub static VIDEO_EFFECTS: &\[&VideoEffectDef\] = &\[', rs_order_src)
    rs_order = [re.sub(r"^DEF_", "", t.strip().lstrip("&")) for t in
                balanced(rs_order_src, rs_order_src.index("[", ro.end() - 1)).replace("\n", " ").split(",")
                if t.strip()]

    ts_const_src = TS_CONSTANTS.read_text(encoding="utf-8")
    dis = re.search(r'DISABLED_EFFECT_CATEGORIES = new Set<EffectCategory>\(\[(.*?)\]\)',
                    ts_const_src, re.S).group(1)
    dis_cats = sorted(re.findall(r'"([a-z-]+)"', dis))

    # Kinds whose temporal access lives in the export evaluator, not the
    # per-pixel registry - absent by design, and pinned by
    # RUST_ENGINE_REGISTRY_PENDING_KINDS in the capability manifest.
    TEMPORAL_EXCEPTIONS = {
        "posterize-time": "temporal: evaluated per frame in export, not a per-pixel registry entry",
        "echo": "temporal: needs other frames, evaluated in export",
    }

    # Const names legitimately differ (`LINEAR_WIPE_FX` vs `DEF_LINEAR_WIPE`);
    # compare by `kind` so a rename is not reported as a missing effect.
    ts_by_kind = {v["kind"]: v for v in ts_defs.values() if v["kind"]}
    rs_by_kind = {v["kind"]: v for v in rs_defs.values() if v["kind"]}
    rs_by_const = {re.sub(r"^DEF_", "", k): v for k, v in rs_defs.items()}
    ts_order_kinds = [ts_defs[c]["kind"] for c in ts_order if c in ts_defs]
    rs_order_kinds = [rs_by_const[k]["kind"] for k in rs_order if k in rs_by_const]
    ts_common = [k for k in ts_order_kinds if k not in TEMPORAL_EXCEPTIONS]

    out = {"ts_entries": len(ts_order), "rust_entries": len(rs_order),
           "ts_temporal_exceptions": sorted(TEMPORAL_EXCEPTIONS),
           "order_matches": ts_common == rs_order_kinds,
           "ts_disabled_categories": dis_cats, "differences": []}
    if ts_common != rs_order_kinds:
        out["differences"].append({"kind": "order", "ts": ts_common, "rust": rs_order_kinds})

    for k in sorted(set(ts_common) - set(rs_by_kind)):
        out["differences"].append({"kind": "missing", "effect": k, "in_rust": False})
    for k in sorted(set(rs_by_kind) - set(ts_common)):
        out["differences"].append({"kind": "extra", "effect": k, "in_ts": False})

    for t in ts_common:
        if t not in rs_by_kind:
            continue
        a, b = ts_by_kind[t], rs_by_kind[t]
        for f in ("id", "name", "category"):
            if (a[f] or "") != (b[f] or ""):
                out["differences"].append({"kind": "field", "effect": t, "field": f,
                                           "ts": a[f], "rust": b[f]})
        if len(a["controls"]) != len(b["controls"]):
            out["differences"].append({"kind": "control_count", "effect": t,
                                       "ts": len(a["controls"]), "rust": len(b["controls"]),
                                       "ts_keys": [c["key"] for c in a["controls"]],
                                       "rust_keys": [c["key"] for c in b["controls"]]})
            continue
        for ca, cb in zip(a["controls"], b["controls"]):
            if ca["key"] != cb["key"]:
                out["differences"].append({"kind": "control_key", "effect": t,
                                           "ts": ca["key"], "rust": cb["key"]})
            if (ca["type"] or "").lower() != (cb["kind"] or "").lower():
                out["differences"].append({"kind": "control_type", "effect": t,
                                           "key": ca["key"], "ts": ca["type"],
                                           "rust": cb["kind"]})
            if (ca["label"] or "") != (cb["label"] or ""):
                out["differences"].append({"kind": "control_label", "effect": t,
                                           "key": ca["key"], "ts": ca["label"],
                                           "rust": cb["label"]})
            for f in ("min", "max", "step"):
                fa, fb = num(ca[f]), num(cb[f], rust=True)
                if (fa is None) != (fb is None) or (fa is not None and abs(fa - fb) > 1e-9):
                    out["differences"].append({"kind": "control_" + f, "effect": t,
                                               "key": ca["key"], "ts": ca[f], "rust": cb[f]})
            da = (ca["default"] or "").strip()
            db = (cb["default"] or "").strip()
            # `Str("4")` and the TS select default `"4"` are the same value:
            # strip both the wrapper and the quotes before comparing.
            db_norm = re.sub(r'^(EffectDefault::)?(Num|Bool|Str)\(', '', db).rstrip(')').strip('"')
            na, nb = num(da), num(db_norm)
            same = (na is not None and nb is not None and abs(na - nb) < 1e-9) or \
                   (na is None and nb is None and da.strip('"') == db_norm)
            if not same:
                out["differences"].append({"kind": "control_default", "effect": t,
                                           "key": ca["key"], "ts": da, "rust": db})

    out["total_differences"] = len(out["differences"])
    with open(os.path.join(HERE, "effect_registry_diff.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1)

    print("TS entries   :", out["ts_entries"])
    print("Rust entries :", out["rust_entries"])
    print("Order identical:", out["order_matches"])
    print("Disabled categories (TS):", dis_cats)
    print("Differences  :", out["total_differences"])
    for d in out["differences"][:40]:
        print("  ", json.dumps(d))


if __name__ == "__main__":
    main()
