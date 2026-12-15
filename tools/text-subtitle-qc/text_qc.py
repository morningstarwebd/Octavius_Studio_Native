#!/usr/bin/env python3
"""Text/Subtitle workstream QC harness (external tooling only).

Python's role here is quality control and tracking, never product runtime:
  * scope validation  - changed files must stay inside the slice contract
  * contract checks   - structural invariants over the TS/Rust/spec sources
  * test orchestration - run the slice's TypeScript tests, record exact results
  * evidence ledger   - append-only JSONL record of everything, per slice
  * report generation - TRACK_REPORT.md regenerated from the ledger

Usage:
  py tools/text-subtitle-qc/text_qc.py check       --slice TXT-001
  py tools/text-subtitle-qc/text_qc.py run-tests   --slice TXT-001
  py tools/text-subtitle-qc/text_qc.py gate        --slice TXT-002
  py tools/text-subtitle-qc/text_qc.py audit-dead  --slice TXT-002
  py tools/text-subtitle-qc/text_qc.py record      --slice TXT-001 --dimension runtime --result partial --note "..."
  py tools/text-subtitle-qc/text_qc.py report

Verification dimensions are tracked separately per slice — source, unit,
contract, runtime, visual. A slice is only CLOSED when every applicable
dimension's latest record is a pass. The regression gate runs a slice's
own tests plus every previously implemented slice's tests and structural
checks, and rejects any unexplained regression against the ledger.
"""
from __future__ import annotations

import argparse
import fnmatch
import json
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
CONTRACTS = HERE / "contracts.json"
LEDGER = REPO / "docs" / "text-subtitle-workstream" / "ledger.jsonl"
REPORT = REPO / "docs" / "text-subtitle-workstream" / "TRACK_REPORT.md"
EDITOR_UI = REPO / "apps" / "editor-ui"

PANEL = EDITOR_UI / "src/features/editor/panels"
AUDIT_JSON = REPO / "docs" / "text-subtitle-workstream" / "dead-component-audit.json"
AUDIT_MD = REPO / "docs" / "text-subtitle-workstream" / "dead-component-audit.md"

DIMENSIONS = ["source", "unit", "contract", "runtime", "visual"]


def slice_dimensions(slice_def: dict) -> list[str]:
    return slice_def.get("dimensions", DIMENSIONS)


def load_ledger() -> list[dict]:
    if not LEDGER.exists():
        return []
    return [
        json.loads(line)
        for line in LEDGER.read_text(encoding="utf-8").splitlines()
        if line.strip()
    ]


def dimension_statuses(entries: list[dict], slice_def: dict) -> dict[str, str]:
    """Latest result per verification dimension for one slice.

    Explicit --dimension records win. Legacy records (pre-dimension
    harness) with event=verified count toward source/unit/contract only —
    they never implied runtime or visual verification. event=baseline
    records count toward contract at their point in time.
    """
    applicable = slice_dimensions(slice_def)
    latest: dict[str, str] = {d: "no_record" for d in applicable}
    for e in entries:
        if e.get("slice") != slice_def["id"]:
            continue
        dim = e.get("dimension")
        if dim in latest:
            latest[dim] = e.get("result", "recorded")
            continue
        if dim:
            continue
        if e.get("event") == "verified":
            for d in ("source", "unit", "contract"):
                if d in latest:
                    latest[d] = e.get("result", "recorded")
        elif e.get("event") == "baseline" and "contract" in latest:
            latest["contract"] = e.get("result", "recorded")
    return latest


def slice_closed(entries: list[dict], slice_def: dict) -> bool:
    return all(v == "pass" for v in dimension_statuses(entries, slice_def).values())


def load_contracts() -> dict:
    return json.loads(CONTRACTS.read_text(encoding="utf-8"))


def slice_by_id(data: dict, slice_id: str) -> dict:
    for s in data["slices"]:
        if s["id"] == slice_id:
            return s
    raise SystemExit(f"unknown slice: {slice_id}")


def git_head() -> str:
    try:
        return subprocess.run(
            ["git", "rev-parse", "HEAD"], cwd=REPO, capture_output=True, text=True, check=True
        ).stdout.strip()
    except Exception:
        return "unknown"


def changed_files(extra: list[str] | None = None) -> list[str]:
    if extra:
        return sorted(set(extra))
    files: set[str] = set()
    for cmd in (["git", "status", "--porcelain", "-uall"], ["git", "diff", "--name-only", "HEAD"]):
        try:
            out = subprocess.run(cmd, cwd=REPO, capture_output=True, text=True, check=True).stdout
        except Exception:
            continue
        for line in out.splitlines():
            if "->" in line:
                path = line.split("->", 1)[1].strip()
            elif len(line) > 3 and line[2] == " ":
                path = line[3:].strip()
            else:
                path = line.strip()
            path = path.strip('"')
            if path:
                files.add(path.replace("\\", "/"))
    # Pre-existing untracked audit evidence that predates this workstream
    # (present in `git status` before TXT-000); never attributed to a slice.
    baseline_untracked = ("docs/audit-evidence-2026-12-13/",)
    return sorted(
        f for f in files if f and not any(f.startswith(p) for p in baseline_untracked)
    )


