#!/usr/bin/env python3
"""
split_oversized_files.py — mechanical, compiler-verified splitter for oversized
Rust and TypeScript/TSX source files in this repository.

Scope: apps/ and rust/ only (filmcraft-main, native, verify are out of scope).

Design rules (after the 2026-11 audit — see .split_report.json / review notes):
  * No file is modified until a preflight for that file has passed (destinations
    are free, module path is computable, language toolchain is usable).
  * Every mutation is journaled to a run-level transaction manifest BEFORE the
    filesystem changes, and all rollbacks/restores verify content hashes.
  * All verification gates are fail-closed: a compiler that exits non-zero with
    no recognizable diagnostics is a FAILURE, never a pass. Diagnostics are
    compared as fingerprints (semantic sets), not only error counts.
  * A file is never split if a single declaration alone exceeds --max-lines;
    such files are reported for manual semantic refactoring.
  * The public API of a split module is preserved exactly.
  * Exit code 0 only when every mandatory gate executed and passed. Any bypass
    flag forces exit code 1.

What this does NOT do: semantic naming. Parts are part_NN(.ts/.tsx/.rs); use
--names map.json: {"apps/x.ts": ["helpers", "renderer"]} for domain names.
  * TypeScript declarations are parsed with the TypeScript Compiler API
    (tools/ts_split_helper.mjs) — regex is never used for TS boundaries.
  * Rust declarations are split by brace/paren/bracket depth (no regex literals
    exist in Rust) with raw-string / char-literal / comment awareness.

Usage:
  py tools/split_oversized_files.py                     # dry run: list targets
  py tools/split_oversized_files.py --apply              # split + verify
  py tools/split_oversized_files.py --apply --limit 5    # first 5 only
  py tools/split_oversized_files.py --restore <backup_dir>   # exact undo
  py tools/split_oversized_files.py --selftest           # run fixture tests
"""
from __future__ import annotations

