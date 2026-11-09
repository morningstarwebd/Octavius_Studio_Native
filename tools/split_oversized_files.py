#!/usr/bin/env python3
"""
split_oversized_files.py — mechanical, compiler-verified splitter for oversized
Rust and TypeScript/TSX source files in this repository.

Scope: apps/ and rust/ only (filmcraft-main, native, verify are out of scope).

Guarantees:
  * dry-run unless --apply is passed
  * every file is backed up before touching; failed files are rolled back
  * per split file: Biome check (with safe --write autofix) on the files it created
  * per run, Phase B: cargo check --all-targets / tsc --noEmit, diffed against a
    pre-split baseline; compiler errors whose files map back to a split roll back
    just those splits (bounded rounds), then re-check
  * optional node --test before/after comparison; NEW failing tests are reported
    (no auto-rollback — that decision stays with you)
  * --strip-console: remove single-line console.log/debug/info/trace(...) in
    created files; multiline ones are kept and reported for manual review
  * report written to .split_report.json (+ per-run backup dir .split_backup_<ts>/)

Limitations (by design):
  * this is a MECHANICAL split, not a re-architecture. Parts are named part_NN;
    use --names for a semantic map:
      { "apps/editor-ui/src/x.ts": ["helpers", "renderer"] }
  * TS value-circular imports across parts are possible in theory; tsc + your
    test suite decide. If tsc fails, the offending split is rolled back automatically.
  * macro_rules! defined and used across parts is handled via #[macro_use] on a
    macro_00 part; anything more exotic is caught by cargo check -> rollback.
  * Biome gate is differential: the split may not INCREASE diagnostic count vs the
    original file. Pre-existing lint issues travel with the code (they are not fixed
    unless --strip-console removes console lines, which also counts toward the diff).
  * Exit code: 0 = clean run, 1 = failures/rollbacks/new test failures/unmapped gate
    errors, 2 = restore error. Every --apply writes a manifest.json into the backup
    dir so --restore removes exactly what the run created (byte-identical roundtrip).

Usage:
  py tools/split_oversized_files.py                  # dry run: list targets
  py tools/split_oversized_files.py --apply          # split everything eligible
  py tools/split_oversized_files.py --apply --only transitions_registry
  py tools/split_oversized_files.py --apply --limit 5
  py tools/split_oversized_files.py --restore .split_backup_20261109_101500
"""
from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
from collections import Counter
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AREAS = ("apps", "rust")
SOURCE_EXTS = {".rs", ".ts", ".tsx"}
SKIP_DIR_NAMES = {
    "node_modules", "target", "dist", "build", ".next", "out",
    "coverage", "filmcraft-main", ".git",
}
DATA_PATH_RE = re.compile(
    r"(data[\\/]fonts[\\/])|(fonts_registry[\\/](families|rows)[\\/])"
    r"|(_tables\.rs$)|(\.tables\.)",
    re.IGNORECASE,
)
GENERATED_MARKER_RE = re.compile(r"(@generated|AUTO-?GENERATED|This file is generated)", re.IGNORECASE)
TEST_PATH_RE = re.compile(
    r"([\\/]tests?[\\/])|(_test\.rs$)|(_tests\.rs$)|(\.test\.(ts|tsx)$)|(\.spec\.(ts|tsx)$)|(^|[\\/])tests\.rs$",
    re.IGNORECASE,
)

# ---------------------------------------------------------------------- scan

def iter_source_files(root: Path, areas):
    for area in areas:
        base = root / area
        if not base.exists():
            continue
        for p in base.rglob("*"):
            if not p.is_file():
                continue
            if p.name.endswith(".d.ts"):
                continue
            if p.suffix not in SOURCE_EXTS:
                continue
            if set(p.parts) & SKIP_DIR_NAMES:
                continue
            yield p


def classify(rel: str, text: str) -> str:
    head = "\n".join(text.splitlines()[:25])
    if GENERATED_MARKER_RE.search(head):
        return "generated"
    if DATA_PATH_RE.search(rel):
        return "data"
    if TEST_PATH_RE.search(rel):
        return "test"
    return "source"


def count_lines(p: Path) -> int:
    with p.open("r", encoding="utf-8", errors="replace") as f:
        return sum(1 for _ in f)

# --------------------------------------------------- brace-depth scanner (rs/ts)

def line_depths(text: str, lang: str):
    """Return (depth_after_line, lines). Raises ValueError on unrecoverable input."""
    lines = text.splitlines(keepends=True)
    depths = [0] * len(lines)
    if not lines:
        return depths, lines
    depth = 0
    line_idx = 0
    i, n = 0, len(text)
    while i < n:
        ch = text[i]
        # nested block comments
        if text.startswith("/*", i):
            j, level = i + 2, 1
            while j < n and level:
                if text.startswith("/*", j):
                    level += 1
                    j += 2
                elif text.startswith("*/", j):
                    level -= 1
                    j += 2
                else:
                    j += 1
            for _ in range(text.count("\n", i, j)):
                depths[line_idx] = depth
                line_idx += 1
            i = j
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j == -1 else j
            continue
        # Rust raw strings: r"...", r#"..."#, br#"..."#
        if lang == "rs" and ch in "rRbB":
            m = re.match(r'[rR][bB]?(#+)?"', text[i:i + 14])
            if m:
                term = '"' + (m.group(1) or "")
                end = text.find(term, i + m.end())
                if end == -1:
                    raise ValueError("unterminated raw string")
                end += len(term)
                for _ in range(text.count("\n", i, end)):
                    depths[line_idx] = depth
                    line_idx += 1
                i = end
                continue
        if ch == '"':
            j = i + 1
            while j < n:
                cj = text[j]
                if cj == "\\":
                    j += 2
                    continue
                if cj == '"':
                    j += 1
                    break
                if cj == "\n" and lang != "rs":
                    break
                j += 1
            for _ in range(text.count("\n", i, j)):
                depths[line_idx] = depth
                line_idx += 1
            i = j
            continue
        if ch == "'" and lang == "ts":
            j = i + 1
            while j < n:
                cj = text[j]
                if cj == "\\":
                    j += 2
                    continue
                if cj == "'":
                    j += 1
                    break
                if cj == "\n":
                    break
                j += 1
            for _ in range(text.count("\n", i, j)):
                depths[line_idx] = depth
                line_idx += 1
            i = j
            continue
        if ch == "'" and lang == "rs":
            if re.match(r"'(\\.|[^\\'\n])'", text[i:i + 6]):  # char literal
                i += 2
                continue
            i += 1  # lifetime apostrophe
            continue
        if ch == "`" and lang == "ts":  # template literal with ${} nesting
            j, brace_stack = i + 1, 0
            while j < n:
                cj = text[j]
                if cj == "\\":
                    j += 2
                    continue
                if cj == "`" and brace_stack == 0:
                    j += 1
                    break
                if text.startswith("${", j):
                    brace_stack += 1
                    depth += 1
                    depths[line_idx] = depth
                    j += 2
                    continue
                if cj == "}" and brace_stack > 0:
                    brace_stack -= 1
                    depth -= 1
                    depths[line_idx] = depth
                    j += 1
                    continue
                if cj == "\n":
                    depths[line_idx] = depth
                    line_idx += 1
                j += 1
            i = j
            continue
        if ch == "\n":
            depths[line_idx] = depth
            line_idx += 1
            i += 1
            continue
        if ch == "{":
            depth += 1
            i += 1
            continue
        if ch == "}":
            depth -= 1
            if depth < 0:
                raise ValueError("brace underflow (regex or literal confusion)")
            i += 1
            continue
        i += 1
    return depths, lines