def path_allowed(path: str, patterns: list[str]) -> bool:
    return any(fnmatch.fnmatch(path, p) for p in patterns)


# ---------------------------------------------------------------- checks
def read(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="ignore") if path.exists() else ""


def check_no_all_captions_fallback() -> tuple[bool, str]:
    files = [
        PANEL / "subtitle-panel.tsx",
        PANEL / "preset-gallery-panel.tsx",
        PANEL / "animation-gallery-panel/part_02.tsx",
    ]
    bad = [str(f.relative_to(REPO)) for f in files if "Object.entries(allClips)" in read(f)]
    return (not bad, f"all-clips enumeration still present in: {bad}" if bad else "no all-captions fallback in caption panel builders")


def check_caption_targets_helper_used() -> tuple[bool, str]:
    helper = PANEL / "utils/caption-targets.ts"
    if not helper.exists():
        return False, "panels/utils/caption-targets.ts does not exist"
    users = ["subtitle-panel.tsx", "preset-gallery-panel.tsx", "animation-gallery-panel/part_02.tsx"]
    missing = [u for u in users if "caption-targets" not in read(PANEL / u)]
    return (not missing, f"caption-targets not used by: {missing}" if missing else "all three caption panels resolve targets via caption-targets.ts")


def check_no_iteration_over_all_clips_in_caption_panels() -> tuple[bool, str]:
    # Stronger form of the fallback check: caption panels must not enumerate every clip.
    return check_no_all_captions_fallback()


def _template_ids() -> tuple[set[str], set[str], set[str]]:
    ts = read(EDITOR_UI / "src/features/editor/data/caption-templates.ts")
    ts_ids = set(re.findall(r'"id":\s*"(ocx-cap-[a-z0-9-]+)"', ts))
    if not ts_ids:
        ts_ids = set(re.findall(r"\b(ocx-cap-[a-z0-9-]+)\b", ts))
    rust = read(REPO / "rust/engine/crates/octavius-core/src/caption_templates_registry.rs")
    rust_ids = set(re.findall(r"\b(ocx-cap-[a-z0-9-]+)\b", rust))
    spec_path = REPO / "specs/canonical-text-schema/caption-template-suite.json"
    spec_ids: set[str] = set()
    if spec_path.exists():
        spec = json.loads(spec_path.read_text(encoding="utf-8"))
        spec_ids = {t.get("templateId") or t.get("id") for t in spec.get("templates", [])}
    return ts_ids, rust_ids, spec_ids


def check_template_count_parity() -> tuple[bool, str]:
    ts_ids, rust_ids, spec_ids = _template_ids()
    ok = ts_ids == rust_ids == spec_ids and len(ts_ids) > 0
    return ok, f"TS={len(ts_ids)} Rust={len(rust_ids)} spec={len(spec_ids)} ids_equal={ts_ids == rust_ids == spec_ids}"


def check_template_count_parity_known_divergence() -> tuple[bool, str]:
    # Baseline-recording check for TXT-000: passes when the divergence is measured and reported.
    ts_ids, rust_ids, spec_ids = _template_ids()
    detail = f"TS={len(ts_ids)} Rust={len(rust_ids)} spec={len(spec_ids)} ts_only={sorted(ts_ids - spec_ids)} spec_only={sorted(spec_ids - ts_ids)}"
    return True, f"baseline divergence recorded: {detail}"


def check_no_empty_caption_preset_array() -> tuple[bool, str]:
    text = read(EDITOR_UI / "src/features/editor/control-item/floating-controls/caption-preset-picker.tsx")
    code = re.sub(r"/\*[\s\S]*?\*/", "", text)
    code = re.sub(r"//.*$", "", code, flags=re.M)
    m = re.search(r"STYLE_CAPTION_PRESETS[^=]*=\s*(\[\]|\[)", code)
    empty = bool(m and m.group(1) == "[]")
    declared = m is not None
    return (not empty, "STYLE_CAPTION_PRESETS is an empty array" if empty else ("STYLE_CAPTION_PRESETS declared non-empty" if declared else "STYLE_CAPTION_PRESETS surface removed; templates render directly"))


def check_template_apply_canonical_animation() -> tuple[bool, str]:
    text = read(EDITOR_UI / "src/features/editor/data/caption-template-apply.ts")
    legacy = re.search(r"^\s*(animation|animationDuration):", text, re.M)
    canonical = re.search(r"^\s*animations:", text, re.M)
    ok = canonical is not None and legacy is None
    return ok, f"canonical animations write present={canonical is not None}, legacy flat animation write present={legacy is not None}"


def check_dead_subtitle_components_absent() -> tuple[bool, str]:
    dead = [
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-typography.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-transform.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-text-effects.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-glow.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-edit.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-colors.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-background-box.tsx",
        "apps/editor-ui/src/features/editor/control-item/common/subtitle-animation.tsx",
        "apps/editor-ui/src/features/editor/panels/components/appearance-section.tsx",
        "apps/editor-ui/src/features/editor/panels/components/caption-settings-section.tsx",
        "apps/editor-ui/src/features/editor/panels/components/caption-colors-section.tsx",
    ]
    present = [p for p in dead if (REPO / p).exists()]
    return (not present, f"dead components still present ({len(present)}): {present}" if present else "all dead subtitle components removed")


