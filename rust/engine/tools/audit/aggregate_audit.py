"""Aggregate all audit evidence into docs/native/N0_N13_FIDELITY_AUDIT.json.

Reads:
  tools/audit/n3.json, n4.json, n5.json, n6_n7.json, n8_n9.json   (node audits)
  tools/audit/lead_findings.json                                   (lead findings + corrections)
  tools/audit/effect_registry_diff.json                            (machine registry diff)
  tools/audit/transition_degrade.json                              (CPU transition coverage)
  tools/audit/cargo_test.log                                       (raw test run)

Writes:
  docs/native/N0_N13_FIDELITY_AUDIT.json
"""
import json
import os
import re
import datetime

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
DOCS = os.path.join(ROOT, "docs", "native")

FIELDS = ["node", "source_file", "native_file", "feature", "source_behavior",
          "native_behavior", "mathematical_equivalence", "runtime_equivalence",
          "ui_wiring", "visual_verification", "test_evidence", "status",
          "discrepancy", "severity", "required_fix"]

STATUSES = ["VERIFIED_EQUIVALENT", "VERIFIED_WITH_INTENTIONAL_DIVERGENCE",
            "FUNCTIONAL_DISCREPANCY", "VISUAL_DISCREPANCY", "UNVERIFIED", "BLOCKED"]

NODE_ORDER = ["N0", "N1", "N2", "N3", "N4", "N5", "N6", "N7", "N8", "N9",
              "N10", "N11", "N12", "N13", "CROSS"]


def norm(f):
    out = {k: f.get(k, "") for k in FIELDS}
    st = (f.get("status") or "UNVERIFIED").strip().upper()
    aliases = {"INTENTIONAL_DIVERGENCE": "VERIFIED_WITH_INTENTIONAL_DIVERGENCE",
               "VERIFIED_WITH_INTENTIONAL_DIVERGENCE": "VERIFIED_WITH_INTENTIONAL_DIVERGENCE",
               "DIVERGENT": "FUNCTIONAL_DISCREPANCY"}
    st = aliases.get(st, st)
    out["status"] = st if st in STATUSES else "UNVERIFIED"
    sev = (f.get("severity") or "INFO").strip().upper()
    if sev in ("", "NONE"):
        sev = "INFO"
    out["severity"] = sev
    if not out["node"]:
        out["node"] = "CROSS"
    out["node"] = out["node"].split("+")[0].strip().upper() if out["node"].startswith("N") else "CROSS"
    return out


findings = []
sources = {}
for name, default_node in [("n3.json", "N3"), ("n4.json", "N4"), ("n5.json", "N5"),
                           ("n6_n7.json", "N6"), ("n8_n9.json", "N8")]:
    path = os.path.join(HERE, name)
    if not os.path.exists(path):
        continue
    d = json.load(open(path, encoding="utf-8"))
    sources[name] = {"findings": len(d.get("findings", [])), "summary": d.get("summary", {})}
    for f in d.get("findings", []):
        if not f.get("node"):
            f["node"] = default_node
        findings.append(norm(f))

lead = json.load(open(os.path.join(HERE, "lead_findings.json"), encoding="utf-8"))
for f in lead["findings"]:
    findings.append(norm(f))

silent = []
for name in ("n3.json", "n4.json", "n5.json", "n6_n7.json", "n8_n9.json"):
    path = os.path.join(HERE, name)
    if not os.path.exists(path):
        continue
    d = json.load(open(path, encoding="utf-8"))
    for s in d.get("silent_failures", []) or []:
        s = dict(s)
        s.setdefault("source", name)
        silent.append(s)
silent.append({
    "file": "apps/desktop/src/main.rs:50",
    "kind": "dead_code",
    "text": "let _registry = AssetRegistry::new(); - constructed and discarded; the whole octavius-media pipeline is unreachable from the running app",
    "impact": "N12 media import has no runtime path despite being recorded CLOSED",
    "severity": "HIGH", "source": "lead"})
silent.append({
    "file": "native-export-runtime/crates/renderer/src/lib.rs:2907",
    "kind": "silent_degradation",
    "text": "_ => { warn_once_per_kind(kind); ... cross-dissolve fallback } - 24 enabled transition kinds render as cross-dissolve with only a log line",
    "impact": "preview and export diverge from the web editor for 24 transitions",
    "severity": "HIGH", "source": "lead"})