# ---------------------------------------------------------------- item finder

RS_ITEM_START = re.compile(
    r"^(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:async\s+)?(?:unsafe\s+)?"
    r"(?:extern\s*(?:\"[^\"]*\")?\s+)?"
    r"(?:(?:fn|struct|enum|union|trait|impl|mod|const|static|type|use)\b|macro_rules!)"
)
TS_ITEM_START = re.compile(
    r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?"
    r"(?:async\s+)?(?:function|class|interface|type|enum|const|let|var|namespace|module)\s"
)
TS_BARE_EXPORT_FROM = re.compile(r"^export\s+(\*|type\s*\{[^}]*\}|\{[^}]*\})\s+from\s")
TS_IMPORT_START = re.compile(r"^import\b")
META_LINE = re.compile(r"^\s*(#\[|///|//!|//|/\*|\*)")

def find_items(lines, depths, lang):
    """(kind, start_line, end_line) 0-based inclusive; start includes leading attrs/docs."""
    item_re = RS_ITEM_START if lang == "rs" else TS_ITEM_START
    n = len(lines)
    items, pending = [], []
    i = 0
    while i < n:
        stripped = lines[i].strip()
        depth_here = depths[i - 1] if i > 0 else 0
        if depth_here == 0 and (stripped == "" or META_LINE.match(lines[i])):
            pending.append(i)
            i += 1
            continue
        is_item = False
        if depth_here == 0:
            if item_re.match(stripped):
                is_item = True
            elif lang == "ts" and (TS_BARE_EXPORT_FROM.match(stripped) or TS_IMPORT_START.match(stripped)):
                is_item = True
        if is_item:
            start = pending[0] if pending else i
            pending = []
            j = i
            while True:
                depth_after = depths[j] if j < len(depths) else 0
                if depth_after == 0:
                    break
                j += 1
                if j >= n:
                    j = n - 1
                    break
            items.append((stripped.split()[0], start, j))
            i = j + 1
            continue
        pending.append(i)  # free-floating token at depth 0: attach to next item
        i += 1
    return items

def chunk_items(items, cap):
    chunks, cur, cur_lines = [], [], 0
    for it in items:
        span = it[2] - it[1] + 1
        if cur and cur_lines + span > cap:
            chunks.append(cur)
            cur, cur_lines = [], 0
        cur.append(it)
        cur_lines += span
    if cur:
        chunks.append(cur)
    return chunks

# ---------------------------------------------------------------- helpers

def find_crate_src(file: Path):
    d = file.parent
    while True:
        cargo = d / "Cargo.toml"
        if cargo.exists():
            txt = cargo.read_text(encoding="utf-8", errors="replace")
            if re.search(r"^\[package\]", txt, re.M):
                return d, txt
        if d.parent == d:
            return None, None
        d = d.parent

def module_path_for(file: Path, crate_dir: Path) -> str | None:
    src = crate_dir / "src"
    base = src if src.exists() else crate_dir
    try:
        rel = file.relative_to(base).with_suffix("")
    except ValueError:
        return None
    parts = list(rel.parts)
    if parts and parts[-1] in ("mod", "lib", "main"):
        parts = parts[:-1]
    return "::".join(parts) if parts else None

def crate_package_name(cargo_txt: str | None) -> str | None:
    if not cargo_txt:
        return None
    m = re.search(r'^name\s*=\s*"([^"]+)"', cargo_txt, re.M)
    return m.group(1) if m else None

def first_code_idx(lines, s, e):
    j = s
    while j <= e:
        st = lines[j].strip()
        if st and not st.startswith(("#", "//", "/*", "*")):
            return j
        j += 1
    return s

def fix_relative_path(p: str) -> str:
    if p.startswith("./"):
        return "../" + p[2:]
    if p.startswith("../"):
        return "../" + p
    return p

def rewrite_relative_paths(block: str) -> str:
    return re.sub(
        r"(from\s*|import\s*\(\s*|import\s*|export\s+[^'\"]*from\s*)(['\"])(\.[^'\"]*)\2",
        lambda m: m.group(1) + m.group(2) + fix_relative_path(m.group(3)) + m.group(2),
        block,
    )

def _norm_line(l: str, lang_prefix: str | None = None) -> str:
    l = re.sub(r"^pub\(in crate(::[A-Za-z0-9_:]+)?\) ", "", l)  # forced visibility (rust)
    l = re.sub(r"^export ", "", l)                             # forced export (ts)
    if l.startswith("use super::*;"):
        return ""
    return l


def integrity_report(original_text: str, new_texts):
    def norm(l):
        return _norm_line(l)
    def skip(l):
        return bool(CONSOLE_ONE_LINE.match(l)) or bool(re.match(r"^\s*(import\b|export\b|export\s+type\b)", l))
    orig = Counter(norm(l) for l in original_text.splitlines() if l.strip() and not skip(l))
    new = Counter(norm(l) for t in new_texts for l in t.splitlines() if l.strip() and not CONSOLE_ONE_LINE.match(l))
    missing = [l for l, c in orig.items() if new[l] < c]
    return missing

# ---------------------------------------------------------------- rust transform


