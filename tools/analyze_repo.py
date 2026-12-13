#!/usr/bin/env python3
"""Octavius Studio Native — whole-repository deep analyzer (analysis tooling only).

Reads EVERY file in the repository (tracked + untracked, gitignore-respecting by
default; `--include-ignored` walks literally everything except .git/node_modules/
target), hashes it, scans every line, extracts symbols/imports/commands, builds
the crate graph, the TypeScript import graph (with cycle detection), the Tauri
command surface matrix (defined / registered / called), duplicate detection,
manifest + CI inventories, git evidence, and scores production readiness across
14 weighted dimensions — including a professional-parity benchmark against the
DaVinci Resolve and Premiere Pro subsystem standards (official product pages,
see BENCHMARK_SOURCES), mathematical/contract correctness evidence, functional
completeness of buttons/options, and efficiency/duplication/responsiveness
design — with an explicit P0/P1/P2 blocker list and a human-evaluation record
(HUMAN_EVALUATION) from source reading and live gate execution.

This is a development audit tool (like tools/inventory.py). It is NOT part of
the product runtime and adds zero product dependencies (Python stdlib only).

Honesty contract (project standard): a static scan proves presence of code,
tests, gates and wiring evidence — it does not prove behavior. Scores produced
here are therefore an UPPER BOUND on readiness until execution evidence exists.
Use --run-checks to also execute the fast repo gates (bridge-wiring gate,
its negative tests, historical-instruction guard, VCS line-limit checker) and
record their real exit codes in the report. Full cargo/ptest suites are never
run implicitly; they are too slow and too stateful for an analyzer pass.

Usage (from repo root):
    python tools/analyze_repo.py                 # static deep scan -> analysis-output/
    python tools/analyze_repo.py --run-checks    # + execute fast gates
    python tools/analyze_repo.py --fail-under 70 # exit 1 if overall readiness < 70

Outputs (default dir <root>/analysis-output/):
    REPORT.md    human deep-analysis report (subsystems, relationships, readiness)
    report.json  full machine-readable evidence (per-file records included)
    files.csv    one row per scanned file

Exit codes: 0 = analysis completed; 1 = --fail-under threshold not met;
2 = fatal error (bad root, no files found).
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import re
import subprocess
import sys
import time
import tomllib
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from pathlib import Path

# --------------------------------------------------------------------------
# Constants / taxonomy
# --------------------------------------------------------------------------

HARD_SKIP_DIRS = {".git", "node_modules", "target", "__pycache__", ".turbo", ".next"}
BINARY_EXTS = {
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".bmp", ".tiff",
    ".mp3", ".wav", ".flac", ".ogg", ".mp4", ".mov", ".mkv", ".webm",
    ".zip", ".gz", ".7z", ".rar", ".pdf", ".docx", ".xlsx", ".pptx",
    ".ttf", ".otf", ".woff", ".woff2", ".eot", ".dll", ".exe", ".so", ".dylib",
    ".pdb", ".bin", ".dat", ".wasm", ".crate", ".rhtml",
}
TEXT_LANG_BY_EXT = {
    ".rs": "rust", ".ts": "typescript", ".tsx": "typescript", ".js": "javascript",
    ".jsx": "javascript", ".mjs": "javascript", ".cjs": "javascript",
    ".py": "python", ".md": "markdown", ".json": "json", ".toml": "toml",
    ".yaml": "yaml", ".yml": "yaml", ".css": "css", ".scss": "css",
    ".html": "html", ".c": "c", ".h": "c", ".cpp": "cpp", ".cc": "cpp",
    ".hpp": "cpp", ".wgsl": "wgsl", ".ps1": "powershell", ".sh": "shell",
    ".bat": "shell", ".xhtml": "html", ".xml": "xml", ".txt": "text",
    ".lock": "lockfile", ".transit": "transit", ".f32": "data", ".gitignore": "text",
    ".gitattributes": "text",
}
# Prefix rules evaluated top-down; first match wins. (subsystem, plane, vendored, generated)
SUBSYSTEM_RULES: list[tuple[str, str, str, bool, bool]] = [
    ("rust/engine/vendor/", "engine:vendored-transit", "engine", True, False),
    ("rust/engine/crates/", "engine:{crate}", "engine", False, False),
    ("rust/engine/", "engine:other", "engine", False, False),
    ("rust/export/crates/", "export:{crate}", "export", False, False),
    ("rust/export/tests/", "export:tests", "export", False, False),
    ("rust/export/", "export:other", "export", False, False),
    ("apps/editor-ui/", "web:editor-ui", "web", False, False),
    ("apps/desktop/", "shell:tauri", "shell", False, False),
    ("apps/native-gpui/", "app:native-gpui", "shell", False, False),
    ("connector/", "sidecar:connector", "sidecars", False, False),
    ("power-word-detection/", "sidecar:captions", "sidecars", False, False),
    ("native/", "native:cef-host", "native", False, False),
    ("specs/", "specs", "specs", False, False),
    ("verify/", "verify:gates", "verification", False, False),
    ("docs/", "docs", "docs", False, False),
    ("packaging/", "packaging", "release", False, False),
    (".github/", "ci:workflows", "ci", False, False),
    ("tools/", "tooling:tools", "tooling", False, False),
    ("scripts/", "tooling:scripts", "tooling", False, False),
    ("dev/", "tooling:dev", "tooling", False, False),
    ("filmcraft-main/", "donor:filmcraft", "reference", False, False),
    ("Trimora_v2/", "donor:trimora", "reference", False, False),
    ("graft/", "reference:graft", "reference", False, False),
    ("dist/", "generated:dist", "generated", False, True),
]
PLANE_OF_ROOT_FILE = "root"

LINE_LIMIT_OK = 320      # project rule: 1-320 compliant
LINE_LIMIT_WARN = 400    # 321-400 warning; >400 not permitted without exception
MAX_TEXT_BYTES = 8 * 1024 * 1024   # line-scan cap; larger text files hashed+counted only

# Architecture-evidence patterns: presence counts prove (or refute) wiring claims.
ARCH_PATTERNS: dict[str, re.Pattern[str]] = {
    "validate_publication_gate": re.compile(r"validate_publication_gate"),
    "write_candidate": re.compile(r"write_candidate"),
    "save_candidate_version": re.compile(r"save_candidate_version"),
    "find_unique_merge_base": re.compile(r"find_unique_merge_base"),
    "unwrap_or_ours_fallback": re.compile(r"unwrap_or\(\s*(our_head|ours|our\b)"),
    "three_way_merge": re.compile(r"three_way_merge"),
    "impl_unsupported_capability": re.compile(r"UnsupportedCapability"),
    "sha256_verify": re.compile(r"sha256|Sha256|verify.*hash|hash.*verif", re.I),
    "fsync_atomic": re.compile(r"fsync|sync_all|rename\("),
    "crash_test_ref": re.compile(r"subprocess_crash|process_crash|kill.*child|Child.*kill", re.I),
    "direct_dispatch_ts": re.compile(r"engineStore\.dispatch\(|store\.dispatch\("),
    "invoke_tauri": re.compile(r"\binvoke\s*(?:<[^>]*>)?\s*\("),
    "preview_native_only": re.compile(r"PREVIEW_DEFAULT|NativeOnly|PROOF_RECORDED"),
    "vcs_enabled_const": re.compile(r"VCS_ENABLED\s*:\s*bool\s*=\s*(true|false)"),
}
# Professional-parity feature probes. Each entry: name, Octavius area, the
# Resolve/Premiere professional standard it maps to, whether it is table-stakes
# (critical), a cheap lowercase trigger substring, and the evidence regex.
# Verdicts: PRESENT >=3 hits in own non-test source, PARTIAL 1-2, ABSENT 0.
# Sources fetched for this baseline (see BENCHMARK_SOURCES below).
def _fp(name: str, area: str, standard: str, critical: bool, trigger: str, pattern: str) -> dict:
    return {"name": name, "area": area, "standard": standard, "critical": critical,
            "trigger": trigger, "regex": re.compile(pattern, re.I)}


FEATURE_PROBES: list[dict] = [
    _fp("multicam_editing", "timeline", "Premiere multicam sources + Resolve multicam viewer/cut", True, "multicam", r"multicam|multi[-_ ]cam"),
    _fp("nested_sequences", "timeline", "Premiere nested sequences; Resolve compound clips", True, "nest", r"nested sequence|compound clip|sequence[^.]{0,30}nest|nest[^.]{0,30}sequence"),
    _fp("timeline_markers", "timeline", "Premiere markers (clip/sequence, chapters); Resolve markers", False, "marker", r"\bmarkers?\b"),
    _fp("magnetic_snapping", "timeline", "Premiere snapping; Resolve snap to playhead/clips", False, "snap", r"\bsnapping\b|magnetic|snap_to|snap[-_ ]engine"),
    _fp("ripple_roll_extend_trims", "timeline", "Premiere ripple/roll/slip/slide/extend trims; Resolve trim modes", True, "ripple", r"ripple|roll edit|slip edit|slide edit|extend edit"),
    _fp("bezier_keyframes", "timeline/fx", "Premiere/Risolve keyframe interpolation with Bezier handles", False, "bezier", r"bezier"),
    _fp("pro_scopes", "color", "Resolve HDR scopes (ST2084/HLG nit scales, waveform/parade/vectorscope); Premiere Lumetri scopes", True, "scope", r"vectorscope|waveform monitor|rgb parade|yuv parade|\bscopes?\b[^.]{0,40}(waveform|rgb|yuv|histogram|ire)"),
    _fp("hdr_grading", "color", "Resolve Dolby Vision/HDR10+ grading; Premiere HDR wheels/scopes", True, "hdr", r"dolby vision|hdr10|st\.?2084|\bhlg\b|\bpq\b|hdr grading|nits?\b"),
    _fp("color_wheels_warper", "color", "Resolve Color Warper + lift/gamma/gain wheels; Premiere Lumetri wheels/HSL curves", False, "wheel", r"color warper|colour warper|lift.*gamma.*gain|color wheel|colour wheel"),
    _fp("lut_pipeline", "color", "Resolve LUTs/DCTL GPU color transforms; Premiere LUTs via Lumetri", False, "lut", r"\blut\b|dctl|3d ?lut"),
    _fp("node_grading", "color", "Resolve node-based grading (serial/parallel/layer nodes)", True, "node", r"node graph|serial node|parallel node|layer node|grading node"),
    _fp("noise_reduction", "color/fx", "Resolve temporal+AI spatial noise reduction (Studio); Premiere Lumetri denoise", False, "noise", r"noise ?reduction|denoise"),
    _fp("loudness_metering", "audio", "Resolve Fairlight loudness meters (LUFS/true-peak); Premiere loudness radar", True, "loud", r"lufs|loudness|true[- ]?peak"),
    _fp("immersive_audio", "audio", "Resolve Fairlight Dolby Atmos 5.1.2-9.1.6, ADM/IAB; Premiere 5.1 mixing", False, "atmos", r"atmos|ambison|immersive audio|5\.1|7\.1"),
    _fp("voice_isolation", "audio", "Resolve AI voice isolation/dialogue separator; Premiere Enhance Speech", True, "voice", r"voice isolation|dialogue separat|enhance speech|speech polish"),
    _fp("pro_audio_mixer", "audio", "Fairlight mixer (buses, automation, plug-ins per track); Premiere Track Mixer/Essential Sound", False, "mixer", r"\bmixer\b|channel strip|\bfader\b"),
    _fp("text_based_editing", "titles/captions", "Premiere Text-Based Editing (edit by transcript); Resolve transcribe/edit by text", True, "transcript", r"text[- ]based edit|edit by transcript|transcript[- ]based"),
    _fp("speech_to_text", "titles/captions", "Premiere Speech to Text; Resolve AI transcription/subtitles", True, "whisper", r"speech[- ]to[- ]text|\bwhisper\b|transcri(be|ption|bing)"),
    _fp("caption_formats", "titles/captions", "Premiere caption tracks (SRT/WebVTT/embedded); Resolve subtitle tracks + delivery", False, "caption", r"\bsrt\b|webvtt|subtitle|caption"),
    _fp("mask_tracking", "fx/vfx", "Premiere auto mask & track subjects; Resolve Magic Mask object isolation/tracking", True, "mask", r"mask.*track|object track|magic mask|rotoscop"),
    _fp("effect_presets", "fx/vfx", "Premiere 100+ effects/transitions with presets; Resolve FX library (45+ Studio extras)", False, "preset", r"\bpresets?\b"),
    _fp("proxy_workflow", "media", "Premiere proxy workflow; Resolve optimized/proxy media", True, "proxy", r"proxy media|optimized media|\bproxies\b|proxy (attach|detach|toggle|generat)"),
    _fp("hardware_acceleration", "media", "Premiere Mercury Playback (Metal/CUDA acceleration); Resolve multi-GPU + HW H.264/H.265", True, "accel", r"hardware accel|nvenc|videotoolbox|quicksync|media ?engine|multi[- ]gpu"),
    _fp("pro_formats_raw", "media", "Resolve 10-bit pro formats, BRAW/RAW, IMF/DCP; Premiere ProRes/RAW camera formats", True, "prores", r"prores|braw|\braw\b|\bmxf\b|\bimf\b|\bdcp\b|xdcam|xavc"),
    _fp("interchange_edl_aaf_xml", "delivery", "Resolve/Premiere interchange: EDL, AAF, FCPXML, XMEML round-trips", True, "xmeml", r"xmeml|\bedl\b|\baaf\b|fcp ?xml|fcp7"),
    _fp("render_queue_presets", "delivery", "Resolve Deliver page presets; Premiere Media Encoder presets/watch folders", False, "preset", r"render queue|export preset|deliver page|encode"),
    _fp("collaboration_multiuser", "collaboration", "Resolve collaboration (bin locking, multi-user, Blackmagic Cloud); Premiere Team Projects/Productions", True, "collabor", r"collaborat|bin lock|team project|multi[- ]user"),
    _fp("autosave_recovery", "reliability", "Premiere autosave + project recovery; Resolve project backup/recovery, relink", True, "autosave", r"autosave|auto[- ]save|recovery snapshot|crash recovery|project journal|transaction journal"),
    _fp("ai_magic_mask_reframe", "ai", "Resolve Neural Engine: Magic Mask, Smart Reframe, Speed Warp optical flow, SuperScale, scene-cut detection, object removal; Premiere AI mask/reframe", True, "reframe", r"smart reframe|auto reframe|magic mask|scene[- ]cut|superscale|super ?scale|optical flow|object removal|speed warp"),
    _fp("generative_ai_clips", "ai", "Premiere generative clips (Firefly/Veo/Kling via AI partners)", False, "firefly", r"firefly|text[- ]to[- ]video|generat(e|ed|ing) (a )?clip|veo\b"),
    _fp("scripting_plugin_api", "ai/platform", "Resolve Python/Lua scripting + workflow/encoder plug-ins (JS APIs); Premiere UXP/ExtendScript extensibility", False, "scripting", r"scripting api|developer api|plugin sdk|workflow plug-?in|encoder plug-?in"),
    _fp("hardware_panels", "platform", "Resolve color/editor/Fairlight control surfaces; Premiere panel workflows", False, "panel", r"control surface|color panel|speed editor|fader panel"),
]
BENCHMARK_SOURCES = [
    "https://www.blackmagicdesign.com/products/davinciresolve/studio — Resolve Studio: 120fps/32K, multi-GPU, "
    "Neural Engine (Magic Mask, SuperScale, Speed Warp, Smart Reframe, object removal, scene-cut), HDR scopes "
    "ST2084/HLG, Dolby Vision/HDR10+, DCTL, Fairlight immersive Atmos/ADM-IAB, voice isolation, collaboration, "
    "IMF/DCP delivery, Python/Lua scripting + workflow plug-ins (fetched this session).",
    "https://www.blackmagicdesign.com/products/davinciresolve/{cut,edit,color,fusion,fairlight,collaboration} — "
    "page structure (Media/Cut/Edit/Fusion/Color/Fairlight/Deliver) and node grading (URLs confirmed in page nav).",
    "https://www.adobe.com/products/premiere.html — Premiere: Text-Based Editing, 1-click mask & track, AI audio, "
    "100+ effects/transitions presets, animated titles/captions templates (20+ language caption translation), "
    "Lumetri-class color, AI media organization + generative clips (fetched this session; helpx.adobe.com returned 403).",
    "https://www.blackmagicdesign.com/products/davinciresolve/color — node-based grading, 32-bit processing, "
    "primary wheels/bars/log controls, auto balance/match (fetched via Firecrawl this session).",
    "https://www.blackmagicdesign.com/products/davinciresolve/fairlight — 1000+ tracks, live-during-playback "
    "focus-mode editing, per-clip EQ/pan/pitch, full automation, mastering to immersive formats (Firecrawl).",
    "https://www.blackmagicdesign.com/products/davinciresolve/collaboration — Blackmagic Cloud simultaneous "
    "multi-user same-timeline work, accept-changes review, timeline compare/merge (Firecrawl).",
    "https://www.blackmagicdesign.com/products/davinciresolve/edit — three-point editing, automatic trim cursor, "
    "insert/overwrite/replace/fit/append/ripple-overwrite, swap/shuffle, split edits, tape-style scrubbing (Firecrawl).",
]
# Human semantic evaluation performed by reading source and executing gates this
# session (evidence lines below). Pattern counts support these notes; they do
# not replace them. Keep each note <= ~45 words and tied to file:line evidence.
HUMAN_EVALUATION: list[str] = [
    "Bridge gate executed live: FAIL with exactly 3 allowlist problems (octavius_audio_session_prep_stats at native-audio-transport.ts:498, octavius_preview_fetched at webgpu-preview-canvas.tsx:412, octavius_record_timeline_metric at upload-store.ts:75). All three ARE registered in app.rs (lines 145/173/235); gate recounts 261 defined = 261 registered. Verdict: governance drift, not runtime breakage. This analyzer counts 252 defined (misses some macro/pub patterns); trust the gate's 261 for surface parity.",
    "Easing math verified by reading both implementations: TS applyTransitionEasing (transitions/easing.ts:59-81) and Rust apply_easing (transition_eval.rs:857-874) are formula-identical for all six easings including spring 1-cos(2.5*pi*t)*exp(-4t) and unknown-easing linear fallthrough. One asymmetry: TS clamps t to [0,1] and maps non-finite to 0; Rust does not clamp inside apply_easing. Divergence risk exists only for out-of-range t.",
    "Softness conversion happens once at the snapshot boundary (SOFTNESS_BAND_SCALE=0.15, transition_eval.rs:846-855), a deliberate fix for a documented 666x double-conversion bug. Correct contract placement.",
    "Responsiveness is engineered: RAF-throttled pointer/seek/drag paths with synchronous commit of exact press/release positions (ruler.tsx:311,335; playhead.tsx:291), horizontal viewport virtualization for large timelines (timeline-tracks-layer.tsx:122), trailing debounce for zoom geometry, gesture batching at ~60/s. Movement is throttled by design; commits land exact. This matches the Resolve automatic-trim-cursor immediacy principle.",
    "Dead-button hunt: literal no-op onClick handlers in current source appear only in comments describing a previously fixed silent no-op (media-toolbar.tsx:448, snapshot-capture.ts:11). No live () => {} handlers found. Buttons route through the dispatch facade or typed command builders.",
    "TypeScript typecheck executed live on the dirty tree: PASS (tsc --noEmit, exit 0). TS wiring is type-sound at HEAD plus WIP.",
    "Preview policy is honest but incomplete: PREVIEW_DEFAULT=NativeOnly with PROOF_RECORDED=false (preview_default.rs:86,94), guarded by a test that fails any false authority claim. Native preview ships without the GATE 2 parity proof recorded.",
    "VCS verdict: library PASS (candidate pipeline, publication gate, unique merge base, subprocess crash tests; 216 gate refs). Shell integration FAIL: zero shell callers of write_candidate/save_candidate_version. The feature must not be claimed production-integrated.",
    "Against Resolve/Fairlight (1000+ tracks, live-during-playback automation) and Premiere (text-based editing, Enhance Speech, Team Projects), Octavius exceeds typical NLE autosave depth on crash-safety/versioning (content-addressed DAG, transaction journal, subprocess crash tests) while missing the collaboration and transcript-editing systems entirely.",
]
ARCH_TRIGGERS = {
    "validate_publication_gate": "validate", "write_candidate": "write_candidate",
    "save_candidate_version": "save_candidate", "find_unique_merge_base": "merge_base",
    "unwrap_or_ours_fallback": "unwrap_or", "three_way_merge": "three_way",
    "impl_unsupported_capability": "unsupportedcapability", "sha256_verify": "sha256",
    "fsync_atomic": "fsync", "crash_test_ref": "crash",
    "direct_dispatch_ts": "dispatch", "invoke_tauri": "invoke",
    "preview_native_only": "preview", "vcs_enabled_const": "vcs_enabled",
}
SECRET_KINDS: list[tuple[str, re.Pattern[str]]] = [
    ("api_key_assignment", re.compile(r"(api[_-]?key|apikey|secret|password|passwd|access[_-]?token|auth[_-]?token)\s*[:=]\s*[\"'][^\"'\s]{8,}[\"']", re.I)),
    ("aws_key", re.compile(r"AKIA[0-9A-Z]{16}")),
    ("github_token", re.compile(r"gh[pousr]_[A-Za-z0-9]{20,}")),
    ("openai_style_key", re.compile(r"\bsk-[A-Za-z0-9_-]{20,}")),
    ("private_key_block", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
]
MD_LINK_RE = re.compile(r"\[[^\]]*\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
TS_IMPORT_RE = re.compile(
    r"^\s*(?:import|export)\s+(?:type\s+)?(?:[^'\"]*?\s+from\s+)?['\"]([^'\"]+)['\"]"
    r"|^\s*import\s*\(\s*['\"]([^'\"]+)['\"]\s*\)"
    r"|require\(\s*['\"]([^'\"]+)['\"]\s*\)", re.M)
RUST_MOD_RE = re.compile(r"^\s*(?:pub\s+)?mod\s+([A-Za-z0-9_]+)\s*;")
RUST_USE_RE = re.compile(r"^\s*(?:pub\s+)?use\s+([A-Za-z0-9_:]+)")
PY_IMPORT_RE = re.compile(r"^\s*(?:from\s+([A-Za-z0-9_.]+)|import\s+([A-Za-z0-9_.]+))")
TAURI_DEF_RE = re.compile(
    r"#\[tauri::command[^\]]*\]\s*(?:#\[[^\]]*\]\s*)*"
    r"(?:pub(?:\s*\([^)]*\))?\s*)?(?:async\s+)?fn\s+([A-Za-z0-9_]+)")
SELF_REL = "tools/analyze_repo.py"  # the analyzer must not evidence its own probes/secrets
TAURI_HANDLER_RE = re.compile(r"generate_handler!\s*\[(.*?)\]\s*[,\)]", re.S)
INVOKE_RE = re.compile(r"\binvoke\s*(?:<[^>]*>)?\s*\(\s*['\"]([A-Za-z0-9_:]+)['\"]")
TODO_RE = re.compile(r"\b(TODO|FIXME|HACK|XXX)\b")


# --------------------------------------------------------------------------
# Records
# --------------------------------------------------------------------------

@dataclass
class FileRec:
    path: str
    subsystem: str
    plane: str
    ext: str
    lang: str
    size: int
    sha256: str
    lines: int = 0
    blank: int = 0
    comment: int = 0
    code: int = 0
    max_line_len: int = 0
    long_lines: int = 0          # >240 chars
    tab_indented: int = 0
    trailing_ws: int = 0
    is_test: bool = False
    vendored: bool = False
    generated: bool = False
    binary: bool = False
    line_scanned: bool = False
    parse_error: str | None = None
    counts: Counter[str] = field(default_factory=Counter)
    symbols: Counter[str] = field(default_factory=Counter)
    imports: list[str] = field(default_factory=list)
    exports: list[str] = field(default_factory=list)
    arch_hits: Counter[str] = field(default_factory=Counter)
    secret_hits: list[list] = field(default_factory=list)   # [line_no, kind] — values never stored
    md_links_total: int = 0
    md_links_broken: int = 0
    md_broken_examples: list[str] = field(default_factory=list)
    tauri_defined: list[str] = field(default_factory=list)
    invokes: list[str] = field(default_factory=list)
    json_keys: int = -1
    toml_top_keys: int = -1

    @property
    def own_source(self) -> bool:
        return (not self.vendored and not self.generated and not self.binary
                and self.lang in {"rust", "typescript", "javascript", "python", "c", "cpp"})

    def to_json(self) -> dict:
        d = dict(self.__dict__)
        d["counts"] = dict(self.counts)
        d["symbols"] = dict(self.symbols)
        d["arch_hits"] = dict(self.arch_hits)
        return d


@dataclass
class Blocker:
    severity: str   # P0 | P1 | P2
    dimension: str
    subsystem: str
    title: str
    evidence: str
    effort: str     # S | M | L

    def to_json(self) -> dict:
        return dict(self.__dict__)


@dataclass
class Dimension:
    key: str
    title: str
    weight: float
    score: float        # 0..100
    evidence: dict
    blockers: list[Blocker] = field(default_factory=list)

    @property
    def grade(self) -> str:
        s = self.score
        return ("A" if s >= 90 else "B" if s >= 75 else "C" if s >= 60
                else "D" if s >= 40 else "F")


def grade_of(score: float) -> str:
    return Dimension("", "", 0, score, {}).grade


# --------------------------------------------------------------------------
# Discovery
# --------------------------------------------------------------------------

def discover_files(root: Path, include_ignored: bool, code_only: bool = False) -> tuple[list[str], dict]:
    """Return sorted relative POSIX paths. Git-aware by default."""
    info: dict = {"mode": "git ls-files (cached + others, standard excludes)"}

    def _excluded(rel: str) -> bool:
        if rel.startswith("analysis-output/"):
            return True
        if code_only and (rel.startswith("docs/") or rel.lower().endswith((".md", ".markdown", ".rst"))):
            return True
        return False

    if code_only:
        info["mode"] += " + --code-only (documentation excluded)"
    if include_ignored:
        info["mode"] = "filesystem walk (--include-ignored; .git/node_modules/target/__pycache__/.turbo/.next still skipped)"
        out: list[str] = []
        for dirpath, dirnames, filenames in root.walk() if hasattr(root, "walk") else _walk(root):
            dirnames[:] = sorted(d for d in dirnames if d not in HARD_SKIP_DIRS)
            for fn in sorted(filenames):
                p = Path(dirpath) / fn
                out.append(p.relative_to(root).as_posix())
        return sorted(p for p in out if not _excluded(p)), info
    r = subprocess.run(["git", "-C", str(root), "ls-files", "--cached", "--others",
                        "--exclude-standard", "-z"],
                       capture_output=True, timeout=180)
    if r.returncode == 0 and r.stdout:
        files = [p for p in r.stdout.decode("utf-8", "replace").split("\0") if p]
        return sorted(p for p in files if not _excluded(p)), info
    info["mode"] = "filesystem walk (git unavailable)"
    out2: list[str] = []
    for dirpath, dirnames, filenames in _walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in HARD_SKIP_DIRS)
        for fn in sorted(filenames):
            out2.append((Path(dirpath) / fn).relative_to(root).as_posix())
    return sorted(out2), info


def _walk(root: Path):
    import os
    for dirpath, dirnames, filenames in os.walk(root):
        yield dirpath, dirnames, filenames


def classify_subsystem(rel: str) -> tuple[str, str, bool, bool]:
    parts = rel.split("/")
    for prefix, template, plane, vendored, generated in SUBSYSTEM_RULES:
        if rel.startswith(prefix):
            sub = template
            if "{crate}" in sub:
                # rust/engine/crates/<crate>/... or rust/export/crates/<crate>/...
                idx = parts.index("crates")
                crate = parts[idx + 1] if len(parts) > idx + 1 else "?"
                sub = sub.replace("{crate}", crate)
            return sub, plane, vendored, generated
    if "/" not in rel:
        return "root", PLANE_OF_ROOT_FILE, False, False
    return f"other:{parts[0]}", PLANE_OF_ROOT_FILE, False, False


def is_test_path(rel: str, lang: str) -> bool:
    low = rel.lower()
    base = low.rsplit("/", 1)[-1]
    if "/tests/" in low or "/test/" in low or "/__tests__/" in low:
        return True
    if re.search(r"\.(test|spec)\.(ts|tsx|js|jsx|mjs|cjs)$", base):
        return True
    if re.match(r"test_.*\.py$", base) or base.endswith("_test.py"):
        return True
    if base.endswith("_test.rs") or base.startswith("test_"):
        return True
    if "fixture" in low or "golden" in low:
        return True
    return False


# --------------------------------------------------------------------------
# Per-file deep scan (every line)
# --------------------------------------------------------------------------

def comment_prefixes(lang: str) -> tuple[str, ...]:
    if lang in {"rust", "typescript", "javascript", "c", "cpp", "wgsl"}:
        return ("//", "/*", "*")
    if lang == "python":
        return ("#", '"""', "'''")
    if lang == "toml":
        return ("#",)
    if lang == "css":
        return ("/*", "*")
    if lang == "markdown":
        return ("<!--",)
    if lang in {"powershell", "shell"}:
        return ("#",)
    return ()