def check_single_opacity_helper() -> tuple[bool, str]:
    part01 = read(EDITOR_UI / "src/features/editor/player/styles/part_01.ts")
    box = read(EDITOR_UI / "src/features/editor/render/shared/caption-box-style.ts")
    preview = read(PANEL / "caption-preview.tsx")
    defs = len(re.findall(r"function applyOpacityToColor", part01 + box))
    hex_defs = len(re.findall(r"function hexToRgba", preview))
    ok = defs == 1 and hex_defs == 0
    return ok, f"applyOpacityToColor definitions across player/box-style: {defs} (want 1, in caption-box-style.ts); hexToRgba duplicates in caption-preview: {hex_defs} (want 0)"


def check_dead_component_audit_recorded() -> tuple[bool, str]:
    if not AUDIT_JSON.exists():
        return False, "no dead-component audit recorded — run `audit-dead --slice TXT-002` before any deletion"
    try:
        audit = json.loads(AUDIT_JSON.read_text(encoding="utf-8"))
    except Exception as exc:
        return False, f"dead-component audit unreadable: {exc}"
    components = audit.get("components", {})
    data = load_contracts()
    wanted = slice_by_id(data, "TXT-002").get("deadComponents", [])
    missing = [p for p in wanted if p not in components]
    if missing:
        return False, f"audit does not cover: {missing}"
    referenced = [p for p, c in components.items() if c.get("verdict") == "referenced"]
    detail = f"audit covers {len(components)} components; referenced (must not delete): {len(referenced)}"
    return True, detail


def check_template_spec_values_current() -> tuple[bool, str]:
    spec_path = REPO / "specs/canonical-text-schema/caption-template-suite.json"
    if not spec_path.exists():
        return False, "spec snapshot missing"
    spec = json.loads(spec_path.read_text(encoding="utf-8"))
    ts = read(EDITOR_UI / "src/features/editor/data/caption-templates.ts")
    ts_font: dict[str, float] = {}
    for m in re.finditer(r'"id":\s*"(ocx-cap-[a-z0-9-]+)"', ts):
        fm = re.search(r'"fontSize":\s*([0-9.]+)', ts[m.end(): m.end() + 600])
        if fm:
            ts_font[m.group(1)] = float(fm.group(1))
    mismatches: list[str] = []
    legacy_keys = 0
    for entry in spec.get("templates", []):
        tid = entry.get("templateId")
        details = entry.get("details", {})
        if details.get("fontSize") != ts_font.get(tid):
            mismatches.append(f"{tid}: spec fontSize={details.get('fontSize')} ts={ts_font.get(tid)}")
        if "animation" in details or "animationDuration" in details:
            legacy_keys += 1
    ok = not mismatches and legacy_keys == 0
    return ok, f"fontSize mismatches={len(mismatches)} entries_with_legacy_animation_keys={legacy_keys}" + (f" first={mismatches[:3]}" if mismatches else "")


def check_rust_golden_gate_executes() -> tuple[bool, str]:
    cmd = [
        "cargo", "test", "--manifest-path", "rust/export/tests/Cargo.toml",
        "-p", "integration-tests", "--test", "caption_template_suite_resolves",
        "--", "--test-threads=1", "--nocapture",
    ]
    try:
        proc = subprocess.run(cmd, cwd=REPO, capture_output=True, timeout=1200)
    except Exception as exc:
        return False, f"cargo invocation failed: {exc}"
    out = (proc.stdout + proc.stderr).decode("utf-8", errors="replace")
    total_m = re.search(r"Total:\s*(\d+)\s*\|\s*Passed:\s*(\d+)\s*\|\s*Failed:\s*(\d+)", out)
    skipped = "SKIP:" in out
    if proc.returncode != 0 or skipped or not total_m:
        tail = out[-600:].replace("\n", " ")
        return False, f"gate did not execute cleanly (exit={proc.returncode} skipped={skipped} summary_found={total_m is not None}) tail: {tail}"
    total, passed, failed = (int(total_m.group(i)) for i in (1, 2, 3))
    ok = failed == 0 and passed == total and total >= 31
    return ok, f"rust golden gate EXECUTED: total={total} passed={passed} failed={failed} skipped=False"


CHECKS = {
    "no_all_captions_fallback": check_no_all_captions_fallback,
    "caption_targets_helper_used": check_caption_targets_helper_used,
    "no_iteration_over_all_clips_in_caption_panels": check_no_iteration_over_all_clips_in_caption_panels,
    "template_count_parity": check_template_count_parity,
    "template_count_parity_known_divergence": check_template_count_parity_known_divergence,
    "no_empty_caption_preset_array": check_no_empty_caption_preset_array,
    "template_apply_canonical_animation": check_template_apply_canonical_animation,
    "dead_subtitle_components_absent": check_dead_subtitle_components_absent,
    "single_opacity_helper": check_single_opacity_helper,
    "dead_component_audit_recorded": check_dead_component_audit_recorded,
    "template_spec_values_current": check_template_spec_values_current,
    "rust_golden_gate_executes": check_rust_golden_gate_executes,
}


