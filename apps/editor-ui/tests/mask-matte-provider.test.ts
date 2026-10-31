import assert from "node:assert/strict";
import test from "node:test";
import {
  matteRequestSignature,
  PreviewMatteProvider,
  type MatteAdapter,
  type MatteMetaInfo,
  type MatteMetaResult,
  type MatteRequest,
} from "../src/features/editor/player/mask/matte-provider";

const W = 4;
const H = 4;

const META: MatteMetaInfo = {
  fps: 24,
  totalFrames: 100,
  analysisWidth: W,
  analysisHeight: H,
  version: 1,
};

function alphaFrame(value = 128): Uint8Array {
  return new Uint8Array(W * H).fill(value);
}

class FakeAdapter implements MatteAdapter {
  meta: MatteMetaResult = { meta: META, status: "ready" };
  alpha: (frame: number) => Promise<Uint8Array | null> = async () => alphaFrame();
  metaCalls = 0;
  alphaCalls: number[] = [];
  failMeta = false;
  failAlpha = false;
  /** Optional gate so a test can inspect in-flight state. */
  gate?: Promise<void>;

  async loadMeta(): Promise<MatteMetaResult> {
    this.metaCalls += 1;
    if (this.failMeta) throw new Error("meta boom");
    return this.meta;
  }

  async loadAlpha(_setId: string, _version: number, frame: number): Promise<Uint8Array | null> {
    this.alphaCalls.push(frame);
    if (this.gate) await this.gate;
    if (this.failAlpha) throw new Error("alpha boom");
    return this.alpha(frame);
  }

  toDataUrl(rgba: Uint8ClampedArray, w: number, h: number): string {
    return `data:image/png;base64,${w}x${h}:${rgba.length}`;
  }
}

function req(over: Partial<MatteRequest> = {}): MatteRequest {
  return {
    setId: "set-a",
    version: null,
    timeSec: 1,
    alpha: "coverage",
    inverted: false,
    opacity: 1,
    subtract: false,
    missing: "fail",
    ...over,
  };
}

test("concurrent resolves of the same key share one decode", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  const [a, b, c] = await Promise.all([
    provider.resolve(req()),
    provider.resolve(req()),
    provider.resolve(req({ inverted: false })),
  ]);
  assert.equal(adapter.alphaCalls.length, 1);
  assert.deepEqual([a.status, b.status, c.status], ["ready", "ready", "ready"]);
  assert.equal(a.url, b.url);
  assert.equal(provider.stats().inflight, 0);
});

test("a repeated resolve is served from the cache", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  await provider.resolve(req());
  await provider.resolve(req());
  assert.equal(adapter.alphaCalls.length, 1);
  assert.equal(provider.stats().cached, 1);
});

test("semantics are part of the cache key", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  await provider.resolve(req());
  await provider.resolve(req({ opacity: 0.5 }));
  await provider.resolve(req({ inverted: true }));
  assert.equal(provider.stats().cached, 3);
});

test("missing set preserves the native missing policy", async () => {
  const adapter = new FakeAdapter();
  adapter.meta = { meta: null, status: "missing-set" };
  const provider = new PreviewMatteProvider(adapter);
  const transparent = await provider.resolve(req({ missing: "transparent" }));
  const opaque = await provider.resolve(req({ missing: "opaque" }));
  const fail = await provider.resolve(req({ missing: "fail" }));
  assert.equal(transparent.status, "missing-set");
  assert.equal(transparent.coverage, 0);
  assert.equal(opaque.coverage, 1);
  assert.equal(fail.coverage, 0);
  assert.equal(adapter.alphaCalls.length, 0);
});

test("a version mismatch is reported, never silently accepted", async () => {
  const adapter = new FakeAdapter();
  adapter.meta = { meta: null, status: "version-mismatch" };
  const provider = new PreviewMatteProvider(adapter);
  const res = await provider.resolve(req({ version: 7 }));
  assert.equal(res.status, "version-mismatch");
  assert.equal(res.url, undefined);
});

test("matte dimensions are never rescaled", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  const res = await provider.resolve(req({ matteWidth: W + 1 }));
  assert.equal(res.status, "invalid");
  assert.equal(adapter.alphaCalls.length, 0);
});

test("an r16f matte is rejected before touching the adapter", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  const res = await provider.resolve(req({ matteFormat: "r16f" }));
  assert.equal(res.status, "invalid");
  assert.equal(adapter.metaCalls, 0);
  assert.equal(adapter.alphaCalls.length, 0);
});