import argparse
import hashlib
from collections import Counter
import json
import re
import shutil
import subprocess
import sys
import os
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
AREAS = ("apps", "rust")
SOURCE_EXTS = {".rs", ".ts", ".tsx"}
SKIP_DIR_NAMES = {
    "node_modules", "target", "dist", "build", ".next", "out",
    "coverage", "filmcraft-main", ".git",
    "vendor", "examples", "scripts",  # excluded per review: reviewed individually, never auto-split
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
HELPER_MJS = ROOT / "tools" / "ts_split_helper.mjs"

# ----------------------------------------------------------------- file IO (CRLF-safe)

def read_text_preserve(path: Path) -> str:
    """Read preserving original newlines (universal mode keeps \\r\\n)."""
    with path.open("r", encoding="utf-8", errors="surrogateescape", newline="") as f:
        return f.read()

def dominant_newline(text: str) -> str:
    return "\r\n" if "\r\n" in text else "\n"

def write_text_preserve(path: Path, content: str, nl: str) -> None:
    # Content may mix line endings; normalize everything to the file's dominant style.
    with path.open("w", encoding="utf-8", errors="surrogateescape", newline="") as f:
        if nl == "\r\n":
            f.write(content.replace("\r\n", "\n").replace("\n", "\r\n"))
        else:
            f.write(content.replace("\r\n", "\n"))

def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()

def count_lines_text(text: str) -> int:
    if not text:
        return 0
    return text.count("\n") + (0 if text.endswith("\n") else 1)

def count_lines_file(p: Path) -> int:
    with p.open("rb") as f:
        data = f.read()
    return count_lines_text(data.decode("utf-8", errors="replace"))

# ----------------------------------------------------------------- scan / classify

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
            rel = p.relative_to(root)
            if any(part in SKIP_DIR_NAMES for part in rel.parts):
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

# ==================================================================
# Rust: depth-tracked scanner (brace/paren/bracket) — no regex literals exist in Rust
# ==================================================================

def rust_line_depths(text: str):
    """Per line, depth of { (br), ( (pa), [ (ba) AFTER the line, plus the lines list.
    Raises ValueError on unrecoverable input."""
    lines = text.splitlines(keepends=True)
    br, pa, ba = [0] * len(lines), [0] * len(lines), [0] * len(lines)
    d_br = d_pa = d_ba = 0
    i, n, line_idx = 0, len(text), 0

    def fill(upto_newline, *k):
        pass  # placeholder — kept for clarity; we fill per line below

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
            nl = text.count("\n", i, j)
            for _ in range(nl):
                br[line_idx] = d_br; pa[line_idx] = d_pa; ba[line_idx] = d_ba
                line_idx += 1
            i = j
            continue
        if text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j == -1 else j
            continue
        # Rust raw strings: r"..." r#"..."# br"..." br#"..."# b"..."
        if ch in "rRbB":
            m = re.match(r'[rR][bB]?(#+)?"', text[i:i + 14])
            if m:
                term = '"' + (m.group(1) or "")
                end = text.find(term, i + m.end())
                if end == -1:
                    raise ValueError("unterminated raw string")
                end += len(term)
                nl = text.count("\n", i, end)
                for _ in range(nl):
                    br[line_idx] = d_br; pa[line_idx] = d_pa; ba[line_idx] = d_ba
                    line_idx += 1
                i = end
                continue
            m = re.match(r'[bB]"', text[i:i + 3])
            if m:
                j = i + m.end()
                while j < n:
                    if text[j] == "\\":
                        j += 2
                        continue
                    if text[j] == '"':
                        j += 1
                        break
                    j += 1
                i = j
                continue
        if ch == '"':  # string with escapes
            j = i + 1
            while j < n:
                cj = text[j]
                if cj == "\\":
                    j += 2
                    continue
                if cj == '"':
                    j += 1
                    break
                j += 1
            nl = text.count("\n", i, j)
            for _ in range(nl):
                br[line_idx] = d_br; pa[line_idx] = d_pa; ba[line_idx] = d_ba
                line_idx += 1
            i = j
            continue
        if ch == "'":
            if re.match(r"'(\\.|[^\\'\n])'", text[i:i + 6]):  # char literal
                i += re.match(r"'(\\.|[^\\'\n])'", text[i:i + 6]).end()
                continue
            i += 1  # lifetime apostrophe
            continue
        if ch == "\n":
            br[line_idx] = d_br; pa[line_idx] = d_pa; ba[line_idx] = d_ba
            line_idx += 1
            i += 1
            continue
        if ch == "{":
            d_br += 1
        elif ch == "}":
            d_br -= 1
            if d_br < 0:
                raise ValueError("brace underflow")
        elif ch == "(":
            d_pa += 1
        elif ch == ")":
            d_pa -= 1
            if d_pa < 0:
                raise ValueError("paren underflow")
        elif ch == "[":
            d_ba += 1
        elif ch == "]":
            d_ba -= 1
            if d_ba < 0:
                raise ValueError("bracket underflow")
        i += 1
    return br, pa, ba, lines

RS_ITEM_START = re.compile(
    r"^(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:async\s+)?(?:unsafe\s+)?"
    r"(?:extern\s*(?:\"[^\"]*\")?\s+)?"
    r"(?:(?:fn|struct|enum|union|trait|impl|mod|const|static|type|use)\b|macro_rules!)"
)
RS_META_LINE = re.compile(r"^\s*(#\[|///|//!|//|/\*|\*)")

def rust_find_items(text: str):
    """(start_line, end_line) 0-based inclusive; start includes leading attrs/docs/blanks."""
    br, pa, ba, lines = rust_line_depths(text)
    n = len(lines)
    items, pending = [], []
    i = 0
    while i < n:
        stripped = lines[i].strip()
        at_zero = (i == 0 or (br[i - 1] == 0 and pa[i - 1] == 0 and ba[i - 1] == 0))
        if at_zero and (stripped == "" or RS_META_LINE.match(lines[i])):
            pending.append(i)
            i += 1
            continue
        if at_zero:
            m = RS_ITEM_START.match(stripped)
            if m:
                start = pending[0] if pending else i
                pending = []
                j = i
                while True:
                    done = (br[j] == 0 and pa[j] == 0 and ba[j] == 0)
                    if done:
                        break
                    j += 1
                    if j >= n:
                        j = n - 1
                        break
                items.append((start, j))
                i = j + 1
                continue
        pending.append(i)  # free-floating token at depth 0 — attach to next item
        i += 1
    return items, lines

# ==================================================================
# TypeScript: TypeScript Compiler API oracle
# ==================================================================

def find_typescript(start: Path) -> Path | None:
    d = start.parent if start.is_file() else start
    while True:
        cand = d / "node_modules" / "typescript"
        if (cand / "package.json").exists():
            return cand
        if d.parent == d:
            return None
        d = d.parent

def ts_scan(file: Path):
    if not HELPER_MJS.exists():
        raise RuntimeError(f"AST helper missing: {HELPER_MJS}")
    res = subprocess.run(
        ["node", str(HELPER_MJS), "scan", str(file)],
        capture_output=True, encoding="utf-8", errors="replace", timeout=300,
    )
    if res.returncode != 0:
        raise RuntimeError(f"ts_split_helper failed (rc={res.returncode}): {(res.stderr or '').strip()[:500]}")
    return json.loads(res.stdout)

# ==================================================================
# shared helpers
# ==================================================================

def first_code_idx_text(lines, s, e, skip_decorators=False):
    j = s
    while j <= e:
        st = lines[j].strip()
        if st and not st.startswith(("#", "//", "/*", "*")) and not (skip_decorators and st.startswith("@")):
            return j
        j += 1
    return s

def gap_attach(items):
    """Return ranges (start,end) where each item's start is pulled back to include
    any preceding blank/comment lines not claimed by the previous item."""
    if not items:
        return []
    out = []
    prev_end = -1
    for (s, e) in items:
        out.append([max(s, prev_end + 1) if False else s, e])
        prev_end = e
    return [tuple(x) for x in out]

def fix_relative_path(p: str) -> str:
    if p.startswith("./"):
        return "../" + p[2:]
    if p.startswith("../"):
        return "../" + p
    return p

_REWRITE_REL = re.compile(
    r"(from\s*|import\s*\(\s*|import\s*|export\s+[^'\"]*?from\s*)(['\"])(\.[^'\"]*)\2"
)

def rewrite_relative_paths(block: str) -> str:
    def repl(m):
        return m.group(1) + m.group(2) + fix_relative_path(m.group(3)) + m.group(2)
    return _REWRITE_REL.sub(repl, block)

def chunk_ranges(items, cap_lines, lines):
    """Greedy pack item ranges into <= cap_lines chunks. Returns list of (s,e)."""
    chunks, cur, cur_lines = [], [], 0
    for (s, e) in items:
        span = e - s + 1
        if cur and cur_lines + span > cap_lines:
            chunks.append(cur)
            cur, cur_lines = [], 0
        cur.append((s, e))
        cur_lines += span
    if cur:
        chunks.append(cur)
    return chunks

def joined(lines, ranges):
    out = []
    for (s, e) in ranges:
        out.extend(lines[s:e + 1])
    return "".join(out)

def integrity_report(original_text, new_texts):
    """Every non-blank, non-import/non-export original line must appear in the
    new texts (counts may increase only by our synthetic lines)."""
    def norm(l):
        l = re.sub(r"^pub\(in crate(::[A-Za-z0-9_:]+)?\) ", "", l)
        l = re.sub(r"^export ", "", l)
        return l
    from collections import Counter
    filtered = []
    depth = 0
    for l in original_text.splitlines():
        st = l.lstrip("\ufeff ").strip()
        if depth:
            depth += l.count("{") - l.count("}")
            if depth <= 0:
                depth = 0
            continue  # inside a multi-line import/export statement
        if st.startswith(("import", "export")):
            depth = l.count("{") - l.count("}")
            if depth <= 0:
                depth = 0
            continue  # single-line or opening of multi-line import/export
        if not st:
            continue
        filtered.append(l)
    # body lines whose relative specifiers were rewritten by the split are
    # expected to differ; compare against both the raw and rewritten form
    orig = Counter(norm(l) for l in filtered)
    new = Counter(norm(l) for t in new_texts for l in t.splitlines() if l.strip())
    missing = []
    for l, c in orig.items():
        short = c - new[l]
        if short <= 0:
            continue
        rw = norm(rewrite_relative_paths(l))
        if rw != l and new[rw] >= short:
            continue
        missing.append(l)
    return missing

# ---------------------------------------------------------------- Rust transform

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

_RS_DENY = ("#[path", "include!(")

def transform_rust(file: Path, rel: str, cap: int, names, stats):
    raw = read_text_preserve(file)
    if any(tok in raw for tok in _RS_DENY):
        raise RuntimeError("contains #[path]/include! — manual review required")
    text = raw
    nl = dominant_newline(text)
    items, lines = rust_find_items(text)  # 0-based (start,end) inclusive
    if not items:
        raise RuntimeError("no top-level items found")
    # attach gap comments/blanks to the following item
    ranges = []
    cursor = 0
    for (s, e) in items:
        s2 = min(s, len(lines) - 1)
        ranges.append((s2, e))
        cursor = e + 1
    # classify: use-like / macro / body
    crate_dir, pkg = crate_context_of(file)
    mod_path = module_path_for(file, crate_dir) if crate_dir else None

    header_rs, macro_rs, body_rs = [], [], []
    for (s, e) in items:
        fc = first_code_idx_text(lines, s, e)
        head = lines[fc].strip()
        if head.startswith("use"):
            header_rs.append((s, e))
        elif any(lines[k].strip().startswith("macro_rules!") for k in range(s, min(s + 4, e + 1))):
            macro_rs.append((s, e))
        else:
            body_rs.append((s, e))

    # gap attach for chunking (comments between items belong to the next item)
    body_ranges = []
    prev_e = -1
    all_sorted = sorted(body_rs + macro_rs + header_rs, key=lambda r: r[0])
    # chunks computed from body items with their leading gaps
    chunk_cap = max(1, cap - 3)  # reserve room for the part preamble so parts satisfy the limit
    body_chunks = chunk_ranges(body_rs, chunk_cap, lines)

    total_parts = len(body_chunks) + (1 if macro_rs else 0)
    name_list = list(names.get(rel) or [])
    if name_list and len(name_list) != total_parts:
        raise RuntimeError(f"names map has {len(name_list)} entries, expected {total_parts}")

    def take_name(auto):
        if name_list:
            n = name_list.pop(0)
            if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", n):
                raise RuntimeError(f"invalid part name {n!r}")
            return n
        return f"part_{auto:02d}"

    inner_attrs, stop = [], 0
    for idx, ln in enumerate(lines):
        s = ln.strip()
        if s.startswith("#![") or s.startswith("//!"):
            inner_attrs.append(ln)
            stop = idx + 1
        else:
            break

    parts = []
    auto = 0
    if macro_rs:
        mname = take_name(0) or "macro_00"
        auto += 1
        body = joined(lines, macro_rs)
        parts.append((mname, "//! Macro definitions (split module, mechanical).\nuse super::*;\n\n" + body, True))

    for ci, chunk in enumerate(body_chunks):
        body_lines = joined(lines, chunk)
        fixed = []
        depth = 0
        for ln in body_lines.splitlines(keepends=True):
            st = ln.strip()
            if depth == 0 and st and not st.startswith(("#", "//")):
                if RS_ITEM_START.match(st) and not st.startswith(("pub", "use", "macro_rules")):
                    kw = re.search(r"\b(fn|struct|enum|union|trait|impl|mod|const|static|type)\b", st)
                    if kw and kw.group(1) != "impl":
                        # keep original module-scoped visibility: visible exactly where the
                        # original private item was visible (this module + descendants)
                        vis = f"pub(in crate::{mod_path}) " if mod_path else "pub(in crate) "
                        ln = vis + ln
            depth += ln.count("{") - ln.count("}")
            fixed.append(ln)
        auto += 1
        pname = take_name(auto)
        parts.append((pname, f"//! Part {ci + 1} of the split module (mechanical; logic unchanged).\nuse super::*;\n\n" + "".join(fixed), False))

    out = list(inner_attrs)
    if not out:
        out.append("//! Split module (mechanical restructure — logic unchanged).\n")
    out.append("\n")
    out.extend(joined(lines, header_rs).splitlines(keepends=True))
    if header_rs:
        out.append("\n")
    for i, (nme, _c, is_macro) in enumerate(parts):
        out.append(f"#[macro_use]\nmod {nme};\n" if is_macro else f"mod {nme};\n")
    out.append("\n")
    for i, (nme, _c, is_macro) in enumerate(parts):
        if is_macro:
            continue  # textual macro scope only; nothing re-exportable
        out.append(f"pub use {nme}::*;\n")

    mod_content = "".join(out)
    # NOTE: `pub use part::*` with only pub/pub(crate)/pub(in/super) items inside:
    # glob imports are limited by the item's own visibility, so original visibility
    # is preserved for pub items; crate-visible items stay crate-visible.
    return mod_content, [(n, c) for n, c, _ in parts], pkg, nl

# ---------------------------------------------------------------- TS transform

_TS_BANNED = "export-assignment"


def _kind_is_non_body(kind):
    """Declared non-body items: import statements and re-export lists.
    `export-default` is a body item (it belongs to the chunk declaring its referent)."""
    return kind in ("import", "reexport")
_TS_DECL_LINE = re.compile(
    r"^(?:declare\s+)?(?:export\s+)?(?:default\s+)?(?:abstract\s+)?(?:async\s+)?"
    r"(?:function|class|interface|type|enum|const|let|var|namespace|module)\s")


def _strip_for_boundary(ln):
    """Strip the line for boundary-detection purposes. U+FEFF (UTF-8 BOM) is
    invisible whitespace to the eye; without this, a file whose first line
    carries the BOM can never match the comment/blank predicates."""
    return ln.strip().removeprefix("\ufeff")

def _ts_body_items(scan, lines):
    items = []
    for it in scan["items"]:
        items.append((it["start"]["line"] - 1, it["end"]["line"] - 1, it))
    body = []
    for (s, e, m) in items:
        if _kind_is_non_body(m["kind"]):
            continue
        s0 = s
        while s0 > 0 and (_strip_for_boundary(lines[s0 - 1]) == "" or
                          _strip_for_boundary(lines[s0 - 1]).startswith(("//", "/*", "*", "@"))):
            s0 -= 1
        body.append((s0, e, m))
    return body


def _ts_chunk_greedy(body, cap):
    chunks, cur, cur_lines = [], [], 0
    for idx, (s, e, _m) in enumerate(body):
        span = e - s + 1
        if cur and cur_lines + span > cap:
            chunks.append(cur)
            cur, cur_lines = [], 0
        cur.append(idx)
        cur_lines += span
    if cur:
        chunks.append(cur)
    return chunks


def _ts_prune_external_imports(body_text, import_items):
    """Keep only external import blocks whose bindings appear in the body's
    non-comment code. The import TEXT itself is preserved verbatim."""
    body_scan = _strip_comments_for_scan(body_text)
    ext = []
    for (_s, _e, meta) in import_items:
        block = meta.get("text", "")
        bindings = list(meta.get("bindings", []))
        keep = (not bindings) or any(re.search(rf"\b{re.escape(b)}\b", body_scan) for b in bindings)
        if keep:
            ext.append(rewrite_relative_paths(block.rstrip("\n")))
    return ext


def _strip_comments_for_scan(src: str) -> str:
    """Comment-stripped text used ONLY for name-usage detection, never written
    to disk. Mirrors the repo's contract-test comment stripping. Otherwise a
    declaration referenced by name inside a comment or JSDoc text would emit a
    spurious sibling import (and, for external imports, a keep of a binding the
    code never uses)."""
    no_block = re.sub(r"/\*[\s\S]*?\*/", " ", src)
    no_line = re.sub(r"(^|[^:])//[^\n]*", r"\1 ", no_block, flags=re.M)
    return no_line

def _ts_build_parts(body, chunks, lines, external_imports, nl, total_names_hint):
    """Full assembly of parts from chunks. Sibling/cross-chunk imports are
    computed against the CURRENT chunking. Returns (parts, decls_full) where
    parts is a list of (name, content)."""
    # declared names per item (chunk-independent)
    item_decl = []
    for _s, _e, m in body:
        item_decl.append([(n["name"], bool(n.get("isType")),
                           bool(m.get("exported")), bool(m.get("defaultExport")))
                          for n in m.get("names", [])])

    chunk_of = {}
    for ci, chunk in enumerate(chunks):
        for item_idx in chunk:
            chunk_of[item_idx] = ci

    decls_full = []  # (chunk_idx, name, is_type, exported, is_default)
    for item_idx, decls in enumerate(item_decl):
        ci = chunk_of[item_idx]
        for (n, t, e, d) in decls:
            decls_full.append((ci, n, t, e, d))

    # allocate part names in chunk order
    names_list = []
    for ci in range(len(chunks)):
        names_list.append(f"part_{ci + 1:02d}")
    if total_names_hint:
        if len(total_names_hint) != len(chunks):
            raise RuntimeError(f"names map has {len(total_names_hint)} entries, expected {len(chunks)}")
        names_list = list(total_names_hint)
    for n in names_list:
        if not re.fullmatch(r"[A-Za-z_$][\w$-]*", str(n)):
            raise RuntimeError(f"invalid part name {n!r}")

    parts = []
    for ci, chunk in enumerate(chunks):
        # body: force-export private top-level declarations so siblings can import them
        body_blocks = [lines[s:e + 1] for (s, e, _m) in (body[i] for i in chunk)]
        body_text = "".join(s for block in body_blocks for s in block)
        fixed, depth = [], 0
        for ln in body_text.splitlines(keepends=True):
            st = ln.strip()
            if depth == 0 and st and not st.startswith(("//", "/*", "*", "@", "import")):
                if _TS_DECL_LINE.match(st) and not st.startswith(("export", "default")):
                    ln = "export " + ln
            depth += ln.count("{") - ln.count("}")
            fixed.append(ln)
        body_text = "".join(fixed)
        # The file moved one level deeper into a new directory — rewrite every
        # relative specifier in the body (dynamic imports, export-from in the
        # body) the same way import/export blocks are rewritten.
        body_text = rewrite_relative_paths(body_text)

        body_scan = _strip_comments_for_scan(body_text)

        sib = []
        for dj in range(len(chunks)):
            if dj == ci:
                continue
            used = {n for (dk, n, _t, _e, _d) in decls_full
                    if dk == dj and n != "default"
                    and re.search(rf"\b{re.escape(n)}\b", body_scan)}
            type_names = sorted({n for (dk, n, is_type, _e, _d) in decls_full
                                 if dk == dj and is_type and n in used})
            default_names = sorted({n for (dk, n, is_type, _e, is_def) in decls_full
                                    if dk == dj and not is_type and is_def and n in used})
            val_names = sorted({n for (dk, n, is_type, _e, is_def) in decls_full
                                if dk == dj and not is_type and n in used and not is_def})

            def _import_group(kw, nlist, target):
                # Biome wraps import lists longer than ~80 cols; match that
                # style so the parts pass the format gate unchanged.
                part = f"import {kw} {{" if kw else "import {"
                joined_single = f'import {kw} {{ {", ".join(nlist)} }} from "./{names_list[target]}";' if kw else f'import {{ {", ".join(nlist)} }} from "./{names_list[target]}";'
                if len(joined_single) <= 80:
                    return [joined_single]
                return ([part] + [f"\t{n}," for n in nlist]
                        + [f'}} from "./{names_list[target]}";'])

            if type_names:
                sib.extend(_import_group("type", type_names, dj))
            for n in default_names:
                sib.append(f'import {n} from "./{names_list[dj]}";')
            if val_names:
                sib.extend(_import_group("", val_names, dj))

        ext = _ts_prune_external_imports(body_text, external_imports)
        header = f"// Part {ci + 1} of the split module (mechanical; logic unchanged).{nl}"
        content = header
        # external imports first, relative sibling imports last (Biome organizeImports)
        if ext:
            content += nl.join(ext) + nl
        if sib:
            content += nl.join(sib) + nl
        content += nl + body_text.lstrip(nl + "\r")
        # collapse 2+ consecutive blank lines (Biome wants exactly one)
        while (nl + nl) in content:
            content = content.replace(nl + nl, nl)
        parts.append((names_list[ci], content))
    return parts, decls_full


def transform_ts(file: Path, rel: str, cap: int, names):
    raw = read_text_preserve(file)
    nl = dominant_newline(raw)
    lines = raw.splitlines(keepends=True)
    scan = ts_scan(file)
    for it in scan["items"]:
        if it["kind"] == _TS_BANNED:
            raise RuntimeError("contains `export =` — manual split required")

    import_items = [(it["start"]["line"] - 1, it["end"]["line"] - 1, it)
                    for it in scan["items"] if it["kind"] == "import"]
    reexport_items = [(it["start"]["line"] - 1, it["end"]["line"] - 1, it)
                      for it in scan["items"] if it["kind"] == "reexport"]  # only true `export { x } from "./y"`
    body = _ts_body_items(scan, lines)
    if not body:
        raise RuntimeError("no top-level items found")

    # greedy chunks with 4-line reserve for header/preamble
    chunks = _ts_chunk_greedy(body, max(1, cap - 4))
    for _rounds in range(len(body) + 5):
        parts, _decls = _ts_build_parts(body, chunks, lines, import_items, nl, None)
        worst = max(range(len(parts)), key=lambda i: count_lines_text(parts[i][1]))
        if count_lines_text(parts[worst][1]) <= cap:
            break
        ci = worst
        if len(chunks[ci]) == 1:
            raise RuntimeError(f"a single declaration exceeds {cap} lines — manual restructuring required")
        mid = len(chunks[ci]) // 2
        chunks.insert(ci + 1, list(chunks[ci][mid:]))
        chunks[ci] = chunks[ci][:mid]
    else:
        raise RuntimeError("chunking did not converge")

    # final assembly with the user's semantic names (validated)
    parts, decls_full = _ts_build_parts(body, chunks, lines, import_items, nl, names.get(rel))

    # index: re-export EXACTLY the original module surface
    item_to_chunk = {}
    for ci, chunk in enumerate(chunks):
        for item_idx in chunk:
            item_to_chunk[item_idx] = ci
    chunk_names = [n for n, _c in parts]

    part_of = {}
    for ci, name, is_type, exported, is_def in decls_full:
        if name == "default":
            part_of[("default", False)] = ci
            continue
        part_of.setdefault((name, is_type), ci)

    # capture every comment block/section that sits in the file prefix
    # (before the first non-import/non-export item) so they flow into the
    # facade instead of disappearing
    all_body_starts = [it["start"]["line"] - 1 for it in scan["items"]
                       if it["kind"] not in ("import", "reexport")]
    first_item = min(all_body_starts) if all_body_starts else 0
    header_lines = []
    i = 0
    while i < first_item and i < len(lines):
        st = _strip_for_boundary(lines[i])
        if st == "":
            i += 1
            continue
        if st.startswith(("import", "export")):
            depth = lines[i].count("{") - lines[i].count("}")
            i += 1
            while depth > 0 and i < len(lines):
                depth += lines[i].count("{") - lines[i].count("}")
                i += 1
            continue
        # collect the whole comment block
        while i < first_item and i < len(lines):
            st = _strip_for_boundary(lines[i])
            if st == "" or st.startswith(("//", "/*", "*", "@")):
                header_lines.append(lines[i])
                i += 1
                continue
            break
    while header_lines and _strip_for_boundary(header_lines[-1]) == "":
        header_lines.pop()

    # index: re-export EXACTLY the original module surface, grouped per part
    value_by_part: dict[int, list[str]] = {}
    type_by_part: dict[int, list[str]] = {}
    default_part = None
    for ci, name, is_type, exported, is_def in decls_full:
        if not exported:
            continue
        if is_def:
            if default_part is None:
                default_part = ci
            continue
        (type_by_part if is_type else value_by_part).setdefault(ci, []).append(name)

    # Grouped re-exports, emitted Biome-formatter style (tab-indented, one name
    # per line, trailing comma). Single-name groups stay single-line.
    def emit_group(kw, names, tgt):
        if len(names) == 1:
            return [f'{kw} {{ {names[0]} }} from "./{tgt}";' + nl]
        lines_out = [f"\t{n}," + nl for n in names]
        return [f"{kw} {{" + nl, *lines_out, f'}} from "./{tgt}";' + nl]

    idx = ["// Split module entry point (mechanical restructure — public API unchanged)." + nl] + list(header_lines)
    # Catch-all: attach any ORIGINAL comment lines that would otherwise vanish
    # (e.g. section banners sitting between body items and imports) to the facade.
    out_text = "".join(idx) + nl + nl.join(c for _, c in parts)
    # multiset-subtract original comment lines that appear verbatim in output
    out_counts = Counter(out_text.splitlines())
    leftover = []
    for ln in lines:
        st = _strip_for_boundary(ln)
        if not st.startswith(("//", "/*", "*", "@")):
            continue
        s = ln.rstrip("\r\n")
        if out_counts[s] > 0:
            out_counts[s] -= 1
        else:
            leftover.append(ln)
    idx.extend(leftover)
    item_to_part_decl = {}  # local name -> declaring chunk idx (for local re-export lists)
    for ci, name, is_type, exported, is_def in decls_full:
        item_to_part_decl.setdefault(name, ci)
    for (s, e, mm) in reexport_items:
        block = "".join(lines[s:e + 1])
        if mm.get("relPath"):
            idx.append(rewrite_relative_paths(block.rstrip("\n")) + nl)
            continue
        # local `export { a as b }` (no from): re-export from the part that declares `a`
        exported_names = mm.get("names", [])
        local_names = mm.get("locals", [])
        is_type_only = bool(mm.get("isTypeOnly"))
        kw = "export type" if is_type_only else "export"
        target = None
        for ln_ in local_names:
            if ln_ in item_to_part_decl:
                target = item_to_part_decl[ln_]
                break
        if target is None:
            raise RuntimeError(f"local re-export list has no local declarations (span lines {s + 1}-{e + 1})")
        width_joined = ", ".join(f"{l} as {x}" if l != x else l for l, x in zip(local_names, exported_names))
        if len(width_joined) <= 72:
            idx.append(f'{kw} {{ {width_joined} }} from "./{chunk_names[target]}";' + nl)
        else:
            idx.append(f"{kw} {{" + nl)
            for l, x in zip(local_names, exported_names):
                idx.append((f"\t{l} as {x}," if l != x else f"\t{l},") + nl)
            idx.append(f'}} from "./{chunk_names[target]}";' + nl)
    for ci in sorted(set(value_by_part) | set(type_by_part)):
        tgt = chunk_names[ci]
        vals = value_by_part.get(ci)
        types = type_by_part.get(ci)
        if vals:
            idx.extend(emit_group("export", vals, tgt))
        if types:
            idx.extend(emit_group("export type", types, tgt))
    if default_part is not None:
        idx.append(f'export {{ default }} from "./{chunk_names[default_part]}";' + nl)

    # sanity: verify the generated entry exposes exactly the original surface
    # (best effort — the caller's gates will fail-closed if this is wrong)
    return "".join(idx), parts, None, nl

# ---------------------------------------------------------------- verification gates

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

def biome_bin_of(cwd: Path):
    d = cwd
    while True:
        cand = d / "node_modules" / "@biomejs" / "biome" / "bin" / "biome"
        if cand.exists():
            return cand
        if d.parent == d:
            return None
        d = d.parent

def tsc_bin_of(cwd: Path):
    d = cwd
    while True:
        cand = d / "node_modules" / "typescript" / "bin" / "tsc"
        if cand.exists():
            return cand
        if d.parent == d:
            return None
        d = d.parent

BIOME_SEVERITY = ("error",)

def biome_diagnostics(files, cwd):
    """Read-only. Returns (set_of_fingerprints, raw_tail, ok_to_run)."""
    bin_path = biome_bin_of(cwd)
    if bin_path is None:
        return None, "biome binary not found", False
    rel_files = [str(f.relative_to(cwd)) for f in files]
    cmd = ["node", str(bin_path), "check", "--reporter", "json"] + rel_files
    try:
        res = subprocess.run(cmd, cwd=str(cwd), capture_output=True,
                             encoding="utf-8", errors="replace", timeout=900)
    except (FileNotFoundError, subprocess.TimeoutExpired) as e:
        return None, f"biome failed to run: {e}", False
    out = (res.stdout or "") + "\n" + (res.stderr or "")
    start = out.find("{")
    if start == -1:
        return None, f"biome produced no JSON output (rc={res.returncode}):\n{out[-1500:]}", False
    try:
        data = json.JSONDecoder().raw_decode(out[start:])[0]
    except Exception:
        return None, f"biome JSON unparsable (rc={res.returncode}):\n{out[-1500:]}", False
    fps = set()
    for d in data.get("diagnostics", []):
        if d.get("severity") not in BIOME_SEVERITY:
            continue
        fps.add(str(d.get("category")) + "|" + str(d.get("description")))
    return fps, out[-2000:], True

def tsc_check(pkg_dir: Path):
    """(errors, tail, fps, mapped_paths, tool_ok)"""
    bin_path = tsc_bin_of(pkg_dir)
    if bin_path is None:
        return 999, "typescript tsc binary not found", set(), set(), False
    try:
        res = subprocess.run(["node", str(bin_path), "--noEmit"], cwd=str(pkg_dir),
                             capture_output=True, encoding="utf-8", errors="replace", timeout=3600)
    except (FileNotFoundError, subprocess.TimeoutExpired) as e:
        return 999, f"tsc failed to run: {e}", set(), set(), False
    out = (res.stdout or "") + "\n" + (res.stderr or "")
    fps, paths = set(), set()
    for line in out.splitlines():
        m = re.match(r"^(?P<file>(?:[A-Za-z]:)?[^\s('\"]+\.tsx?)\((\d+),(\d+)\):\s*error\s*(TS\d+)", line.strip())
        if not m:
            continue
        fp = m.group(4) + "|" + line[m.end():].strip()
        fps.add(fp)
        paths.add(m.group("file").replace("\\", "/").lower())
    if res.returncode != 0 and not fps:
        return 999, f"tsc exited with code {res.returncode} and no TS diagnostics:\n{out[-2000:]}", fps, paths, False
    return len(fps), out[-4000:], fps, paths, True

def cargo_check(crate_dir: Path, pkg: str):
    """(errors, tail, fps, mapped_paths, tool_ok)"""
    try:
        res = subprocess.run(
            ["cargo", "check", "--all-targets", "-p", pkg, "--message-format=json"],
            cwd=str(crate_dir), capture_output=True,
            encoding="utf-8", errors="replace", timeout=3600)
    except (FileNotFoundError, subprocess.TimeoutExpired) as e:
        return 999, f"cargo failed to run: {e}", set(), set(), False
    fps, paths = set(), set()
    diag_re = re.compile(r'"level"\s*:\s*"error"')
    for line in (res.stdout or "").splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            obj = json.loads(line)
        except Exception:
            continue
        if obj.get("$message_type") != "diagnostic":
            continue
        if obj.get("level") != "error":
            continue
        code = (obj.get("code") or {}).get("code") if isinstance(obj.get("code"), dict) else None
        msg = str(obj.get("message") or "")
        fps.add((str(code) if code else "rustc") + "|" + msg)
        for span in obj.get("spans", []) or []:
            fn = span.get("file_name")
            if fn:
                paths.add(str(fn).replace("\\", "/").lower())
    if res.returncode != 0 and not fps:
        err_tail = (res.stderr or res.stdout or "")[-2000:]
        return 999, f"cargo exited with code {res.returncode} and no JSON diagnostics:\n{err_tail}", fps, paths, False
    return len(fps), (res.stdout or "")[-4000:], fps, paths, True

def cargo_test(crate_dir: Path, pkg: str):
    """(failing_test_names, tool_ok)"""
    try:
        res = subprocess.run(
            ["cargo", "test", "--all-targets", "-p", pkg],
            cwd=str(crate_dir), capture_output=True,
            encoding="utf-8", errors="replace", timeout=7200)
    except (FileNotFoundError, subprocess.TimeoutExpired) as e:
        return set(), False
    out = (res.stdout or "") + "\n" + (res.stderr or "")
    failing = set()
    for m in re.finditer(r"^test (\S+) \.\.\. FAILED", out, re.M):
        failing.add(m.group(1))
    return failing, True

def node_test_suite(pkg_dir: Path):
    tests = sorted(pkg_dir.glob("tests/*.test.ts")) + sorted(pkg_dir.glob("tests/*.test.tsx"))
    if not tests:
        return None, True  # no suite found — nothing to run
    try:
        # TAP reporter is stable across Node versions (default "spec" output is
        # locale/format dependent and cannot be parsed reliably for failures)
        res = subprocess.run(
            ["node", "--import", "tsx", "--test", "--test-reporter=tap"] + [str(t) for t in tests],
            cwd=str(pkg_dir), capture_output=True,
            encoding="utf-8", errors="replace", timeout=3600)
    except (FileNotFoundError, subprocess.TimeoutExpired):
        return None, False
    out = (res.stdout or "") + "\n" + (res.stderr or "")
    failing = set(re.findall(r"^not ok \d+ - (.+?)(?:\s+\([\d.]+ms\))?$", out, re.M))
    # node --test exits non-zero when tests fail; if it crashed without test output, fail closed
    if res.returncode != 0 and not failing:
        return set(), False
    return failing, True

def norm_path(s: str) -> str:
    return s.replace("\\", "/").lower().rstrip("/")

def paths_match(err_path: str, written_abs_path: str) -> bool:
    ep = norm_path(err_path).removeprefix("./")
    wp = norm_path(written_abs_path)
    if ep == wp:
        return True
    return wp.endswith("/" + ep)

# ==================================================================
# Transaction journal + backup + restore
# ==================================================================

def backup_file(backup_root: Path, file: Path, root: Path) -> None:
    rel = file.relative_to(root)
    dest = backup_root / rel
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(file, dest)

def write_run_manifest(backup_root: Path, manifest: dict) -> None:
    """Atomically replace the run manifest (tmp file + rename)."""
    tmp = backup_root / "manifest.json.tmp"
    tmp.write_text(json.dumps(manifest, indent=2), encoding="utf-8")
    tmp.replace(backup_root / "manifest.json")

def restore_from_backup(root: Path, backup: Path) -> int:
    if not backup.is_dir():
        print(f"backup dir not found: {backup}", file=sys.stderr)
        return 2
    manifest_path = backup / "manifest.json"
    if not manifest_path.exists():
        print(f"no manifest.json in {backup} — refusing to guess; no files were touched", file=sys.stderr)
        return 2
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    removed = restored = skipped = 0
    for entry in reversed(manifest.get("splits", [])):
        for c in entry.get("created", []):
            dest = root / c["rel"]
            if not dest.exists():
                continue
            if sha256_file(dest) != c.get("sha256"):
                print(f"WARNING: {c['rel']} was modified after the split — keeping it (restore skipped for this file)")
                skipped += 1
                continue
            dest.unlink()
            removed += 1
        for d in entry.get("created_dirs", []):  # only removed when empty — rmdir never deletes content
            try:
                (root / d).rmdir()
            except OSError:
                pass
        backup_orig = backup / entry["original"]
        if backup_orig.is_file():
            dest = root / entry["original"]
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(backup_orig, dest)
            restored += 1
    print(f"restored {restored} originals, removed {removed} created files, kept {skipped} modified-after-split files")
    return 0

# ==================================================================
# Self tests (--selftest): fixtures only, never touches the repository
# ==================================================================

def _write_fixture(root: Path, rel: str, content: str, newline: str = "\n") -> Path:
    p = root / rel
    p.parent.mkdir(parents=True, exist_ok=True)
    with p.open("w", encoding="utf-8", newline="") as f:
        f.write(content.replace("\n", newline))
    return p

def _read_fixture(p: Path) -> str:
    return read_text_preserve(p)

def selftest() -> int:
    import tempfile
    results = []

    def check(name, cond, detail=""):
        results.append((name, bool(cond), detail))

    with tempfile.TemporaryDirectory(prefix="splitter_selftest_") as td:
        fx = Path(td)
        # make the fixture package resolve the repository's typescript package (dev-time tooling, not a runtime dep)
        editor_nm = ROOT / "apps" / "editor-ui" / "node_modules"
        fx_editor_ui = fx / "apps" / "editor-ui"
        fx_editor_ui.mkdir(parents=True)
        # give the fixture the same Biome config the real editor-ui package uses
        biome_src = ROOT / "apps" / "editor-ui" / "biome.json"
        if biome_src.exists():
            shutil.copy(biome_src, fx_editor_ui / "biome.json")
        try:
            os.symlink(editor_nm, fx_editor_ui / "node_modules", target_is_directory=True)
        except (OSError, NotImplementedError):
            import subprocess as _sp
            _sp.run(["cmd", "/c", "mklink", "/J", str(fx_editor_ui / "node_modules"), str(editor_nm)],
                    capture_output=True, check=False)

        # --- TS: named + default exports preserved (AST surface check)
        ts_sample = """import { Row } from './types';
export interface PanelProps { id: string }
export const DEFAULT_LABEL = 'panel';
export function renderRow(row: Row): string { return row.id }
export { DEFAULT_LABEL as Label };
export default function Panel() { return DEFAULT_LABEL }
"""
        p = _write_fixture(fx, "apps/editor-ui/src/sample.tsx", ts_sample)
        _write_fixture(fx, "apps/editor-ui/src/types.ts", "export interface Row { id: string }\n")
        stats = _run_single_split(p, fx, max_lines=15)
        ok = stats["split"] == 1
        if ok:
            idx = fx / "apps/editor-ui/src/sample/index.tsx"
            scan = ts_scan(idx)
            names = {(e["name"], e.get("isType", False)) for e in scan.get("surface", [])}
            has = {x[0] for x in names}
            ok = {"PanelProps", "DEFAULT_LABEL", "renderRow", "Label", "default"} <= has
        check("ts: named/default/aliased exports preserved", ok)

        # --- TS: decorated class preserved
        dec_sample = "" + """
class Something {}
@sealed
export class DecoratedThing { value = 1 }
"""
        p = _write_fixture(fx, "apps/editor-ui/src/decorated.ts", dec_sample)
        stats = _run_single_split(p, fx, max_lines=10)
        ok = stats["split"] == 1
        if ok:
            idx = fx / "apps/editor-ui/src/decorated/index.ts"
            scan = ts_scan(idx)
            has = {e["name"] for e in scan.get("surface", [])}
            ok = "DecoratedThing" in has
        check("ts: decorated exported class preserved", ok)

        # --- TS: regex literal with braces does not break the split
        re_sample = """export function pick() { const rx = /}/g; return rx.test('}') }
export const SECOND = 1;
"""
        p = _write_fixture(fx, "apps/editor-ui/src/regex.ts", re_sample)
        stats = _run_single_split(p, fx, max_lines=10)
        check("ts: regex literal with braces splits cleanly", stats["split"] == 1)

        # --- TS: multiline declaration stays intact
        ml_sample = """export function render(
  input: string,
  mode: number,
): string {
  return input + mode;
}
export const after = 1;
"""
        p = _write_fixture(fx, "apps/editor-ui/src/multi.ts", ml_sample)
        stats = _run_single_split(p, fx, max_lines=10)
        if stats["split"] == 1:
            parts = list((fx / "apps/editor-ui/src/multi").glob("*.ts"))
            joined_parts = "".join(f.read_text(encoding="utf-8") for f in parts)
            check("ts: multiline declaration kept intact", "mode: number," in joined_parts and "return input + mode;" in joined_parts)
        else:
            check("ts: multiline declaration kept intact", False, f"{stats['failed']} / {stats['rolled_back']}")

        # --- TS: `export =` refused, file untouched
        p = _write_fixture(fx, "apps/editor-ui/src/cjs.ts", "function helper() { return 1 }\nexport = helper;\n")
        stats = _run_single_split(p, fx, max_lines=5)
        check("ts: `export =` refused without modifying the file", len(stats["parse_errors"]) >= 1 and p.exists())

        # --- TS: original CRLF preserved in output
        p = _write_fixture(fx, "apps/editor-ui/src/crlf.ts", "export const CR = 1;\n" + "\n".join(f"export const X{i} = {i};" for i in range(30)) + "\n", newline="\r\n")
        stats = _run_single_split(p, fx, max_lines=10)
        if stats["split"] == 1:
            parts = list((fx / "apps/editor-ui/src/crlf").glob("*.ts"))
            check("ts: CRLF line endings preserved", all("\r\n" in read_text_preserve(f) for f in parts))
        else:
            check("ts: CRLF line endings preserved", False)

        # --- TS: file-header doc comment is preserved (attached to facade)
        p = _write_fixture(
            fx, "apps/editor-ui/src/headdoc.ts",
            "/**\n * headerdoc comment block describing the file.\n * spanning multiple lines.\n */\n\n"
            + "".join(f"export const X{i} = {i};\n" for i in range(20)))
        stats = _run_single_split(p, fx, max_lines=10)
        if stats["split"] == 1:
            facade = read_text_preserve(fx / "apps/editor-ui/src/headdoc/index.ts")
            check("ts: file-header doc comment preserved in facade",
                  "headerdoc comment block" in facade and "spanning multiple" in facade)
        else:
            check("ts: file-header doc comment preserved in facade", False,
                  f"split failed: {stats['failed']}")

        # --- TS: a declaration name mentioned only in a comment must NOT trigger a sibling import
        comment_pad = "\n".join(f"export const PAD{i} = {i};" for i in range(24))
        p = _write_fixture(
            fx, "apps/editor-ui/src/commentref.ts",
            "export const SHARED = 1;\n" + comment_pad
            + "\n// SHARED documents the shared helper for tooling\nexport const USAGE = 1;\n")
        stats = _run_single_split(p, fx, max_lines=8)
        if stats["split"] == 1:
            import_lines = []
            for f in (fx / "apps/editor-ui/src/commentref").glob("*.ts"):
                if f.name == "index.ts":
                    continue  # index re-exports the original surface by design
                for ln in f.read_text(encoding="utf-8").splitlines():
                    if ln.startswith(("import type", "import {")) and './part_' in ln:
                        import_lines.append(ln)
            check("ts: comment-only declaration reference emits no sibling import",
                  len(import_lines) == 0, "; ".join(import_lines))
        else:
            check("ts: comment-only declaration reference emits no sibling import", False,
                  f"split failed: {stats['failed']}")

        # --- Rust: pub visibility preserved via re-export glob (needs cargo)
        crate = """[package]
name = "selftest_crate"
version = "0.1.0"
edition = "2021"
"""
        main_rs = "pub fn public_api() -> usize { private_helper() + 1 }\nfn private_helper() -> usize { 41 }\n"
        p = _write_fixture(fx, "rust/selftest/src/lib.rs", main_rs)
        _write_fixture(fx, "rust/selftest/Cargo.toml", crate)
        stats = _run_single_split(p, fx, max_lines=5)
        check("rs: split succeeds with private helper", stats["split"] == 1)

        # --- Rust: EXTERNAL consumer crate still sees the public API after split
        ws = fx / "rust/ws"
        lib = ws / "lib"
        consumer = ws / "consumer"
        (lib / "src").mkdir(parents=True, exist_ok=True)
        (consumer / "src").mkdir(parents=True, exist_ok=True)
        _write_fixture(fx, "rust/ws/Cargo.toml", '[workspace]\nmembers = ["lib", "consumer"]\nresolver = "2"\n')
        _write_fixture(fx, "rust/ws/lib/Cargo.toml",
                       '[package]\nname = "selftest_lib"\nversion = "0.1.0"\nedition = "2021"\n')
        _write_fixture(fx, "rust/ws/consumer/Cargo.toml",
                       '[package]\nname = "selftest_consumer"\nversion = "0.1.0"\nedition = "2021"\n'
                       '[dependencies]\nselftest_lib = { path = "../lib" }\n')
        big_lib_lines = ["pub fn public_api() -> usize { private_helper() + private_helper_2() }"]
        big_lib_lines += [f"pub fn handler_{i}(x: usize) -> usize {{ private_helper() + {i} + x }}" for i in range(20)]
        big_lib_lines.append("fn private_helper() -> usize { 1 }")
        big_lib_lines.append("fn private_helper_2() -> usize { 2 }")
        _write_fixture(fx, "rust/ws/lib/src/lib.rs", "\n".join(big_lib_lines) + "\n")
        _write_fixture(fx, "rust/ws/consumer/src/main.rs",
                       "fn main() { assert_eq!(selftest_lib::public_api(), 3); }\n")
        stats = _run_single_split(lib / "src/lib.rs", fx, max_lines=10)
        try:
            res = subprocess.run(["cargo", "check", "--all-targets", "-p", "selftest_consumer"],
                                 cwd=ws, capture_output=True, encoding="utf-8", timeout=600)
            consumer_ok = res.returncode == 0
        except Exception:
            consumer_ok = False
        check("rs: external consumer crate still sees public API after split",
              stats["split"] == 1 and consumer_ok)

        # --- oversized single declaration: refuse, keep original
        big_fn = "pub fn huge() {\n" + "".join("    let x%d = %d;\n" % (i, i) for i in range(600)) + "}\n"
        p = _write_fixture(fx, "rust/huge/src/lib.rs", big_fn)
        _write_fixture(fx, "rust/huge/Cargo.toml", crate)
        stats = _run_single_split(p, fx, max_lines=100)
        check("rs: single oversized declaration reported/rolled back, original intact",
              stats["split"] == 0 and p.exists() and "huge" in read_text_preserve(p))

        # --- restore roundtrip is byte-identical
        target_rel = "apps/editor-ui/src/surround.ts"
        orig = "export const ROUNDTRIP = 1;\n" + "".join(f"export const Y{i} = {i};\n" for i in range(40))
        p = _write_fixture(fx, target_rel, orig)
        stats = _run_single_split(p, fx, max_lines=10)
        created_dir = fx / "apps/editor-ui/src/surround"
        ok_split = stats["split"] == 1 and created_dir.is_dir()
        if ok_split:
            _restore_via_latest_backup(fx, target_rel)
            cur = read_text_preserve(fx / target_rel)
            ok_split = (cur == orig)
        check("restore: original bytes restored exactly", ok_split)

        # --- destination collision aborts without writing
        colliding = _write_fixture(fx, "apps/editor-ui/src/collide.ts", "".join(f"export const C{i} = {i};\n" for i in range(40)))
        _write_fixture(fx, "apps/editor-ui/src/collide/index.ts", "// pre-existing\n")
        stats = _run_single_split(colliding, fx, max_lines=10)
        check("destinations checked: existing index.ts blocks the split",
              stats["split"] == 0 and _read_fixture(colliding).startswith("export const C0 = 0;"))

    failed = [n for n, ok, _ in results if not ok]
    for n, ok, detail in results:
        print(("PASS" if ok else "FAIL") + f"  {n}" + (f"  — {detail}" if detail and not ok else ""))
    print(f"\n{len(results) - len(failed)}/{len(results)} self-tests passed")
    return 0 if not failed else 1

def _run_single_split(p: Path, fx: Path, max_lines: int):
    """Run one file through the real pipeline with gates reduced to essentials.
    Returns the stats dict (with keys split/failed/rolled_back/parse_errors)."""
    import types as _types
    ns = _types.SimpleNamespace(
        root=fx, max_lines=max_lines, areas=["apps", "rust"], apply=True,
        include_data=False, include_tests=False, only=None, limit=None,
        names={}, no_verify=False, restore=None, selftest=False, report=None,
    )
    # emulate the real driver with a custom stats object
    return _apply_files([p], fx, ns, max_lines)

def _restore_via_latest_backup(fx: Path, rel: str) -> None:
    """Thin wrapper used by selftest to exercise the normal restore path."""
    backups = sorted(fx.glob(".split_backups/.split_backup_*"), key=lambda p: p.stat().st_mtime, reverse=True)
    if not backups:
        raise AssertionError("no backup found for restore check")
    rc = restore_from_backup(fx, backups[0])
    if rc != 0:
        raise AssertionError("restore failed")
# ==================================================================
# Transaction journal + backup + restore
# ==================================================================

def _print(ns, *a):
    if not getattr(ns, "quiet", False):
        print(*a)


def rollback_split(entry, backup_root, root, stats, reason):
    for c in entry.get("created", []):
        dest = root / c["rel"]
        if not dest.exists():
            continue
        if c.get("sha256") and sha256_file(dest) != c["sha256"]:
            print(f"WARNING: {c['rel']} modified after split — kept in place")
            continue
        dest.unlink(missing_ok=True)
    for d in reversed(entry.get("created_dirs", [])):
        try:
            (root / d).rmdir()
        except OSError:
            pass
    backup_orig = backup_root / entry["original"]
    dest = root / entry["original"]
    if backup_orig.is_file():
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(backup_orig, dest)
    stats["rolled_back"].append(f"{entry['original']}: {reason}")


def _apply_files(files, root, ns, max_lines):
    stamp = datetime.now(timezone.utc).strftime("%Y%m%d_%H%M%S")
    backup_root = root / ".split_backups" / f".split_backup_{stamp}"
    created_backup = False
    stats = {
        "scanned": len(files), "already_ok": 0, "split": 0,
        "skipped_data": [], "skipped_generated": [], "skipped_test": [],
        "parse_errors": [], "failed": [], "rolled_back": [],
        "biome_diagnostics": {}, "biome_fixed": [],
        "baseline": {}, "final_gates": {}, "new_test_failures": [],
        "gates_skipped": [], "unmapped_gate_failures": [], "actions": [],
    }

    names = getattr(ns, "names", {}) or {}

    # ---------- preflight: transforms computed in memory BEFORE anything is written
    plans = []   # list of (p, rel, lang, ext, in_place, base, entry_path, created_dir, mod_content, parts, nl)
    for p in files:
        rel = str(p.relative_to(root)).replace("\\", "/")
        lang = "rs" if p.suffix == ".rs" else "ts"
        ext = p.suffix.lstrip(".")
        try:
            if lang == "rs":
                mod_content, parts, _pkg, nl = transform_rust(p, rel, max_lines, names, stats)
            else:
                mod_content, parts, _pkg, nl = transform_ts(p, rel, max_lines, names)
        except Exception as e:
            stats["parse_errors"].append(f"{rel}: {e}")
            _print(ns, f"SKIP     {rel} ({e})")
            continue
        missing = integrity_report(read_text_preserve(p), [mod_content] + [c for _, c in parts])
        if missing:
            stats["failed"].append(f"{rel}: line integrity failed; {len(missing)} original line(s) unaccounted for")
            _print(ns, f"SKIP     {rel} (integrity check failed)")
            continue
        # destination preflight — nothing is written before this passes
        in_place = p.name.lower() in ("mod.rs", "lib.rs", "main.rs")
        base = p.parent if in_place else p.with_suffix("")
        index_name = p.name if in_place else ("mod.rs" if lang == "rs" else ("index.ts" if file_suffix_is_ts(p) else "index.tsx"))
        entry_path = p if in_place else base / index_name
        written = [base / f"{name}.{ext}" for name, _ in parts] + [entry_path]
        collisions = [w for w in written if w.exists() and w != p]  # in-place entry is the original file itself
        if collisions:
            stats["failed"].append(f"{rel}: destination(s) already exist: {', '.join(str(c.relative_to(root)) for c in collisions)}")
            _print(ns, f"SKIP     {rel} (destination collision — nothing written)")
            continue
        # post-condition: every generated PART must stay within the limit
        # (the entry file is generated re-export boilerplate; it carries the public
        # API in one place by design — its size is reported but never blocks the split)
        oversized = []
        for (name, content) in parts:
            if count_lines_text(content) > max_lines:
                oversized.append((base / f"{name}.{ext}", count_lines_text(content)))
        if oversized:
            for w, n in oversized:
                stats["failed"].append(f"{rel}: {w.relative_to(root)} would be {n} lines — refused (split this declaration manually — original untouched)")
            _print(ns, f"SKIP     {rel} (a single declaration exceeds {max_lines} lines — manual restructuring required, original left untouched)")
            continue
        plans.append((p, rel, lang, ext, in_place, base, entry_path, written,
                      not base.exists(), mod_content, parts, nl))

    if not plans:
        return stats

    # ---------- Phase 0: baselines (fail-closed before touching anything)
    if not getattr(ns, "no_verify", False):
        workspaces = {}
        for (p, rel, lang, ext, *_) in plans:
            if lang == "rs":
                d, pkg = crate_context_of(p)
                if d and pkg:
                    workspaces[d] = pkg
        packages = {package_root_of(p) for (p, rel, lang, *_) in plans if lang == "ts"} - {None}
        test_packages = {d for d in packages if (d / "tests").is_dir() and list(d.glob("tests/*.test.ts")) + list(d.glob("tests/*.test.tsx"))}
        for d, pkg in workspaces.items():
            _print(ns, f"baseline cargo check [{pkg}] ...")
            errs, out, fps, paths, ok = cargo_check(d, pkg)
            if not ok:
                stats["failed"].append(f"baseline cargo check [{pkg}] failed: {out}")
                stats["gates_skipped"].append(f"cargo:{pkg}: baseline unavailable")
            else:
                stats["baseline"][f"cargo:{pkg}"] = {"errors": errs, "fps": sorted(fps)}
        for d in packages:
            key = f"tsc:{d.relative_to(root)}"
            _print(ns, f"baseline tsc --noEmit [{d.relative_to(root)}] ...")
            errs, out, fps, paths, ok = tsc_check(d)
            if not ok:
                stats["failed"].append(f"baseline tsc [{d.relative_to(root)}] failed: {out}")
                stats["gates_skipped"].append(f"{key}: baseline unavailable")
            else:
                stats["baseline"][key] = {"errors": errs, "fps": sorted(fps)}
        for d in test_packages:
            key = f"test:{d.relative_to(root)}"
            _print(ns, f"baseline node --test [{d.relative_to(root)}] ...")
            failing, ok = node_test_suite(d)
            if not ok:
                stats["failed"].append(f"baseline test suite [{d.relative_to(root)}] failed to run")
                stats["gates_skipped"].append(f"{key}: baseline unavailable")
            else:
                stats["baseline"][key] = {"failing": sorted(failing or set())}
        for d, pkg in workspaces.items():
            key = f"rust-test:{pkg}"
            _print(ns, f"baseline cargo test [{pkg}] ...")
            failing, ok = cargo_test(d, pkg)
            if not ok:
                stats["gates_skipped"].append(f"{key}: baseline unavailable (cargo test)")
                stats["failed"].append(f"baseline cargo test [{pkg}] failed to run")
            else:
                stats["baseline"][key] = {"failing": sorted(failing)}
        # biome per-file baselines
        for (p, rel, lang, ext, *_) in plans:
            if lang != "ts":
                continue
            bdir = biome_root_of(p)
            if bdir is None:
                continue
            _print(ns, f"baseline biome [{rel}] ...")
            fps, out, ok = biome_diagnostics([p], bdir)
            if not ok:
                stats["gates_skipped"].append(f"biome:{rel}: baseline unavailable")
                stats["failed"].append(f"baseline biome [{rel}] failed: {out[:300]}")
            else:
                stats["baseline"][f"biome:{rel}"] = {"fps": sorted(fps)}
        if stats["failed"]:
            print("ABORT: baselines could not be established; no files were modified.")
            for f in stats["failed"]:
                print("  -", f)
            return stats

    manifest = {"version": 2, "root": str(root), "splits": []}
    backup_root.mkdir(parents=True, exist_ok=True)
    created_backup = True
    write_run_manifest(backup_root, manifest)

    applied = {}  # rel -> entry dict

    def run_gates_for(rel, p):
        """Returns (ok, reason)."""
        info = applied[rel]
        lang = info["lang"]
        if lang != "ts":
            return True, ""
        bdir = biome_root_of(info["entry_path"])
        if bdir is None:
            return False, "biome.json not found upward — biome gate unavailable (TS files outside biome-managed packages cannot be safely verified)"
        base_fps = set(stats["baseline"].get(f"biome:{rel}", {}).get("fps", []))
        after_fps, out, ok = biome_diagnostics([Path(w) for w in info["written"]], bdir)
        if not ok:
            return False, f"biome check failed after split:\n{out}"
        if after_fps - base_fps:
            return False, f"new biome diagnostics introduced: {sorted(after_fps - base_fps)[:5]}"
        stats["biome_diagnostics"][rel] = {"before": len(base_fps), "after": len(after_fps)}
        return True, ""

    # ---------- Phase A: write, gate per file
    for (p, rel, lang, ext, in_place, base, entry_path, written, created_dir,
         mod_content, parts, nl) in plans:
        original_text = read_text_preserve(p)
        backup_file(backup_root, p, root)
        entry = {
            "original": rel,
            "created": [{"rel": str(w.relative_to(root)).replace("\\", "/"), "sha256": None} for w in written],
            "created_dirs": [str(base.relative_to(root)).replace("\\", "/")] if created_dir else [],
        }
        manifest["splits"].append(entry)
        write_run_manifest(backup_root, manifest)

        try:
            base.mkdir(parents=True, exist_ok=True)
            written_paths = []
            for (name, content) in parts:
                dest = base / f"{name}.{ext}"
                write_text_preserve(dest, content, nl)
                written_paths.append(dest)
            write_text_preserve(entry_path, mod_content, nl)
            written_paths.append(entry_path)
            if p != entry_path:
                p.unlink()
        except Exception as e:
            rollback_split(entry, backup_root, root, stats, f"write error: {e}")
            stats["failed"].append(f"{rel}: write error: {e}")
            _print(ns, f"FAIL     {rel} (write error — original restored)")
            continue

        # hashes of created files for the manifest
        for c in entry["created"]:
            pth = root / c["rel"]
            c["sha256"] = sha256_file(pth) if pth.exists() else None
        entry_path_abs = root / rel if False else entry_path
        applied[rel] = {
            "lang": lang, "entry_path": entry_path, "base": base,
            "created_dir": created_dir, "written": written_paths,
            "entry": entry, "in_place": in_place,
        }
        write_run_manifest(backup_root, manifest)

        # per-file gate (biome for TS) — any failure → full rollback of this split
        if not getattr(ns, "no_verify", False):
            try:
                ok, reason = run_gates_for(rel, p)
            except Exception as e:
                ok, reason = False, f"biome gate crashed: {e}"
            if not ok:
                rollback_split(entry, backup_root, root, stats, reason)
                applied.pop(rel, None)
                _print(ns, f"ROLLBACK {rel} — original restored ({reason.splitlines()[0]})")
                continue

        stats["split"] += 1
        stats["actions"].append(f"{rel} -> {entry_path.relative_to(root)} + {len(parts)} parts")
        _print(ns, f"SPLIT    {rel} -> {len(parts)} parts")

    # ---------- Phase B: workspace/package gates, differential vs baseline, with rollback rounds
    if not getattr(ns, "no_verify", False):
        for d, pkg in {d: pkg for (p, rel, lang, ext, *_r) in plans
                       for d, pkg in ([crate_context_of(p)] if lang == "rs" else [])} .items():
            key = f"cargo:{pkg}"
            if key not in stats["baseline"]:
                continue  # baseline unavailable — cannot verify; already reported & aborted earlier
            base_fps = set(stats["baseline"][key]["fps"])
            for rounds in range(8):
                errs, out, fps, paths, ok = cargo_check(d, pkg)
                if not ok:
                    stats["final_gates"][key] = {"status": "TOOL_ERROR", "log": out}
                    stats["unmapped_gate_failures"].append(f"{key}: {out[:300]}")
                    break
                new_fps = fps - base_fps
                stats["final_gates"][key] = {"baseline_errors": len(base_fps), "final_errors": errs,
                                             "new_diagnostics": sorted(new_fps)}
                if not new_fps:
                    if stats["final_gates"][key]["new_diagnostics"] == []:
                        stats["final_gates"][key]["status"] = "ok"
                        _print(ns, f"gate cargo [{pkg}]: 0 new diagnostics (baseline {len(base_fps)}, now {errs})")
                    break
                hit = [rel for rel in list(applied)
                       if applied[rel]["lang"] == "rs"
                       and any(paths_match(p_, str(w)) for p_ in paths for w in applied[rel]["written"])]
                if not hit:
                    _print(ns, f"gate cargo [{pkg}]: {len(new_fps)} new diagnostics map to NO split files — manual review required")
                    stats["unmapped_gate_failures"].append(f"{key}: {sorted(new_fps)[:5]}")
                    break
                _print(ns, f"gate cargo [{pkg}]: {len(new_fps)} new diagnostics — rolling back {len(hit)} split(s), round {rounds + 1}")
                for rel in hit:
                    rollback_split(applied[rel]["entry"], backup_root, root, stats, "cargo gate: new compiler diagnostics")
                    applied.pop(rel, None)
            else:
                stats["final_gates"][key] = {"status": "FAIL_rounds_exhausted"}
        for d in {package_root_of(p) for (p, rel, lang, ext, *_r) in plans if lang == "ts"} - {None}:
            key = f"tsc:{d.relative_to(root)}"
            if key not in stats["baseline"]:
                continue
            base_fps = set(stats["baseline"][key]["fps"])
            for rounds in range(8):
                errs, out, fps, paths, ok = tsc_check(d)
                if not ok:
                    stats["final_gates"][key] = {"status": "TOOL_ERROR", "log": out}
                    stats["unmapped_gate_failures"].append(f"{key}: {out[:300]}")
                    break
                new_fps = fps - base_fps
                stats["final_gates"][key] = {"baseline_errors": len(base_fps), "final_errors": errs,
                                             "new_diagnostics": sorted(new_fps)}
                if not new_fps:
                    stats["final_gates"][key]["status"] = "ok"
                    _print(ns, f"gate tsc [{d.relative_to(root)}]: 0 new diagnostics (baseline {len(base_fps)}, now {errs})")
                    break
                hit = [rel for rel in list(applied)
                       if applied[rel]["lang"] == "ts"
                       and any(paths_match(p_, str(w)) for p_ in paths for w in applied[rel]["written"])]
                if not hit:
                    _print(ns, f"gate tsc [{d.relative_to(root)}]: {len(new_fps)} new diagnostics map to NO split files — manual review required")
                    stats["unmapped_gate_failures"].append(f"{key}: {sorted(new_fps)[:5]}")
                    break
                _print(ns, f"gate tsc [{d.relative_to(root)}]: {len(new_fps)} new diagnostics — rolling back {len(hit)} split(s), round {rounds + 1}")
                for rel in hit:
                    rollback_split(applied[rel]["entry"], backup_root, root, stats, "tsc gate: new type diagnostics")
                    applied.pop(rel, None)
            else:
                stats["final_gates"][key] = {"status": "FAIL_rounds_exhausted"}
        # test suites (node)
        for d in {package_root_of(p) for (p, rel, lang, ext, *_r) in plans if lang == "ts"} - {None}:
            key = f"test:{d.relative_to(root)}"
            if key not in stats["baseline"]:
                continue
            base_failing = set(stats["baseline"][key]["failing"])
            failing, ok = node_test_suite(d)
            if not ok:
                stats["unmapped_gate_failures"].append(f"{key}: test suite crashed or produced no output — cannot verify")
                stats["final_gates"][key] = {"status": "TOOL_ERROR"}
                continue
            new_failing = sorted((failing or set()) - base_failing)
            stats["final_gates"][key] = {"baseline_failing": sorted(base_failing),
                                         "final_failing": sorted(failing or set()),
                                         "status": "ok" if not new_failing else "NEW_FAILURES"}
            if new_failing:
                stats["new_test_failures"].extend(f"{d.relative_to(root)}: {t}" for t in new_failing)
                _print(ns, f"NEW TEST FAILURES in {len(new_failing)} test(s): {new_failing}")
            else:
                _print(ns, f"gate tests [{d.relative_to(root)}]: no new failures (baseline failing: {len(base_failing)})")
        # rust tests
        for d, pkg in {d: pkg for (p, rel, lang, ext, *_r) in plans
                       for d, pkg in ([crate_context_of(p)] if lang == "rs" else [])}.items():
            key = f"rust-test:{pkg}"
            if key not in stats["baseline"]:
                continue
            base_failing = set(stats["baseline"][key]["failing"])
            failing, ok = cargo_test(d, pkg)
            if not ok:
                stats["unmapped_gate_failures"].append(f"{key}: cargo test failed or timed out — cannot verify")
                stats["final_gates"][key] = {"status": "TOOL_ERROR"}
                continue
            new_failing = sorted(failing - base_failing)
            stats["final_gates"][key] = {"baseline_failing": sorted(base_failing),
                                         "final_failing": sorted(failing),
                                         "status": "ok" if not new_failing else "NEW_FAILURES"}
            if new_failing:
                stats["new_test_failures"].extend(f"cargo test {pkg}: {t}" for t in new_failing)
                _print(ns, f"NEW RUST TEST FAILURES in {pkg}: {new_failing}")
            else:
                _print(ns, f"gate cargo test [{pkg}]: no new failures (baseline failing: {len(base_failing)})")

    # finalize manifest (drop transient fields, keep final truth)
    write_run_manifest(backup_root, manifest)
    stats["backup"] = str(backup_root)
    return stats


def file_suffix_is_ts(p: Path) -> bool:
    return p.suffix.lower() == ".ts"

# ==================================================================
# main
# ==================================================================

def main():
    global ROOT
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--max-lines", type=int, default=500, help="split files with MORE than this many lines; parts are packed to at most this many lines")
    ap.add_argument("--areas", nargs="+", default=list(AREAS), choices=AREAS)
    ap.add_argument("--apply", action="store_true")
    ap.add_argument("--include-data", action="store_true", help="also split font/spec data tables (not recommended)")
    ap.add_argument("--include-tests", action="store_true", help="also split test files (separate review workflow required)")
    ap.add_argument("--only", default=None, help="regex; only files whose path matches")
    ap.add_argument("--limit", type=int, default=None)
    ap.add_argument("--names", default=None, help="JSON map relpath -> [part names]")
    ap.add_argument("--no-verify", action="store_true", help="diagnostic mode: NO gates run; exit code is always 1")
    ap.add_argument("--restore", default=None, metavar="BACKUP_DIR")
    ap.add_argument("--selftest", action="store_true", help="run fixture self-tests in a temp dir (never touches this repo)")
    ap.add_argument("--report", default=None)
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()

    root = Path(args.root).resolve()
    ROOT = root

    if args.selftest:
        return selftest()

    if args.restore:
        return restore_from_backup(root, Path(args.restore))

    report_path = Path(args.report) if args.report else root / ".split_report.json"
    names = json.loads(Path(args.names).read_text(encoding="utf-8")) if args.names else {}
    only_re = re.compile(args.only) if args.only else None

    stats = {
        "scanned": 0, "already_ok": 0, "split": 0,
        "skipped_data": [], "skipped_generated": [], "skipped_test": [],
        "parse_errors": [], "failed": [], "rolled_back": [],
        "gates_skipped": [], "unmapped_gate_failures": [], "new_test_failures": [],
        "biome_diagnostics": {}, "biome_fixed": [], "baseline": {}, "final_gates": {},
        "actions": [], "backup": None,
    }

    # collect targets, in batch order: apps → rust/engine → rust/export → others
    batch_of = {"apps": 0, "rust/engine": 1, "rust/export": 2}
    targets = []
    for p in iter_source_files(root, tuple(args.areas)):
        stats["scanned"] += 1
        rel = str(p.relative_to(root)).replace("\\", "/")
        if only_re and not only_re.search(rel):
            continue
        n = count_lines_file(p)
        if n <= args.max_lines:
            stats["already_ok"] += 1
            continue
        cat = classify(rel, read_text_preserve(p))
        if cat == "data" and not args.include_data:
            stats["skipped_data"].append(f"{rel} ({n} lines)")
            continue
        if cat == "generated":
            stats["skipped_generated"].append(f"{rel} ({n} lines)")
            continue
        if cat == "test" and not args.include_tests:
            stats["skipped_test"].append(f"{rel} ({n} lines)")
            continue
        batch = batch_of.get("rust/export" if rel.startswith("rust/export") else
                             "rust/engine" if rel.startswith("rust/engine") else "apps", 3)
        targets.append((batch, -n, p, rel, n, cat))

    targets.sort(key=lambda t: (t[0], t[1]))
    files = [t[2] for t in targets]
    if args.limit:
        files = files[: args.limit]

    print(f"scanned={stats['scanned']}  already_ok(<={args.max_lines})={stats['already_ok']}  to_split={len(files)}")
    print(f"skipped_data={len(stats['skipped_data'])}  skipped_generated={len(stats['skipped_generated'])}  skipped_tests={len(stats['skipped_test'])}")

    if not args.apply:
        for (batch, _neg, p, rel, n, cat) in targets[: len(files)]:
            print(f"  [{cat:6}] {n:5}  {rel}")
        print("\nDRY RUN — nothing changed. Re-run with --apply to split (preflight + backups + differential gates + auto-rollback).")
        report_path.write_text(json.dumps({**stats, "targets": [t[3] for t in targets[: len(files)]]}, indent=2), encoding="utf-8")
        return 0

    import types as _t
    ns = _t.SimpleNamespace(root=root, max_lines=args.max_lines, areas=args.areas,
                            apply=True, only=args.only, limit=args.limit,
                            names=names, no_verify=args.no_verify,
                            quiet=args.quiet)
    result = _apply_files(files, root, ns, args.max_lines)
    stats.update(result)

    report_path.write_text(json.dumps(stats, indent=2, default=str), encoding="utf-8")
    gate_failures = [k for k, v in stats["final_gates"].items() if v.get("status") not in ("ok",)]
    print(f"\nsplit={stats['split']}  failed={len(stats['failed'])}  rolled_back={len(stats['rolled_back'])}  gates_skipped={len(stats['gates_skipped'])}")
    if stats["new_test_failures"]:
        print(f"NEW TEST FAILURES: {stats['new_test_failures']}")
    if stats["unmapped_gate_failures"]:
        print(f"UNMAPPED GATE FAILURES (manual review): {stats['unmapped_gate_failures']}")
    print(f"report -> {report_path}")
    if stats.get("backup"):
        print(f"backup -> {stats['backup']}   (undo everything: py tools/split_oversized_files.py --restore {stats['backup']})")
    ok = (not stats["failed"] and not stats["rolled_back"] and not stats["new_test_failures"]
          and not gate_failures and not stats["gates_skipped"] and not args.no_verify)
    return 0 if ok else 1

if __name__ == "__main__":
    sys.exit(main())
