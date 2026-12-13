/**
 * tests/effect-capability-manifest.test.ts
 *
 * The per-effect capability manifest must agree with the NATIVE pipeline —
 * flag by flag — and an unsupported kind must produce an explicit
 * unsupported result, never a fallback render.
 *
 * What is proven here:
 *   1. the manifest covers every catalogue kind (and every audio kind);
 *   2. `nativeCpu` == the native Rust renderer's dispatch list
 *      (`ner_renderer::CPU_EFFECT_KINDS`);
 *   3. `nativeGpu` == the native GPU executor's shader kinds;
 *   4. `audioOnly` == the native audio rack's kind list (`AUDIO_DSP_KINDS`);
 *   5. the native Rust ENGINE registry carries no kind the manifest does
 *      not know, and its known lag is pinned explicitly;
 *   6. an unsupported kind resolves to an EXPLICIT unsupported result — the
 *      declared CSS / WebGL fallback chain is never auto-enabled.
 *
 * RUN: node --import tsx --test tests/effect-capability-manifest.test.ts
 */

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

import {
  AUDIO_ONLY_EFFECT_KINDS,
  EFFECT_CAPABILITY_MANIFEST,
  LEGACY_NATIVE_EFFECT_KINDS,
  NATIVE_CPU_EFFECT_KINDS,
  NATIVE_GPU_EFFECT_KINDS,
  RUST_ENGINE_REGISTRY_PENDING_KINDS,
  UNSUPPORTED_EFFECT_POLICY,
  getEffectCapability,
  manifestKinds,
  resolveEffectCapability,
} from "../src/features/editor/data/effect-capability-manifest";
import {
  GPU_CAPABLE_EFFECTS,
  RUST_ADOPTED_EFFECT_KINDS,
  VIDEO_EFFECTS,
} from "../src/features/editor/data/video-effects";
import { AUDIO_EFFECTS } from "../src/features/editor/data/audio-effects";

const REPO = join(process.cwd(), "..", "..");

/** Read a `const NAME: &[&str] = [ ... ]` table out of a Rust source file. */
function rustKindTable(file: string, name: string): string[] {
  const src = readFileSync(join(REPO, file), "utf8");
  const start = src.indexOf(`const ${name}`);
  assert.ok(start >= 0, `${name} must exist in ${file}`);
  const open = src.indexOf("= &[", start) + 3;
  assert.ok(open > 3, `${name} must be a slice literal in ${file}`);
  let depth = 0;
  let end = open;
  for (let i = open; i < src.length; i++) {
    if (src[i] === "[") depth++;
    else if (src[i] === "]") {
      depth--;
      if (depth === 0) {
        end = i;
        break;
      }
    }
  }
  return [...src.slice(open, end + 1).matchAll(/"([^"]+)"/g)].map((m) => m[1]);
}

const RUST_CPU_KINDS = rustKindTable(
  "rust/export/crates/renderer/src/types.rs",
  "CPU_EFFECT_KINDS",
);
const RUST_AUDIO_KINDS = rustKindTable(
  "rust/export/crates/evaluation/src/effect_domain.rs",
  "AUDIO_DSP_KINDS",
);
const RUST_GPU_KINDS = rustKindTable(
  "rust/export/crates/gpu/src/executor/effects/shader.rs",
  "LEGACY_SHADER_KINDS",
);
/** Every `.rs` file under `dir`, recursively — the registry is split per family. */
function walkRustFiles(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = join(dir, entry.name);
    return entry.isDirectory()
      ? walkRustFiles(full)
      : entry.name.endsWith(".rs")
        ? [full]
        : [];
  });
}

const RUST_ENGINE_REGISTRY = [
  ...new Set(
    walkRustFiles(
      join(REPO, "rust/engine/crates/octavius-core/src/effects_registry"),
    ).flatMap((file) =>
      [
        ...readFileSync(file, "utf8").matchAll(/kind: "([a-z0-9-]+)"/g),
      ].map((m) => m[1]),
    ),
  ),
];

test("the manifest covers every catalogue kind and every audio kind", () => {
  for (const def of VIDEO_EFFECTS) {
    const capability = getEffectCapability(def.kind);
    assert.ok(capability, `the manifest must know ${def.kind}`);
    assert.equal(capability.kind, def.kind);
  }
  for (const def of AUDIO_EFFECTS) {
    assert.ok(
      getEffectCapability(def.kind),
      `the manifest must know the audio kind ${def.kind}`,
    );
  }
  // Every kind the manifest knows is unique.
  const kinds = manifestKinds();
  assert.equal(new Set(kinds).size, kinds.length);
});

test("nativeCpu agrees with the native Rust renderer's dispatch list", () => {
  const fromManifest = manifestKinds().filter(
    (k) => EFFECT_CAPABILITY_MANIFEST[k].nativeCpu,
  );
  assert.deepEqual(
    fromManifest.sort(),
    [...RUST_CPU_KINDS].sort(),
    "the TS manifest and the Rust renderer must dispatch exactly the same kinds",
  );
});

test("nativeGpu agrees with the native GPU executor's shader kinds", () => {
  const fromManifest = manifestKinds().filter(
    (k) => EFFECT_CAPABILITY_MANIFEST[k].nativeGpu,
  );
  assert.deepEqual(
    fromManifest.sort(),
    [...RUST_GPU_KINDS].sort(),
    "the TS manifest and the native GPU executor must know the same kinds",
  );
});