def scan_file(root: Path, rel: str) -> FileRec:
    sub, plane, vendored, generated = classify_subsystem(rel)
    ext = ("." + rel.rsplit(".", 1)[-1].lower()) if "." in rel.rsplit("/", 1)[-1] else ""
    if rel.rsplit("/", 1)[-1] in {".gitignore", ".gitattributes", ".ignore"}:
        ext = "." + rel.rsplit("/", 1)[-1].lstrip(".")
    lang = TEXT_LANG_BY_EXT.get(ext, "")
    if rel.endswith(("Dockerfile",)) or rel.rsplit("/", 1)[-1] == "Dockerfile":
        lang = "dockerfile"
    abspath = root / rel
    try:
        data = abspath.read_bytes()
    except OSError as e:
        rec = FileRec(rel, sub, plane, ext, lang, 0, "", is_test=is_test_path(rel, lang),
                      vendored=vendored, generated=generated, parse_error=f"unreadable: {e}")
        return rec
    sha = hashlib.sha256(data).hexdigest()
    is_bin = ext in BINARY_EXTS or b"\x00" in data[:8192]
    rec = FileRec(rel, sub, plane, ext, lang, len(data), sha,
                  is_test=is_test_path(rel, lang), vendored=vendored,
                  generated=generated, binary=is_bin)
    if is_bin or not lang or len(data) > MAX_TEXT_BYTES:
        if not is_bin and lang and len(data) > MAX_TEXT_BYTES:
            rec.parse_error = f"text file >{MAX_TEXT_BYTES//1024//1024}MiB line-scan cap (hashed + sized only)"
        return rec

    text = data.decode("utf-8", "replace")
    rec.line_scanned = True
    lines = text.splitlines()
    rec.lines = len(lines)
    cps = comment_prefixes(lang)
    is_rust = lang == "rust"
    is_ts = lang in {"typescript", "javascript"}
    lowcache: dict[int, str] = {}

    def low(i: int) -> str:
        v = lowcache.get(i)
        if v is None:
            v = lines[i].lower()
            lowcache[i] = v
        return v

    last_test_marker = -10 ** 9
    for idx, line in enumerate(lines):
        n = idx + 1
        stripped = line.strip()
        if not stripped:
            rec.blank += 1
            continue
        if line[:1] == "\t" or line.startswith("    "):
            pass
        if stripped.startswith("\t"):
            rec.tab_indented += 1
        if line != line.rstrip() and stripped:
            rec.trailing_ws += 1
        ll = len(line)
        if ll > rec.max_line_len:
            rec.max_line_len = ll
        if ll > 240:
            rec.long_lines += 1
        if cps and stripped.startswith(cps):
            rec.comment += 1
        else:
            rec.code += 1
        lo = low(idx)
        if "#[test]" in lo or "#[tokio::test" in lo or "cfg(test" in lo or "mod tests" in lo:
            last_test_marker = n

        # --- universal debt / risk markers (substring-first, then regex) ---
        if "todo" in lo or "fixme" in lo or "hack" in lo or "xxx" in lo:
            for m in TODO_RE.finditer(line):
                rec.counts[f"marker_{m.group(1).lower()}"] += 1
        if ("api_key" in lo or "apikey" in lo or "secret" in lo or "password" in lo
                or "passwd" in lo or "token" in lo or "akia" in lo or "ghp_" in lo
                or "sk-" in lo or "private key" in lo):
            for kind, rx in SECRET_KINDS:
                if rx.search(line):
                    test_ctx = rec.is_test or rel == SELF_REL or (n - last_test_marker <= 60) or any(
                        w in lo for w in ("assert", "redact", "seed_", "fake", "dummy", "mock", "example", "sample"))
                    k2 = kind + "@testctx" if test_ctx else kind
                    rec.secret_hits.append([n, k2])
                    rec.counts[f"secret_{k2}"] += 1
                    break

        if "cache" in lo:
            rec.counts["cache_mention"] += 1

        # --- architecture evidence (substring pre-check then regex) ---
        for name, rx in ARCH_PATTERNS.items():
            if ARCH_TRIGGERS.get(name, name) in lo and rx.search(line):
                rec.arch_hits[name] += 1
        # --- professional-parity feature probes (Resolve/Premiere baseline) ---
        if rel != SELF_REL:
            for probe in FEATURE_PROBES:
                if probe["trigger"] in lo and probe["regex"].search(line):
                    rec.arch_hits[f"feat:{probe['name']}"] += 1

        # --- language specific ---
        if is_rust:
            s = stripped
            if "pub fn " in line or s.startswith("fn ") or s.startswith("async fn ") or "pub async fn" in line:
                rec.symbols["fn"] += 1
            if "pub struct " in line:
                rec.symbols["pub_struct"] += 1
            if "pub enum " in line:
                rec.symbols["pub_enum"] += 1
            if "pub trait " in line:
                rec.symbols["pub_trait"] += 1
            if "impl " in s[:12] or s.startswith("impl"):
                rec.symbols["impl_block"] += 1
            if "#[test]" in line or "#[tokio::test" in line:
                rec.symbols["rust_test_fn"] += 1
            if ".unwrap()" in line:
                rec.counts["unwrap"] += 1
            if ".expect(" in line:
                rec.counts["expect"] += 1
            if "panic!(" in line:
                rec.counts["panic"] += 1
            if "todo!(" in line:
                rec.counts["todo_macro"] += 1
            if "unimplemented!(" in line:
                rec.counts["unimplemented_macro"] += 1
            if "unsafe" in line and ("{" in line or "fn" in line):
                rec.counts["unsafe"] += 1
            if "dbg!(" in line:
                rec.counts["dbg"] += 1
            if ".clone()" in line:
                rec.counts["clone"] += 1
            if stripped.startswith("let _ =") or "let _=" in line:
                rec.counts["let_underscore"] += 1
            if ".ok()" in line:
                rec.counts["ok_discard"] += 1
            if "timebase" in lo:
                rec.counts["timebase_mention"] += 1
            if "allow(dead_code)" in line:
                rec.counts["allow_dead_code"] += 1
            if s.startswith("mod ") or "mod " in s[:8]:
                m = RUST_MOD_RE.match(line)
                if m:
                    rec.imports.append(f"mod:{m.group(1)}")
            if stripped.startswith("use "):
                m = RUST_USE_RE.match(line)
                if m:
                    rec.imports.append(m.group(1))
            if "#[tauri::command" in line:
                rec.counts["tauri_command_attr"] += 1
        elif is_ts:
            if stripped.startswith(("import ", "import(", "export ", "require(")) or " from '" in line or ' from "' in line:
                for m in TS_IMPORT_RE.finditer(line):
                    spec = next((g for g in m.groups() if g), None)
                    if spec:
                        rec.imports.append(spec)
                        if len(rec.imports) > 400:
                            rec.imports = rec.imports[:400]
            if "export function" in line or "export const" in line or "export class" in line or "export interface" in line:
                rec.symbols["export"] += 1
            if "export default" in line:
                rec.symbols["export_default"] += 1
            if re.search(r"\bfunction\s+[A-Za-z_$]", line):
                rec.symbols["function"] += 1
            if re.search(r"\binterface\s+[A-Za-z_$]", line):
                rec.symbols["interface"] += 1
            if re.search(r"\btype\s+[A-Za-z_$][A-Za-z0-9_$]*\s*=", line):
                rec.symbols["type_alias"] += 1
            if ": any" in line or "as any" in line or "<any>" in line or "any[]" in line:
                rec.counts["any"] += line.count("any")
            if "@ts-ignore" in line or "@ts-expect-error" in line or "@ts-nocheck" in line:
                rec.counts["ts_suppress"] += 1
            if "console.log(" in line:
                rec.counts["console_log"] += 1
            if "console.warn(" in line:
                rec.counts["console_warn"] += 1
            if "console.error(" in line:
                rec.counts["console_error"] += 1
            if re.search(r"\bdebugger\b", line):
                rec.counts["debugger"] += 1
            if "<button" in line:
                rec.counts["button_open"] += 1
            if "onClick" in line:
                rec.counts["onclick_mention"] += 1
            if re.search(r"onClick=\{\(\) => \{\}\}|onClick=\{undefined\}|onClick=\{\(\) => undefined\}", line):
                rec.counts["noop_handler"] += 1
            if re.search(r"catch\s*(\([^)]*\))?\s*\{\s*\}", line):
                rec.counts["catch_empty"] += 1
            if "JSON.parse(" in line:
                rec.counts["json_parse"] += 1
            if "JSON.stringify(" in line:
                rec.counts["json_stringify"] += 1
            if "requestAnimationFrame" in line:
                rec.counts["raf"] += 1
            if "debounce" in lo or "throttle" in lo:
                rec.counts["throttle_mention"] += 1
            if "batch" in lo:
                rec.counts["batch_mention"] += 1
            if re.search(r"\b(describe|it|test)\s*\(", line):
                rec.symbols["ts_test_call"] += 1
            if "fetch(" in line:
                rec.counts["fetch"] += 1
            if ".innerHTML" in line or "dangerouslySetInnerHTML" in line:
                rec.counts["inner_html"] += 1
            if "eval(" in line or "new Function(" in line:
                rec.counts["eval"] += 1
            for m in INVOKE_RE.finditer(line):
                rec.invokes.append(m.group(1))
        elif lang == "python":
            if stripped.startswith(("def ", "async def ")):
                rec.symbols["function"] += 1
            if stripped.startswith("class "):
                rec.symbols["class"] += 1
            if stripped.startswith(("import ", "from ")):
                m = PY_IMPORT_RE.match(line.strip())
                if m:
                    rec.imports.append(m.group(1) or m.group(2) or "")
            if "print(" in stripped and not stripped.startswith("#"):
                rec.counts["print"] += 1

    # --- whole-file passes ---
    if is_rust:
        for m in TAURI_DEF_RE.finditer(text):
            rec.tauri_defined.append(m.group(1))
    if lang == "json":
        try:
            obj = json.loads(text)
            def count_keys(o):
                if isinstance(o, dict):
                    return len(o) + sum(count_keys(v) for v in o.values())
                if isinstance(o, list):
                    return sum(count_keys(v) for v in o)
                return 0
            rec.json_keys = count_keys(obj)
        except Exception as e:  # noqa: BLE001 - record, don't die
            rec.parse_error = f"JSON parse error: {str(e)[:160]}"
    if lang == "toml":
        try:
            obj = tomllib.loads(text)
            rec.toml_top_keys = len(obj)
        except Exception as e:  # noqa: BLE001
            rec.parse_error = f"TOML parse error: {str(e)[:160]}"
    if lang == "markdown":
        for m in MD_LINK_RE.finditer(text):
            target = m.group(1)
            if target.startswith(("http://", "https://", "mailto:", "#", "data:")):
                continue
            rec.md_links_total += 1
            t = target.split("#")[0]
            if not t:
                continue
            cand = (abspath.parent / t)
            if not cand.exists():
                rec.md_links_broken += 1
                if len(rec.md_broken_examples) < 5:
                    rec.md_broken_examples.append(target)
        for m in re.finditer(r"^#{1,6}\s", text, re.M):
            rec.symbols["heading"] += 1
    # handler registration list (app.rs macro body may contain #[cfg(...)] attrs with brackets)
    if "generate_handler!" in text:
        for hm in re.finditer(r"generate_handler!\s*\[", text):
            start = hm.end() - 1
            depth = 0
            j = start
            while j < len(text):
                ch = text[j]
                if ch == "[":
                    depth += 1
                elif ch == "]":
                    depth -= 1
                    if depth == 0:
                        break
                j += 1
            body = re.sub(r"#\[[^\]]*\]", " ", text[start + 1:j])
            for nm in re.findall(r"([A-Za-z_][A-Za-z0-9_:]*)\s*(?=,|\s*$)", body):
                tail = nm.rsplit("::", 1)[-1]
                if tail and tail not in ("cfg", "test", "not", "generate_handler"):
                    rec.counts[f"handler_registered:{tail}"] += 1
    if rec.imports and len(rec.imports) > 400:
        rec.imports = rec.imports[:400]
    return rec