silent.append({
    "file": "native-export-runtime/crates/evaluation/src/transition_eval.rs:586",
    "kind": "unimplemented_branch",
    "text": "_ => t catches ease-in-out-cubic and spring, making them silent linear passthroughs",
    "impact": "two selectable easings do nothing",
    "severity": "HIGH", "source": "lead"})
silent.append({
    "file": "ui/main.slint:520,530",
    "kind": "placeholder_panel",
    "text": "Source and Project panels are a single Text label each, commented as if they were the ported N5/N12 panels",
    "impact": "two primary panels are non-functional while their nodes are recorded CLOSED",
    "severity": "HIGH", "source": "lead"})
silent.append({
    "file": "crates/octavius-app/src/persistence_ops.rs:6-12",
    "kind": "fabricated_citation",
    "text": "docstring cites engine/persistence/* and loader.ts as the TS authority; neither exists in the frozen repo",
    "impact": "the persistence envelope was invented rather than ported, breaking JSON interchange",
    "severity": "HIGH", "source": "lead"})
silent.append({
    "file": "crates/octavius-playback/src/frame_cache.rs",
    "kind": "dead_code",
    "text": "frame_cache is referenced only by its own pub mod in lib.rs:20 and is never instantiated",
    "impact": "no frame caching; the monitor re-evaluates and rebuilds the font store every frame",
    "severity": "MEDIUM", "source": "n5"})
silent.append({
    "file": "crates/octavius-playback/src/scene.rs:398",
    "kind": "hardcoded",
    "text": "merged_clip_data: Vec::new() is hardcoded while TS populates it and the runtime walks it",
    "impact": "merged clips lose every child layer",
    "severity": "HIGH", "source": "n5"})

by_node = {}
for f in findings:
    by_node.setdefault(f["node"], []).append(f)

# Node verdict rules (applied in order, first match wins):
#   1. any BLOCKER-severity finding -> that finding's status
#   2. any proven FUNCTIONAL_DISCREPANCY -> FUNCTIONAL_DISCREPANCY
#   3. any BLOCKED -> BLOCKED
#   4. any VISUAL_DISCREPANCY -> VISUAL_DISCREPANCY
#   5. any UNVERIFIED -> UNVERIFIED
#   6. any intentional divergence -> VERIFIED_WITH_INTENTIONAL_DIVERGENCE
#   7. otherwise -> VERIFIED_EQUIVALENT
# Unverified sub-areas inside an otherwise-discrepant node are listed
# separately in `node_unverified` so nothing is hidden by the roll-up.
SEV_RANK = {"BLOCKER": 0, "HIGH": 1, "MEDIUM": 2, "LOW": 3, "INFO": 4}
ST_RANK = {"FUNCTIONAL_DISCREPANCY": 0, "BLOCKED": 1, "VISUAL_DISCREPANCY": 2,
           "UNVERIFIED": 3, "VERIFIED_WITH_INTENTIONAL_DIVERGENCE": 4,
           "VERIFIED_EQUIVALENT": 5}


def verdict_for(fs):
    blockers = [f for f in fs if f["severity"] == "BLOCKER"]
    if blockers:
        return min(blockers, key=lambda f: ST_RANK.get(f["status"], 9))
    for st in ("FUNCTIONAL_DISCREPANCY", "BLOCKED", "VISUAL_DISCREPANCY",
               "UNVERIFIED", "VERIFIED_WITH_INTENTIONAL_DIVERGENCE"):
        hits = [f for f in fs if f["status"] == st]
        if hits:
            return min(hits, key=lambda f: SEV_RANK.get(f["severity"], 9))
    return min(fs, key=lambda f: SEV_RANK.get(f["severity"], 9))


node_status = {}
node_worst = {}
node_unverified = {}
for n in NODE_ORDER:
    fs = by_node.get(n, [])
    if not fs:
        node_status[n] = "UNVERIFIED"
        continue
    worst = verdict_for(fs)
    node_status[n] = worst["status"]
    node_worst[n] = {"feature": worst["feature"], "status": worst["status"],
                     "severity": worst["severity"], "discrepancy": worst["discrepancy"][:300]}
    uv = [f for f in fs if f["status"] == "UNVERIFIED"]
    if uv and worst["status"] != "UNVERIFIED":
        node_unverified[n] = [{"feature": f["feature"], "severity": f["severity"],
                               "discrepancy": f["discrepancy"][:200]} for f in uv]

