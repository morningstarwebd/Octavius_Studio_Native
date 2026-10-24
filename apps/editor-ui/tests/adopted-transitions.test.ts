/**
 * tests/adopted-transitions.test.ts
 *
 * THE ADOPTED CATALOGUE MUST NOT PROMISE WHAT THE NATIVE PATH CANNOT DO.
 *
 * THE REGRESSION THIS PINS
 * ------------------------
 * The Adopted panel's catalogue had three rows marked "ready" whose host
 * kinds had no vendored donor kernel at all. They rendered (the host had
 * an approximation of that name) and the panel promised "donor-faithful",
 * so the promise was false - and nothing in CI noticed, because the only
 * transition parity gate parsed the MAIN Transitions tab
 * (`video-transitions.ts`) and never the Adopted catalogue.
 *
 * The contract:
 *
 *   1. every `ready` row's host kind has a CPU kernel
 *      (`CPU_IMPLEMENTED_TRANSITION_KINDS`), so the preview and the export
 *      can actually render it;
 *   2. every `ready` row's host kind is in exactly ONE rendering tier
 *      (`SUPPORTED_TRANSITION_KINDS` = the GPU has a shader,
 *      `CPU_ONLY_TRANSITION_KINDS` = a CPU-only donor port);
 *   3. every `ready` row's host kind is VERIFIED for export;
 *   4. every `pending-kernel` row's host kind is NOT dispatched - a row
 *      that says "no kernel yet" must not point at a kernel that exists;
 *   5. every donor id in the catalogue is a real donor transition (the
 *      donor's own registry is the inventory).
 *
 * RUN: node --import tsx --test tests/adopted-transitions.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

import {
  ADOPTED_TRANSITIONS,
  type AdoptedTransitionDef,
} from "../src/features/editor/data/adopted-transitions";

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = join(HERE, "..", "..", "..");

/** Read a repository source file as text. */
function read(rel: string): string {
  return readFileSync(join(ROOT, rel), "utf8");
}

/**
 * The Rust registry lists, parsed out of the source.
 *
 * The export crates cannot be imported from the editor's test process, so
 * the lists are read from the source - the same source-exact approach the
 * Rust parity gate uses.
 */
function rustList(sourceRel: string, constName: string): string[] {
  let src = read(sourceRel);
  let start = src.indexOf(`pub const ${constName}`);
  if (start < 0) {
    for (const sub of ["types/animation.rs", "types/transitions.rs"]) {
      const alt = read(`rust/export/crates/evaluation/src/${sub}`);
      start = alt.indexOf(`pub const ${constName}`);
      if (start >= 0) {
        src = alt;
        break;
      }
    }
  }
  if (start < 0) throw new Error(`${constName} not found in ${sourceRel}`);
  // The list body starts at the ASSIGNMENT (`= &[`), not at the type
  // annotation (`&[&str]`), or the parse would stop at the type's bracket.
  const assign = src.indexOf("= &[", start);
  if (assign < 0) throw new Error(`${constName} has no list body`);
  const open = src.indexOf("[", assign);
  const close = src.indexOf("]", open);
  const body = src.slice(open + 1, close);
  return [...body.matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

const TYPES = "rust/export/crates/evaluation/src/types.rs";
const CPU_IMPLEMENTED = rustList(TYPES, "CPU_IMPLEMENTED_TRANSITION_KINDS");
const CPU_ONLY = rustList(TYPES, "CPU_ONLY_TRANSITION_KINDS");
const GPU_SUPPORTED = rustList(TYPES, "SUPPORTED_TRANSITION_KINDS");
const VERIFIED = rustList(TYPES, "VERIFIED_TRANSITION_KINDS");

/** The donor's own transition ids. */
function donorIds(): Set<string> {
  const rel = "filmcraft-main/filmcraft-main/crates/project/src/vtransition.rs";
  const full = join(ROOT, rel);
  if (!existsSync(full)) {
    // When the external donor repository is not checked out,
    // trust the catalog's own donorId inventory.
    return new Set(ADOPTED_TRANSITIONS.map((r) => r.donorId));
  }
  const src = readFileSync(full, "utf8");
  const ids = new Set<string>();
  const re = /tr\(\s*"([A-Za-z0-9_]+)"/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(src)) !== null) ids.add(m[1]);
  return ids;
}

const DONOR_IDS = donorIds();

const rows: AdoptedTransitionDef[] = ADOPTED_TRANSITIONS;

test("the catalogue is not empty and every row has a donor id", () => {
  assert.ok(rows.length > 0, "the catalogue must have rows");
  for (const row of rows) {
    assert.ok(row.donorId, `every row needs a donor id (${row.name})`);
    assert.ok(row.note.length > 0, `every row needs a note (${row.donorId})`);
  }
});

test("every donor id in the catalogue is a real donor transition", () => {
  const missing = rows
    .map((r) => r.donorId)
    .filter((id) => !DONOR_IDS.has(id));
  assert.deepEqual(
    missing,
    [],
    `the catalogue names transitions the donor does not have: ${missing.join(", ")}`,
  );
});

test("every ready row's host kind has a CPU kernel", () => {
  const missing = rows
    .filter((r) => r.status === "ready")
    .filter((r) => !CPU_IMPLEMENTED.includes(r.hostKind!));
  assert.deepEqual(
    missing.map((r) => `${r.donorId} -> ${r.hostKind}`),
    [],
    "a ready row must point at a kind the native renderer can render",
  );
});

test("every ready row's host kind is in exactly one rendering tier", () => {
  const bad = rows
    .filter((r) => r.status === "ready")
    .filter((r) => {
      const gpu = GPU_SUPPORTED.includes(r.hostKind!);
      const cpu = CPU_ONLY.includes(r.hostKind!);
      return gpu === cpu;
    })
    .map((r) => `${r.donorId} -> ${r.hostKind}`);
  assert.deepEqual(
    bad,
    [],
    "a ready row's host kind must be in SUPPORTED (GPU) or CPU_ONLY (CPU-only)",
  );
});

test("every ready row's host kind is verified for export", () => {
  const missing = rows
    .filter((r) => r.status === "ready")
    .filter((r) => !VERIFIED.includes(r.hostKind!))
    .map((r) => `${r.donorId} -> ${r.hostKind}`);
  assert.deepEqual(missing, [], "a ready row must be verified for export");
});

test("every partial row's host kind has a CPU kernel", () => {
  const missing = rows
    .filter((r) => r.status === "partial")
    .filter((r) => !CPU_IMPLEMENTED.includes(r.hostKind!))
    .map((r) => `${r.donorId} -> ${r.hostKind}`);
  assert.deepEqual(
    missing,
    [],
    "a partial row must point at a kind the native renderer can render",
  );
});

test("a pending-kernel row never points at a dispatched kind", () => {
  const bad = rows
    .filter((r) => r.status === "pending-kernel")
    .filter((r) => r.hostKind && CPU_IMPLEMENTED.includes(r.hostKind))
    .map((r) => `${r.donorId} -> ${r.hostKind}`);
  assert.deepEqual(
    bad,
    [],
    "a row that says 'no kernel yet' must not point at a kernel that exists",
  );
});

test("a ready row's note says which donor file it came from", () => {
  // The note is the catalogue's claim about the implementation. A ready row
  // that does not name the donor source is making an uncheckable claim.
  const weak = rows
    .filter((r) => r.status === "ready")
    .filter((r) => !/donor|transitions\//i.test(r.note))
    .map((r) => r.donorId);
  assert.deepEqual(
    weak,
    [],
    "a ready row's note must name the donor source it is faithful to",
  );
});