# --------------------------------------------------------------------------
# Cargo workspace / crate graph
# --------------------------------------------------------------------------

def parse_cargo_graph(root: Path, rel_paths: set[str]) -> dict:
    cargo_files = sorted(p for p in rel_paths if p.endswith("Cargo.toml"))
    crates: dict[str, dict] = {}
    workspaces: list[dict] = []
    parse_errors: list[str] = []
    for rel in cargo_files:
        try:
            obj = tomllib.loads((root / rel).read_text(encoding="utf-8", errors="replace"))
        except Exception as e:  # noqa: BLE001
            parse_errors.append(f"{rel}: {str(e)[:140]}")
            continue
        pkg = obj.get("package", {}) if isinstance(obj.get("package"), dict) else {}
        ws = obj.get("workspace", {}) if isinstance(obj.get("workspace"), dict) else {}
        deps_raw = {}
        for section in ("dependencies", "dev-dependencies", "build-dependencies"):
            d = obj.get(section, {})
            if isinstance(d, dict):
                deps_raw.update(d)
        edges: list[dict] = []
        for dep_name, dep_val in deps_raw.items():
            if isinstance(dep_val, dict):
                path_dep = dep_val.get("path")
                ver = str(dep_val.get("version", "")) if dep_val.get("version") else ""
                edges.append({"name": dep_name, "path": path_dep, "version": ver,
                              "git": dep_val.get("git")})
            elif isinstance(dep_val, str):
                edges.append({"name": dep_name, "path": None, "version": dep_val, "git": None})
        entry = {
            "manifest": rel,
            "name": pkg.get("name") or ws.get("name") or Path(rel).parent.name,
            "version": (pkg.get("version") if isinstance(pkg.get("version"), str)
                        else ("workspace" if isinstance(pkg.get("version"), dict) else "")),
            "license": pkg.get("license") or "",
            "edition": pkg.get("edition") or "",
            "is_workspace_root": bool(ws),
            "members_raw": ws.get("members", []) if isinstance(ws.get("members"), list) else [],
            "deps": edges,
            "vendored": "/vendor/" in rel,
        }
        crates[rel] = entry
        if ws:
            workspaces.append({"manifest": rel, "members_raw": entry["members_raw"]})
    # Expand workspace globs
    for w in workspaces:
        base = (root / w["manifest"]).parent
        members: list[str] = []
        for pat in w["members_raw"]:
            if "*" in pat:
                for p in sorted(base.glob(pat)):
                    if p.is_dir() and (p / "Cargo.toml").exists():
                        members.append((p / "Cargo.toml").relative_to(root).as_posix())
            else:
                cand = base / pat / "Cargo.toml"
                if cand.exists():
                    members.append(cand.relative_to(root).as_posix())
        w["members_expanded"] = sorted(set(members))
        w["member_count"] = len(w["members_expanded"])
    # Path-dep edges resolved to crate names
    path_edges: list[dict] = []
    by_dir: dict[str, str] = {}
    for rel, c in crates.items():
        by_dir[str(Path(rel).parent.as_posix())] = c["name"]
    for rel, c in crates.items():
        base = Path(rel).parent
        for e in c["deps"]:
            if e["path"]:
                target_dir = (base / e["path"]).as_posix()
                # normalize ./ ../ segments textually
                parts: list[str] = []
                for seg in target_dir.split("/"):
                    if seg == "..":
                        if parts:
                            parts.pop()
                    elif seg not in (".", ""):
                        parts.append(seg)
                target_dir = "/".join(parts)
                path_edges.append({"from_manifest": rel, "from_crate": c["name"],
                                   "to_crate": by_dir.get(target_dir, e["name"]),
                                   "to_dir": target_dir})
    # Cycle check on crate-name graph (condensed repeated edges)
    vendored_crate_names = {c["name"] for c in crates.values() if c["vendored"]}
    graph: dict[str, set[str]] = defaultdict(set)
    for e in path_edges:
        if e["from_crate"] == e["to_crate"]:
            continue  # self-edge from normalized "." path deps is not a cycle
        if e["from_crate"] in vendored_crate_names or e["to_crate"] in vendored_crate_names:
            continue  # vendored tree reported separately; own-code cycles only
        graph[e["from_crate"]].add(e["to_crate"])
    cycles = find_cycles(graph)
    return {"crates": crates, "workspaces": workspaces, "path_edges": path_edges,
            "parse_errors": parse_errors, "crate_cycles": cycles,
            "crate_count": len(crates)}


def find_cycles(graph: dict[str, set[str]]) -> list[list[str]]:
    """Tarjan SCC (iterative). Returns SCCs with size>1 or self-loops."""
    index_counter = [0]
    stack: list[str] = []
    lowlink: dict[str, int] = {}
    index: dict[str, int] = {}
    on_stack: dict[str, bool] = {}
    result: list[list[str]] = []

    def strongconnect(v0: str):
        work = [(v0, iter(sorted(graph.get(v0, ()))))]
        index[v0] = lowlink[v0] = index_counter[0]
        index_counter[0] += 1
        stack.append(v0)
        on_stack[v0] = True
        while work:
            v, it = work[-1]
            advanced = False
            for w in it:
                if w not in index:
                    index[w] = lowlink[w] = index_counter[0]
                    index_counter[0] += 1
                    stack.append(w)
                    on_stack[w] = True
                    work.append((w, iter(sorted(graph.get(w, ())))))
                    advanced = True
                    break
                elif on_stack.get(w):
                    lowlink[v] = min(lowlink[v], index[w])
            if advanced:
                continue
            work.pop()
            if work:
                p = work[-1][0]
                lowlink[p] = min(lowlink[p], lowlink[v])
            if lowlink[v] == index[v]:
                comp = []
                while True:
                    w = stack.pop()
                    on_stack[w] = False
                    comp.append(w)
                    if w == v:
                        break
                if len(comp) > 1 or v in graph.get(v, set()):
                    result.append(sorted(comp))

    for v in sorted(graph.keys()):
        if v not in index:
            strongconnect(v)
    return result


# --------------------------------------------------------------------------
# TypeScript import graph
# --------------------------------------------------------------------------