counts = {s: sum(1 for f in findings if f["status"] == s) for s in STATUSES}
sev_counts = {}
for f in findings:
    sev_counts[f["severity"]] = sev_counts.get(f["severity"], 0) + 1

test_log = ""
lp = os.path.join(HERE, "cargo_test.log")
if os.path.exists(lp):
    test_log = open(lp, encoding="utf-8", errors="replace").read()
test_summary = {
    "command": "cargo test --workspace --no-fail-fast",
    "exit_code": 101 if "EXIT=101" in test_log else None,
    "passing_targets": re.findall(r"test result: ok\. (\d+) passed", test_log),
    "failing_targets": ["octavius-desktop --test export_panel (ffmpeg not found for muxing)",
                        "octavius-desktop --test render (navbar_rail_and_media_icons_rasterize 145 != 900)"],
}

eff = {}
ep = os.path.join(HERE, "effect_registry_diff.json")
if os.path.exists(ep):
    eff = json.load(open(ep, encoding="utf-8"))
tr = {}
tp = os.path.join(HERE, "transition_degrade.json")
if os.path.exists(tp):
    tr = json.load(open(tp, encoding="utf-8"))

out = {
    "audit": "N0-N13 COMPLETE FIDELITY AUDIT",
    "generated": datetime.datetime.now().isoformat(timespec="seconds"),
    "mode": "READ-ONLY - no implementation was modified in this pass",
    "repos": {
        "frozen_spec": "D:/Octavius_Studio_Native/video-editor",
        "native": "D:/Octavius_Studio_Native/video-editor-native",
        "runtime": "D:/Octavius_Studio_Native/native-export-runtime",
        "converter": "D:/Octavius_Studio_Native/typescript-to-rust",
    },
    "verdict": node_status,
    "node_headline": node_worst,
    "node_unverified": node_unverified,
    "totals": {
        "capabilities_audited": len(findings),
        "verified_equivalent": counts["VERIFIED_EQUIVALENT"],
        "verified_with_intentional_divergence": counts["VERIFIED_WITH_INTENTIONAL_DIVERGENCE"],
        "functional_discrepancy": counts["FUNCTIONAL_DISCREPANCY"],
        "visual_discrepancy": counts["VISUAL_DISCREPANCY"],
        "unverified": counts["UNVERIFIED"],
        "blocked": counts["BLOCKED"],
        "by_severity": sev_counts,
        "silent_failure_findings": len(silent),
    },
    "measured_counts": {
        "ts_reducer_cases": 85,
        "rust_command_variants": 83,
        "commands_without_native_variant": ["SET_PLAYER_REF", "SET_SCENE_MOVEABLE_REF"],
        "ts_effect_entries": eff.get("ts_entries"),
        "rust_effect_entries": eff.get("rust_entries"),
        "effect_registry_order_identical": eff.get("order_matches"),
        "effect_registry_field_differences": eff.get("total_differences"),
        "ts_transition_entries": tr.get("registry_entries"),
        "transitions_enabled": tr.get("enabled"),
        "transitions_disabled": tr.get("disabled"),
        "cpu_implemented_transition_kinds": tr.get("cpu_kinds"),
        "enabled_transitions_that_degrade_to_cross_dissolve": tr.get("enabled_defs_degraded"),
        "degraded_transition_kinds": tr.get("degraded_kinds"),
        "ts_ui_primitives": 37,
        "native_ui_primitives": 22,
        "ts_extension_hints": 45,
        "native_extension_hints": 16,
        "native_slint_callbacks": 58,
    },
    "test_evidence": test_summary,
    "sources": sources,
    "corrections_to_delegated_claims": lead.get("corrections_to_delegated_claims", []),
    "silent_failures": silent,
    "findings": findings,
}

os.makedirs(DOCS, exist_ok=True)
dest = os.path.join(DOCS, "N0_N13_FIDELITY_AUDIT.json")
with open(dest, "w", encoding="utf-8") as fh:
    json.dump(out, fh, indent=1)

print("wrote", dest)
print("findings:", len(findings), counts)
print("node verdicts:", json.dumps(node_status, indent=1))
