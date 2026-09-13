/**
 * media/storage/hashing.ts
 *
 * Content hashing abstraction. The pipeline depends on ContentHasher, never
 * on a specific algorithm. SHA-256 (WebCrypto, chunked) is the default;
 * BLAKE3 / xxHash can be added later by registering a new implementation.
 */

export interface ContentHasher {
  readonly id: "sha256" | "blake3" | "xxhash";
  hash(data: Blob | ArrayBuffer | Uint8Array, chunkSize?: number): Promise<string>;
}

const DEFAULT_CHUNK_SIZE = 64 * 1024 * 1024;

function toUint8(data: Blob | ArrayBuffer | Uint8Array): Uint8Array {
  if (data instanceof Uint8Array) return data;
  if (data instanceof ArrayBuffer) return new Uint8Array(data);
  throw new Error("Blob hashing requires a browser runtime");
}

function toHex(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let out = "";
  for (let i = 0; i < bytes.length; i++) {
    out += bytes[i].toString(16).padStart(2, "0");
  }
  return out;
}

export class Sha256Hasher implements ContentHasher {
  readonly id = "sha256" as const;

  async hash(data: Blob | ArrayBuffer | Uint8Array): Promise<string> {
    const subtle = globalThis.crypto?.subtle;
    if (!subtle) {
      throw new Error("WebCrypto (crypto.subtle) is not available");
    }

    const bytes = data instanceof Blob ? new Uint8Array(await data.arrayBuffer()) : toUint8(data);
    const digest = await subtle.digest("SHA-256", bytes.buffer as ArrayBuffer);
    return toHex(digest);
  }
}

export const sha256Hasher: ContentHasher = new Sha256Hasher();

const REGISTERED_HASHERS: Record<string, ContentHasher> = {
  sha256: sha256Hasher,
};

/** Register a new hash algorithm implementation (e.g. blake3, xxhash). */
export function registerHasher(hasher: ContentHasher): void {
  REGISTERED_HASHERS[hasher.id] = hasher;
}

export function getHasher(id: "sha256" | "blake3" | "xxhash"): ContentHasher {
  const hasher = REGISTERED_HASHERS[id];
  if (!hasher) throw new Error(`Hasher not registered: ${id}`);
  return hasher;
}