test("audioOnly agrees with the native audio rack's kind list", () => {
  const fromManifest = manifestKinds().filter(
    (k) => EFFECT_CAPABILITY_MANIFEST[k].audioOnly,
  );
  assert.deepEqual(
    fromManifest.sort(),
    [...RUST_AUDIO_KINDS].sort(),
    "the TS manifest and the native audio rack must know the same kinds",
  );
  for (const kind of fromManifest) {
    assert.equal(
      EFFECT_CAPABILITY_MANIFEST[kind].nativeCpu,
      false,
      `${kind} is an audio kind — it must never be a pixel effect`,
    );
  }
});

test("the catalogue, the donor badge and the browser WebGL list are consistent", () => {
  // Every catalogue kind is natively executed...
  for (const def of VIDEO_EFFECTS) {
    assert.equal(
      getEffectCapability(def.kind)?.nativeCpu,
      true,
      `${def.kind} is in the catalogue and must be natively executable`,
    );
  }
  // ... and the donor badge only appears for natively executed kinds.
  for (const kind of RUST_ADOPTED_EFFECT_KINDS) {
    assert.equal(
      getEffectCapability(kind)?.nativeCpu,
      true,
      `${kind} wears the [Rust] badge, so it must be natively executable`,
    );
  }
  // The browser WebGL list is a DIFFERENT pipeline than the native GPU
  // list: it is a subset of the native capability, and it carries the
  // browser-only `hueRotate` alias the native pipeline does not know.
  for (const kind of GPU_CAPABLE_EFFECTS) {
    if (!getEffectCapability(kind)) continue; // browser-only alias
    assert.equal(
      getEffectCapability(kind)?.nativeCpu,
      true,
      `${kind} renders in the browser, so it must be natively executable too`,
    );
  }
  assert.equal(
    getEffectCapability("hueRotate"),
    null,
    "the browser-only hueRotate alias is not a native kind",
  );
  assert.ok(
    NATIVE_GPU_EFFECT_KINDS.length > GPU_CAPABLE_EFFECTS.length,
    "the native GPU pipeline covers more kinds than the browser WebGL chain",
  );
});

test("the native Rust engine registry carries no unknown kind", () => {
  for (const kind of RUST_ENGINE_REGISTRY) {
    assert.ok(
      getEffectCapability(kind),
      `the Rust engine registry knows ${kind}, so the manifest must know it too`,
    );
  }
  // The generated registry lags behind the catalogue by these kinds; the
  // list is pinned so regenerating the registry fails loudly instead of
  // drifting silently.
  const missing = VIDEO_EFFECTS.map((d) => d.kind).filter(
    (k) => !RUST_ENGINE_REGISTRY.includes(k),
  );
  assert.deepEqual(
    missing.sort(),
    [...RUST_ENGINE_REGISTRY_PENDING_KINDS].sort(),
    "the Rust engine registry's known lag changed — regenerate it and update the pinned list",
  );
});

test("an unsupported kind resolves to an explicit unsupported result", () => {
  const resolution = resolveEffectCapability("no-such-effect");
  assert.equal(resolution.supported, false);
  assert.equal(resolution.path, "unsupported");
  assert.equal(resolution.capability, null);
  assert.equal(resolution.code, UNSUPPORTED_EFFECT_POLICY.code);
  assert.ok(resolution.reason && resolution.reason.length > 0);

  // The declared CSS / WebGL fallback chain is NEVER auto-enabled.
  assert.equal(
    UNSUPPORTED_EFFECT_POLICY.autoFallback,
    false,
    "an unimplemented fallback must produce an unsupported result, never wrong pixels",
  );
  assert.equal(UNSUPPORTED_EFFECT_POLICY.outcome, "unsupported");
});

test("a supported kind resolves to a native path, never to a fallback", () => {
  const lumetri = resolveEffectCapability("ocx-color-grade");
  assert.equal(lumetri.supported, true);
  assert.ok(
    lumetri.path === "native-cpu" || lumetri.path === "native-gpu",
    "a video effect must resolve to a native path",
  );

  const compressor = resolveEffectCapability("compressor");
  assert.equal(compressor.supported, true);
  assert.equal(compressor.path, "audio", "an audio kind must resolve to the audio path");

  // No kind may resolve to a browser fallback.
  for (const kind of manifestKinds()) {
    const resolution = resolveEffectCapability(kind);
    assert.ok(
      ["native-cpu", "native-gpu", "audio", "unsupported"].includes(resolution.path),
      `${kind} resolved to an unknown path ${resolution.path}`,
    );
  }
});

test("the legacy native kinds are part of the native capability set", () => {
  const catalogueKinds = new Set(VIDEO_EFFECTS.map((d) => d.kind));
  for (const kind of LEGACY_NATIVE_EFFECT_KINDS) {
    assert.equal(
      getEffectCapability(kind)?.nativeCpu,
      true,
      `${kind} is dispatched by the native renderer`,
    );
    assert.ok(
      !catalogueKinds.has(kind),
      `${kind} is a legacy dispatch — it must have no panel definition`,
    );
  }
});