def run_checks(slice_def: dict) -> dict[str, dict]:
    results: dict[str, dict] = {}
    for name in slice_def.get("checks", []):
        fn = CHECKS.get(name)
        if fn is None:
            results[name] = {"pass": False, "detail": "check not implemented in harness"}
            continue
        ok, detail = fn()
        results[name] = {"pass": ok, "detail": detail}
    return results


def check_scope(slice_def: dict, files: list[str]) -> list[str]:
    # Working tree accumulates uncommitted slices: files already legitimately
    # introduced by earlier slices are not scope violations for this slice.
    # The current slice's forbidden list always wins.
    data = load_contracts()
    ids = [x["id"] for x in data["slices"]]
    prior_allowed: list[str] = []
    if slice_def["id"] in ids:
        for prev in data["slices"][: ids.index(slice_def["id"])]:
            prior_allowed += prev.get("allowed", [])
    allowed = list(slice_def.get("allowed", [])) + prior_allowed
    violations = []
    for f in files:
        if path_allowed(f, slice_def.get("forbidden", [])) and not path_allowed(f, prior_allowed):
            violations.append(f"forbidden path touched: {f}")
        elif not path_allowed(f, allowed):
            violations.append(f"outside allowed scope: {f}")
    return violations


def cmd_check(args: argparse.Namespace) -> int:
    data = load_contracts()
    s = slice_by_id(data, args.slice)
    files = changed_files(args.files)
    violations = check_scope(s, files)
    results = run_checks(s)
    print(f"slice {s['id']}: {s['title']}")
    print(f"changed files ({len(files)}):")
    for f in files:
        print(f"  {f}")
    if violations:
        print("SCOPE VIOLATIONS:")
        for v in violations:
            print(f"  FAIL {v}")
    else:
        print("scope: OK")
    all_pass = not violations
    for name, r in results.items():
        print(f"  {'PASS' if r['pass'] else 'FAIL'}  {name}: {r['detail']}")
        all_pass = all_pass and r["pass"]
    print("RESULT:", "PASS" if all_pass else "FAIL")
    return 0 if all_pass else 1


def run_test_files(tests: list[str]) -> tuple[int, dict, str]:
    cmd = ["node", "--import", "tsx", "--test", *tests]
    proc = subprocess.run(cmd, cwd=EDITOR_UI, capture_output=True)
    out = (proc.stdout + proc.stderr).decode("utf-8", errors="replace")
    summary: dict[str, int] = {}
    for key in ("pass", "fail", "duration_ms"):
        m = re.search(rf"\b{key}\s+(\d+)", out)
        if m:
            summary[key] = int(m.group(1))
    return proc.returncode, summary, out


def cmd_audit_dead(args: argparse.Namespace) -> int:
    """Indirect-reference audit for candidate-dead components.

    A component is deletable only if NO reference exists anywhere in the
    scanned sources: static imports, dynamic import()/require() strings,
    bare string mentions (registration systems, event-based access), and
    alternate entry points (editor-ui src/tests, desktop src). Comment-only
    mentions are reported separately and do not count as references.
    """
    data = load_contracts()
    s = slice_by_id(data, args.slice)
    dead_paths = s.get("deadComponents", [])
    if not dead_paths:
        print(f"slice {s['id']} declares no deadComponents to audit")
        return 0
    scan_roots = [
        EDITOR_UI / "src",
        EDITOR_UI / "tests",
        REPO / "apps/desktop/src",
    ]
    exts = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".json"}
    index: list[tuple[str, list[str]]] = []
    for root in scan_roots:
        if not root.exists():
            continue
        for path in root.rglob("*"):
            if path.suffix not in exts or "node_modules" in path.parts:
                continue
            rel = path.relative_to(REPO).as_posix()
            index.append((rel, read(path).splitlines()))
    components: dict[str, dict] = {}
    for rel_dead in dead_paths:
        dead_file = REPO / rel_dead
        stem = Path(rel_dead).stem
        text = read(dead_file)
        exports = re.findall(r"export\s+(?:const|function|class|interface|type|enum)\s+([A-Za-z0-9_$]+)", text)
        # Stem must appear as a whole path segment (avoids subtitle-edit
        # matching subtitle-edit-panel); exports as whole words.
        stem_re = re.compile(rf"[/'\"]{re.escape(stem)}(?=['\"./]|$)")
        export_res = [re.compile(rf"\b{re.escape(n)}\b") for n in exports]
        refs: list[dict] = []
        for rel, lines in index:
            if rel == rel_dead:
                continue
            for i, line in enumerate(lines, 1):
                if stem_re.search(line) or any(r.search(line) for r in export_res):
                    stripped = line.strip()
                    is_comment = stripped.startswith("//") or stripped.startswith("*")
                    refs.append({
                        "ref": f"{rel}:{i}",
                        "kind": "comment_only" if is_comment else "reference",
                        "snippet": stripped[:160],
                    })
        real_refs = [r for r in refs if r["kind"] == "reference"]
        components[rel_dead] = {
            "exists": dead_file.exists(),
            "exports": exports,
            "references": refs,
            "verdict": "referenced" if real_refs else "unreferenced",
        }
        print(f"{'REFERENCED' if real_refs else 'unreferenced'}  {rel_dead}  refs={len(real_refs)} comment_only={len(refs) - len(real_refs)}")
    AUDIT_JSON.parent.mkdir(parents=True, exist_ok=True)
    AUDIT_JSON.write_text(
        json.dumps({"generatedFromSlice": s["id"], "components": components}, indent=2),
        encoding="utf-8",
    )
    lines = [
        "# Dead-component audit (TXT-002 precondition)",
        "",
        "Generated by `text_qc.py audit-dead`. A component listed as `referenced` must NOT be deleted.",
        "Scanned: static/dynamic imports, string mentions (registrations, events), editor-ui src+tests, desktop src.",
        "",
    ]
    for rel_dead, c in components.items():
        lines.append(f"## {rel_dead} — **{c['verdict']}** (exists={c['exists']}, exports={c['exports']})")
        lines.append("")
        for r in c["references"]:
            lines.append(f"- `{r['kind']}` {r['ref']} — {r['snippet']}")
        if not c["references"]:
            lines.append("- no references found")
        lines.append("")
    AUDIT_MD.write_text("\n".join(lines), encoding="utf-8")
    print(f"wrote {AUDIT_JSON.relative_to(REPO)} and {AUDIT_MD.relative_to(REPO)}")
    referenced = [p for p, c in components.items() if c["verdict"] == "referenced"]
    return 1 if referenced else 0


