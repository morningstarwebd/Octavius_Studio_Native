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

HERE = os.path.dirname(os.path.abspath(__file__))
TS = r"D:\Octavius_Studio_Native\video-editor\src\features\editor\data\video-effects.ts"
RS = r"D:\Octavius_Studio_Native\video-editor-native\crates\octavius-core\src\effects_registry.rs"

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


def main():
    ts_src = open(TS, encoding="utf-8").read()
    rs_src = open(RS, encoding="utf-8").read()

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
                    ctrls.append({"key": k.group(1), "label": field(cb, "label"),
                                  "type": field(cb, "type"), "default": field(cb, "default"),
                                  "min": field(cb, "min"), "max": field(cb, "max"),
                                  "step": field(cb, "step")})
        ts_defs[name] = {"id": field(body, "id"), "kind": field(body, "kind"),
                         "name": field(body, "name"), "category": field(body, "category"),
                         "controls": ctrls}

    ts_order_m = re.search(r'export const VIDEO_EFFECTS: VideoEffectDef\[\] = \[', ts_src)
    ts_order = [t.strip() for t in balanced(ts_src, ts_src.index("[", ts_order_m.end() - 1))
                .replace("\n", " ").split(",") if t.strip()]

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
            arr_m = re.search(r'static ' + ref.group(1) + r': &\[EffectControl\] = &\[', rs_src)
            if arr_m:
                arr = balanced(rs_src, rs_src.index("[", arr_m.end() - 1))
                if arr:
                    for cb in iter_structs(arr, "EffectControl {"):
                        def g(k, cb=cb):
                            mm = re.search(r'\b' + k + r':\s*(.+?),?\n', cb)
                            return mm.group(1).strip() if mm else None
                        ctrls.append({"key": (g("key") or "").strip('"'),
                                      "label": (g("label") or "").strip('"'),
                                      "kind": g("kind"), "default": g("default"),
                                      "min": g("min"), "max": g("max"), "step": g("step")})
        rs_defs[name] = {"id": field(body, "id", True), "kind": field(body, "kind", True),
                         "name": field(body, "name", True),
                         "category": field(body, "category", True),
                         "disabled_category": field(body, "disabled_category", True),
                         "controls": ctrls}

    ro = re.search(r'pub static VIDEO_EFFECTS: &\[&VideoEffectDef\] = &\[', rs_src)
    rs_order = [re.sub(r"^DEF_", "", t.strip().lstrip("&")) for t in
                balanced(rs_src, rs_src.index("[", ro.end() - 1)).replace("\n", " ").split(",")
                if t.strip()]

    dis = re.search(r'DISABLED_EFFECT_CATEGORIES = new Set<EffectCategory>\(\[(.*?)\]\)',
                    ts_src, re.S).group(1)
    dis_cats = sorted(re.findall(r'"([a-z-]+)"', dis))

    out = {"ts_entries": len(ts_order), "rust_entries": len(rs_order),
           "order_matches": ts_order == rs_order, "ts_disabled_categories": dis_cats,
           "differences": []}
    if ts_order != rs_order:
        out["differences"].append({"kind": "order", "ts": ts_order, "rust": rs_order})

    rs_defs = {re.sub(r"^DEF_", "", k): v for k, v in rs_defs.items()}

    for t in ts_order:
        if t not in ts_defs or t not in rs_defs:
            out["differences"].append({"kind": "missing", "ts_const": t,
                                       "in_ts": t in ts_defs, "in_rust": t in rs_defs})
            continue
        a, b = ts_defs[t], rs_defs[t]
        for f in ("id", "kind", "name", "category"):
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
            db_norm = re.sub(r'^(EffectDefault::)?(Num|Bool|Str)\(', '', db).rstrip(')')
            na, nb = num(da), num(db_norm)
            same = (na is not None and nb is not None and abs(na - nb) < 1e-9) or \
                   (na is None and nb is None and da.strip('"') == db_norm.strip('"'))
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