def transform_rust(file: Path, rel: str, cap: int, names):
    text = file.read_text(encoding="utf-8")
    lines = text.splitlines(keepends=True)
    depths, _ = line_depths(text, "rs")
    items = find_items(lines, depths, "rs")

    crate_dir, cargo_txt = find_crate_src(file)
    mod_path = module_path_for(file, crate_dir) if crate_dir else None
    crate_name = crate_package_name(cargo_txt)

    header_items, macro_items, body_items = [], [], []
    for it in items:
        fc = first_code_idx(lines, it[1], it[2])
        head = lines[fc].strip()
        if head.startswith("use") or head.startswith("pub use"):
            header_items.append(it)
        elif head.startswith("macro_rules!") or (
            any(lines[k].strip().startswith("macro_rules!") for k in range(it[1], min(it[1] + 3, it[2] + 1)))
        ):
            macro_items.append(it)
        else:
            body_items.append(it)

    name_list = list(names.get(rel) or [])
    total_parts = len(chunk_items(body_items, cap)) + (1 if macro_items else 0)
    if name_list and len(name_list) != total_parts:
        raise ValueError(f"names map for {rel} has {len(name_list)} entries, expected {total_parts}")

    def take_name():
        if name_list:
            n = name_list.pop(0)
            if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", n):
                raise ValueError(f"invalid part name {n!r}")
            return n
        return None

    # leading inner attrs / module docs stay at the top of the mod file
    head_extra, stop = [], 0
    for idx, ln in enumerate(lines):
        s = ln.strip()
        if s.startswith("#![") or s.startswith("//!"):
            head_extra.append(ln)
            stop = idx + 1
        else:
            break

    parts = []  # (part_name, content)
    if macro_items:
        mname = take_name() or "macro_00"
        body = [ln for (_, s, e) in ((k, a, b) for k, a, b in macro_items) for ln in lines[s:e + 1]]
        parts.append((mname, "//! Macro definitions (split module, mechanical).\nuse super::*;\n\n" + "".join(body)))

    chunk_cap = max(50, cap - 6)
    chunks = chunk_items(body_items, chunk_cap)
    auto = 0
    for ci, ch in enumerate(chunks):
        s, e = min(it[1] for it in ch), max(it[2] for it in ch)
        body, depth = [], 0
        for ln in lines[s:e + 1]:
            st = ln.strip()
            if depth == 0 and st and not st.startswith(("#", "//")):
                if RS_ITEM_START.match(st) and not st.startswith(("pub", "use", "macro_rules")):
                    kw = re.search(r"\b(fn|struct|enum|union|trait|impl|mod|const|static|type)\b", st)
                    if kw and kw.group(1) != "impl":  # impls carry no visibility modifier
                        vis = f"pub(in crate::{mod_path}) " if mod_path else "pub(in crate) "
                        ln = vis + ln
            depth += ln.count("{") - ln.count("}")
            body.append(ln)
        auto += 1
        pname = take_name() or f"part_{auto:02d}"
        parts.append((pname, f"//! Part {ci + 1} of the split module (mechanical; logic unchanged).\nuse super::*;\n\n" + "".join(body)))

    out = list(head_extra)
    if not out:
        out.append("//! Split module (mechanical restructure — logic unchanged).\n")
    out.append("\n")
    for (_, s, e) in header_items:
        out.extend(lines[s:e + 1])
    if header_items:
        out.append("\n")
    for i, (nme, _) in enumerate(parts):
        out.append(f"#[macro_use]\nmod {nme};\n" if (macro_items and i == 0) else f"mod {nme};\n")
    out.append("\n")
    for i, (nme, _) in enumerate(parts):
        if macro_items and i == 0:
            continue
        out.append(f"pub(crate) use {nme}::*;\n")

    return "".join(out), parts, crate_name

# ---------------------------------------------------------------- ts transform

TS_DECL = re.compile(
    r"^(export\s+)?(default\s+)?(declare\s+)?(abstract\s+)?(async\s+)?"
    r"(function|class|interface|type|enum|const|let|var|namespace|module)\s+([A-Za-z_$][\w$]*)\b"
)

def ts_import_bindings(block: str):
    bindings = []
    m = re.match(r"\s*import\s+type\s+", block)
    body = block
    m2 = re.match(r"\s*import\s+([A-Za-z_$][\w$]*)\s*[,\n]", body)
    if m2:
        bindings.append(m2.group(1))
    m3 = re.match(r"\s*import\s+([A-Za-z_$][\w$]*)\s*from", body)
    if m3:
        bindings.append(m3.group(1))
    m4 = re.match(r"\s*import\s+\*\s*as\s+([A-Za-z_$][\w$]*)", body)
    if m4:
        bindings.append(m4.group(1))
    mm = re.search(r"\{([^}]*)\}", body, re.S)
    if mm:
        for piece in mm.group(1).split(","):
            piece = piece.strip()
            if not piece:
                continue
            piece = re.sub(r"^type\s+", "", piece)
            piece = piece.split(" as ")[-1].strip()
            if re.fullmatch(r"[A-Za-z_$][\w$]*", piece):
                bindings.append(piece)
    return list(dict.fromkeys(bindings))