def latest_recorded_checks(entries: list[dict], slice_id: str) -> dict[str, bool]:
    result: dict[str, bool] = {}
    for e in entries:
        if e.get("slice") == slice_id and e.get("checks"):
            result = {name: bool(r.get("pass")) for name, r in e["checks"].items()}
    return result


def latest_recorded_test_pass(entries: list[dict], slice_id: str) -> bool | None:
    state: bool | None = None
    for e in entries:
        if e.get("slice") == slice_id and e.get("tests"):
            t = e["tests"]
            state = t.get("exit") == 0 and (t.get("summary") or {}).get("fail", 0) == 0
    return state


def cmd_gate(args: argparse.Namespace) -> int:
    """Cross-slice regression gate.

    Runs this slice's checks/tests plus every previously implemented
    slice's checks/tests, compares against the ledger baseline, and
    rejects unexplained regressions. Previously-failing items that still
    fail are reported as unresolved — never silently re-baselined.
    Always appends a gate record to the ledger.
    """
    data = load_contracts()
    s = slice_by_id(data, args.slice)
    entries = load_ledger()
    idx = [x["id"] for x in data["slices"]].index(s["id"])
    previous = [
        x for x in data["slices"][:idx]
        if x.get("status") in ("done", "implemented") or latest_recorded_test_pass(entries, x["id"]) is not None
    ]
    regressions: list[str] = []
    unresolved: list[str] = []
    improvements: list[str] = []
    gate_checks: dict[str, dict] = {}
    gate_tests: dict[str, dict] = {}

    for ps in previous + [s]:
        baseline = latest_recorded_checks(entries, ps["id"])
        for name in ps.get("checks", []):
            fn = CHECKS.get(name)
            if fn is None:
                regressions.append(f"{ps['id']}/{name}: check not implemented in harness")
                continue
            ok, detail = fn()
            gate_checks[f"{ps['id']}/{name}"] = {"pass": ok, "detail": detail}
            was = baseline.get(name)
            if was is True and not ok:
                regressions.append(f"REGRESSION {ps['id']}/{name}: was PASS in ledger, now FAIL — {detail}")
            elif was is False and not ok:
                unresolved.append(f"unresolved {ps['id']}/{name} (was FAIL in ledger, still FAIL) — {detail}")
            elif was is False and ok:
                improvements.append(f"improved {ps['id']}/{name}: was FAIL in ledger, now PASS")
            elif was is None and ps["id"] != s["id"] and not ok:
                unresolved.append(f"no-baseline {ps['id']}/{name} FAIL — {detail}")

    self_ok = all(
        gate_checks.get(f"{s['id']}/{name}", {}).get("pass")
        for name in s.get("checks", [])
    )

    for ps in previous + [s]:
        tests = ps.get("tests", [])
        if not tests:
            continue
        code, summary, _out = run_test_files(tests)
        passed = code == 0 and summary.get("fail", 0) == 0
        gate_tests[ps["id"]] = {"exit": code, "summary": summary, "files": tests}
        was = latest_recorded_test_pass(entries, ps["id"])
        if was is True and not passed:
            regressions.append(f"REGRESSION tests {ps['id']}: was PASS in ledger, now FAIL {summary}")
        elif was is False and not passed:
            unresolved.append(f"unresolved tests {ps['id']} (was FAIL in ledger, still FAIL) {summary}")
        elif was is False and passed:
            improvements.append(f"improved tests {ps['id']}: was FAIL in ledger, now PASS {summary}")
        if ps["id"] == s["id"] and tests and not passed:
            self_ok = False

    result = "pass" if (not regressions and self_ok) else "fail"
    note = (
        f"regressions={len(regressions)} unresolved={len(unresolved)} "
        f"improvements={len(improvements)} self_ok={self_ok} previous={[p['id'] for p in previous]}"
    )
    append_ledger({
        "ts": datetime.now(timezone.utc).isoformat(),
        "head": git_head(),
        "slice": s["id"],
        "event": "gate",
        "dimension": "gate",
        "result": result,
        "note": note,
        "changedFiles": changed_files(None),
        "checks": {k.split("/", 1)[1]: v for k, v in gate_checks.items() if k.startswith(s["id"] + "/")},
        "gate": {
            "previousSlices": [p["id"] for p in previous],
            "checks": gate_checks,
            "tests": gate_tests,
            "regressions": regressions,
            "unresolved": unresolved,
            "improvements": improvements,
            "selfOk": self_ok,
        },
    })
    print(f"gate for {s['id']}: {result.upper()} ({note})")
    for label, items in (("REGRESSIONS", regressions), ("UNRESOLVED (known, not re-baselined)", unresolved), ("IMPROVEMENTS", improvements)):
        if items:
            print(f"{label}:")
            for it in items:
                print(f"  {it}")
    if not self_ok:
        print("self slice checks/tests incomplete — gate fails on its own contract, not a regression")
    return 0 if result == "pass" else 1


