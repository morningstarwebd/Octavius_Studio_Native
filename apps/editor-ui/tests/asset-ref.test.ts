/**
 * Tests for content-addressed asset references.
 * Run with: node --import tsx --test tests/asset-ref.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  assetRefFileName,
  createAssetRef,
  isAssetRef,
  isLocalRef,
  parseAssetRef,
} from "../src/features/editor/media/storage/asset-ref";

test("createAssetRef produces a stable content address", () => {
  assert.equal(createAssetRef("sha256", "abc"), "asset://sha256:abc");
});

test("parseAssetRef round-trips", () => {
  const ref = createAssetRef("sha256", "0123456789abcdef");
  assert.deepEqual(parseAssetRef(ref), { scheme: "asset", algorithm: "sha256", hash: "0123456789abcdef" });
});

test("parseAssetRef rejects malformed references", () => {
  assert.equal(parseAssetRef("asset://"), null);
  assert.equal(parseAssetRef("asset://sha256:"), null);
  assert.equal(parseAssetRef("asset://md5:abc"), null);
  assert.equal(parseAssetRef("https://example.com/file.mp4"), null);
});

test("isAssetRef and isLocalRef discriminate schemes", () => {
  assert.equal(isAssetRef("asset://sha256:abc"), true);
  assert.equal(isAssetRef("blob:https://x"), false);
  assert.equal(isAssetRef(undefined), false);
  assert.equal(isLocalRef("asset://sha256:abc"), true);
  assert.equal(isLocalRef("blob://local"), true);
  assert.equal(isLocalRef("s3://bucket/key"), false);
});

test("assetRefFileName derives the OPFS file name", () => {
  assert.equal(assetRefFileName("asset://sha256:deadbeef"), "sha256-deadbeef");
  assert.equal(assetRefFileName("https://example.com/x"), null);
});
