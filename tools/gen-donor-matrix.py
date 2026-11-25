#!/usr/bin/env python3
"""Generate DONOR_MATRIX.json: deduplicated FilmCraft-donor -> Octavius inventory.

Sources (actual checkout, no guesses):
  donor reg  filmcraft-main/crates/project/src/effect.rs          video()/audio() defs
  donor reg  filmcraft-main/crates/project/src/effect/vfx.rs      video()/vr() defs
  donor reg  filmcraft-main/crates/project/src/vtransition.rs     tr() defs
  donor reg  filmcraft-main/crates/project/src/effect/audio.rs    audio() defs
  donor impl filmcraft-main/crates/render/src/effects.rs          match arms
  donor impl filmcraft-main/crates/render/src/vfx/mod.rs         dispatch + aliases
  donor impl filmcraft-main/crates/render/src/gpufx.rs            GPU_EFFECTS
  donor impl filmcraft-main/crates/render/src/transitions/*.rs    transition fns
  donor impl filmcraft-main/crates/audio-dsp/src/...              DSP structs
  host reg   rust/engine/crates/octavius-core/src/{effects_registry,transitions_registry,audio_registry}.rs
  host eval  rust/export/crates/evaluation/src/types.rs           from_browser arms
  host cpu   rust/export/crates/renderer/src/lib.rs               dispatch arms
  host gpu   rust/export/crates/gpu/src/executor.rs              dispatch arms
  host vend  rust/export/crates/renderer/src/vendor/              vendored copies

Usage: python tools/gen-donor-matrix.py  (run from repo root)
Writes docs/20_SUBSYSTEM_SPECS/integration/DONOR_MATRIX.json + docs/20_SUBSYSTEM_SPECS/integration/DONOR_MATRIX.md
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
FC = ROOT / "filmcraft-main"
OCT_CORE = ROOT / "rust/engine/crates/octavius-core/src"
OCT_EVAL = ROOT / "rust/export/crates/evaluation/src/types.rs"
OCT_CPU = ROOT / "rust/export/crates/renderer/src/lib.rs"
OCT_GPU = ROOT / "rust/export/crates/gpu/src/executor.rs"
VENDOR = ROOT / "rust/export/crates/renderer/src/vendor"


def read(p: Path) -> str:
    return p.read_text(encoding="utf-8", errors="replace")


def video_defs(src: str):
    # video("id", "Name", CATEGORY, ...) — category is 3rd arg identifier/expr,
    # either bare (STYLIZE) or module-qualified (vfx::LIGHTS, vfx::OBSOLETE).
    out = []
    for m in re.finditer(r'\bvideo\(\s*"([a-z0-9_]+)"\s*,\s*"([^"]+)"\s*,\s*([\w:]+)', src):
        cat = m.group(3).replace("vfx::", "")
        out.append((m.group(1), m.group(2), cat))
    return out


def vr_defs(src: str):
    return re.findall(r'\bvr\(\s*"([a-z0-9_]+)"\s*,\s*"([^"]+)"', src)


def audio_defs(src: str):
    return re.findall(r'\baudio\(\s*"([a-z0-9_]+)"\s*,\s*"([^"]+)"', src)


def tr_defs(src: str):
    out = []
    for m in re.finditer(r'\btr\(\s*"([a-z0-9_]+)"\s*,\s*"([^"]+)"\s*,\s*([A-Z0-9_]+)', src):
        out.append((m.group(1), m.group(2), m.group(3)))
    return out


def main() -> int:
    effect_rs = read(FC / "crates/project/src/effect.rs")
    vfx_rs = read(FC / "crates/project/src/effect/vfx.rs")
    vtr_rs = read(FC / "crates/project/src/vtransition.rs")
    dsp_index = read(FC / "crates/audio-dsp/src/effects/mod.rs") if (FC / "crates/audio-dsp/src/effects/mod.rs").exists() else ""
    try:
        audio_rs = read(FC / "crates/project/src/effect/audio.rs")
    except FileNotFoundError:
        audio_rs = ""

    fx_dispatch = read(FC / "crates/render/src/effects.rs")
    vfx_mod = read(FC / "crates/render/src/vfx/mod.rs")
    gpufx = read(FC / "crates/render/src/gpufx.rs")
    trans_dir = FC / "crates/render/src/transitions"
    trans_src = "\n".join(read(p) for p in sorted(trans_dir.glob("*.rs"))) if trans_dir.exists() else ""

    host_fx = read(OCT_CORE / "effects_registry.rs")
    host_tr = read(OCT_CORE / "transitions_registry.rs")
    host_ar = read(OCT_CORE / "audio_registry.rs") if (OCT_CORE / "audio_registry.rs").exists() else ""
    host_eval = read(OCT_EVAL)
    host_cpu = read(OCT_CPU)
    host_gpu = read(OCT_GPU)

    # ---- donor effect catalog (dedupe: vfx legacy aliases fold into base ids)
    donor_fx: dict[str, dict] = {}
    for i, n, c in video_defs(effect_rs):
        donor_fx.setdefault(i, {"name": n, "cat": c, "file": "effect.rs"})
    for i, n, c in video_defs(vfx_rs):
        donor_fx.setdefault(i, {"name": n, "cat": c, "file": "effect/vfx.rs"})
    for i, n in vr_defs(vfx_rs):
        donor_fx.setdefault(i, {"name": n, "cat": "IMMERSIVE", "file": "effect/vfx.rs"})
    donor_ax: dict[str, dict] = {}
    for i, n in audio_defs(audio_rs):
        donor_ax.setdefault(i, {"name": n, "file": "effect/audio.rs"})
    donor_tr: dict[str, dict] = {}
    for i, n, c in tr_defs(vtr_rs):
        donor_tr.setdefault(i, {"name": n, "cat": c})

    # legacy aliases in donor vfx dispatch: alias(img, "base")
    aliases = dict(re.findall(r'"([a-z0-9_]+_legacy)"\s*=>\s*alias\(\s*img\s*,\s*"([a-z0-9_]+)"', vfx_mod))
    # Host kind renames (same implementation, different kind string).
    HOST_RENAMES = {
        "proc_amp": "procamp",
        "lumetri": "lumetri-color",
        "noise_legacy": "noise",
        "mosaic_legacy": "mosaic",
        "magnify_legacy": "magnify",
    }

    # donor impl evidence — dispatch arms may list several ids per line
    # ("mosaic" | "mosaic_legacy" => ...), so collect every quoted id on
    # any dispatch line instead of only single-id arms.
    def arm_ids(src: str) -> set:
        ids = set()
        for line in src.splitlines():
            if "=>" in line:
                ids.update(re.findall(r'"([a-z0-9_]+)"', line))
        return ids
    fx_arms = arm_ids(fx_dispatch)
    vfx_arms = arm_ids(vfx_mod)
    gpu_ids = set(re.findall(r'"([a-z0-9_]+)"', gpufx[gpufx.find("GPU_EFFECTS"):gpufx.find("GPU_EFFECTS") + 4000] if "GPU_EFFECTS" in gpufx else ""))

    # ---- host registries
    host_fx_rows = re.findall(
        r'id:\s*"([^"]+)"\s*,\s*kind:\s*"([^"]+)"[\s\S]{0,400}?disabled_category:\s*(true|false)', host_fx)
    host_tr_rows = re.findall(
        r'id:\s*"([^"]+)"\s*,\s*kind:\s*"([^"]+)"[\s\S]{0,400}?disabled:\s*(true|false)', host_tr)

    # host cpu dispatch: dedicated arms vs css-fx list
    css_block = host_cpu[host_cpu.find("CSS-FX family"):host_cpu.find("CSS-FX family") + 3000] \
        if "CSS-FX family" in host_cpu else ""
    css_kinds = set(re.findall(r'"([a-z0-9\-_]+)"', css_block))
    cpu_arms = set(re.findall(r'^\s{16}"([a-z0-9\-_]+)"\s*=>', host_cpu, re.M))
    eval_arms = set(re.findall(r'^\s{12}"([a-z0-9\-_]+)"\s*=>', host_eval, re.M))
    gpu_arms = set(re.findall(r'^\s{16}"([a-z0-9\-_]+)"\s*=>', host_gpu, re.M))
    vendored_stems = {p.stem for p in VENDOR.glob("*.rs") if p.stem != "mod"}
    # vendor file stems use short names; map them to donor ids explicitly.
    VENDOR_MAP = {
        "twirl": {"twirl"}, "wave": {"wave_warp"}, "lens": {"lens_distortion"},
        "magnify": {"magnify"}, "mirror": {"mirror", "offset"},
        "spherize": {"spherize"}, "turbulent": {"turbulent_displace"},
        "cornerpin": {"corner_pin"}, "warp": set(),
        "blur": {"bokeh_blur", "channel_blur", "compound_blur", "focus_blur"},
        "keying": {"ultra_key", "color_key", "luma_key"},
        "color": {"black_white", "color_pass", "gamma_correction", "channel_mix",
                   "color_replace", "alpha_adjust", "horizontal_flip",
                   "vertical_flip", "logo_cutout", "vignette",
                   "cineon_converter", "noise", "cineon"},
        "adopted": {"grid", "circle", "replicate", "median", "ramp",
                    "crop", "edge_feather", "leave_color", "change_to_color",
                    "transform", "ellipse", "checkerboard", "cell_pattern",
                    "paint_bucket", "bevel_alpha", "alpha_glow",
                    "block_dissolve", "simple_text", "timecode", "clip_name",
                    "metadata_burnin", "lightning", "linear_wipe"},
        "rounded_crop": {"rounded_crop"},
        "clone": {"clone", "clone_fx"},
        "auto_align": {"auto_align", "auto_align_fx"},
        "stylize": {"brush_strokes", "color_emboss", "roughen_edges", "mosaic",
                    "find_edges", "strobe", "stroke"},
        "lights": {"echo_glow", "edge_glow", "glint", "light_leaks", "rgb_split",
                   "volumetric_rays", "wonder_glow", "lens_flare"},
        "generate": {"gradient", "four_color_gradient"},
        "perspective": {"long_shadow", "drop_shadow", "basic_3d"},
        "transform": {"grow", "shrink", "move", "spin", "wiggle",
                      "camera_shake", "rotate_3d", "spacer"},
    }
    vendored_ids = set()
    for stem, ids in VENDOR_MAP.items():
        if stem in vendored_stems:
            vendored_ids |= ids

    # normalize donor snake -> host kebab for join
    def norm(donor_id: str) -> str:
        return donor_id.replace("_", "-")

    host_fx_by_kind = {}
    for i, k, dis in host_fx_rows:
        host_fx_by_kind.setdefault(k, {"id": i, "disabled": dis == "true"})

    rows = []
    for did, meta in sorted(donor_fx.items()):
        base = aliases.get(did, did)
        is_alias = did in aliases
        hk = norm(HOST_RENAMES.get(base, base))
        host = host_fx_by_kind.get(hk)
        if did in HOST_RENAMES and host:
            is_alias = True
            base = HOST_RENAMES[did]
        in_css = hk in css_kinds or did in css_kinds
        dedicated = (hk in cpu_arms or did in cpu_arms) and not in_css
        vend = base in vendored_ids or hk in vendored_ids
        if vend and dedicated:
            status = "complete-vendored"
        elif host and host["disabled"] and in_css:
            status = "registered-approximated"
        elif host and host["disabled"]:
            status = "registered-disabled"
        elif host and dedicated:
            status = "protected-working"
        elif host and not dedicated and not in_css:
            status = "registered-noop"
        elif not host:
            status = "missing-adoptable"
        else:
            status = "present-incomplete"
        if is_alias:
            status = f"donor-alias->{base};" + status
        cat = meta["cat"]
        if "OBSOLETE" in cat or "LEGACY" in cat:
            status += ";donor-obsolete-or-legacy"
        rows.append({
            "donor_id": did, "donor_name": meta["name"], "donor_cat": cat,
            "donor_file": meta["file"], "octavius_kind": hk if host else None,
            "octavius_id": host["id"] if host else None,
            "host_disabled": host["disabled"] if host else None,
            "cpu_dedicated": dedicated, "in_css_approx": in_css,
            "eval_arm": hk in eval_arms or did in eval_arms,
            "gpu_arm": hk in gpu_arms or did in gpu_arms,
            "vendored": vend, "status": status,
        })

    trows = []
    for did, meta in sorted(donor_tr.items()):
        hk = norm(did)
        host = next(({"id": i, "disabled": d == "true"} for i, k, d in host_tr_rows if k == hk or k == did), None)
        trows.append({
            "donor_id": did, "donor_name": meta["name"], "donor_cat": meta["cat"],
            "octavius_kind": hk if host else None,
            "octavius_id": host["id"] if host else None,
            "status": "present" if host else "missing-adoptable",
        })

    out = {
        "generated_from": "checkout source parse (see script header)",
        "donor_effect_count": len(donor_fx),
        "donor_transition_count": len(donor_tr),
        "donor_audio_count": len(donor_ax),
        "host_effect_rows": len(host_fx_rows),
        "host_transition_rows": len(host_tr_rows),
        "effects": rows,
        "transitions": trows,
        "audio_ops": sorted(donor_ax),
    }
    docs = ROOT / "docs"
    docs.mkdir(exist_ok=True)
    (docs / "DONOR_MATRIX.json").write_text(json.dumps(out, indent=1), encoding="utf-8")

    def count(pred):
        return sum(1 for r in rows if pred(r))

    md = ["# DONOR_MATRIX (generated — do not hand-edit; rerun tools/gen-donor-matrix.py)",
          "",
          f"- Donor effect ids (deduped): **{len(donor_fx)}**",
          f"- Donor transition ids: **{len(donor_tr)}**",
          f"- Donor audio ops: **{len(donor_ax)}**",
          f"- Octavius effect registry rows: **{len(host_fx_rows)}**",
          f"- Octavius transition registry rows: **{len(host_tr_rows)}**",
          "",
          "| Status | Count |",
          "|---|---|",
          f"| complete-vendored | {count(lambda r: r['status'].startswith('complete-vendored'))} |",
          f"| protected-working | {count(lambda r: r['status'] == 'protected-working')} |",
          f"| registered-approximated (CSS stand-in) | {count(lambda r: r['status'] == 'registered-approximated')} |",
          f"| missing-adoptable | {count(lambda r: r['status'] == 'missing-adoptable')} |",
          f"| other (disabled/noop/incomplete/alias) | {count(lambda r: r['status'].startswith('complete-vendored') is False and r['status'] not in ('protected-working', 'registered-approximated', 'missing-adoptable'))} |",
          ""]
    (docs / "DONOR_MATRIX.md").write_text("\n".join(md), encoding="utf-8")
    print(json.dumps({"effects": len(donor_fx), "transitions": len(donor_tr),
                      "audio": len(donor_ax), "host_fx": len(host_fx_rows),
                      "host_tr": len(host_tr_rows)}, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