test("a missing frame falls back to the missing policy", async () => {
  const adapter = new FakeAdapter();
  adapter.alpha = async () => null;
  const provider = new PreviewMatteProvider(adapter);
  const transparent = await provider.resolve(req({ missing: "transparent" }));
  const opaque = await provider.resolve(req({ missing: "opaque" }));
  assert.equal(transparent.status, "missing-frame");
  assert.equal(transparent.coverage, 0);
  assert.equal(opaque.coverage, 1);
});

test("adapter failures surface as provider-error", async () => {
  const meta = new FakeAdapter();
  meta.failMeta = true;
  const metaProvider = new PreviewMatteProvider(meta);
  assert.equal((await metaProvider.resolve(req())).status, "provider-error");

  const alpha = new FakeAdapter();
  alpha.failAlpha = true;
  const alphaProvider = new PreviewMatteProvider(alpha);
  assert.equal((await alphaProvider.resolve(req())).status, "provider-error");
});

test("an inflight result from a previous epoch is stale", async () => {
  const adapter = new FakeAdapter();
  let release!: () => void;
  adapter.gate = new Promise<void>((r) => {
    release = r;
  });
  const provider = new PreviewMatteProvider(adapter);
  const pending = provider.resolve(req());
  await Promise.resolve();
  const epochBefore = provider.epoch;
  provider.invalidateAll();
  release();
  const res = await pending;
  assert.equal(res.status, "stale");
  assert.notEqual(res.epoch, provider.epoch);
  assert.equal(provider.epoch, epochBefore + 1);
  assert.equal(provider.stats().cached, 0);
});

test("invalidate drops a set's frames and metadata", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  await provider.resolve(req());
  assert.equal(provider.stats().cached, 1);
  provider.invalidate("set-a");
  assert.equal(provider.stats().cached, 0);
  await provider.resolve(req());
  assert.equal(adapter.metaCalls, 2);
  assert.equal(adapter.alphaCalls.length, 2);
});

test("invalidating one version keeps the other", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  await provider.resolve(req({ version: 1 }));
  provider.invalidate("set-a", 2);
  assert.equal(provider.stats().cached, 1);
  provider.invalidate("set-a", 1);
  assert.equal(provider.stats().cached, 0);
});

test("a new set version produces a new frame key", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  const first = await provider.resolve(req());
  adapter.meta = { meta: { ...META, version: 2 }, status: "ready" };
  provider.invalidate("set-a");
  const second = await provider.resolve(req());
  assert.match(first.key, /:s1:f/);
  assert.match(second.key, /:s2:f/);
  assert.equal(adapter.alphaCalls.at(-1), 24);
});

test("the cache evicts least-recently-used entries under its budget", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter, { budgetBytes: 1 });
  await provider.resolve(req());
  await provider.resolve(req({ opacity: 0.5 }));
  assert.equal(provider.stats().cached, 1);
  assert.equal(provider.stats().bytes > 0, true);
});

test("peek returns only an already decoded exact frame", async () => {
  const adapter = new FakeAdapter();
  const provider = new PreviewMatteProvider(adapter);
  assert.equal(provider.peek(req()), null);
  const res = await provider.resolve(req());
  assert.equal(res.status, "ready");
  assert.equal(provider.peek(req())?.status, "ready");
  // A different time maps to a different frame → never a neighbour.
  assert.equal(provider.peek(req({ timeSec: 2 })), null);
  // Mismatched declared dimensions are invalid, not a cache hit.
  assert.equal(provider.peek(req({ matteWidth: W + 1 })), null);
  // The epoch on a peeked entry matches the live provider.
  assert.equal(provider.peek(req())?.epoch, provider.epoch);
});

test("invalidateAll clears everything and bumps the epoch", () => {
  const provider = new PreviewMatteProvider(new FakeAdapter());
  const before = provider.epoch;
  provider.invalidateAll();
  assert.equal(provider.epoch, before + 1);
  assert.deepEqual(provider.stats(), { cached: 0, inflight: 0, bytes: 0, epoch: before + 1 });
});

test("the request signature pins playhead, version and semantics", () => {
  const base = matteRequestSignature("m1", req());
  assert.equal(base, matteRequestSignature("m1", req()));
  assert.notEqual(base, matteRequestSignature("m1", req({ timeSec: 1.1 })));
  assert.notEqual(base, matteRequestSignature("m1", req({ version: 2 })));
  assert.notEqual(base, matteRequestSignature("m1", req({ opacity: 0.5 })));
  assert.notEqual(base, matteRequestSignature("m1", req({ inverted: true })));
  assert.notEqual(base, matteRequestSignature("m1", req({ matteFormat: "r8" })));
  assert.notEqual(base, matteRequestSignature("m2", req()));
});