def transform_ts(file: Path, rel: str, cap: int, names):
    text = file.read_text(encoding="utf-8")
    lines = text.splitlines(keepends=True)
    depths, _ = line_depths(text, "ts")
    items = find_items(lines, depths, "ts")

    import_items, reexport_items, body_items = [], [], []
    for it in items:
        fc = first_code_idx(lines, it[1], it[2])
        head = lines[fc].strip()
        if head.startswith("import"):
            import_items.append(it)
        elif TS_BARE_EXPORT_FROM.match(head):
            reexport_items.append(it)
        else:
            body_items.append(it)

    name_list = list(names.get(rel) or [])
    chunk_cap = max(50, cap - 6)
    chunks = chunk_items(body_items, chunk_cap)
    if name_list and len(name_list) != len(chunks):
        raise ValueError(f"names map for {rel} has {len(name_list)} entries, expected {len(chunks)}")
    names_list = [(name_list[i] if name_list else f"part_{i + 1:02d}") for i in range(len(chunks))]
    for n in names_list:
        if not re.fullmatch(r"[A-Za-z_$][\w$-]*", n):
            raise ValueError(f"invalid part name {n!r}")

    # top-level declared names per chunk (exported or not) + type-ness + export status
    declared = []  # (chunk_idx, name, is_type, originally_exported, is_default)
    for ci, ch in enumerate(chunks):
        for it in ch:
            fc = first_code_idx(lines, it[1], it[2])
            head = lines[fc].strip()
            m = TS_DECL.match(head)
            if m:
                declared.append((ci, m.group(7), m.group(6) in ("interface", "type"),
                                 bool(m.group(1)), head.startswith("export default")))
            elif head.startswith("export default "):
                declared.append((ci, "default", False, True, True))

    # force-export every top-level declaration so sibling parts can import it
    forced_parts = []
    for ci, ch in enumerate(chunks):
        blocks = []
        for it in ch:
            blocks.append("".join(lines[it[1]:it[2] + 1]))
        out_blocks = []
        for it, blk in zip(ch, blocks):
            fc_rel = None
            blines = blk.splitlines(keepends=True)
            depth = 0
            for bi, bl in enumerate(blines):
                st = bl.strip()
                if depth == 0 and st and not st.startswith(("//", "/*", "*")):
                    fc_rel = bi
                    break
                depth += bl.count("{") - bl.count("}")
            if fc_rel is not None:
                head = blines[fc_rel].strip()
                if TS_DECL.match(head) and not head.startswith("export"):
                    blines[fc_rel] = "export " + blines[fc_rel]
            out_blocks.append("".join(blines))
        forced_parts.append("".join(out_blocks))

    parts = []
    for ci in range(len(chunks)):
        body = forced_parts[ci]
        sib = []
        for dj in range(len(chunks)):
            if dj == ci:
                continue
            used = {n for (dk, n, _, _, _) in declared
                    if dk == dj and n != "default"
                    and re.search(rf"\b{re.escape(n)}\b", body)}
            type_names = sorted({n for (dk, n, is_type, _, _) in declared
                                 if dk == dj and is_type and n in used})
            default_names = sorted({n for (dk, n, is_type, _, is_default) in declared
                                    if dk == dj and not is_type and is_default and n in used})
            val_names = sorted({n for (dk, n, is_type, _, is_default) in declared
                                if dk == dj and not is_type and n in used and not is_default})
            if type_names:
                sib.append(f"import type {{ {', '.join(type_names)} }} from './{names_list[dj]}';")
            for n in default_names:  # default-exported decl used by name — needs a default import
                sib.append(f"import {n} from './{names_list[dj]}';")
            if val_names:
                sib.append(f"import {{ {', '.join(val_names)} }} from './{names_list[dj]}';")
        ext = []
        for (_, s, e) in import_items:
            block = "".join(lines[s:e + 1])
            bindings = ts_import_bindings(block)
            keep = (not bindings) or any(re.search(rf"\b{re.escape(b)}\b", body) for b in bindings)
            if keep:
                ext.append(rewrite_relative_paths(block.rstrip("\n")))
        content = f"// Part {ci + 1} of the split module (mechanical; logic unchanged).\n"
        if sib:
            content += "\n".join(sib) + "\n"
        if ext:
            content += "\n".join(ext) + "\n"
        content += "\n" + body
        parts.append((names_list[ci], content))

    # index: re-export ONLY the names the original module exported (public API unchanged)
    value_by_part, type_by_part, default_part = {}, {}, None
    for ci, name, is_type, originally_exported, is_default in declared:
        if not originally_exported:
            continue
        if is_default:  # `export default ...` — not re-exported by name
            if default_part is None:
                default_part = ci
            continue
        (type_by_part if is_type else value_by_part).setdefault(ci, []).append(name)

    idx = ["// Split module entry point (mechanical restructure — public API unchanged).\n"]
    for (_, s, e) in reexport_items:
        idx.append(rewrite_relative_paths("".join(lines[s:e + 1]).rstrip("\n")) + "\n")
    for ci in sorted(value_by_part):
        idx.append(f"export {{ {', '.join(sorted(value_by_part[ci]))} }} from './{names_list[ci]}';\n")
    for ci in sorted(type_by_part):
        idx.append(f"export type {{ {', '.join(sorted(type_by_part[ci]))} }} from './{names_list[ci]}';\n")
    if default_part is not None:
        idx.append(f"export {{ default }} from './{names_list[default_part]}';\n")

    return "".join(idx), parts

# ---------------------------------------------------------------- verify / apply

def backup_file(backup_root: Path, file: Path):
    rel = file.relative_to(ROOT)
    dest = backup_root / rel
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(file, dest)

# ------------------------------------------------------------ verification gates

def find_upward(start: Path, marker: str) -> Path | None:
    d = start
    while True:
        if (d / marker).exists():
            return d
        if d.parent == d:
            return None
        d = d.parent


def package_root_of(p: Path) -> Path | None:
    return find_upward(p.parent if p.is_file() else p, "package.json")


def biome_root_of(p: Path) -> Path | None:
    return find_upward(p.parent if p.is_file() else p, "biome.json")


def biome_diagnostic_count(files: list[Path], cwd: Path) -> tuple[int | None, str]:
    """Count diagnostics via --reporter=json (robust vs text parsing)."""
    code, out = biome_run(files, cwd, ["--reporter", "json"])
    if code == -1:
        return None, out
    # biome prints JSON to stdout (diagnostics + summary); tolerate trailing noise
    start = out.find("{")
    try:
        data, _end = json.JSONDecoder().raw_decode(out[start:])
        diags = data.get("diagnostics", [])
        return len(diags), out[-2000:]
    except Exception:
        return None, out[-2000:]


def biome_safe_write(files: list[Path], cwd: Path) -> tuple[bool, str]:
    code, out = biome_run(files, cwd, ["--write"])
    if code == 0:
        return True, out
    code2, out2 = biome_run(files, cwd, ["--apply"])  # biome <1.8 flag
    return code2 == 0, out2


CONSOLE_ONE_LINE = re.compile(r"^\s*console\.(log|debug|info|trace)\s*\(")


def strip_console_calls(text: str):
    """Remove single-line console.log/debug/info/trace(...) statements.
    Multi-line console calls are kept and counted for manual review."""
    out, removed, multiline = [], 0, 0
    for line in text.splitlines(keepends=True):
        if CONSOLE_ONE_LINE.match(line):
            if line.count("(") == line.count(")"):
                removed += 1
                continue
            multiline += 1
        out.append(line)
    return "".join(out), removed, multiline


