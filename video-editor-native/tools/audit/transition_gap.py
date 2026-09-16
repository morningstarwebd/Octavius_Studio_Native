"""Extract the TS transition registry and diff it against native coverage.

Evidence tool for CYCLE-23 Phase A item (7): "all currently degraded enabled
transitions". Produces the exact gap between the frozen TS registry and the
native GPU / parity-verified / CPU-fallback implementations instead of relying
on summary counts.

TS authority: src/features/editor/data/video-transitions.ts
  - VIDEO_TRANSITIONS is the master registry (order matters for the panel).
  - DISABLED_TRANSITION_KINDS is derived by CATEGORY, not by literal listing:
      new Set([...consts].filter((t) => DISABLED_TRANSITION_CATEGORIES.has(t.category))
                           .map((t) => t.kind))
    so the extractor must resolve each const's category (either from the object
    literal or from the `make*` factory the const was built with).
"""

import json
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[3]
TS = ROOT / "video-editor" / "src" / "features" / "editor" / "data" / "video-transitions.ts"
NATIVE_TYPES = ROOT / "native-export-runtime" / "crates" / "evaluation" / "src" / "types.rs"
NATIVE_REGISTRY = ROOT / "video-editor-native" / "crates" / "octavius-core" / "src" / "transitions_registry.rs"


def native_disabled_kinds() -> set[str]:
    """Kinds the native panel registry marks `disabled: true`.

    TS greys these out and refuses to apply them, while still rendering them
    for old projects. The native panel must agree kind-for-kind.
    """
    src = NATIVE_REGISTRY.read_text(encoding="utf-8")
    out: set[str] = set()
    # Each entry is a struct literal ending in `},`; walk them in order so a
    # `disabled: true` is attributed to the nearest preceding `kind:`.
    current: str | None = None
    for line in src.splitlines():
        km = re.search(r'kind:\s*"([^"]+)"', line)
        if km:
            current = km.group(1)
        if "disabled: true" in line and current:
            out.add(current)
    return out


def ts_registry():
    src = TS.read_text(encoding="utf-8")

    name2kind: dict[str, str] = {}
    kind2category: dict[str, str] = {}

    # 1. `const X: VideoTransitionDef = <factory>("id", "kind", ...)`
    for const, _id, kind in re.findall(
        r'const (\w+): VideoTransitionDef = \w+\(\s*"([^"]+)",\s*"([^"]+)"', src
    ):
        name2kind[const] = kind

    # 2. `const X: VideoTransitionDef = { ... };` object literals
    for const, body in re.findall(
        r"const (\w+): VideoTransitionDef = \{(.*?)\n\};", src, re.S
    ):
        km = re.search(r'kind:\s*"([^"]+)"', body)
        if km:
            name2kind[const] = km.group(1)
        cm = re.search(r'category:\s*"([^"]+)"', body)
        if km and cm:
            kind2category[km.group(1)] = cm.group(1)

    # 3. factory helpers hardcode their category in the arrow body.
    helper_cat: dict[str, str] = {}
    for helper, body in re.findall(
        r"const (make\w+) = \([^)]*\)[^=]*=> \(\{?(.*?)\n\}\);", src, re.S
    ):
        cm = re.search(r'category:\s*"([^"]+)"', body)
        if cm:
            helper_cat[helper] = cm.group(1)
    for helper, kind in re.findall(
        r'const \w+: VideoTransitionDef = (make\w+)\(\s*"[^"]+",\s*"([^"]+)"', src
    ):
        if helper in helper_cat:
            kind2category[kind] = helper_cat[helper]

    # 4. master registry order
    reg_block = src.split("export const VIDEO_TRANSITIONS: VideoTransitionDef[] = [")[1].split("];")[0]
    order = [x.strip().rstrip(",") for x in reg_block.replace("\n", " ").split(",") if x.strip()]

    # 5. disabled categories, then the disabled kinds they imply
    cat_block = (
        src.split("const DISABLED_TRANSITION_CATEGORIES = new Set<TransitionCategory>([")[1].split("]")[0]
    )
    disabled_categories = {
        x.strip().strip('"').strip("'") for x in cat_block.replace("\n", " ").split(",") if x.strip()
    }
    dis_block = src.split("const DISABLED_TRANSITION_KINDS")[1].split("]")[0]
    # The list opens as `new Set(\n  [\n    FI_MOTION_CAMERA, ...` — splitting on
    # commas leaves the first identifier glued to `= new Set( [`, which silently
    # dropped `fi-motion-camera` from the disabled set. Extract bare
    # identifiers instead.
    disabled_consts = re.findall(r"\b[A-Z][A-Z0-9_]*\b", dis_block)
    disabled_kinds = {
        name2kind[c]
        for c in disabled_consts
        if c in name2kind and kind2category.get(name2kind[c]) in disabled_categories
    }

    unresolved = [n for n in order if n not in name2kind]
    kinds = [name2kind[n] for n in order if n in name2kind]
    return kinds, disabled_kinds, unresolved, disabled_categories, kind2category


