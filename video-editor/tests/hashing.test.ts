/**
 * Tests for the SHA-256 content hasher.
 * Run with: node --import tsx --test tests/hashing.test.ts
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { sha256Hasher, getHasher, registerHasher } from "../src/features/editor/media/storage/hashing";

test("hashes a Blob to the known SHA-256 of 'abc'", async () => {
  const digest = await sha256Hasher.hash(new Blob(["abc"]));
  assert.equal(digest, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
});

test("hashes identical content to the same digest regardless of input type", async () => {
  const fromBlob = await sha256Hasher.hash(new Blob(["hello world"]));
  const fromBytes = await sha256Hasher.hash(new TextEncoder().encode("hello world"));
  assert.equal(fromBlob, fromBytes);
});

test("different content yields a different digest", async () => {
  const a = await sha256Hasher.hash(new Blob(["aaa"]));
  const b = await sha256Hasher.hash(new Blob(["aab"]));
  assert.notEqual(a, b);
});

test("getHasher resolves the default and rejects unknown algorithms", () => {
  assert.equal(getHasher("sha256").id, "sha256");
  assert.throws(() => getHasher("blake3"));
});

test("registerHasher makes a new algorithm resolvable", () => {
  const fake = {
    id: "blake3" as const,
    async hash(): Promise<string> {
      return "fake-blake3";
    },
  };
  registerHasher(fake);
  assert.equal(getHasher("blake3").id, "blake3");
});
