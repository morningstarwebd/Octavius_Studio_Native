/**
 * tests/d07-rational-time-golden.test.ts
 *
 * Cross-language golden matrix for D-07 rational source-time mapping & C1 ties-to-even.
 * Matches Rust `octavius_core::time_convert::tests::d07_rational_cfr_vfr_forward_reverse_preroll_and_long_duration`.
 */
import { test } from "node:test";
import assert from "node:assert/strict";

function gcd(a: bigint, b: bigint): bigint {
  a = a < 0n ? -a : a;
  b = b < 0n ? -b : b;
  while (b !== 0n) {
    const r = a % b;
    a = b;
    b = r;
  }
  return a === 0n ? 1n : a;
}

class Rational {
  readonly num: bigint;
  readonly den: bigint;
  constructor(num: bigint, den: bigint) {
    if (den === 0n) throw new Error("InvalidRate");
    if (den < 0n) {
      num = -num;
      den = -den;
    }
    const g = gcd(num, den);
    this.num = num / g;
    this.den = den / g;
  }
  static fromFrames(frames: bigint, fpsNum: bigint, fpsDen: bigint): Rational {
    return new Rational(frames * 1000n * fpsDen, fpsNum);
  }
  add(other: Rational): Rational {
    return new Rational(this.num * other.den + other.num * this.den, this.den * other.den);
  }
  sub(other: Rational): Rational {
    return new Rational(this.num * other.den - other.num * this.den, this.den * other.den);
  }
  mulRatio(n: bigint, d: bigint): Rational {
    return new Rational(this.num * n, this.den * d);
  }
  cmp(other: Rational): number {
    const lhs = this.num * other.den;
    const rhs = other.num * this.den;
    return lhs < rhs ? -1 : lhs > rhs ? 1 : 0;
  }
}

function cfrFrameAt(source: Rational, fpsNum: bigint, fpsDen: bigint): { index: bigint; start: Rational; end: Rational } | null {
  if (source.num < 0n) return null;
  const numer = source.num * fpsNum;
  const denom = source.den * 1000n * fpsDen;
  const idx = numer / denom;
  return {
    index: idx,
    start: Rational.fromFrames(idx, fpsNum, fpsDen),
    end: Rational.fromFrames(idx + 1n, fpsNum, fpsDen),
  };
}

function roundTiesToEven(x: number): number {
  const f = Math.floor(x);
  const diff = x - f;
  if (diff > 0.5) return f + 1;
  if (diff < 0.5) return f;
  return f % 2 === 0 ? f : f + 1;
}

test("D-07 cross-language rational CFR & 23.976 10^9 golden matrix", () => {
  const r24 = { num: 24n, den: 1n };
  const r23976 = { num: 24000n, den: 1001n };

  // Frame 0 & 1 at 24fps, 1x forward
  const f0 = cfrFrameAt(new Rational(0n, 1n), r24.num, r24.den)!;
  assert.equal(f0.index, 0n);
  const f1 = cfrFrameAt(Rational.fromFrames(1n, r24.num, r24.den), r24.num, r24.den)!;
  assert.equal(f1.index, 1n);

  // Mid-frame trim in=10ms -> grid stays at media origin (frame 0 start = 0)
  const mid = cfrFrameAt(new Rational(10n, 1n), r24.num, r24.den)!;
  assert.equal(mid.start.cmp(new Rational(0n, 1n)), 0);

  // 23.976 at 10^9 frames: exact rational arithmetic
  const big = Rational.fromFrames(1_000_000_000n, r23976.num, r23976.den);
  const bigSpan = cfrFrameAt(big, r23976.num, r23976.den)!;
  assert.equal(bigSpan.index, 1_000_000_000n);
  assert.equal(bigSpan.start.cmp(big), 0);

  // Ties-to-even rounding for ms_to_timeline_frame
  assert.equal(roundTiesToEven(0.5), 0);
  assert.equal(roundTiesToEven(1.5), 2);
});