def rust_list(src: str, const_name: str):
    block = src.split(f"pub const {const_name}: &[&str] = &[")[1].split("];")[0]
    return re.findall(r'"([^"]+)"', block)


def main():
    kinds, disabled, unresolved, disabled_categories, kind2category = ts_registry()
    enabled = sorted({k for k in kinds if k not in disabled})

    rsrc = NATIVE_TYPES.read_text(encoding="utf-8")
    gpu = rust_list(rsrc, "SUPPORTED_TRANSITION_KINDS")
    cpu = rust_list(rsrc, "CPU_IMPLEMENTED_TRANSITION_KINDS")
    verified = rust_list(rsrc, "VERIFIED_TRANSITION_KINDS")

    enabled_set = set(enabled)
    missing_cpu = sorted(k for k in enabled_set if k not in cpu)
    missing_gpu = sorted(k for k in enabled_set if k not in gpu)
    missing_verified = sorted(k for k in enabled_set if k not in verified)

    nat_disabled = native_disabled_kinds()
    panel_disabled_matches = nat_disabled == disabled

    report = {
        "ts_source": "video-editor/src/features/editor/data/video-transitions.ts",
        "native_source": "native-export-runtime/crates/evaluation/src/types.rs",
        "ts_registry_order_len": len(kinds),
        "ts_unresolved_consts": unresolved,
        "ts_disabled_categories": sorted(disabled_categories),
        "ts_total_distinct_kinds": len(set(kinds)),
        "ts_disabled_kinds": sorted(disabled),
        "ts_disabled_count": len(disabled),
        "ts_enabled_count": len(enabled_set),
        "ts_enabled_kinds": enabled,
        "native_gpu_supported_count": len(gpu),
        "native_cpu_implemented_count": len(cpu),
        "native_verified_count": len(verified),
        "enabled_missing_from_gpu": missing_gpu,
        "enabled_missing_from_verified": missing_verified,
        "enabled_missing_from_cpu": missing_cpu,
        "counts": {
            "enabled_missing_from_gpu": len(missing_gpu),
            "enabled_missing_from_verified": len(missing_verified),
            "enabled_missing_from_cpu": len(missing_cpu),
        },
        "native_cpu_kinds_not_in_ts_enabled": sorted(set(cpu) - enabled_set),
        "native_gpu_kinds_not_in_ts_enabled": sorted(set(gpu) - enabled_set),
        "panel_disabled_parity": {
            "ts_disabled_kinds": sorted(disabled),
            "native_registry_disabled_kinds": sorted(nat_disabled),
            "match": panel_disabled_matches,
            "only_in_ts": sorted(disabled - nat_disabled),
            "only_in_native": sorted(nat_disabled - disabled),
        },
        "disabled_kinds_missing_from_gpu": sorted(disabled - set(gpu)),
        "disabled_kinds_missing_from_verified": sorted(disabled - set(verified)),
    }
    out = ROOT / "video-editor-native" / "tools" / "audit" / "transition_gap.json"
    out.write_text(json.dumps(report, indent=2), encoding="utf-8")

    print(f"TS registry order entries : {len(kinds)}")
    print(f"TS disabled categories    : {sorted(disabled_categories)}")
    print(f"TS enabled / disabled     : {len(enabled_set)} / {len(disabled)}")
    print(f"native GPU / verified / CPU: {len(gpu)} / {len(verified)} / {len(cpu)}")
    print(f"enabled missing from GPU  : {len(missing_gpu)} {missing_gpu}")
    print(f"enabled missing from VERIF: {len(missing_verified)} {missing_verified}")
    print(f"enabled missing from CPU  : {len(missing_cpu)}")
    for k in missing_cpu:
        print(f"    {k:28s} category={kind2category.get(k, '?')}")
    print(f"panel-disabled parity     : {panel_disabled_matches} "
          f"(ts={len(disabled)} native={len(nat_disabled)})")
    if not panel_disabled_matches:
        print(f"    only in TS    : {sorted(disabled - nat_disabled)}")
        print(f"    only in native: {sorted(nat_disabled - disabled)}")
    print(f"disabled kinds missing GPU: {sorted(disabled - set(gpu))}")
    print(f"disabled missing VERIFIED : {sorted(disabled - set(verified))}")


if __name__ == "__main__":
    main()