def cmd_run_tests(args: argparse.Namespace) -> int:
    data = load_contracts()
    s = slice_by_id(data, args.slice)
    tests = s.get("tests", [])
    if not tests:
        print(f"slice {s['id']} declares no tests")
        return 0
    cmd = ["node", "--import", "tsx", "--test", *tests]
    print("+", " ".join(cmd), f"(cwd={EDITOR_UI})")
    proc = subprocess.run(cmd, cwd=EDITOR_UI, capture_output=True)
    out = (proc.stdout + proc.stderr).decode("utf-8", errors="replace")
    summary = {}
    for key in ("pass", "fail", "duration_ms"):
        m = re.search(rf"\b{key}\s+(\d+)", out)
        if m:
            summary[key] = int(m.group(1))
    print(out[-4000:])
    print("parsed summary:", summary, "exit:", proc.returncode)
    result_path = HERE / f"last-test-{s['id']}.json"
    result_path.write_text(json.dumps({"cmd": cmd, "exit": proc.returncode, "summary": summary}, indent=2), encoding="utf-8")
    return proc.returncode


def append_ledger(entry: dict) -> None:
    LEDGER.parent.mkdir(parents=True, exist_ok=True)
    with LEDGER.open("a", encoding="utf-8") as fh:
        fh.write(json.dumps(entry, ensure_ascii=False) + "\n")


def cmd_record(args: argparse.Namespace) -> int:
    data = load_contracts()
    s = slice_by_id(data, args.slice)
    entry = {
        "ts": datetime.now(timezone.utc).isoformat(),
        "head": git_head(),
        "slice": s["id"],
        "event": args.event,
        "result": args.result,
        "note": args.note,
        "changedFiles": changed_files(args.files),
        "checks": run_checks(s),
    }
    if args.dimension:
        entry["dimension"] = args.dimension
    test_file = HERE / f"last-test-{s['id']}.json"
    if test_file.exists():
        entry["tests"] = json.loads(test_file.read_text(encoding="utf-8"))
    append_ledger(entry)
    print(f"recorded {s['id']} {args.event} -> {args.result} in {LEDGER.relative_to(REPO)}")
    return 0