TS_RESOLVE_EXTS = [".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".json"]
def resolve_ts_import(spec: str, from_rel: str, editor_ui_src: str, pathset: set[str]) -> str | None:
    if spec.startswith("@/"):
        base = editor_ui_src + spec[1:]
    elif spec.startswith("."):
        parent = from_rel.rsplit("/", 1)[0] if "/" in from_rel else ""
        parts: list[str] = []
        for seg in (parent + "/" + spec).split("/"):
            if seg == "..":
                if parts:
                    parts.pop()
            elif seg not in (".", ""):
                parts.append(seg)
        base = "/".join(parts)
    else:
        return None  # bare/external
    cands = [base] + [base + e for e in TS_RESOLVE_EXTS] + [base + "/index" + e for e in TS_RESOLVE_EXTS]
    for c in cands:
        if c in pathset:
            return c
    return None


def build_ts_graph(recs: list[FileRec], pathset: set[str]) -> dict:
    editor_ui_src = "apps/editor-ui/src"
    edges: dict[str, set[str]] = defaultdict(set)
    unresolved: Counter[str] = Counter()
    external: Counter[str] = Counter()
    for r in recs:
        if r.lang not in {"typescript", "javascript"} or r.vendored:
            continue
        for spec in r.imports:
            tgt = resolve_ts_import(spec, r.path, editor_ui_src, pathset)
            if tgt:
                if tgt != r.path:
                    edges[r.path].add(tgt)
            elif spec.startswith((".", "@/")):
                unresolved[spec] += 1
            else:
                external[spec] += 1
    cycles = find_cycles(edges)
    in_deg: Counter[str] = Counter()
    for src, dsts in edges.items():
        for d in dsts:
            in_deg[d] += 1
    hubs = sorted(edges.items(), key=lambda kv: (-len(kv[1]), kv[0]))[:25]
    most_imported = in_deg.most_common(25)
    # orphan candidates: own-source TS files (non-test, non-barrel) with zero inbound edges
    pathset_ts = {r.path for r in recs if r.lang in {"typescript", "javascript"} and not r.vendored}
    imported_targets = set(in_deg.keys())
    orphans = sorted(
        p for p in pathset_ts
        if p not in imported_targets
        and ".test." not in p and "/tests/" not in p
        and not p.endswith(("index.ts", "index.tsx"))
        and "/app/" not in p and not p.endswith(("layout.tsx", "page.tsx"))
    )
    return {
        "edges_total": int(sum(len(v) for v in edges.values())),
        "files_with_imports": len(edges),
        "unresolved_relative_imports": dict(unresolved.most_common(100)),
        "unresolved_total": int(sum(unresolved.values())),
        "external_packages": dict(external.most_common(200)),
        "external_total_distinct": len(external),
        "cycles": cycles,
        "hubs_out": [{"file": k, "out_degree": len(v)} for k, v in hubs],
        "most_imported": [{"file": k, "in_degree": v} for k, v in most_imported],
        "orphan_candidates": orphans,
        "orphan_count": len(orphans),
    }


# --------------------------------------------------------------------------
# Package.json inventory
# --------------------------------------------------------------------------

def inventory_packages(root: Path, rel_paths: set[str]) -> list[dict]:
    out = []
    for rel in sorted(p for p in rel_paths if p.endswith("package.json")):
        try:
            obj = json.loads((root / rel).read_text(encoding="utf-8", errors="replace"))
        except Exception as e:  # noqa: BLE001
            out.append({"manifest": rel, "parse_error": str(e)[:120]})
            continue
        deps = obj.get("dependencies", {}) if isinstance(obj.get("dependencies"), dict) else {}
        dev = obj.get("devDependencies", {}) if isinstance(obj.get("devDependencies"), dict) else {}
        scripts = obj.get("scripts", {}) if isinstance(obj.get("scripts"), dict) else {}
        out.append({
            "manifest": rel, "name": obj.get("name"), "version": str(obj.get("version", "")),
            "private": bool(obj.get("private")),
            "deps": len(deps), "dev_deps": len(dev), "scripts": scripts,
            "dep_names": sorted(deps.keys()),
            "caret_or_loose": sum(1 for v in deps.values() if isinstance(v, str) and (v.startswith("^") or v == "latest" or v == "*")),
            "exact_pinned": sum(1 for v in deps.values() if isinstance(v, str) and re.match(r"^\d+\.\d+\.\d+$", v)),
            "link_or_file": sum(1 for v in deps.values() if isinstance(v, str) and (v.startswith("link:") or v.startswith("file:"))),
        })
    return out


# --------------------------------------------------------------------------
# Git evidence
# --------------------------------------------------------------------------

def git_evidence(root: Path) -> dict:
    def run(args: list[str], timeout: int = 120) -> tuple[int, str]:
        try:
            r = subprocess.run(["git", "-C", str(root)] + args, capture_output=True,
                               encoding="utf-8", errors="replace", timeout=timeout)
            return r.returncode, (r.stdout or "").strip()
        except Exception as e:  # noqa: BLE001
            return -1, str(e)
    _, branch = run(["branch", "--show-current"])
    _, head = run(["rev-parse", "HEAD"])
    _, short = run(["rev-parse", "--short", "HEAD"])
    _, commit_count = run(["rev-list", "--count", "HEAD"])
    _, log = run(["log", "--oneline", "-15"])
    _, status = run(["status", "--porcelain"])
    _, remotes = run(["remote", "-v"])
    _, tracked_ls = run(["ls-files", "--cached"])
    _, count_objects = run(["count-objects", "-vH"])
    _, stash = run(["stash", "list"])
    buckets: Counter[str] = Counter()
    deleted: list[str] = []
    renamed: list[str] = []
    untracked: list[str] = []
    for line in status.splitlines():
        if not line:
            continue
        code = line[:2]
        path = line[3:] if len(line) > 3 else ""
        buckets[code] += 1
        if code.strip() == "D" or code == " D":
            deleted.append(path)
        if "R" in code:
            renamed.append(path)
        if code == "??":
            untracked.append(path)
    return {
        "branch": branch, "head": head, "head_short": short,
        "commit_count": int(commit_count) if commit_count.isdigit() else commit_count,
        "recent_log": log.splitlines() if log else [],
        "remotes": remotes.splitlines() if remotes else [],
        "status_buckets": dict(buckets), "status_total": sum(buckets.values()),
        "deleted": deleted, "renamed": renamed, "untracked": untracked,
        "count_objects": count_objects.splitlines() if count_objects else [],
        "stash_count": len(stash.splitlines()) if stash else 0,
        "tracked_count": len([l for l in tracked_ls.splitlines() if l]) if tracked_ls else None,
    }


# --------------------------------------------------------------------------
# Optional executed checks (fast gates only, explicit opt-in)
# --------------------------------------------------------------------------

def run_checks(root: Path) -> list[dict]:
    checks = [
        ("bridge-wiring gate negative tests", ["node", "verify/bridge-wiring-gate.test.mjs"]),
        ("historical-instruction guard tests", ["node", "verify/historical-instruction-guard.test.mjs"]),
        ("historical-instruction guard (real files)", ["node", "verify/historical-instruction-guard.mjs"]),
        ("bridge-wiring gate + recount", ["node", "verify/bridge-wiring-gate.mjs"]),
        ("VCS line-limit checker (octavius-vcs)",
         [sys.executable, "rust/engine/crates/octavius-vcs/scripts/check_line_limits.py",
          "rust/engine/crates/octavius-vcs"]),
    ]
    results: list[dict] = []
    for name, cmd in checks:
        target = cmd[1] if cmd[0] in {"node"} else (cmd[1] if len(cmd) > 1 else "")
        exists = (root / target).exists() if target and not target.startswith("-") else True
        if not exists:
            results.append({"name": name, "command": " ".join(cmd), "skipped": True,
                            "reason": f"script not found: {target}", "exit_code": None, "output_tail": ""})
            continue
        t0 = time.time()
        try:
            r = subprocess.run(cmd, cwd=str(root), capture_output=True, encoding="utf-8",
                               errors="replace", timeout=300)
            tail = ((r.stdout or "") + (r.stderr or "")).strip().splitlines()[-25:]
            results.append({"name": name, "command": " ".join(cmd), "skipped": False,
                            "exit_code": r.returncode, "seconds": round(time.time() - t0, 1),
                            "output_tail": tail})
        except Exception as e:  # noqa: BLE001
            results.append({"name": name, "command": " ".join(cmd), "skipped": True,
                            "reason": str(e)[:200], "exit_code": None, "output_tail": []})
    return results


# --------------------------------------------------------------------------
# Production-readiness scoring (transparent formulas; see REPORT appendix)
# --------------------------------------------------------------------------

def duplicate_blocks(root: Path, recs: list[FileRec], window: int = 8) -> dict:
    """Near-duplicate detection: rolling 8-line normalized windows hashed across files.
    A window counts as cross-file duplication when the identical block appears in a
    different file. Boilerplate (imports, license headers, part_ file scaffolding)
    inflates this; it is a duplication signal, not proof of harmful copy-paste."""
    import zlib
    seen: dict[tuple[int, int], tuple[str, int]] = {}
    total = 0
    cross_dup = 0
    examples: list[dict] = []
    pair_counts: Counter[tuple[str, str]] = Counter()
    for r in recs:
        if r.vendored or r.generated or r.is_test or r.binary or r.lang not in {"rust", "typescript", "javascript"}:
            continue
        try:
            text = (root / r.path).read_text(encoding="utf-8", errors="replace")
        except OSError:
            continue
        norm = [s.strip() for s in text.splitlines()]
        norm = [s for s in norm if s and s not in {"{", "}", "});", ")", "]", "},", "};"}]
        for i in range(len(norm) - window + 1):
            block = "\n".join(norm[i:i + window])
            key = (zlib.crc32(block.encode("utf-8", "replace")), len(block))
            total += 1
            prev = seen.get(key)
            if prev is None:
                seen[key] = (r.path, i + 1)
            elif prev[0] != r.path:
                cross_dup += 1
                pair_counts[tuple(sorted((prev[0], r.path)))] += 1
                if len(examples) < 12:
                    examples.append({"block_crc": f"{key[0]:08x}", "first": f"{prev[0]}:{prev[1]}",
                                     "again": f"{r.path}:{i + 1}"})
    top_pairs = [{"files": list(p), "shared_windows": c} for p, c in pair_counts.most_common(10)]
    return {"window": window, "windows_total": total, "cross_file_duplicate_windows": cross_dup,
            "duplicate_ratio": round(cross_dup / total, 4) if total else 0.0,
            "examples": examples, "top_pairs": top_pairs}


def clamp(v: float, lo: float = 0.0, hi: float = 100.0) -> float:
    return max(lo, min(hi, v))


def ratio_curve(p: float, good: float, bad: float) -> float:
    """Fraction 0..1: p at/good-side ->1.0, p at/bad-side ->0.0, linear between."""
    if good == bad:
        return 1.0 if p >= good else 0.0
    if good > bad:
        t = (p - bad) / (good - bad)
    else:
        t = (bad - p) / (bad - good)
    return clamp(t, 0.0, 1.0)


def assess(recs: list[FileRec], cargo: dict, ts_graph: dict, packages: list[dict],
           git: dict, workflows: list[dict], tauri_matrix: dict, root: Path,
           executed: list[dict] | None, dup_blocks: dict | None = None,
           code_only: bool = False) -> tuple[list[Dimension], float, list[Blocker]]:
    dims: list[Dimension] = []
    blockers: list[Blocker] = []

    def add_blocker(sev: str, dim: str, sub: str, title: str, ev: str, effort: str):
        b = Blocker(sev, dim, sub, title, ev, effort)
        blockers.append(b)
        return b

    own = [r for r in recs if not r.vendored and not r.generated]
    own_src = [r for r in own if r.own_source and not r.is_test]
    own_test = [r for r in own if r.is_test]
    by_sub: dict[str, list[FileRec]] = defaultdict(list)
    for r in recs:
        by_sub[r.subsystem].append(r)

    # ---- D1 build & toolchain -------------------------------------------------
    cargo_bad = len(cargo["parse_errors"])
    pkg_bad = sum(1 for p in packages if p.get("parse_error"))
    ws_roots = cargo["workspaces"]
    lock_rels = {r.path for r in recs if r.path.endswith(("Cargo.lock", "pnpm-lock.yaml", "package-lock.json"))}
    ws_lock_ok = 0
    ws_total = max(1, len(ws_roots))
    for w in ws_roots:
        d = str(Path(w["manifest"]).parent.as_posix())
        if any((str(Path(l).parent.as_posix()) == d) for l in lock_rels):
            ws_lock_ok += 1
    empty_root_cargo = False
    rc = root / "Cargo.toml"
    if "Cargo.toml" in {r.path for r in recs}:
        empty_root_cargo = rc.exists() and rc.stat().st_size == 0
    toolchain_files = [r.path for r in recs if r.path.endswith("rust-toolchain.toml")]
    versions: Counter[str] = Counter()
    for c in cargo["crates"].values():
        if c["version"]:
            versions[c["version"]] += 1
    for p in packages:
        if p.get("version"):
            versions[f"pkg:{p['version']}"] += 1
    b1 = 30 * (1 - cargo_bad / max(1, len(cargo["crates"]))) - 5 * cargo_bad
    b1 += 30 * (ws_lock_ok / ws_total)
    b1 += 15 + 10 * max(0.0, 1 - (len(toolchain_files) - 1) * 0.5)
    b1 -= 10 if empty_root_cargo else 0
    b1 -= 8 * pkg_bad
    b1 = clamp(b1)
    d1 = Dimension("build", "Build & toolchain integrity", 6, round(b1, 1), {
        "cargo_manifests": len(cargo["crates"]), "cargo_parse_errors": cargo_bad,
        "package_json_parse_errors": pkg_bad,
        "workspaces": len(ws_roots), "workspaces_with_lockfile": ws_lock_ok,
        "lockfiles": sorted(lock_rels), "toolchain_pins": toolchain_files,
        "root_cargo_empty": empty_root_cargo, "declared_versions": dict(versions.most_common(12)),
    })
    if empty_root_cargo:
        add_blocker("P1", "build", "root", "Root Cargo.toml is empty (0 bytes) — dead manifest at repo root",
                    "0-byte Cargo.toml tracked at root; real workspaces live in rust/engine, rust/export, apps/*", "S")
    if cargo_bad:
        add_blocker("P0", "build", "rust", "Cargo manifests fail to parse", "; ".join(cargo["parse_errors"][:3]), "M")
    if pkg_bad:
        add_blocker("P1", "build", "web", "package.json files fail to parse", f"{pkg_bad} broken manifest(s)", "S")
    if len(toolchain_files) > 1:
        add_blocker("P2", "build", "rust", "Multiple rust-toolchain.toml pins",
                    ", ".join(toolchain_files) + " — engine/export/shell may drift toolchains", "S")
    dims.append(d1)

    # ---- D2 tests --------------------------------------------------------------
    test_lines = sum(r.code for r in own_test)
    src_lines = max(1, sum(r.code for r in own_src))
    test_ratio = test_lines / src_lines
    rust_test_fns = sum(r.symbols.get("rust_test_fn", 0) for r in own if r.lang == "rust")
    ts_test_calls = sum(r.symbols.get("ts_test_call", 0) for r in own if r.lang in {"typescript", "javascript"})
    subs_with_no_tests = []
    for sub, flist in sorted(by_sub.items()):
        if (flist and any(r.own_source and not r.is_test for r in flist) and not any(r.is_test for r in flist)
                and not any(r.symbols.get("rust_test_fn", 0) or r.symbols.get("ts_test_call", 0) for r in flist)):
            if not (sub.startswith("docs") or sub in {"root"} or sub.startswith("packaging") or sub.startswith("ci")):
                subs_with_no_tests.append(sub)
    crash_tests = [r.path for r in own_test if "crash" in r.path.lower()]
    e2e_like = [r.path for r in own_test if any(k in r.path.lower() for k in ("e2e", "lifecycle", "integration"))]
    ci_runs_tests = any("cargo test" in c or "pnpm test" in c or "npm test" in c or "--test" in c or "test" in c.lower()
                         for w in workflows for c in w.get("run_commands", []))
    t_score = 45 * ratio_curve(test_ratio, 0.35, 0.02) + 20 * ratio_curve(len(own_test) / max(1, len(own_src)), 0.5, 0.03)
    t_score += 15 if crash_tests else 0
    t_score += 10 * (1 - min(1.0, len(subs_with_no_tests) / 12))
    t_score += 10 if ci_runs_tests else 0
    t_score = clamp(t_score)
    d2 = Dimension("tests", "Test evidence (static proxy — not coverage)", 10, round(t_score, 1), {
        "test_files": len(own_test), "source_files": len(own_src),
        "test_code_lines": test_lines, "source_code_lines": src_lines,
        "test_to_source_loc_ratio": round(test_ratio, 3),
        "rust_test_fns": rust_test_fns, "ts_test_calls": ts_test_calls,
        "subsystems_without_any_test_file": subs_with_no_tests,
        "crash_tests": crash_tests[:20], "e2e_or_lifecycle_named_tests": len(e2e_like),
        "ci_runs_tests": ci_runs_tests,
        "note": "LOC ratio is a presence proxy. Real coverage requires running suites with instrumentation.",
    })
    for s in subs_with_no_tests[:12]:
        add_blocker("P1", "tests", s, f"Subsystem '{s}' has source but zero test files", "no /tests/, *.test.* or test_*.py files under this subsystem", "M")
    if not crash_tests:
        add_blocker("P1", "tests", "rust/engine", "No crash/termination tests found by name",
                    "project standard requires real process-termination crash tests for crash-sensitive ops", "M")
    if not ci_runs_tests:
        add_blocker("P1", "tests", "ci", "CI does not appear to run the main test suites",
                    "workflows run gates/parity only; cargo test / editor tests are not in CI jobs", "M")
    dims.append(d2)

    # ---- D3 CI & gates ---------------------------------------------------------
    wf_cmds = [c for w in workflows for c in w.get("run_commands", [])]
    has_bridge = any("bridge-wiring" in c for c in wf_cmds)
    has_parity = any("cargo test" in c and "parity" in c.lower() for c in wf_cmds)
    has_typecheck = any("typecheck" in c or "tsc --noEmit" in c for c in wf_cmds)
    has_lint = any("clippy" in c.lower() or "biome" in c.lower() or "lint" in c.lower() for c in wf_cmds)
    has_cargo_test = any("cargo test" in c for c in wf_cmds)
    has_release = any("release" in (w.get("name", "") + " " + (w.get("file", ""))).lower() for w in workflows)
    path_filtered = sum(1 for w in workflows if w.get("path_filtered"))
    c_score = (25 if has_bridge else 0) + (20 if has_parity else 0) + (15 if has_cargo_test else 0) \
        + (15 if has_typecheck else 0) + (15 if has_lint else 0) + (10 if has_release else 0)
    c_score -= 5 * path_filtered
    c_score = clamp(c_score)
    if executed is not None and any(not e.get("skipped") and e.get("exit_code") not in (0, None)
                                    and "bridge-wiring gate +" in e["name"] for e in executed):
        c_score = clamp(c_score - 15)
    d3 = Dimension("ci", "CI/CD & verification gates", 6, round(c_score, 1), {
        "workflows": [{"file": w["file"], "name": w.get("name"), "path_filtered": w.get("path_filtered"),
                       "jobs": w.get("jobs"), "run_commands": w.get("run_commands", [])[:12]} for w in workflows],
        "runs_bridge_gate": has_bridge, "runs_parity_tests": has_parity,
        "runs_cargo_test": has_cargo_test, "runs_typecheck": has_typecheck,
        "runs_lint_clippy_biome": has_lint, "has_release_workflow": has_release,
        "executed_checks_this_run": ([{"name": e["name"], "exit_code": e.get("exit_code"), "skipped": e.get("skipped")} for e in executed] if executed is not None else "not run (pass --run-checks)"),
    })
    if not has_cargo_test:
        add_blocker("P1", "ci", "ci", "No CI job runs `cargo test` for the Rust workspaces",
                    "engine/export test suites are unenforced in CI; regressions land silently", "M")
    if not has_typecheck:
        add_blocker("P1", "ci", "ci", "No CI job runs TypeScript typecheck", "editor-ui typecheck exists as a script but is not gated", "S")
    if not has_lint:
        add_blocker("P2", "ci", "ci", "No CI lint/clippy/biome job", "only gate+parity workflows exist", "S")
    if not has_release:
        add_blocker("P1", "ci", "release", "No release/signing workflow in CI",
                    "packaging exists (WiX/ps1) but is not automated or signed in CI", "L")
    if executed is not None:
        for e in executed:
            if not e.get("skipped") and e.get("exit_code") not in (0, None):
                tail = " | ".join((e.get("output_tail") or [])[-2:])[:220]
                sev = "P1" if "bridge-wiring gate +" in e["name"] else "P2"
                add_blocker(sev, "ci", "verify", f"Executed gate FAILED during analysis: {e['name']}",
                            f"exit {e.get('exit_code')} · {tail}", "M")
    dims.append(d3)

    # ---- D4 code quality ---------------------------------------------------------
    src_all = [r for r in own_src]
    over400 = [r for r in src_all if r.lines > LINE_LIMIT_WARN]
    warn_band = [r for r in src_all if LINE_LIMIT_OK < r.lines <= LINE_LIMIT_WARN]
    markers = Counter()
    for r in own:
        for k, v in r.counts.items():
            if k.startswith("marker_"):
                markers[k] += v
    todo_total = sum(markers.values())
    unwrap_non_test = sum(r.counts.get("unwrap", 0) + r.counts.get("expect", 0) for r in own_src if r.lang == "rust")
    rust_loc = max(1, sum(r.code for r in own_src if r.lang == "rust"))
    any_ts = sum(r.counts.get("any", 0) for r in own_src if r.lang in {"typescript", "javascript"})
    ts_loc = max(1, sum(r.code for r in own_src if r.lang in {"typescript", "javascript"}))
    ts_suppress = sum(r.counts.get("ts_suppress", 0) for r in own_src)
    console_log = sum(r.counts.get("console_log", 0) for r in own_src)
    dbg = sum(r.counts.get("dbg", 0) for r in own_src if r.lang == "rust")
    unsafe_n = sum(r.counts.get("unsafe", 0) for r in own_src if r.lang == "rust")
    q = 30 * ratio_curve(len(over400) / max(1, len(src_all)), 0.0, 0.35)
    q += 15 * ratio_curve(len(warn_band) / max(1, len(src_all)), 0.0, 0.30)
    q += 20 * ratio_curve(todo_total / max(1, sum(r.code for r in own_src)) * 1000, 0.0, 60)
    q += 15 * ratio_curve(unwrap_non_test / rust_loc * 1000, 0.0, 40)
    q += 10 * ratio_curve(any_ts / ts_loc * 1000, 0.0, 30)
    q += 5 * ratio_curve(ts_suppress / ts_loc * 1000, 0.0, 10)
    q += 5 * ratio_curve((console_log + dbg) / max(1, sum(r.code for r in own_src)) * 1000, 0.0, 20)
    q = clamp(q)
    d4 = Dimension("quality", "Code quality & maintainability (project 320/400-line rule)", 10, round(q, 1), {
        "own_source_files": len(src_all),
        "files_over_400_lines": len(over400), "files_321_400_lines": len(warn_band),
        "worst_files": [{"path": r.path, "lines": r.lines} for r in sorted(src_all, key=lambda r: -r.lines)[:15]],
        "todo_fixme_hack_xxx": dict(markers), "todo_density_per_kloc": round(todo_total / max(1, sum(r.code for r in own_src)) * 1000, 2),
        "rust_unwrap_expect_non_test": unwrap_non_test, "rust_unwrap_per_kloc": round(unwrap_non_test / rust_loc * 1000, 2),
        "rust_unsafe_mentions": unsafe_n, "rust_dbg": dbg,
        "ts_any_mentions": any_ts, "ts_any_per_kloc": round(any_ts / ts_loc * 1000, 2),
        "ts_suppressions": ts_suppress, "console_log_prod": console_log,
    })
    if over400:
        top = sorted(over400, key=lambda r: -r.lines)[:5]
        add_blocker("P1" if len(over400) > 40 else "P2", "quality", "various",
                    f"{len(over400)} own-source files exceed the 400-line project limit (no exception recorded here)",
                    "; ".join(f"{r.path} ({r.lines})" for r in top), "L")
    if unwrap_non_test / rust_loc * 1000 > 20:
        add_blocker("P2", "quality", "rust", "High unwrap()/expect() density in non-test Rust",
                    f"{unwrap_non_test} hits ({unwrap_non_test/rust_loc*1000:.1f}/kLOC) — panic paths in production code", "L")
    if console_log > 50:
        add_blocker("P2", "quality", "web", "console.log remains in production TS source", f"{console_log} hits in non-test source", "S")
    dims.append(d4)

    # ---- D5 architecture ---------------------------------------------------------
    cycles_n = len(ts_graph["cycles"]) + len(cargo["crate_cycles"])
    direct_dispatch = sum(r.arch_hits.get("direct_dispatch_ts", 0) for r in own_src if r.lang in {"typescript", "javascript"} and not r.is_test)
    a_score = 25 * ratio_curve(ts_graph["unresolved_total"], 0, 300)
    a_score += 25 if cycles_n == 0 else max(0.0, 25 - 8 * cycles_n)
    a_score += 15 * ratio_curve(tauri_matrix["called_not_registered"], 0, 60)
    a_score += 10 * ratio_curve(tauri_matrix["defined_not_registered"], 0, 60)
    a_score += 15 * ratio_curve(ts_graph["orphan_count"] / max(1, len([r for r in own_src if r.lang in {"typescript", "javascript"}])), 0.0, 0.4)
    a_score += 10 * ratio_curve(direct_dispatch, 0, 200)
    a_score = clamp(a_score)
    d5 = Dimension("architecture", "Architecture & wiring integrity", 9, round(a_score, 1), {
        "ts_import_edges": ts_graph["edges_total"],
        "ts_unresolved_relative_imports": ts_graph["unresolved_total"],
        "ts_cycles": ts_graph["cycles"], "crate_cycles": cargo["crate_cycles"],
        "ts_orphan_candidates": ts_graph["orphan_count"],
        "direct_dispatch_sites_editor_src": direct_dispatch,
        "tauri": tauri_matrix,
        "crate_path_edges": len(cargo["path_edges"]),
    })
    if ts_graph["cycles"]:
        add_blocker("P1", "architecture", "web", f"{len(ts_graph['cycles'])} TypeScript import cycle group(s)",
                    "SCCs: " + "; ".join(", ".join(c[:4]) for c in ts_graph["cycles"][:3]), "L")
    if tauri_matrix["called_not_registered"]:
        add_blocker("P0", "architecture", "shell", "UI invokes Tauri commands that are not registered",
                    f"{tauri_matrix['called_not_registered']} called-not-registered (see report matrix)", "M")
    if tauri_matrix["defined_not_registered"]:
        add_blocker("P1", "architecture", "shell", "Tauri commands defined but not registered in generate_handler!",
                    f"{tauri_matrix['defined_not_registered']} defined-not-registered", "S")
    if direct_dispatch > 40:
        add_blocker("P2", "architecture", "web", "Direct store dispatch outside the facade remains widespread",
                    f"{direct_dispatch} direct dispatch sites in non-test editor source (facade is the intended single write path)", "L")
    dims.append(d5)

    # ---- D-parity professional benchmark (DaVinci Resolve / Premiere Pro) ----------
    feat_totals: Counter[str] = Counter()
    feat_files: dict[str, list[str]] = defaultdict(list)
    feat_files_all: dict[str, list[str]] = defaultdict(list)
    for r in recs:
        if r.vendored or r.generated:
            continue
        for k, v in r.arch_hits.items():
            if k.startswith("feat:"):
                fname = k[5:]
                if not r.is_test and r.own_source:
                    feat_totals[fname] += v
                    if len(feat_files[fname]) < 3 and r.path not in feat_files[fname]:
                        feat_files[fname].append(r.path)
                if len(feat_files_all[fname]) < 3 and r.path not in feat_files_all[fname]:
                    feat_files_all[fname].append(r.path)
    parity_rows: list[dict] = []
    earned = 0.0
    total_fw = 0.0
    for probe in FEATURE_PROBES:
        hits = feat_totals.get(probe["name"], 0)
        nfiles = len(feat_files.get(probe["name"], []))
        verdict = "PRESENT" if (hits >= 3 and nfiles >= 2) else ("PARTIAL" if hits >= 1 else "ABSENT")
        fw = 2.0 if probe["critical"] else 1.0
        earned += fw * (1.0 if verdict == "PRESENT" else 0.5 if verdict == "PARTIAL" else 0.0)
        total_fw += fw
        parity_rows.append({
            "feature": probe["name"], "area": probe["area"], "critical": probe["critical"],
            "professional_standard": probe["standard"], "probe_hits_own_source_non_test": hits,
            "verdict": verdict, "sample_files": feat_files.get(probe["name"], []),
            "sample_files_anywhere": feat_files_all.get(probe["name"], []),
        })
        if verdict == "ABSENT":
            add_blocker("P1" if probe["critical"] else "P2", "parity", probe["area"],
                        f"Professional baseline feature absent in measured source: {probe['name']}",
                        f"Standard: {probe['standard']} · probe hits in own non-test source: 0", "L")
        elif verdict == "PARTIAL":
            add_blocker("P2", "parity", probe["area"],
                        f"Professional baseline feature only weakly evidenced: {probe['name']}",
                        f"probe hits={hits} (threshold for PRESENT is >=3)", "M")
    parity_score = clamp(100.0 * earned / total_fw) if total_fw else 0.0
    dpar = Dimension("parity", "Professional parity vs Resolve/Premiere baseline", 16, round(parity_score, 1), {
        "sources": BENCHMARK_SOURCES,
        "method": "Each FEATURE_PROBES entry is regex-probed on every scanned line. Verdict uses hits in own "
                  "(non-vendored) non-test source only: PRESENT >=3 hits in >=2 files, PARTIAL otherwise >=1, ABSENT 0. "
                  "Critical (table-stakes) features weigh 2x. Presence of code matching a probe is evidence of "
                  "implementation surface, not of behavioral parity or quality — treat PRESENT as 'claimed, verify by use'.",
        "features": parity_rows,
        "present": sum(1 for r in parity_rows if r["verdict"] == "PRESENT"),
        "partial": sum(1 for r in parity_rows if r["verdict"] == "PARTIAL"),
        "absent": sum(1 for r in parity_rows if r["verdict"] == "ABSENT"),
        "critical_absent": [r["feature"] for r in parity_rows if r["critical"] and r["verdict"] == "ABSENT"],
        "human_evaluation_included": not code_only,
        "human_evaluation": [] if code_only else HUMAN_EVALUATION,
    })
    dims.append(dpar)

    # ---- D-correct correctness of math, contracts, failure paths --------------------
    easing_contract_tests = sorted(r.path for r in own_test if "easing" in r.path.lower())
    transition_parity_tests = sorted(r.path for r in own_test if "transition" in r.path.lower() and "parity" in r.path.lower())
    golden_files = sorted(r.path for r in recs if "golden" in r.path.lower() and not r.vendored)
    timebase_hits = sum(r.counts.get("timebase_mention", 0) for r in own_src if r.lang == "rust")
    swallow_n = (sum(r.counts.get("let_underscore", 0) + r.counts.get("ok_discard", 0) for r in own_src if r.lang == "rust")
                 + sum(r.counts.get("catch_empty", 0) for r in own_src))
    unimpl_n = sum(r.counts.get("unimplemented_macro", 0) + r.counts.get("todo_macro", 0) for r in own_src)
    own_loc = max(1, sum(r.code for r in own_src))
    corr = (30 if (easing_contract_tests or transition_parity_tests) else 0) \
        + (15 if golden_files else 0) + (10 if timebase_hits > 0 else 0) \
        + 20 * ratio_curve(unwrap_non_test / rust_loc * 1000, 0, 40) \
        + 15 * ratio_curve(swallow_n / own_loc * 1000, 0, 30) \
        + 10 * ratio_curve(unimpl_n, 0, 50)
    corr = clamp(corr)
    dcorr = Dimension("correctness", "Mathematical & contract correctness evidence", 10, round(corr, 1), {
        "easing_named_test_files": easing_contract_tests,
        "transition_parity_test_files": transition_parity_tests,
        "golden_files": golden_files[:30], "golden_count": len(golden_files),
        "rust_timebase_mentions": timebase_hits,
        "unwrap_expect_per_kloc_rust": round(unwrap_non_test / rust_loc * 1000, 2),
        "error_swallow_proxy_hits": swallow_n,
        "swallow_proxy_note": "let _ = / .ok() / empty catch counts. .ok() includes legitimate checked uses; this is a triage signal, not a defect count.",
        "unimplemented_todo_macros_non_test": unimpl_n,
        "human_math_verdict": "See parity human_evaluation: TS/Rust easing formulas verified identical by reading both; TS clamps t, Rust relies on callers.",
    })
    if not easing_contract_tests and not transition_parity_tests:
        add_blocker("P1", "correctness", "rust/export", "No easing/transition parity contract tests found by filename",
                    "cross-language math parity (TS easing vs Rust apply_easing) has no dedicated contract test surface by name", "M")
    if unimpl_n:
        add_blocker("P2", "correctness", "various", f"{unimpl_n} todo!/unimplemented! macro(s) in non-test source", "unfinished code paths reachable in production builds", "M")
    if swallow_n / own_loc * 1000 > 15:
        add_blocker("P2", "correctness", "rust", f"Error-swallowing proxy density high ({swallow_n} hits)",
                    "let _ = / .ok() discards may hide failures; triage per site (proxy includes legitimate uses)", "L")
    dims.append(dcorr)

    # ---- D-func functional completeness: every button/option wired -------------------
    buttons_n = sum(r.counts.get("button_open", 0) for r in own_src if r.lang in {"typescript", "javascript"})
    onclick_n = sum(r.counts.get("onclick_mention", 0) for r in own_src if r.lang in {"typescript", "javascript"})
    noop_n = sum(r.counts.get("noop_handler", 0) for r in own_src)
    noop_files = sorted(r.path for r in own_src if r.counts.get("noop_handler", 0))[:20]
    todo_tsx = sum(r.counts.get("marker_todo", 0) + r.counts.get("marker_fixme", 0) for r in own_src if r.ext == ".tsx")
    coverage = min(1.5, onclick_n / max(1, buttons_n))
    func = 30 * ratio_curve(noop_n / max(1, buttons_n), 0, 0.2) \
        + 20 * ratio_curve(coverage, 0.9, 0.15) \
        + 20 * ratio_curve(tauri_matrix["defined_not_registered"], 0, 60) \
        + 20 * ratio_curve(tauri_matrix["called_not_registered"], 0, 60) \
        + 10 * ratio_curve(todo_tsx, 0, 200)
    func = clamp(func)
    dfunc = Dimension("functional", "Functional completeness (buttons/options wired and reachable)", 8, round(func, 1), {
        "button_open_tags": buttons_n, "onclick_mentions": onclick_n,
        "onclick_per_button_proxy": round(coverage, 2),
        "literal_noop_handlers": noop_n, "noop_handler_files": noop_files,
        "todo_fixme_in_tsx": todo_tsx,
        "tauri_defined_not_registered": tauri_matrix["defined_not_registered"],
        "tauri_called_not_registered_own": tauri_matrix["called_not_registered"],
        "note": "Button/onClick counts are per-file-mention proxies (JSX is multiline). Human sweep found live no-op handlers only in comments describing a fixed bug; see human_evaluation.",
        "instant_response_evidence": "RAF-throttle with synchronous commit-on-release + viewport virtualization; see human_evaluation and efficiency dimension.",
    })
    if noop_n >= 10:
        add_blocker("P1", "functional", "web", f"{noop_n} literal no-op click handlers in production TSX",
                    f"sample files: {noop_files[:5]}", "M")
    elif noop_n:
        add_blocker("P2", "functional", "web", f"{noop_n} literal no-op click handler(s) — verify each is intentional",
                    f"files: {noop_files[:5]} (comments describing fixed bugs inflate this count)", "S")
    dims.append(dfunc)

    # ---- D-eff efficiency, duplication, responsiveness design -------------------------
    db = dup_blocks or {}
    clone_n = sum(r.counts.get("clone", 0) for r in own_src if r.lang == "rust")
    clone_per = clone_n / rust_loc * 1000
    json_n = sum(r.counts.get("json_parse", 0) + r.counts.get("json_stringify", 0) for r in own_src if r.lang in {"typescript", "javascript"})
    json_per = json_n / ts_loc * 1000
    resp_mentions = sum(r.counts.get("raf", 0) + r.counts.get("throttle_mention", 0) for r in own_src if r.lang in {"typescript", "javascript"})
    cache_batch = sum(r.counts.get("cache_mention", 0) + r.counts.get("batch_mention", 0) for r in own_src)
    eff = 30 * ratio_curve(db.get("duplicate_ratio", 0.0), 0, 0.05) \
        + 20 * ratio_curve(clone_per, 0, 80) \
        + 15 * ratio_curve(json_per, 0, 20) \
        + 20 * ratio_curve(resp_mentions, 200, 10) \
        + 15 * ratio_curve(cache_batch, 500, 20)
    eff = clamp(eff)
    deff = Dimension("efficiency", "Efficiency, duplication & responsiveness design", 6, round(eff, 1), {
        "duplicate_blocks": db,
        "rust_clone_per_kloc": round(clone_per, 2), "rust_clone_hits": clone_n,
        "ts_json_parse_stringify_per_kloc": round(json_per, 2), "ts_json_hits": json_n,
        "raf_throttle_mentions_ts": resp_mentions,
        "cache_batch_mentions": cache_batch,
        "note": "Mention densities are design signals, not benchmarks. True responsiveness requires profiling (frame times, IPC latency) under complex timelines; see human_evaluation for the synchronous-commit pattern.",
    })
    if db.get("duplicate_ratio", 0) > 0.02:
        add_blocker("P2", "efficiency", "various",
                    f"Cross-file duplicate code blocks: {db.get('duplicate_ratio'):.1%} of 8-line windows recur in other files",
                    f"top pair: {(db.get('top_pairs') or [{}])[0]} — includes boilerplate/part-file scaffolding; deduplicate hot paths first", "L")
    if clone_per > 40:
        add_blocker("P2", "efficiency", "rust", f"High .clone() density in Rust ({clone_per:.1f}/kLOC)",
                    "large-Project cloning on hot paths risks frame hitches; audit playback/preview paths first", "L")
    dims.append(deff)

    # ---- D6 data integrity & safety model ----------------------------------------
    gate_hits = sum(r.arch_hits.get("validate_publication_gate", 0) for r in recs)
    write_cand = sum(r.arch_hits.get("write_candidate", 0) for r in recs)
    shell_write_cand = sum(r.arch_hits.get("write_candidate", 0) + r.arch_hits.get("save_candidate_version", 0)
                           for r in recs if r.plane == "shell")
    shell_gate = sum(r.arch_hits.get("validate_publication_gate", 0) for r in recs if r.plane == "shell")
    vcs_enabled_vals: Counter[str] = Counter()
    for r in recs:
        vcs_enabled_vals.update({k: v for k, v in r.arch_hits.items() if k == "vcs_enabled_const"})
    vcs_enabled_true = any(r.path == "apps/desktop/src-tauri/src/state/core.rs" and r.arch_hits.get("vcs_enabled_const", 0) for r in recs)
    # read the actual const value from core.rs
    vcs_const = None
    core_rs = root / "apps/desktop/src-tauri/src/state/core.rs"
    if core_rs.exists():
        m = re.search(r"pub const VCS_ENABLED:\s*bool\s*=\s*(true|false)", core_rs.read_text(encoding="utf-8", errors="replace"))
        if m:
            vcs_const = m.group(1) == "true"
    ours_fallback = sum(r.arch_hits.get("unwrap_or_ours_fallback", 0) for r in recs if not r.vendored and not r.is_test)
    merge_base_hits = sum(r.arch_hits.get("find_unique_merge_base", 0) for r in recs)
    three_way = sum(r.arch_hits.get("three_way_merge", 0) for r in recs)
    unsupported_cap = sum(r.arch_hits.get("impl_unsupported_capability", 0) for r in recs)
    proof = {}
    pd = root / "rust/engine/crates/octavius-app/src/preview_default.rs"
    if pd.exists():
        t = pd.read_text(encoding="utf-8", errors="replace")
        m1 = re.search(r"PREVIEW_DEFAULT[^=]*=\s*([A-Za-z:]+)", t)
        m2 = re.search(r"PROOF_RECORDED:\s*bool\s*=\s*(true|false)", t)
        proof = {"PREVIEW_DEFAULT": m1.group(1) if m1 else None,
                 "PROOF_RECORDED": (m2.group(1) == "true") if m2 else None}
    di = 25 if gate_hits >= 3 else 10 * min(1.0, gate_hits / 3)
    di += 20 if write_cand > 0 else 0
    di += 15 if shell_write_cand > 0 else 0
    di += 15 if (vcs_const is True) else 0
    di += 10 if merge_base_hits > 0 and ours_fallback == 0 else (5 if merge_base_hits > 0 else 0)
    di += 10 if three_way > 0 else 0
    di += 5 if unsupported_cap > 0 else 0
    di = clamp(di)
    d6 = Dimension("data", "Data integrity & fail-closed model (VCS/publication)", 10, round(di, 1), {
        "publication_gate_refs": gate_hits, "write_candidate_refs": write_cand,
        "shell_write_candidate_refs": shell_write_cand, "shell_gate_refs": shell_gate,
        "three_way_merge_refs": three_way, "find_unique_merge_base_refs": merge_base_hits,
        "unwrap_or_ours_fallback_refs_non_test": ours_fallback,
        "unsupported_capability_refs": unsupported_cap,
        "VCS_ENABLED_in_shell_core_rs": vcs_const, "preview_policy": proof,
        "note": "Library-level maturity does not imply shell integration; shell refs are counted separately on purpose.",
    })
    if vcs_const is False:
        add_blocker("P0", "data", "shell", "Built-in VCS is disabled in the shell (VCS_ENABLED=false)",
                    "34 registered VCS commands error out when called; feature is library-only until the switch flips", "L")
    if shell_write_cand == 0:
        add_blocker("P0", "data", "shell", "Candidate-project pipeline (write_candidate/save_candidate_version) has no shell callers",
                    "publication gate exists in octavius-vcs but the Tauri shell never drives it — writes bypass the mandated path", "L")
    if ours_fallback:
        add_blocker("P1", "data", "rust/engine", "unwrap_or(ours/head) merge-base fallback still present",
                    f"{ours_fallback} non-test refs — architecture forbids arbitrary base selection", "M")
    if proof.get("PROOF_RECORDED") is False:
        add_blocker("P1", "data", "rust/engine", "GATE 2 native-preview parity proof not recorded (PROOF_RECORDED=false)",
                    "native-only preview is active by default without the recorded parity proof", "M")
    dims.append(d6)

    # ---- D7 security ---------------------------------------------------------------
    secret_files = [r for r in own if r.secret_hits]
    secret_total = sum(1 for r in secret_files for h in r.secret_hits if not h[1].endswith("@testctx"))
    secret_testctx = sum(1 for r in secret_files for h in r.secret_hits if h[1].endswith("@testctx"))
    gitignore = (root / ".gitignore").read_text(encoding="utf-8", errors="replace") if (root / ".gitignore").exists() else ""
    env_ignored = ".env" in gitignore
    has_deny = (root / "deny.toml").exists()
    root_license = any((root / n).exists() for n in ("LICENSE", "LICENSE.md", "LICENSE.txt", "LICENCE"))
    loose_ratio_vals = [p["caret_or_loose"] / max(1, p["deps"]) for p in packages if p.get("deps")]
    loose_ratio = sum(loose_ratio_vals) / len(loose_ratio_vals) if loose_ratio_vals else 0.0
    sec = 40 * ratio_curve(secret_total, 0, 40)
    sec += 15 if env_ignored else 0
    sec += 15 if has_deny else 0
    sec += 15 if root_license else 0
    sec += 15 * ratio_curve(loose_ratio, 1.0, 0.0)
    sec = clamp(sec)
    d7 = Dimension("security", "Security & supply-chain hygiene", 4, round(sec, 1), {
        "secret_like_hits_excl_test_context": secret_total,
        "secret_like_hits_test_context": secret_testctx,
        "secret_hit_files": [{"path": r.path, "hits": [[h[0], h[1]] for h in r.secret_hits[:5]]} for r in secret_files[:40]],
        "env_ignored": env_ignored, "cargo_deny_toml": has_deny, "root_license_file": root_license,
        "loose_version_ratio_mean": round(loose_ratio, 3),
        "note": "Secret scan is pattern-based (values never printed). Zero hits ≠ audited-safe; run cargo audit/deny + npm audit.",
    })
    if secret_total >= 5:
        add_blocker("P0", "security", "various", f"{secret_total} secret-like assignments outside test contexts in tracked source",
                    "see report.json secret_hit_files (lines+kinds only); rotate any real credentials and purge from history", "L")
    elif secret_total or secret_testctx:
        add_blocker("P1", "security", "various",
                    f"{secret_total} secret-like hit(s) outside test contexts + {secret_testctx} in test/redaction contexts — manual triage required",
                    "test-context hits are typically synthetic tokens exercising redaction (asserts/seed helpers); verify each line in report.json before dismissing", "S")
    if not root_license:
        add_blocker("P1", "security", "root", "No LICENSE file at repository root",
                    "workspace declares MIT in Cargo.toml but no license text ships; vendored/ffmpeg licenses exist separately", "S")
    if not has_deny:
        add_blocker("P2", "security", "root", "cargo-deny config missing (deny.toml)", "dependency license/ban advisories unenforced", "S")
    dims.append(d7)

    # ---- D8 documentation accuracy ---------------------------------------------------
    md_files = [r for r in recs if r.lang == "markdown"]
    md_links = sum(r.md_links_total for r in md_files)
    md_broken = sum(r.md_links_broken for r in md_files)
    readme_claims = parse_readme_claims(root)
    doc_score = 40 * ratio_curve(md_broken, 0, max(50, md_links) if md_links else 50)
    doc_score += 30 * ratio_curve(len(md_files) / max(1, len(recs)), 0.05, 0.6)  # band: some docs good, docs-dominated bad
    doc_score += 30
    for k in ("tracked_files", "commits", "tauri_commands"):
        claim = readme_claims.get(k)
        actual = {"tracked_files": git.get("tracked_count") or len(recs), "commits": git.get("commit_count"),
                  "tauri_commands": tauri_matrix["defined"]}.get(k)
        if claim is None or not isinstance(actual, int):
            doc_score -= 10
        elif actual and abs(claim - actual) / actual > 0.10:
            doc_score -= 10
    doc_score = clamp(doc_score)
    if code_only:
        doc_score = 0.0  # documentation excluded by instruction; dimension reports exclusion, not quality
    d8 = Dimension("docs", "Documentation presence & accuracy", 2, round(doc_score, 1), {
        "markdown_files": len(md_files), "relative_links": md_links, "broken_relative_links": md_broken,
        "readme_claims": readme_claims,
        "documentation_excluded": code_only,
        "measured": {"tracked_or_scanned_files": len(recs), "commits": git.get("commit_count"),
                     "tauri_defined": tauri_matrix["defined"], "tauri_registered": tauri_matrix["registered"]},
        "broken_link_examples": [{"path": r.path, "targets": r.md_broken_examples} for r in md_files if r.md_links_broken][:20],
    })
    if md_links and md_broken / md_links > 0.15:
        add_blocker("P2", "docs", "docs", f"{md_broken}/{md_links} relative doc links are broken",
                    "documentation link rot hides drift; fix or prune dead docs", "M")
    c = readme_claims
    tracked_n = git.get("tracked_count") or len(recs)
    if c.get("tracked_files") and abs(c["tracked_files"] - tracked_n) / max(1, tracked_n) > 0.05:
        add_blocker("P2", "docs", "root", "README headline file count has drifted from the tree",
                    f"README claims {c['tracked_files']} tracked files, git ls-files --cached counts {tracked_n}", "S")
    dims.append(d8)

    # ---- D9 release & packaging ---------------------------------------------------------
    packaging_files = [r.path for r in recs if r.plane == "release"]
    tauri_conf = next((r for r in recs if r.path.endswith("tauri.conf.json")), None)
    bundle_info: dict = {}
    if tauri_conf:
        try:
            obj = json.loads((root / tauri_conf.path).read_text(encoding="utf-8", errors="replace"))
            b = obj.get("bundle", {}) if isinstance(obj.get("bundle"), dict) else {}
            bundle_info = {"targets": b.get("targets"), "icon_present": bool(b.get("icon")),
                           "publisher": b.get("publisher"), "identifier": obj.get("identifier"),
                           "version": str(obj.get("version", "")),
                           "signing_hint": {k: k in json.dumps(obj) for k in ("sign", "certificate", "updater")}}
        except Exception as e:  # noqa: BLE001
            bundle_info = {"parse_error": str(e)[:120]}
    has_changelog = any(r.path.lower().endswith(("changelog.md", "changes.md", "history.md")) for r in recs)
    has_wix = any(p.lower().endswith(".wxs") for p in packaging_files)
    rel_score = (30 if packaging_files else 0) + (20 if has_wix else 0) + (20 if bundle_info else 0) \
        + (15 if bundle_info.get("icon_present") else 0) + (15 if has_changelog else 0)
    signing_hint = bundle_info.get("signing_hint", {}) if bundle_info else {}
    any_signing = any(signing_hint.values()) if isinstance(signing_hint, dict) else False
    editor_pkg = next((p for p in packages if p.get("manifest") == "apps/editor-ui/package.json"), {})
    bundle_ver = str(bundle_info.get("version", "")) if bundle_info else ""
    ver_mismatch = bool(bundle_ver and editor_pkg.get("version") and bundle_ver != str(editor_pkg.get("version")))
    if not any_signing:
        rel_score -= 25
    if ver_mismatch:
        rel_score -= 15
    if bundle_info and not bundle_info.get("publisher"):
        rel_score -= 10
    rel_score = clamp(rel_score)
    d9 = Dimension("release", "Release & packaging readiness", 2, round(rel_score, 1), {
        "packaging_files": packaging_files, "bundle": bundle_info,
        "changelog_present": has_changelog, "wix_installer_present": has_wix,
        "note": "Signing/notarization/update-channel require executed release evidence; presence of WiX alone is not shippable.",
    })
    if not any_signing:
        add_blocker("P1", "release", "shell", "No code-signing/updater configuration in tauri bundle",
                    "signing_hint all false in tauri.conf.json; unsigned builds will be blocked by Gatekeeper/SmartScreen", "L")
    if ver_mismatch:
        add_blocker("P2", "release", "shell", "Bundle version disagrees with editor-ui package version",
                    f"tauri.conf version {bundle_ver} vs apps/editor-ui/package.json {editor_pkg.get('version')}", "S")
    if not has_changelog:
        add_blocker("P2", "release", "root", "No CHANGELOG found", "release notes discipline absent", "S")
    if bundle_info and not bundle_info.get("icon_present"):
        add_blocker("P2", "release", "shell", "Tauri bundle has no icon configured", "installer/app identity incomplete", "S")
    dims.append(d9)

    # ---- D10 repo hygiene ------------------------------------------------------------------
    status_total = git.get("status_total", 0)
    dup_groups = duplicate_groups(recs)
    dup_wasted = sum(g["wasted_bytes"] for g in dup_groups)
    big_binaries = [r for r in recs if r.size > 5 * 1024 * 1024]
    empty_files = [r.path for r in recs if r.size == 0 and r.path not in ("Cargo.toml",)]
    hy = 40 * ratio_curve(status_total / max(1, len(recs)), 0.0, 0.10)
    hy += 25 * ratio_curve(dup_wasted / max(1, sum(r.size for r in recs)), 0.0, 0.10)
    hy += 20 * ratio_curve(len(big_binaries), 0, 20)
    hy += 15 * ratio_curve(len(empty_files), 0, 40)
    hy = clamp(hy)
    d10 = Dimension("hygiene", "Repository hygiene & working-tree state", 1, round(hy, 1), {
        "git_status_entries": status_total, "git_status_buckets": git.get("status_buckets"),
        "duplicate_groups": len(dup_groups), "duplicate_wasted_bytes": dup_wasted,
        "files_over_5mib": [{"path": r.path, "mib": round(r.size / 1048576, 1)} for r in sorted(big_binaries, key=lambda r: -r.size)[:25]],
        "empty_files": empty_files[:25], "empty_file_count": len(empty_files),
        "vendored_files": sum(1 for r in recs if r.vendored),
        "total_bytes": sum(r.size for r in recs),
    })
    if status_total > 50:
        add_blocker("P1", "hygiene", "root", f"Working tree is heavily dirty ({status_total} git status entries)",
                    "152+ modified / untracked / deleted paths — analyzer measured the tree as-is; commit or stash before any release cut", "M")
    if dup_wasted > 50 * 1024 * 1024:
        add_blocker("P2", "hygiene", "root", f"{dup_wasted//1048576} MiB duplicated in identical-content files",
                    f"{len(dup_groups)} duplicate groups (same SHA-256); see report.json duplicates", "M")
    dims.append(d10)

    # ---- overall ------------------------------------------------------------------------------
    total_w = sum(d.weight for d in dims) or 1.0
    overall = sum(d.score * d.weight for d in dims) / total_w
    p0 = [b for b in blockers if b.severity == "P0"]
    order = {"P0": 0, "P1": 1, "P2": 2}
    blockers.sort(key=lambda b: (order[b.severity], b.dimension, b.subsystem, b.title))
    if p0:
        overall = min(overall, 59.0)
    if d2.score < 40:
        overall = min(overall, 69.0)
    return dims, round(overall, 1), blockers


def duplicate_groups(recs: list[FileRec]) -> list[dict]:
    by_hash: dict[str, list[FileRec]] = defaultdict(list)
    for r in recs:
        if r.sha256 and r.size > 0:
            by_hash[r.sha256].append(r)
    groups = []
    for sha, flist in by_hash.items():
        if len(flist) > 1:
            size = flist[0].size
            groups.append({"sha256": sha[:16], "size": size, "count": len(flist),
                           "wasted_bytes": size * (len(flist) - 1),
                           "paths": sorted(r.path for r in flist)})
    groups.sort(key=lambda g: -g["wasted_bytes"])
    return groups


def parse_readme_claims(root: Path) -> dict:
    p = root / "Readme.md"
    out: dict = {"tracked_files": None, "commits": None, "tauri_commands": None}
    if not p.exists():
        return out
    t = p.read_text(encoding="utf-8", errors="replace")
    m = re.search(r"tracked[-%20]*(\d[\d,]*)", t)
    if m:
        out["tracked_files"] = int(m.group(1).replace(",", ""))
    m = re.search(r"commits-(\d+)", t)
    if m:
        out["commits"] = int(m.group(1))
    m = re.search(r"(\d+)%20commands%20defined|commands defined[=:%20]*(\d+)|IPC-(\d+)", t)
    if m:
        g = next((x for x in m.groups() if x), None)
        if g:
            out["tauri_commands"] = int(g)
    return out


# --------------------------------------------------------------------------
# Tauri surface matrix
# --------------------------------------------------------------------------

def build_tauri_matrix(recs: list[FileRec]) -> dict:
    defined: dict[str, str] = {}
    registered: dict[str, str] = {}
    called: dict[str, list[str]] = defaultdict(list)
    for r in recs:
        for name in r.tauri_defined:
            defined.setdefault(name, r.path)
        for k, v in r.counts.items():
            if k.startswith("handler_registered:"):
                registered[k.split(":", 1)[1]] = r.path
        if not r.is_test:
            for name in r.invokes:
                if r.path not in called[name]:
                    called[name].append(r.path)
    # A command counts as called if any invoke string equals it (direct name match).
    # Only own octavius_* names can be judged against generate_handler!; plugin:*
    # commands are registered through Tauri plugin builders, not the handler list.
    defined_names = set(defined)
    registered_names = set(registered)
    called_names = set(called.keys())
    own_called_names = {k for k in called_names if k.startswith("octavius_")}
    return {
        "defined": len(defined_names),
        "registered": len(registered_names),
        "called_distinct": len(called_names),
        "called_not_registered": len(own_called_names - registered_names),
        "defined_not_registered": len(defined_names - registered_names),
        "registered_not_defined_here": len(registered_names - defined_names),
        "registered_not_called": len((registered_names & defined_names) - called_names),
        "called_not_registered_names": sorted(own_called_names - registered_names)[:60],
        "defined_not_registered_names": sorted(defined_names - registered_names)[:60],
        "defined_sample": {k: defined[k] for k in sorted(defined)[:10]},
        "note": "Registration parsed from generate_handler! in app.rs (balanced-bracket scan, cfg attrs stripped); "
                "defined parsed from #[tauri::command] attrs (allowing pub/pub(crate)/async and intervening attrs); called parsed from TS "
                "invoke() string literals. Commands reached only via the generic octavius_dispatch router are not expected "
                "as TS literals, so registered_not_called is informational and does not lower the architecture score. "
                "Runtime-dynamic invokes are invisible to static scan.",
    }


# --------------------------------------------------------------------------
# Workflow inventory
# --------------------------------------------------------------------------

def inventory_workflows(root: Path, recs: list[FileRec]) -> list[dict]:
    out = []
    wf_recs = [r for r in recs if r.path.startswith(".github/workflows/")]
    for r in sorted(wf_recs, key=lambda x: x.path):
        text = (root / r.path).read_text(encoding="utf-8", errors="replace")
        name_m = re.search(r"^name:\s*(.+)$", text, re.M)
        jobs = re.findall(r"^  ([A-Za-z0-9_-]+):\s*$", text, re.M)
        runs = []
        for line in text.splitlines():
            s = line.strip()
            if s.startswith("run:") and s[4:].strip():
                runs.append(s[4:].strip())
            elif re.match(r"^\s*-\s*run:\s*", line):
                runs.append(re.sub(r"^\s*-\s*run:\s*", "", line).strip())
        # block-scalar run: captures following indented lines crudely
        path_filtered = ("paths:" in text) or ("paths-ignore:" in text)
        always_on = not path_filtered and ("push:" in text or "pull_request:" in text)
        out.append({"file": r.path, "name": name_m.group(1).strip() if name_m else None,
                    "jobs": jobs, "run_commands": runs, "path_filtered": path_filtered,
                    "always_on_trigger": always_on, "lines": r.lines})
    return out


# --------------------------------------------------------------------------
# Rendering
# --------------------------------------------------------------------------

def bar(score: float, width: int = 24) -> str:
    filled = int(round(score / 100 * width))
    return "█" * filled + "░" * (width - filled)


def subsystem_rollup(recs: list[FileRec]) -> list[dict]:
    by: dict[str, list[FileRec]] = defaultdict(list)
    for r in recs:
        by[r.subsystem].append(r)
    rows = []
    for sub in sorted(by):
        flist = by[sub]
        src = [r for r in flist if r.own_source and not r.is_test]
        tst = [r for r in flist if r.is_test]
        rows.append({
            "subsystem": sub, "plane": flist[0].plane,
            "files": len(flist), "source_files": len(src), "test_files": len(tst),
            "code_lines": sum(r.code for r in flist), "comment_lines": sum(r.comment for r in flist),
            "blank_lines": sum(r.blank for r in flist), "total_lines": sum(r.lines for r in flist),
            "bytes": sum(r.size for r in flist),
            "todo": sum(v for r in flist for k, v in r.counts.items() if k.startswith("marker_")),
            "over400": sum(1 for r in flist if r.own_source and r.lines > LINE_LIMIT_WARN),
            "vendored": flist[0].vendored,
            "top_files": [{"path": r.path, "lines": r.lines, "code": r.code}
                          for r in sorted(flist, key=lambda r: -r.lines)[:6]],
        })
    return rows


def render_markdown(ctx: dict) -> str:
    L: list[str] = []
    a = L.append
    overall = ctx["overall"]
    dims: list[Dimension] = ctx["dims"]
    a("# Octavius Studio Native — Whole-Repository Deep Analysis\n")
    a(f"Generated by `tools/analyze_repo.py` · root `{ctx['root']}` · "
      f"scan mode: {ctx['discovery']['mode']} · wall time {ctx['seconds']:.1f}s\n")
    a("> Scope honesty: every discovered file was hashed and, when textual and under the "
      "8 MiB cap, scanned **line by line**. Binary files are hashed/sized but not line-scanned "
      "(they have no lines). Static presence ≠ behavior — scores are an upper bound until the "
      "optional `--run-checks` executions (and full test suites) are run.\n")

    a("## 1. Executive summary\n")
    a(f"- **Files scanned:** {ctx['file_count']} ({sum(1 for r in ctx['recs'] if r.line_scanned)} line-scanned, "
      f"{sum(1 for r in ctx['recs'] if r.binary)} binary-hashed)")
    a(f"- **Total lines (text files):** {sum(r.lines for r in ctx['recs']):,} "
      f"· code-ish {sum(r.code for r in ctx['recs']):,} · comments {sum(r.comment for r in ctx['recs']):,} · blank {sum(r.blank for r in ctx['recs']):,}")
    a(f"- **Git:** branch `{ctx['git']['branch']}` · HEAD `{ctx['git']['head_short']}` · "
      f"{ctx['git']['commit_count']} commits · working tree entries **{ctx['git']['status_total']}** "
      f"(buckets: {ctx['git']['status_buckets']})")
    a(f"- **Overall production readiness: {overall:.1f}/100 — grade {grade_of(overall)}** "
      f"({sum(1 for b in ctx['blockers'] if b.severity=='P0')} P0 blockers, "
      f"{sum(1 for b in ctx['blockers'] if b.severity=='P1')} P1, {sum(1 for b in ctx['blockers'] if b.severity=='P2')} P2)")
    a(f"- **Distance to production:** {100 - overall:.1f} points. The single largest gaps are listed in §7; "
      "clearing every P0 is a precondition for calling any subsystem 'production-ready', regardless of score.\n")

    a("## 2. Production-readiness scorecard (all terms)\n")
    a("| Dimension | Weight | Score | Grade | Bar |")
    a("|---|---:|---:|---|---|")
    for d in dims:
        a(f"| {d.title} | {d.weight:.0f}% | {d.score:.1f} | {d.grade} | `{bar(d.score)}` |")
    a(f"| **OVERALL** | 100% | **{overall:.1f}** | **{grade_of(overall)}** | `{bar(overall)}` |\n")
    a("Score caps applied: any P0 blocker caps overall at 59; test-evidence dimension <40 caps at 69. "
      "Weights are documented judgment, not measurement — see §9 for formulas.\n")

    a("## 3. Subsystem dossiers\n")
    a("| Subsystem | Plane | Files | Src | Tests | Code LOC | TODO | >400-line files |")
    a("|---|---|---:|---:|---:|---:|---:|---:|")
    for s in ctx["subsystems"]:
        a(f"| `{s['subsystem']}` | {s['plane']} | {s['files']} | {s['source_files']} | {s['test_files']} | "
          f"{s['code_lines']:,} | {s['todo']} | {s['over400']} |")
    a("")
    for s in ctx["subsystems"]:
        a(f"### `{s['subsystem']}` ({s['plane']}) — {s['files']} files, {s['code_lines']:,} code lines, "
          f"{s['test_files']} test files\n")
        a(f"- Lines: {s['total_lines']:,} total · {s['comment_lines']:,} comment · {s['blank_lines']:,} blank · "
          f"{s['bytes']/1048576:.1f} MiB")
        a(f"- TODO/FIXME/HACK/XXX: {s['todo']} · own-source files over 400 lines: {s['over400']}")
        if s["top_files"]:
            a("- Largest files: " + "; ".join(f"`{t['path']}` ({t['lines']})" for t in s["top_files"]))
        a("")

    a("## 4. Language & file inventory\n")
    a("| Language | Files | Code LOC |")
    a("|---|---:|---:|")
    lang_rows: Counter[str] = Counter()
    lang_loc: Counter[str] = Counter()
    for r in ctx["recs"]:
        lang_rows[r.lang or "(binary/other)"] += 1
        lang_loc[r.lang or "(binary/other)"] += r.code
    for lang, n in lang_rows.most_common():
        a(f"| {lang} | {n} | {lang_loc[lang]:,} |")
    a("")
    a("Largest files overall:\n")
    for r in sorted(ctx["recs"], key=lambda x: -x.lines)[:20]:
        a(f"- `{r.path}` — {r.lines:,} lines · {r.code:,} code · subsystem `{r.subsystem}`")
    a("")

    a("## 5. Relationships\n")
    cg = ctx["cargo"]
    a(f"### Rust crate graph — {cg['crate_count']} manifests, {len(cg['workspaces'])} workspace roots, "
      f"{len(cg['path_edges'])} path-dependency edges, crate cycles: {cg['crate_cycles'] or 'none'}\n")
    a("| Workspace | Expanded members |")
    a("|---|---:|")
    for w in cg["workspaces"]:
        a(f"| `{w['manifest']}` | {w.get('member_count', 0)} |")
    a("")
    a("Path-dependency edges (from → to crate):\n")
    seen_edges = sorted({(e["from_crate"], e["to_crate"]) for e in cg["path_edges"]})
    for frm, to in seen_edges[:120]:
        a(f"- `{frm}` → `{to}`")
    if len(seen_edges) > 120:
        a(f"- …and {len(seen_edges) - 120} more (full list in report.json)")
    a("")
    tg = ctx["ts_graph"]
    a(f"### TypeScript import graph — {tg['edges_total']} resolved edges, "
      f"{tg['unresolved_total']} unresolved relative imports, {len(tg['cycles'])} cycle group(s)\n")
    if tg["cycles"]:
        a("Cycle groups (SCCs):")
        for c in tg["cycles"]:
            a("- " + ", ".join(f"`{x}`" for x in c[:8]) + (" …" if len(c) > 8 else ""))
    else:
        a("- No import cycles detected.")
    a("\nMost-imported files (in-degree):")
    for h in tg["most_imported"][:15]:
        a(f"- `{h['file']}` ← {h['in_degree']}")
    a("\nLargest importers (out-degree):")
    for h in tg["hubs_out"][:15]:
        a(f"- `{h['file']}` → {h['out_degree']}")
    a(f"\nOrphan candidates (no inbound import; excludes tests/barrels/app entries): **{tg['orphan_count']}** "
      f"(first 25 in report.json)")
    a("")
    tm = ctx["tauri"]
    a(f"### Tauri command surface — defined {tm['defined']} · registered {tm['registered']} · called {tm['called_distinct']}\n")
    a(f"- Called but NOT registered: **{tm['called_not_registered']}** {tm['called_not_registered_names']}")
    a(f"- Defined but NOT registered: **{tm['defined_not_registered']}** {tm['defined_not_registered_names']}")
    a(f"- Registered but not defined in-tree: {tm['registered_not_defined_here']} · "
      f"registered+defined but never called from TS literals: {tm['registered_not_called']}")
    a(f"\n> {tm['note']}\n")

    parity_dim = next((d for d in dims if d.key == "parity"), None)
    a("## 6. Professional parity benchmark — DaVinci Resolve & Premiere Pro baseline\n")
    if parity_dim is not None:
        ev = parity_dim.evidence
        a(f"Parity score **{parity_dim.score:.1f}/100** (weight 20%) · features: "
          f"{ev.get('present')} PRESENT · {ev.get('partial')} PARTIAL · {ev.get('absent')} ABSENT · "
          f"critical-absent: {ev.get('critical_absent') or 'none'}\n")
        a("Sources (fetched for this baseline):")
        for s in ev.get("sources", []):
            a(f"- {s}")
        a(f"\n> {ev.get('method', '')}\n")
        a("| Area | Feature | Professional standard (Resolve / Premiere) | Critical | Probe hits | Verdict | Sample evidence |")
        a("|---|---|---|---|---|---|---|")
        for f in ev.get("features", []):
            sample = ", ".join(f"`{p}`" for p in f.get("sample_files", [])[:2]) or "—"
            a(f"| {f['area']} | `{f['feature']}` | {f['professional_standard']} | "
              f"{'YES' if f['critical'] else 'no'} | {f['probe_hits_own_source_non_test']} | "
              f"**{f['verdict']}** | {sample} |")
        a("")
        a("### Human evaluation — semantic judgment beyond pattern counts\n")
        a("Method: source reading of load-bearing paths, live gate/typecheck execution, and numeric formula comparison. "
          "Pattern probes above support these notes; they do not replace them.\n")
        if ev.get("human_evaluation"):
            for note in ev.get("human_evaluation", []):
                a(f"- {note}")
        else:
            a("- Human evaluation excluded in this run. Reason: --code-only reanalysis uses code evidence only.")
        a("")
    a("## 7. Cross-cutting evidence\n")
    a(f"- Duplicate-content groups: {len(ctx['duplicates'])} · wasted bytes {ctx['dup_wasted']:,}")
    a(f"- Secret-like hits (pattern-only, values never stored): "
      f"{sum(len(r.secret_hits) for r in ctx['recs'])} in "
      f"{sum(1 for r in ctx['recs'] if r.secret_hits)} files")
    a(f"- Parse failures: {sum(1 for r in ctx['recs'] if r.parse_error)} "
      f"(JSON/TOML validated; oversized-cap notes excluded from this count in report.json)")
    a(f"- Broken relative markdown links: {sum(r.md_links_broken for r in ctx['recs'])}")
    if ctx.get("executed") is not None:
        a("\n### Executed checks (`--run-checks`)\n")
        for e in ctx["executed"]:
            st = "SKIPPED" if e.get("skipped") else f"exit {e.get('exit_code')}"
            a(f"- **{e['name']}** — {st} ({e.get('seconds', '?')}s) · `{e['command']}`")
            for line in (e.get("output_tail") or [])[-6:]:
                a(f"  - {line}")
    else:
        a("\n### Executed checks\n- Not run. Re-run with `--run-checks` to execute the fast gates and record real exit codes.\n")

    a("## 8. Blockers — distance to production (P0 → P2)\n")
    if not ctx["blockers"]:
        a("No blockers recorded.\n")
    for b in ctx["blockers"]:
        a(f"- **[{b.severity}] {b.title}** · dimension `{b.dimension}` · subsystem `{b.subsystem}` · effort {b.effort}\n"
          f"  - Evidence: {b.evidence}")
    a("")

    a("## 9. Per-dimension evidence\n")
    for d in dims:
        a(f"### {d.title} — {d.score:.1f}/100 (weight {d.weight:.0f}%, grade {d.grade})\n")
        a("```json")
        a(json.dumps(d.evidence, indent=1, ensure_ascii=False)[:6000])
        a("```\n")

    a("## 10. Method, formulas & limits\n")
    a("- Discovery: `git ls-files --cached --others --exclude-standard` (or `--include-ignored` walk). "
      "Ignored trees (node_modules, target, dist payloads) are excluded by default and stated in the header.")
    a("- Every textual file ≤8 MiB is decoded UTF-8/replacement and scanned line-by-line for: symbols, "
      "imports, debt markers, panic-path calls (unwrap/expect/panic), TS `any`/suppressions, console/debug calls, "
      "secret-like patterns (kind+line only), architecture-evidence patterns, markdown links, JSON/TOML validity.")
    a("- Relationships: Cargo path-dependency graph (tomllib), TS relative-import resolution with SCC cycle detection, "
      "Tauri defined/registered/called set algebra, SHA-256 duplicate groups.")
    a("- Scoring: each dimension is a transparent weighted curve over measured ratios (see per-dimension evidence). "
      "Overall = weighted mean, capped at 59 with any P0 open and at 69 when test evidence <40. "
      "Caps encode the project rule: compilation/unit tests ≠ production integration.")
    a("- Limits: no execution by default (no cargo/tsc/test runs); coverage is proxied by test-file test-LOC ratios, "
      "not line coverage; dynamic invokes/imports and macro-generated commands are invisible statically; "
      "comment/code line split is a per-language heuristic; `any` counting is substring-based and may over/under-count.")
    a("- To convert this upper bound into acceptance evidence: run `--run-checks`, then the tiered suites "
      "(`cargo check` → targeted tests → full crate suites → workspace suite) and the editor typecheck/tests, "
      "and re-run this analyzer to confirm the static blockers cleared.")
    a("")
    a("## 11. What 'production-ready' still requires (checklist derived from blockers)\n")
    seen: set[str] = set()
    for b in ctx["blockers"]:
        key = (b.severity, b.dimension)
        a(f"- [{b.severity}] ({b.dimension}) {b.title} — subsystem `{b.subsystem}`, effort {b.effort}")
        seen.add(key)
    if not ctx["blockers"]:
        a("- No static blockers; remaining work is execution evidence (suites, parity gates, release signing drills).")
    a("")
    return "\n".join(L)


def render_console(ctx: dict) -> str:
    lines: list[str] = []
    lines.append(f"Scanned {ctx['file_count']} files ({sum(r.code for r in ctx['recs']):,} code lines) in {ctx['seconds']:.1f}s")
    lines.append(f"Overall production readiness: {ctx['overall']:.1f}/100 (grade {grade_of(ctx['overall'])})")
    for d in ctx["dims"]:
        lines.append(f"  {d.title:<58} {d.score:5.1f} {d.grade} {bar(d.score, 16)} (w {d.weight:.0f}%)")
    p0 = sum(1 for b in ctx["blockers"] if b.severity == "P0")
    p1 = sum(1 for b in ctx["blockers"] if b.severity == "P1")
    p2 = sum(1 for b in ctx["blockers"] if b.severity == "P2")
    lines.append(f"Blockers: {p0} P0 · {p1} P1 · {p2} P2 — details in REPORT.md §8 (parity benchmark §6)")
    for b in ctx["blockers"][:8]:
        lines.append(f"  [{b.severity}] {b.title[:110]}")
    lines.append(f"Reports: {ctx['out_dir']}/REPORT.md · report.json · files.csv")
    return "\n".join(lines)


# --------------------------------------------------------------------------
# Main
# --------------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Octavius whole-repo deep analyzer")
    ap.add_argument("--root", default=None, help="repo root (default: parent of tools/ if run from tools/, else cwd)")
    ap.add_argument("--out-dir", default=None, help="output dir (default: <root>/analysis-output)")
    ap.add_argument("--include-ignored", action="store_true",
                    help="walk the filesystem including gitignored trees (still skips .git/node_modules/target)")
    ap.add_argument("--run-checks", action="store_true", help="execute fast repo gates and record exit codes")
    ap.add_argument("--code-only", action="store_true",
                    help="exclude all documentation (.md/.rst and docs/ tree) from discovery; code and config only")
    ap.add_argument("--fail-under", type=float, default=None, help="exit 1 if overall readiness < threshold")
    args = ap.parse_args(argv)

    try:
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, ValueError):
        pass
    t0 = time.time()
    if args.root:
        root = Path(args.root).resolve()
    else:
        here = Path(__file__).resolve()
        cand = here.parent.parent if here.parent.name == "tools" else Path.cwd()
        root = cand if (cand / "Readme.md").exists() or (cand / ".git").exists() else Path.cwd()
    if not root.exists():
        print(f"ERROR: root does not exist: {root}", file=sys.stderr)
        return 2

    rel_files, discovery = discover_files(root, args.include_ignored, args.code_only)
    if not rel_files:
        print("ERROR: no files discovered", file=sys.stderr)
        return 2
    relset = set(rel_files)

    recs: list[FileRec] = []
    for rel in rel_files:
        recs.append(scan_file(root, rel))

    cargo = parse_cargo_graph(root, relset)
    ts_graph = build_ts_graph(recs, relset)
    packages = inventory_packages(root, relset)
    git = git_evidence(root)
    wf_recs_probe = [r for r in recs if r.path.startswith(".github/workflows/")]
    workflows = inventory_workflows(root, recs) if wf_recs_probe else []
    tauri_matrix = build_tauri_matrix(recs)
    executed = run_checks(root) if args.run_checks else None

    dup_blocks = duplicate_blocks(root, recs)
    dims, overall, blockers = assess(recs, cargo, ts_graph, packages, git, workflows,
                                     tauri_matrix, root, executed, dup_blocks, args.code_only)
    duplicates = duplicate_groups(recs)
    ctx = {
        "root": str(root), "discovery": discovery, "seconds": time.time() - t0,
        "recs": recs, "file_count": len(recs), "cargo": cargo, "ts_graph": ts_graph,
        "packages": packages, "git": git, "workflows": workflows, "tauri": tauri_matrix,
        "executed": executed, "dims": dims, "overall": overall, "blockers": blockers,
        "subsystems": subsystem_rollup(recs), "duplicates": duplicates,
        "dup_wasted": sum(g["wasted_bytes"] for g in duplicates),
        "out_dir": "",
    }

    out_dir = Path(args.out_dir).resolve() if args.out_dir else (root / "analysis-output")
    out_dir.mkdir(parents=True, exist_ok=True)
    ctx["out_dir"] = str(out_dir)

    (out_dir / "REPORT.md").write_text(render_markdown(ctx), encoding="utf-8")

    report = {
        "generated_by": "tools/analyze_repo.py",
        "root": str(root), "discovery": discovery, "scan_seconds": round(ctx["seconds"], 1),
        "file_count": len(recs),
        "overall_readiness": overall, "overall_grade": grade_of(overall),
        "dimensions": [{"key": d.key, "title": d.title, "weight": d.weight, "score": d.score,
                        "grade": d.grade, "evidence": d.evidence,
                        "blockers": [b.to_json() for b in d.blockers]} for d in dims],
        "blockers": [b.to_json() for b in blockers],
        "subsystems": ctx["subsystems"],
        "cargo": {"crate_count": cargo["crate_count"], "workspaces": cargo["workspaces"],
                  "path_edges": cargo["path_edges"], "parse_errors": cargo["parse_errors"],
                  "crate_cycles": cargo["crate_cycles"]},
        "ts_graph": ts_graph, "tauri": tauri_matrix, "packages": packages,
        "workflows": workflows, "git": git, "executed_checks": executed, "duplicate_blocks": dup_blocks,
        "duplicates": duplicates,
        "files": [r.to_json() for r in recs],
    }
    (out_dir / "report.json").write_text(json.dumps(report, indent=1, ensure_ascii=False), encoding="utf-8")

    with (out_dir / "files.csv").open("w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)
        w.writerow(["path", "subsystem", "plane", "ext", "lang", "size", "lines", "code", "comment",
                    "blank", "is_test", "vendored", "binary", "sha256_16", "parse_error"])
        for r in recs:
            w.writerow([r.path, r.subsystem, r.plane, r.ext, r.lang, r.size, r.lines, r.code,
                        r.comment, r.blank, r.is_test, r.vendored, r.binary, r.sha256[:16],
                        (r.parse_error or "")[:120]])

    print(render_console(ctx))
    if args.fail_under is not None and overall < args.fail_under:
        print(f"FAIL: overall readiness {overall} < --fail-under {args.fail_under}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
