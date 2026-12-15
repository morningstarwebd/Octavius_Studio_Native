#!/usr/bin/env python3
"""Phase-2 quarantine (user-confirmed 2026-12-16). Same safety contract as
remove_dead_code.py: dry-run default, SHA-256 manifest, move-not-delete to a
quarantine OUTSIDE the repo, --confirm token required, --restore via move log.
Code edits required after the move are listed in REQUIRED_EDITS (applied and
compile-gated separately, never silently by this script)."""
import json, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from remove_dead_code import REPO, walk_files, rel, sha256, count_lines, cmd_apply, cmd_restore, load_manifest  # noqa

DIRS = [
    ("apps/native-gpui", "gpui-shell", "Standalone workspace, zero prod refs (only analysis/verify/scripts docs)"),
    ("rust/engine/crates/octavius-audio-transit", "dead-crate", "Sole caller commands/transit.rs; TS invoke count 0"),
    ("rust/export/crates/h264enc", "dead-encoder", "Clean-room H264; desktop never sets backend=native-h264"),
    ("rust/export/crates/bitstream", "dead-encoder-dep", "Only dep of ner-h264enc"),
    ("rust/export/crates/h264-backend", "dead-encoder-adapter", "Adapter for ner-h264enc; same dead path"),
    ("apps/editor-ui/src/app/api", "web-api-backend", "No server in Tauri shell; web hooks fail there already"),
]
FILES = [
    ("apps/desktop/src-tauri/src/commands/transit.rs", "dead-commands", "3 commands, zero TS invocations"),
    ("rust/export/crates/effects/src/definitions.rs", "dead-registry", "EffectRegistry self-admits ZERO consumers (effects/lib.rs:53)"),
    ("rust/export/crates/muxer/src/capabilities/native.rs", "dead-capability", "Trial-encodes with dead ner-h264-backend to badge capability"),
    ("apps/editor-ui/src/features/browser-agent/grouping.ts", "dead-ts-testonly", "Phase1 blocked: only browser-window-perception.test.ts imports it"),
    ("apps/editor-ui/src/features/editor/bridge/native-cache-client.ts", "dead-ts-testonly", "Phase1 blocked: only its contract test imports it"),
    ("apps/editor-ui/src/features/editor/bridge/native-drop-client.ts", "dead-ts-testonly", "Phase1 blocked: only its contract test imports it"),
    ("apps/editor-ui/src/features/editor/captions/word-identity.ts", "dead-ts-testonly", "Phase1 blocked: only word-identity.test + caption-migration-harness"),
    ("apps/editor-ui/src/features/editor/engine/legacy-state-adapter.ts", "dead-ts-testonly", "Phase1 blocked: only 3 legacy-adapter tests (src ref is commented)"),
    ("apps/editor-ui/src/features/editor/panels/color-workspace/native-compare-capability.ts", "dead-ts-testonly", "Phase1 blocked: only compare-view test"),
    ("apps/editor-ui/src/features/editor/panels/color-workspace/scopes/native-scopes-client.ts", "dead-ts-testonly", "Phase1 blocked: only native-scopes-contract test"),
    ("apps/editor-ui/tests/native-cache-contract.test.ts", "dedicated-test", "Tests dead native-cache-client only"),
    ("apps/editor-ui/tests/native-drop-client-contract.test.ts", "dedicated-test", "Tests dead native-drop-client only"),
    ("apps/editor-ui/tests/word-identity.test.ts", "dedicated-test", "Tests dead word-identity only"),
    ("apps/editor-ui/tests/caption-migration-harness.test.ts", "dedicated-test", "Exercises only word-identity migration fns"),
    ("apps/editor-ui/tests/legacy-state-adapter-u3.test.ts", "dedicated-test", "Tests dead legacy-state-adapter only"),
    ("apps/editor-ui/tests/legacy-adapter-masking-warn-u3.test.ts", "dedicated-test", "Tests dead legacy-state-adapter only"),
    ("apps/editor-ui/tests/legacy-adapter-snapshot-cost-u3.test.ts", "dedicated-test", "Tests dead legacy-state-adapter only"),
    ("apps/editor-ui/tests/native-scopes-contract.test.ts", "dedicated-test", "Tests dead native-scopes-client only"),
    ("apps/editor-ui/tests/compare-view-native-capability.test.ts", "dedicated-test", "Tests dead native-compare-capability only"),
]
REQUIRED_EDITS = [
    "rust/engine/Cargo.toml: remove member crates/octavius-audio-transit",
    "apps/desktop/src-tauri/Cargo.toml: remove octavius-audio-transit dep",
    "apps/desktop/src-tauri/src/commands/mod.rs: remove pub mod transit + pub(crate) use transit::*",
    "apps/desktop/src-tauri/src/app.rs: remove octavius_transit_bounce_check/live_devices/live_session_info registrations",
    "rust/export/Cargo.toml: remove members crates/bitstream, crates/h264enc, crates/h264-backend",
    "rust/export/crates/muxer/Cargo.toml + runtime/Cargo.toml: remove ner-h264-backend dep",
    "rust/export/crates/runtime/src/pipeline.rs: remove native encoder branch (use, request, backend, flush, mux)",
    "rust/export/crates/muxer/src/capabilities.rs: remove mod native + register_backends call",
    "rust/export/crates/muxer/src/lib.rs: remove mux_preencoded/mux_preencoded_with_audio_file/mux_preencoded_inner",
    "rust/export/crates/protocol/src/export_config.rs: remove native-h264 acceptance + NativeBackendNeedsMp4H264 variant; fix tests",
    "rust/export/crates/runtime/src/export_lifecycle_tests.rs: remove/rework native-h264 tests",
    "rust/export/crates/encoder/src/capability.rs: rename test fixture backend ner-h264enc -> test-backend",
    "rust/export/crates/effects/src/lib.rs: delete EffectDefinition/ParamRange/EffectRegistry + tests; keep blur, color_matrix",
    "apps/editor-ui/tests/browser-window-perception.test.ts: remove grouping import + section-1 grouping tests",
]
RETAINED_DEFERRED = [
    "effect-capability-manifest.ts + its test + display-name-independence baseline (needs baseline-regeneration decision)",
    "craft-media/craft-xml/craft-audio codecs (lib.rs surgery across 60k lines; Phase-3)",
    "octavius-core fonts_registry/families vs rows (991 vs 1178 faces discrepancy; product decision)",
    "TS data/fonts/*.ts -> JSON catalog (needs runtime verification)",
    "TS reducer mirror + facade bypasses (engine redesign, not a deletion)",
    "browser-agent subsystem (35 commands + mounts; product/trust decision)",
    "VCS schema tables + adapter diff/merge + Value-typed maps (redesign)",
]