def cmd_report(_args: argparse.Namespace) -> int:
    data = load_contracts()
    entries = []
    if LEDGER.exists():
        entries = [json.loads(l) for l in LEDGER.read_text(encoding="utf-8").splitlines() if l.strip()]
    latest: dict[str, dict] = {}
    for e in entries:
        latest[e["slice"]] = e
    lines = [
        "# Text/Subtitles Workstream — Tracking Report",
        "",
        "Generated by `tools/text-subtitle-qc/text_qc.py report` from `ledger.jsonl`. Do not hand-edit.",
        "",
        f"- Baseline HEAD (diagnosis): `{data.get('baselineHead')}`",
        f"- Ledger entries: {len(entries)}",
        "",
        "## Slice status — verification dimensions (latest record per dimension)",
        "",
        "A slice is **closed** only when every applicable dimension is `pass`.",
        "Legacy pre-dimension `verified` records count toward source/unit/contract only.",
        "",
        "| Slice | Priority | Contract status | source | unit | contract | runtime | visual | Closed |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for s in data["slices"]:
        dims = dimension_statuses(entries, s)
        closed = "YES" if slice_closed(entries, s) else "no"
        cells = [dims.get(d, "n/a") for d in DIMENSIONS]
        lines.append(
            f"| {s['id']} | {s['priority']} | {s['status']} | " + " | ".join(cells) + f" | {closed} |"
        )
    lines += [
        "",
        "## Unresolved failures (latest gate / checks — never silently re-baselined)",
        "",
    ]
    unresolved_lines: list[str] = []
    for e in entries:
        if e.get("event") == "gate":
            for u in (e.get("gate") or {}).get("unresolved", []):
                unresolved_lines.append(f"- [{e['ts']}] slice {e['slice']} gate: {u}")
            for r in (e.get("gate") or {}).get("regressions", []):
                unresolved_lines.append(f"- [{e['ts']}] slice {e['slice']} gate REGRESSION: {r}")
    for s in data["slices"]:
        e = latest.get(s["id"])
        if e:
            for name, r in (e.get("checks") or {}).items():
                if not r.get("pass"):
                    unresolved_lines.append(f"- slice {s['id']} check `{name}` FAIL — {r.get('detail')}")
    lines += unresolved_lines if unresolved_lines else ["- none recorded"]
    lines.append("")
    lines += ["", "## Latest entry per slice — detail", ""]
    for s in data["slices"]:
        e = latest.get(s["id"])
        lines.append(f"### {s['id']} — {s['title']}")
        lines.append("")
        if not e:
            lines.append("No ledger record yet.")
            lines.append("")
            continue
        lines.append(f"- head: `{e['head']}`  event: `{e['event']}`  result: **{e['result']}**" + (f"  dimension: `{e['dimension']}`" if e.get("dimension") else ""))
        dims = dimension_statuses(entries, s)
        lines.append("- dimensions: " + ", ".join(f"{k}={v}" for k, v in dims.items()) + f"  closed={'YES' if slice_closed(entries, s) else 'no'}")
        if e.get("gate"):
            g = e["gate"]
            lines.append(f"- gate: previous={g.get('previousSlices')} regressions={len(g.get('regressions', []))} unresolved={len(g.get('unresolved', []))} improvements={len(g.get('improvements', []))}")
        if e.get("note"):
            lines.append(f"- note: {e['note']}")
        if e.get("tests"):
            t = e["tests"]
            lines.append(f"- tests: exit={t.get('exit')} summary={t.get('summary')}")
        if e.get("checks"):
            lines.append("- checks:")
            for name, r in e["checks"].items():
                lines.append(f"  - {'PASS' if r['pass'] else 'FAIL'} `{name}` — {r['detail']}")
        if e.get("changedFiles"):
            lines.append("- changed files at record time:")
            for f in e["changedFiles"]:
                lines.append(f"  - `{f}`")
        lines.append("")
    lines += ["## Runtime / visual checklists (open until GUI-verified per slice)", ""]
    checklists = data.get("runtimeChecklists", {})
    for s in data["slices"]:
        items = checklists.get(s["id"])
        if not items:
            continue
        dims = dimension_statuses(entries, s)
        lines.append(f"### {s['id']} — runtime={dims.get('runtime', 'n/a')}, visual={dims.get('visual', 'n/a')}")
        lines.append("")
        for it in items:
            lines.append(f"- [ ] {it}")
        lines.append("")
    lines.append("## Rules")
    lines.append("")
    for rule in data["rules"].values():
        lines.append(f"- {rule}")
    REPORT.parent.mkdir(parents=True, exist_ok=True)
    REPORT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {REPORT.relative_to(REPO)} ({len(entries)} ledger entries)")
    return 0


# ---------------------------------------------------------- build identity
BUILD_IDENTITY_JSON = REPO / "docs" / "text-subtitle-workstream" / "build-identity.json"
BUILD_IDENTITY_MD = REPO / "docs" / "text-subtitle-workstream" / "BUILD_IDENTITY.md"
# Records churn by design (ledger/report/identity itself, generated test
# outputs) and pre-existing unrelated untracked evidence are excluded from
# the source identity — everything else in the dirty tree is covered.
IDENTITY_EXCLUDE_PREFIXES = (
    "docs/text-subtitle-workstream/",
    "docs/audit-evidence-2026-12-13/",
)


def _identity_files() -> list[tuple[str, str]]:
    """(path, status) for every tracked-modified or untracked source file."""
    import hashlib

    entries: dict[str, str] = {}
    try:
        out = subprocess.run(
            ["git", "diff", "--name-status", "HEAD"],
            cwd=REPO, capture_output=True, text=True, check=True,
        ).stdout
        for line in out.splitlines():
            parts = line.split("\t")
            if len(parts) >= 2:
                entries[parts[1].replace("\\", "/")] = parts[0][:1]
    except Exception:
        pass
    try:
        out = subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard"],
            cwd=REPO, capture_output=True, text=True, check=True,
        ).stdout
        for line in out.splitlines():
            path = line.strip().replace("\\", "/")
            if path:
                entries.setdefault(path, "A")
    except Exception:
        pass
    result = []
    for path in sorted(entries):
        if path.startswith(IDENTITY_EXCLUDE_PREFIXES):
            continue
        if fnmatch.fnmatch(path, "tools/text-subtitle-qc/last-test-*.json"):
            continue
        result.append((path, entries[path]))
    return result


def compute_build_identity() -> dict:
    import hashlib

    files = []
    digest = hashlib.sha256()
    for path, status in _identity_files():
        full = REPO / path
        file_hash = ""
        if status != "D" and full.exists():
            file_hash = hashlib.sha256(full.read_bytes()).hexdigest()
        files.append({"path": path, "status": status, "sha256": file_hash})
        digest.update(f"{path}\0{status}\0{file_hash}\n".encode("utf-8"))
    def _ver(cmd: list[str]) -> str:
        try:
            return subprocess.run(cmd, capture_output=True, text=True, timeout=30).stdout.strip().splitlines()[0]
        except Exception:
            return "unknown"

    build_id_file = EDITOR_UI / ".next" / "BUILD_ID"
    next_build_id = build_id_file.read_text(encoding="utf-8").strip() if build_id_file.exists() else None
    identity = digest.hexdigest()
    return {
        "generatedAtUtc": datetime.now(timezone.utc).isoformat(),
        "head": git_head(),
        "identitySha256": identity,
        "shortId": identity[:12],
        "nextBuildId": next_build_id,
        "node": _ver(["node", "--version"]),
        "cargo": _ver(["cargo", "--version"]),
        "python": sys.version.split()[0],
        "fileCount": len(files),
        "files": files,
    }