def norm_path(s: str) -> str:
    return s.replace("\\", "/").lower().rstrip("/")


def paths_match(err_path: str, written_abs_path: str) -> bool:
    """error paths may be package-relative; written paths are absolute."""
    ep = norm_path(err_path).removeprefix("./")
    wp = norm_path(written_abs_path)
    if ep == wp:
        return True
    return wp.endswith("/" + ep)


def biome_bin(cwd: Path):
    """Direct JS entrypoint for @biomejs/biome (npx is only a .cmd shim on Windows)."""
    d = cwd
    while True:
        cand = d / "node_modules" / "@biomejs" / "biome" / "bin" / "biome"
        if cand.exists():
            return cand
        if d.parent == d:
            return None
        d = d.parent


def tsc_bin(cwd: Path):
    """Direct JS entrypoint for typescript's tsc."""
    d = cwd
    while True:
        cand = d / "node_modules" / "typescript" / "bin" / "tsc"
        if cand.exists():
            return cand
        if d.parent == d:
            return None
        d = d.parent


def biome_run(files: list[Path], cwd: Path, args_extra: list[str]) -> tuple[int, str]:
    bin_path = biome_bin(cwd)
    if bin_path is None:
        return -1, "biome binary not found under node_modules/@biomejs/biome/bin/biome"
    rel_files = [str(f.relative_to(cwd)) for f in files]
    cmd = ["node", str(bin_path), "check"] + args_extra + rel_files
    try:
        res = subprocess.run(cmd, cwd=str(cwd), capture_output=True,
                             encoding="utf-8", errors="replace", timeout=900)
        return res.returncode, (res.stdout or "") + "\n" + (res.stderr or "")
    except (FileNotFoundError, subprocess.TimeoutExpired) as e:
        return -1, f"biome failed to run: {e}"


def cargo_check(crate_dir: Path, pkg: str) -> tuple[int, str, set[str]]:
    """Returns (error_count, output_tail, set_of_error_file_paths_normalized)."""
    try:
        res = subprocess.run(
            ["cargo", "check", "--all-targets", "-p", pkg, "--message-format", "short"],
            cwd=str(crate_dir), capture_output=True, encoding="utf-8", errors="replace", timeout=3600,
        )
        out = res.stdout + "\n" + res.stderr
    except FileNotFoundError:
        return 999, "cargo not found on PATH", set()
    except subprocess.TimeoutExpired:
        return 999, "cargo check timed out", set()
    err_lines = [l for l in out.splitlines() if re.search(r"error(\[|:)", l)]
    paths = set()
    for l in err_lines:
        m = re.match(r"^((?:[A-Za-z]:)?[^\s('\"]+\.rs):\d+:\d+:\s*error", l)
        if m:
            paths.add(norm_path(m.group(1)))
    return len(err_lines), out[-4000:], paths


def tsc_check(pkg_dir: Path) -> tuple[int, str, set[str]]:
    """Returns (error_count, output_tail, set_of_error_file_paths_normalized)."""
    bin_path = tsc_bin(pkg_dir)
    if bin_path is None:
        return 999, "typescript tsc binary not found under node_modules/typescript/bin/tsc", set()
    try:
        res = subprocess.run(
            ["node", str(bin_path), "--noEmit"], cwd=str(pkg_dir), capture_output=True, encoding="utf-8", errors="replace", timeout=3600,
        )
        out = res.stdout + "\n" + res.stderr
    except FileNotFoundError:
        return 999, "node not found on PATH", set()
    except subprocess.TimeoutExpired:
        return 999, "tsc timed out", set()
    err_lines = [l for l in out.splitlines() if re.search(r"error TS\d+", l)]
    paths = set()
    for l in err_lines:
        m = re.match(r"^((?:[A-Za-z]:)?[^\s('\"]+\.tsx?)\(\d+,\d+\):\s*error TS\d+", l.strip())
        if m:
            paths.add(norm_path(m.group(1)))
    return len(err_lines), out[-4000:], paths


def run_node_tests(pkg_dir: Path) -> tuple[set[str], str]:
    """Run editor-ui's node --test suite. Returns (failing_test_files, tail)."""
    import glob as _glob
    tests = sorted(_glob.glob(str(pkg_dir / "tests" / "*.test.ts")))
    if not tests:
        return set(), "no tests found"
    try:
        res = subprocess.run(
            ["node", "--import", "tsx", "--test"] + tests,
            cwd=str(pkg_dir), capture_output=True, encoding="utf-8", errors="replace", timeout=3600,
        )
        out = res.stdout + "\n" + res.stderr
    except (FileNotFoundError, subprocess.TimeoutExpired) as e:
        return set(), f"tests failed to run: {e}"
    failing = set()
    for m in re.finditer(r"not ok[^\n]*(?:\n(?:.*\n){0,8})", out):
        block = m.group(0)
        fm = re.search(r"tests[\\/][\w.-]+\.test\.ts", block)
        if fm:
            failing.add(fm.group(0).replace("\\", "/"))
    return failing, out[-2000:]


def crate_context_of(file: Path):
    d = file.parent
    while True:
        cargo = d / "Cargo.toml"
        if cargo.exists():
            txt = cargo.read_text(encoding="utf-8", errors="replace")
            if re.search(r"^\[package\]", txt, re.M):
                m = re.search(r'^name\s*=\s*"([^"]+)"', txt, re.M)
                return d, (m.group(1) if m else None)
        if d.parent == d:
            return None, None
        d = d.parent