def build(out):
    planned = {}
    for path, cat, reason in DIRS:
        for p in walk_files(os.path.join(REPO, path)):
            planned[rel(p)] = (cat, reason, path)
    for path, cat, reason in FILES:
        planned[path] = (cat, reason, path)
    missing = [t for t, _, _ in DIRS + FILES if not os.path.exists(os.path.join(REPO, t))]
    if missing:
        print("ABORT missing:", missing, file=sys.stderr)
        return 1
    with open(out, "w", encoding="utf-8") as f:
        for r in sorted(planned):
            cat, reason, top = planned[r]
            p = os.path.join(REPO, r)
            f.write(json.dumps({"path": r, "top_target": top, "category": cat, "reason": reason,
                                "size": os.path.getsize(p), "lines": count_lines(p), "sha256": sha256(p)}) + "\n")
    print(f"MANIFEST {out}: {len(planned)} files")
    for e in REQUIRED_EDITS:
        print("REQUIRED_EDIT:", e)
    for e in RETAINED_DEFERRED:
        print("RETAINED_DEFERRED:", e)
    return 0


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--build-manifest", action="store_true")
    ap.add_argument("--manifest", default=os.path.join(REPO, "tools/dead-code-removal/manifest-phase2.jsonl"))
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--confirm", default="")
    ap.add_argument("--quarantine", default=os.path.join(os.path.dirname(REPO), "Octavius-Quarantine", "deadcode-phase2"))
    ap.add_argument("--restore", default="")
    a = ap.parse_args()
    if a.restore:
        return cmd_restore(a.restore)
    if a.build_manifest:
        return build(a.manifest)
    entries = load_manifest(a.manifest)
    if not a.apply:
        from remove_dead_code import verify_all
        bad = verify_all(entries)
        print(f"DRY-RUN: {len(entries)} files, {sum(e['lines'] for e in entries)} lines, "
              f"{sum(e['size'] for e in entries)/1e6:.1f} MB; hash failures: {bad[:5] if bad else 'none'}")
        print(f"to apply: --apply --confirm MOVE-{len(entries)}-FILES")
        return 0
    return cmd_apply(a.manifest, a.quarantine, a.confirm)


if __name__ == "__main__":
    sys.exit(main())