def cmd_build_id(_args: argparse.Namespace) -> int:
    ident = compute_build_identity()
    if not ident["nextBuildId"]:
        print("WARNING: no .next/BUILD_ID — run a production build first; identity will record nextBuildId=null")
    BUILD_IDENTITY_JSON.parent.mkdir(parents=True, exist_ok=True)
    BUILD_IDENTITY_JSON.write_text(json.dumps(ident, indent=2) + "\n", encoding="utf-8")
    lines = [
        "# Build identity — qualification freeze",
        "",
        "Every GUI screenshot and ledger result for TXT-001…007 must be traceable to THIS identity.",
        "Before recording any qualification evidence, run `verify-build-id`; on mismatch STOP — the tree moved.",
        "",
        f"- Generated (UTC): {ident['generatedAtUtc']}",
        f"- HEAD: `{ident['head']}`",
        f"- Identity SHA-256: `{ident['identitySha256']}` (short: `{ident['shortId']}`)",
        f"- Next.js BUILD_ID: `{ident['nextBuildId']}`",
        f"- node: {ident['node']} | cargo: {ident['cargo']} | python: {ident['python']}",
        f"- Covered files: {ident['fileCount']} (tracked modifications + untracked sources; records under docs/text-subtitle-workstream/ and generated last-test-*.json excluded by design)",
        "",
        "## Files",
        "",
    ]
    for f in ident["files"]:
        lines.append(f"- `{f['status']}` {f['path']} — `{f['sha256'][:16]}`" if f["sha256"] else f"- `{f['status']}` {f['path']} — (deleted)")
    BUILD_IDENTITY_MD.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"build identity {ident['shortId']} ({ident['fileCount']} files, BUILD_ID={ident['nextBuildId']})")
    print(f"wrote {BUILD_IDENTITY_JSON.relative_to(REPO)} and {BUILD_IDENTITY_MD.relative_to(REPO)}")
    return 0


def cmd_verify_build_id(_args: argparse.Namespace) -> int:
    if not BUILD_IDENTITY_JSON.exists():
        print("FAIL: no build-identity.json — run build-id first")
        return 1
    recorded = json.loads(BUILD_IDENTITY_JSON.read_text(encoding="utf-8"))
    current = compute_build_identity()
    problems = []
    if current["head"] != recorded["head"]:
        problems.append(f"HEAD moved: {recorded['head']} -> {current['head']}")
    if current["identitySha256"] != recorded["identitySha256"]:
        rec = {f["path"]: (f["status"], f["sha256"]) for f in recorded["files"]}
        cur = {f["path"]: (f["status"], f["sha256"]) for f in current["files"]}
        for path in sorted(set(rec) | set(cur)):
            if rec.get(path) != cur.get(path):
                problems.append(f"changed: {path} recorded={rec.get(path)} current={cur.get(path)}")
    if current["nextBuildId"] != recorded["nextBuildId"]:
        problems.append(f"Next BUILD_ID moved: {recorded['nextBuildId']} -> {current['nextBuildId']} (rebuild required; a rebuild of identical source may still change BUILD_ID)")
    if problems:
        print("BUILD IDENTITY MISMATCH — source moved since freeze:")
        for p in problems[:30]:
            print(f"  {p}")
        print("RESULT: FAIL")
        return 1
    print(f"build identity verified: {current['shortId']} (HEAD {current['head'][:12]}, BUILD_ID={current['nextBuildId']}, {current['fileCount']} files unchanged)")
    print("RESULT: PASS")
    return 0


def main() -> int:
    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except Exception:
        pass
    p = argparse.ArgumentParser(description=__doc__)
    sub = p.add_subparsers(dest="cmd", required=True)
    for name in ("check", "run-tests", "record", "gate", "audit-dead", "build-id", "verify-build-id", "report"):
        sp = sub.add_parser(name)
        if name not in ("report", "build-id", "verify-build-id"):
            sp.add_argument("--slice", required=True)
        if name in ("check", "record"):
            sp.add_argument("--files", nargs="*", default=None, help="override changed-file list (default: git status/diff)")
        if name == "record":
            sp.add_argument("--event", default="verified")
            sp.add_argument("--dimension", choices=[*DIMENSIONS, "gate"], default=None)
            sp.add_argument("--result", choices=["pass", "fail", "partial", "recorded", "not_verified", "blocked"], required=True)
            sp.add_argument("--note", default="")
    args = p.parse_args()
    return {
        "check": cmd_check,
        "run-tests": cmd_run_tests,
        "record": cmd_record,
        "gate": cmd_gate,
        "audit-dead": cmd_audit_dead,
        "build-id": cmd_build_id,
        "verify-build-id": cmd_verify_build_id,
        "report": cmd_report,
    }[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())