def main():
    global ROOT
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--max-lines", type=int, default=500)
    ap.add_argument("--areas", nargs="+", default=list(AREAS), choices=AREAS)
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--include-data", action="store_true")
    ap.add_argument("--only", default=None)
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--names", default=None, help="JSON map: relpath -> [part names]")
    ap.add_argument("--no-verify", action="store_true", help="skip ALL gates (fast, unsafe — not recommended)")
    ap.add_argument("--strip-console", action="store_true",
                    help="remove single-line console.log/debug/info/trace(...) statements in created files (multiline ones are reported, not removed)")
    ap.add_argument("--skip-baseline", action="store_true",
                    help="disable ALL differential gates (cargo/tsc/tests/biome-comparison); biome --write autofix still runs. You take responsibility for verification. Not recommended.")
    ap.add_argument("--skip-tests", action="store_true", help="skip the node --test before/after comparison")
    ap.add_argument("--restore", default=None, metavar="BACKUP_DIR")
    ap.add_argument("--report", default=None)
    args = ap.parse_args()

    root = Path(args.root).resolve()
    ROOT = root

    if args.restore:
        backup = Path(args.restore)
        if not backup.is_dir():
            print(f"backup dir not found: {backup}", file=sys.stderr)
            return 2
        manifest = backup / "manifest.json"
        if manifest.exists():
            data = json.loads(manifest.read_text(encoding="utf-8"))
            removed_files = removed_dirs = 0
            for rel in data.get("created_files", []):
                dest = root / rel
                if dest.is_file():
                    dest.unlink()
                    removed_files += 1
            for rel in sorted(data.get("created_dirs", []), key=len, reverse=True):
                try:
                    (root / rel).rmdir()  # only succeeds if empty — never deletes user files
                    removed_dirs += 1
                except OSError:
                    pass
            count = 0
            for rel in data.get("originals", []):
                src = backup / rel
                if src.is_file():
                    dest = root / rel
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(src, dest)
                    count += 1
            print(f"restored {count} originals, removed {removed_files} created files/dirs artifacts ({removed_dirs} dirs) from {backup}")
            return 0
        # legacy backup without manifest: restore originals only, keep created files (conservative)
        count = 0
        for src in backup.rglob("*"):
            if src.is_file():
                rel = src.relative_to(backup)
                dest = root / rel
                dest.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(src, dest)
                count += 1
        print(f"restored {count} originals from {backup} (no manifest found — created part files were NOT removed)")
        return 0

    report_path = Path(args.report) if args.report else root / ".split_report.json"
    names = json.loads(Path(args.names).read_text(encoding="utf-8")) if args.names else {}
    only_re = re.compile(args.only) if args.only else None

    stats = {
        "scanned": 0, "already_ok": 0, "split": 0,
        "skipped_data": [], "skipped_generated": [],
        "parse_errors": [], "failed": [], "rolled_back": [],
        "biome_fixed": [], "console_removed": 0, "console_manual_review": [],
        "biome_diagnostics": {},
        "baseline": {}, "final_gates": {}, "new_test_failures": [], "gates_skipped": [],
        "actions": [],
    }

    targets = []
    for p in iter_source_files(root, tuple(args.areas)):
        stats["scanned"] += 1
        rel = str(p.relative_to(root)).replace("\\", "/")
        if only_re and not only_re.search(rel):
            continue
        n = count_lines(p)
        if n <= args.max_lines:
            stats["already_ok"] += 1
            continue
        cat = classify(rel, p.read_text(encoding="utf-8", errors="replace"))
        if cat == "data" and not args.include_data:
            stats["skipped_data"].append(f"{rel} ({n} lines)")
            continue
        if cat == "generated":
            stats["skipped_generated"].append(f"{rel} ({n} lines)")
            continue
        targets.append((p, rel, n, cat))

    targets.sort(key=lambda t: -t[2])
    if args.limit:
        targets = targets[: args.limit]

    print(f"scanned={stats['scanned']}  already_ok(<={args.max_lines})={stats['already_ok']}  to_split={len(targets)}")
    print(f"skipped_data={len(stats['skipped_data'])}  skipped_generated={len(stats['skipped_generated'])}")

    if not args.apply:
        for _, rel, n, cat in targets:
            print(f"  [{cat:6}] {n:5}  {rel}")
        print("\nDRY RUN — nothing changed. Re-run with --apply to split (backups + biome/tsc/cargo/test gates + auto-rollback).")
        report_path.write_text(json.dumps(stats, indent=2, default=str), encoding="utf-8")
        return 0

    stamp = datetime.now(timezone.utc).strftime("%Y%m%d_%H%M%S")
    backup_root = root / f".split_backup_{stamp}"
    backup_root.mkdir(parents=True, exist_ok=True)
    print(f"backups -> {backup_root}")

    # ---- Phase 0: baseline (differential gates) — snapshot pre-split error counts
    workspaces: dict[Path, str] = {}   # crate_dir -> package name
    packages: set[Path] = set()        # package dirs for tsc
    test_packages: set[Path] = set()   # package dirs with a node --test suite
    biome_baselines: dict[str, int] = {}  # rel -> diagnostics in the ORIGINAL file
    for p, rel, _n, _cat in targets:
        if p.suffix == ".rs":
            d, pkg = crate_context_of(p)
            if d and pkg:
                workspaces[d] = pkg
        else:
            pkg_root = package_root_of(p)
            if pkg_root:
                packages.add(pkg_root)
                if (pkg_root / "tests").is_dir() and list((pkg_root / "tests").glob("*.test.ts")):
                    test_packages.add(pkg_root)

    if not args.no_verify and not args.skip_baseline:
        for d, pkg in workspaces.items():
            print(f"baseline cargo check [{pkg}] ...")
            errs, out, _paths = cargo_check(d, pkg)
            if errs == 999:
                stats["gates_skipped"].append(f"cargo:{pkg}: {out}")
            else:
                stats["baseline"][f"cargo:{pkg}"] = errs
        for pkg_root in packages:
            print(f"baseline tsc --noEmit [{pkg_root.relative_to(root)}] ...")
            errs, out, _paths = tsc_check(pkg_root)
            if errs == 999:
                stats["gates_skipped"].append(f"tsc:{pkg_root.relative_to(root)}: {out}")
            else:
                stats["baseline"][f"tsc:{pkg_root.relative_to(root)}"] = errs
        if not args.skip_tests:
            for pkg_root in test_packages:
                print(f"baseline node --test [{pkg_root.relative_to(root)}] ...")
                failing, out = run_node_tests(pkg_root)
                if out.startswith("tests failed to run"):
                    stats["gates_skipped"].append(f"test:{pkg_root.relative_to(root)}: {out}")
                else:
                    stats["baseline"][f"test:{pkg_root.relative_to(root)}"] = sorted(failing)
        for p, rel, _n, _cat in targets:
            if p.suffix == ".rs":
                continue
            bdir = biome_root_of(p)
            if bdir is None:
                continue
            print(f"baseline biome diagnostics [{rel}] ...")
            cnt, out = biome_diagnostic_count([p], bdir)
            if cnt is None:
                stats["gates_skipped"].append(f"biome:{rel}: {out[:300]}")
            else:
                biome_baselines[rel] = cnt

    applied = {}  # rel -> bookkeeping dict for rollback / phase B

    for p, rel, n, cat in targets:
        lang = "rs" if p.suffix == ".rs" else "ts"
        ext = p.suffix.lstrip(".")
        try:
            original_text = p.read_text(encoding="utf-8")
        except Exception as e:
            stats["failed"].append(f"{rel}: unreadable: {e}")
            continue
        backup_file(backup_root, p)

        in_place = p.name.lower() in ("mod.rs", "lib.rs", "main.rs")
        base = p.parent if in_place else p.with_suffix("")
        if lang == "rs":
            index_name = p.name if in_place else "mod.rs"
        else:
            index_name = p.name if in_place else ("index.ts" if p.suffix == ".ts" else "index.tsx")
        # NOTE: TS in-place case (e.g. package.json "main" pointing at foo.ts via directory
        # resolution) does not exist for .ts entry files; in_place TS only via --only mod-like names.
        entry_path = p if in_place else base / index_name
        created_dir = not base.exists()

        try:
            if lang == "rs":
                mod_content, parts, crate_name = transform_rust(p, rel, args.max_lines, names)
            else:
                mod_content, parts = transform_ts(p, rel, args.max_lines, names)
        except Exception as e:
            stats["parse_errors"].append(f"{rel}: {e}")
            print(f"SKIP     {rel} ({e})")
            continue

        missing = integrity_report(original_text, [mod_content] + [c for _, c in parts])
        if missing:
            stats["failed"].append(f"{rel}: integrity check failed; {len(missing)} original lines not found in output")
            print(f"SKIP     {rel} (integrity check failed)")
            continue

        # write new layout
        try:
            base.mkdir(parents=True, exist_ok=True)
            written = []
            if args.strip_console:
                mod_content, r_mod, m_mod = strip_console_calls(mod_content)
                stripped_parts = []
                removed = r_mod
                multiline = m_mod
                for name, c in parts:
                    c2, r2, m2 = strip_console_calls(c)
                    stripped_parts.append((name, c2))
                    removed += r2
                    multiline += m2
                parts = stripped_parts
                stats["console_removed"] += removed
                if multiline:
                    stats["console_manual_review"].append(f"{rel}: {multiline} multiline console call(s) kept for manual review")
            for name, content in parts:
                dest = base / f"{name}.{ext}"
                dest.write_text(content, encoding="utf-8")
                written.append(dest)
            entry_path.write_text(mod_content, encoding="utf-8")
            written.append(entry_path)
            if p != entry_path:
                p.unlink()
        except Exception as e:
            for w in written:
                w.unlink(missing_ok=True)
            if created_dir:
                try:
                    base.rmdir()
                except OSError:
                    pass
            shutil.copy2(backup_root / rel, p)
            stats["failed"].append(f"{rel}: write error: {e}")
            print(f"FAIL     {rel} (write error)")
            continue

        def _rollback():
            nonlocal created_dir
            for w in written:
                w.unlink(missing_ok=True)
            if created_dir:
                try:
                    base.rmdir()
                except OSError:
                    pass
            shutil.copy2(backup_root / rel, p)

        # ---- per-file gate: Biome — no NEW diagnostics vs the original file
        try:
            biome_dir = biome_root_of(entry_path)
            if args.no_verify:
                biome_note = "verification skipped"
            elif lang == "ts" and biome_root_of(entry_path) is not None:
                biome_dir = biome_root_of(entry_path)
                if args.skip_baseline:  # explicit opt-out of differential gates: autofix only
                    ok_write, fixlog = biome_safe_write(written, biome_dir)
                    stats["biome_diagnostics"][rel] = {"before": None, "after": None, "autofixed": ok_write}
                    stats["biome_fixed"].append(rel)
                elif rel not in biome_baselines:
                    stats["gates_skipped"].append(f"biome:{rel}: gate skipped (no baseline)")
                    print(f"SKIP     {rel}: biome gate skipped (no baseline)")
                    continue
                else:
                    before_count = biome_baselines[rel]
                    ok_write, fixlog = biome_safe_write(written, biome_dir)
                    after_count, after_out = biome_diagnostic_count(written, biome_dir)
                    if after_count is None:
                        _rollback()
                        stats["rolled_back"].append(f"{rel}: biome check unparsable after write\n{after_out[:800]}")
                        print(f"ROLLBACK {rel} — biome output unparsable after write")
                        continue
                    stats["biome_diagnostics"][rel] = {"before": before_count, "after": after_count,
                                                        "autofixed": ok_write}
                    if after_count > before_count:
                        _rollback()
                        stats["rolled_back"].append(
                            f"{rel}: biome diagnostics increased ({before_count} -> {after_count})\n{after_out[:1500]}")
                        print(f"ROLLBACK {rel} — biome diagnostics increased {before_count} -> {after_count}")
                        continue
                biome_note = f"biome diagnostics {before_count} -> {after_count}"
                if after_count < before_count:
                    stats["biome_fixed"].append(f"{rel}: {before_count} -> {after_count}")
            elif lang == "ts":
                print(f"NOTE     {rel}: no biome.json found upward — per-file biome gate skipped")
        except Exception as e:
            _rollback()
            stats["rolled_back"].append(f"{rel}: biome gate error: {e}")
            print(f"ROLLBACK {rel} — original restored (gate error: {e})")
            continue

        applied[rel] = {
            "p": p, "entry_path": entry_path, "base": base,
            "written": written, "created_dir": created_dir,
            "in_place": p == entry_path, "lang": lang,
        }
        stats["split"] += 1
        stats["actions"].append(f"{rel} -> {entry_path.relative_to(root)} + {len(parts)} parts")
        print(f"SPLIT    {rel} -> {len(parts)} parts")

    # ---- Phase B: full compile/typecheck gates, differential vs baseline, with rollback rounds
    def rollback_split(rel: str) -> None:
        info = applied.get(rel)
        if not info:
            return
        for w in info["written"]:
            w.unlink(missing_ok=True)
        if info["created_dir"]:
            try:
                info["base"].rmdir()
            except OSError:
                pass
        shutil.copy2(backup_root / rel, info["p"])
        applied.pop(rel, None)
        stats["rolled_back"].append(f"{rel}: rolled back in Phase B gate")

    def split_paths(rel: str) -> set[str]:
        return {norm_path(str(w)) for w in applied[rel]["written"]}

    def hit_splits(paths: set[str], lang: str) -> list[str]:
        out = []
        for rel, info in applied.items():
            if info["lang"] != lang:
                continue
            if any(paths_match(ep, wp) for ep in paths for wp in split_paths(rel)):
                out.append(rel)
        return out

    if not args.no_verify and args.skip_baseline:
        print("WARNING: --skip-baseline was passed — compile/test gates (cargo check, tsc, node --test) are DISABLED.")
        print("         biome --write autofix still runs per file, but you are responsible for verification.")

    if not args.no_verify and not args.skip_baseline:
        for d, pkg in workspaces.items():
            base_key = f"cargo:{pkg}"
            if base_key not in stats["baseline"]:
                print(f"SKIP gate cargo [{pkg}]: no baseline (toolchain unavailable — see gates_skipped in report)")
                stats["gates_skipped"].append(f"cargo:{pkg}: gate skipped (no baseline)")
                continue
            base_errs = stats["baseline"][base_key]
            for rounds in range(8):
                errs, out, paths = cargo_check(d, pkg)
                if errs <= base_errs:
                    stats["final_gates"][f"cargo:{pkg}"] = {"baseline_errors": base_errs, "final_errors": errs, "status": "ok"}
                    print(f"gate cargo [{pkg}]: {base_errs} baseline -> {errs} errors")
                    break
                # roll back any split whose written files are referenced by the compiler
                hit = hit_splits(paths, "rs")
                stats["final_gates"][f"cargo:{pkg}"] = {"baseline_errors": base_errs, "final_errors": errs}
                if not hit:
                    print(f"gate cargo [{pkg}]: {errs} errors > baseline {base_errs}, but none map to split files — manual review required")
                    stats["final_gates"][f"cargo:{pkg}"]["status"] = "FAIL_unmapped_errors"
                    stats["final_gates"][f"cargo:{pkg}"]["log"] = out
                    break
                print(f"gate cargo [{pkg}]: {errs} errors > baseline {base_errs} — rolling back {len(hit)} split file(s), round {rounds + 1}")
                for rel in hit:
                    rollback_split(rel)
            else:
                stats["final_gates"][f"cargo:{pkg}"] = {"status": "FAIL_rounds_exhausted"}
        for pkg_root in packages:
            key = f"tsc:{pkg_root.relative_to(root)}"
            if key not in stats["baseline"]:
                print(f"SKIP gate tsc [{pkg_root.relative_to(root)}]: no baseline (toolchain unavailable — see gates_skipped in report)")
                stats["gates_skipped"].append(f"{key}: gate skipped (no baseline)")
                continue
            base_errs = stats["baseline"][key]
            for rounds in range(8):
                errs, out, paths = tsc_check(pkg_root)
                if errs <= base_errs:
                    stats["final_gates"][key] = {"baseline_errors": base_errs, "final_errors": errs, "status": "ok"}
                    print(f"gate tsc [{pkg_root.relative_to(root)}]: {base_errs} baseline -> {errs} errors")
                    break
                hit = hit_splits(paths, "ts")
                stats["final_gates"][key] = {"baseline_errors": base_errs, "final_errors": errs}
                if not hit:
                    print(f"gate tsc [{pkg_root.relative_to(root)}]: {errs} errors > baseline {base_errs}, but none map to split files — manual review required")
                    stats["final_gates"][key]["status"] = "FAIL_unmapped_errors"
                    stats["final_gates"][key]["log"] = out
                    break
                print(f"gate tsc [{pkg_root.relative_to(root)}]: {errs} errors > baseline {base_errs} — rolling back {len(hit)} split file(s), round {rounds + 1}")
                for rel in hit:
                    rollback_split(rel)
            else:
                stats["final_gates"][key] = {"status": "FAIL_rounds_exhausted"}
        if not args.skip_tests:
            for pkg_root in test_packages:
                key = f"test:{pkg_root.relative_to(root)}"
                print(f"running node --test [{pkg_root.relative_to(root)}] (after split) ...")
                failing, tail = run_node_tests(pkg_root)
                base_failing = set(stats["baseline"].get(key, []))
                new_failing = sorted(failing - base_failing)
                stats["final_gates"][key] = {"baseline_failing": sorted(base_failing),
                                             "final_failing": sorted(failing),
                                             "status": "ok" if not new_failing else "NEW_FAILURES"}
                if new_failing:
                    stats["new_test_failures"].extend(f"{pkg_root.relative_to(root)}: {f}" for f in new_failing)
                    print(f"NEW TEST FAILURES in {len(new_failing)} file(s): {new_failing}")
                else:
                    print(f"gate tests [{pkg_root.relative_to(root)}]: no new failures (baseline failing: {len(base_failing)})")

    manifest = {
        "originals": sorted(applied),
        "created_files": sorted({str(w.relative_to(root)).replace("\\", "/")
                                 for info in applied.values() for w in info["written"]}),
        "created_dirs": sorted((str(info["base"].relative_to(root)).replace("\\", "/")
                                for info in applied.values() if info["created_dir"]),
                               key=len, reverse=True),
    }
    try:
        (backup_root / "manifest.json").write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    except Exception as e:
        print(f"WARNING: could not write restore manifest to {backup_root}: {e}")

    report_path.write_text(json.dumps(stats, indent=2, default=str), encoding="utf-8")
    gate_failures = [k for k, v in stats["final_gates"].items() if v.get("status") != "ok"]
    print(f"\nsplit={stats['split']}  failed={len(stats['failed'])}  rolled_back={len(stats['rolled_back'])}  "
          f"biome_autofixed={len(stats['biome_fixed'])}  console_lines_removed={stats['console_removed']}")
    if stats["console_manual_review"]:
        print(f"console calls kept for manual review: {len(stats['console_manual_review'])} file(s)")
    if stats["gates_skipped"]:
        print(f"GATES SKIPPED (unverified!): {stats['gates_skipped']}")
    if stats["new_test_failures"]:
        print(f"NEW TEST FAILURES: {stats['new_test_failures']}")
    if gate_failures:
        print(f"GATE FAILURES (unmapped): {gate_failures}")
    print(f"report -> {report_path}")
    print(f"backup -> {backup_root}   (undo everything: py tools/split_oversized_files.py --restore {backup_root})")
    ok = (not stats["rolled_back"] and not stats["failed"] and not stats["new_test_failures"]
          and not gate_failures and not stats["gates_skipped"])
    return 0 if ok else 1

if __name__ == "__main__":
    sys.exit(main())
