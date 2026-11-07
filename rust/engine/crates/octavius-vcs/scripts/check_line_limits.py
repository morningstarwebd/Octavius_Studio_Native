#!/usr/bin/env python3
"""
Physical line-size enforcement checker conforming to VCS Production Architecture Addendum §20.2.
Rule:
- Max 400 physical lines per maintained handwritten file (>400 fails).
- Warning threshold at >320 physical lines.
- Blank lines, comments, and doc-comments all count.
- CRLF and LF are normalized before counting.
- Trailing line without newline is counted (+1).
"""

import sys
from pathlib import Path

MAX_LINES = 400
WARN_LINES = 320

# Root of octavius-vcs
VCS_ROOT = Path(__file__).resolve().parent.parent

EXEMPTIONS = {
    # Generated, vendor, lock, binary files only.
    # Handwritten source/test files are NEVER exempt under §20.2.
}

def count_physical_lines(file_path: Path) -> int:
    with open(file_path, "rb") as f:
        content = f.read()
    if not content:
        return 0
    # Normalize CRLF to LF
    normalized = content.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
    lines = normalized.split(b"\n")
    # If the last character was a newline, split gives an extra empty element at the end
    if normalized.endswith(b"\n"):
        return len(lines) - 1
    else:
        # File has no trailing newline; count the final partial line
        return len(lines)

def scan_files(root: Path):
    violations = []
    warnings = []
    compliant = []

    # Scan src and tests directories
    dirs_to_scan = [root / "src", root / "tests"]
    scanned_files = []

    for d in dirs_to_scan:
        if d.exists():
            for p in sorted(d.rglob("*.rs")):
                scanned_files.append(p)

    for p in scanned_files:
        rel = p.relative_to(root)
        rel_str = str(rel).replace("\\", "/")
        if rel_str in EXEMPTIONS:
            continue
        lines = count_physical_lines(p)
        if lines > MAX_LINES:
            violations.append((rel_str, lines))
        elif lines > WARN_LINES:
            warnings.append((rel_str, lines))
        else:
            compliant.append((rel_str, lines))

    return violations, warnings, compliant

def main():
    print(f"=== Octavius VCS Physical Line Counter (§20.2) ===")
    print(f"Scanning: {VCS_ROOT}")
    violations, warnings, compliant = scan_files(VCS_ROOT)

    print(f"\n--- Compliant files (<= {WARN_LINES} lines): {len(compliant)} ---")
    for f, c in compliant:
        print(f"  OK   [{c:3d} lines] {f}")

    print(f"\n--- Warning files (> {WARN_LINES} and <= {MAX_LINES} lines): {len(warnings)} ---")
    for f, c in warnings:
        print(f"  WARN [{c:3d} lines] {f}")

    print(f"\n--- Violating files (> {MAX_LINES} lines): {len(violations)} ---")
    for f, c in violations:
        print(f"  FAIL [{c:3d} lines] {f}")

    print("\nSummary:")
    print(f"  Total scanned: {len(compliant) + len(warnings) + len(violations)}")
    print(f"  Compliant:     {len(compliant)}")
    print(f"  Warnings:      {len(warnings)}")
    print(f"  Violations:    {len(violations)}")

    if violations:
        print(f"\nERROR: {len(violations)} file(s) exceed {MAX_LINES} physical lines (§20.2)!")
        return 1
    return 0

if __name__ == "__main__":
    sys.exit(main())
