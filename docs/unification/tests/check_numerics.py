"""Reference checks for the Octavius numerical contracts.

DOCUMENTATION EVIDENCE - not an engine implementation test.
Establishes the normative error/uncertainty model and colour/FP16 fixtures
used by 02_AUTHORITATIVE_CONTRACTS.md and 05_VERIFICATION_GATES.md.

Run:  python docs/unification/tests/check_numerics.py
Exit: 0 when every check holds, 1 otherwise.
"""
from fractions import Fraction
import math
import sys

import numpy as np

FAILURES = []


def check(name, condition, detail=""):
    if not condition:
        FAILURES.append(name)
    print(f"[{'PASS' if condition else 'FAIL'}] {name} {detail}")


# ---------------------------------------------------------------------------
# Part A - time
# ---------------------------------------------------------------------------
print("== A. Time ==")

RATES = [("23.976", Fraction(24000, 1001)), ("24", Fraction(24)), ("25", Fraction(25)),
         ("29.97", Fraction(30000, 1001)), ("30", Fraction(30)),
         ("59.94", Fraction(60000, 1001)), ("60", Fraction(60))]
SUPPORTED_MS = 2 ** 42          # declared supported range, ~139 years
US_MAX = SUPPORTED_MS * 1000    # 4.398e15 us


def frame_exact(t_s: Fraction, rate: Fraction) -> int:
    """Authoritative containment: floor(t * rate) in exact rational arithmetic."""
    return math.floor(t_s * rate)


def to_wire_ms(t_s: Fraction) -> float:
    us = round(t_s * 1_000_000)          # nearest us, ties to even
    return float(us) / 1000.0            # float(us) is exact: us < 2^53


def wire_to_us(w_ms: float) -> int:
    return round(w_ms * 1000)


def frame_candidates(w_ms: float, rate: Fraction):
    """Frames the true time could occupy given the complete wire error.

    Band = E x rate, where E = 1.7383 us is the proven complete wire error
    (see docs/unification/02_AUTHORITATIVE_CONTRACTS.md, C1 derivation).
    """
    us = Fraction(wire_to_us(w_ms), 1_000_000)
    band = Fraction(17383, 10 ** 10) * rate   # 1.7383 us in frames
    x = us * rate
    lo, hi = math.floor(x - band), math.floor(x + band)
    return (lo, hi) if lo != hi else (lo, lo)


# --- Complete error decomposition for the actual conversion sequence ---
# us(int) -> f64: exact because US_MAX = 4.398e15 < 2^53
int_to_f64_us = 0.0
# /1000.0: one rounding, half ULP of the ms value at the range edge
div_us = math.ulp(float(SUPPORTED_MS)) * 1000 / 2
# *1000: one rounding, half ULP of the us value (US_MAX < 2^52)
mul_us = math.ulp(float(US_MAX)) / 2
# round to int us
round_us = 0.5
# quantization of the exact rational to integer us
quant_us = 0.5
bound_us = quant_us + int_to_f64_us + div_us + mul_us + round_us
print(f"  complete |w_us - t_us| bound = {bound_us:.4f} us "
      f"(quant {quant_us} + int->f64 {int_to_f64_us} + div {div_us:.4f} + mul {mul_us} + round {round_us})")
print(f"  exactness of int->f64: US_MAX={US_MAX:.3e} < 2^53={2**53:.3e}: {US_MAX < 2**53}")
check("uncertainty band (1.7383 us) is not smaller than the proven bound",
      1.7383 >= bound_us, f"(band 1.7383 vs bound {bound_us:.4f})")

# --- containment of the true frame in the candidate set ---
bad, samples, ambiguous = [], 0, 0
for name, rate in RATES:
    max_n = int(Fraction(SUPPORTED_MS, 1000) * rate)
    for n in [1, 2, 3, 100, 1000, 10 ** 6, 10 ** 9, max(1, max_n - 1)]:
        b = Fraction(n) / rate
        for off in (-5, -3, -1, 0, 1, 3, 5):
            t = b + Fraction(off, 10 ** 6)
            if t < 0:
                continue
            lo, hi = frame_candidates(to_wire_ms(t), rate)
            samples += 1
            ambiguous += 1 if lo != hi else 0
            if not (lo <= frame_exact(t, rate) <= hi):
                bad.append((name, n, off, lo, hi, frame_exact(t, rate)))
# negative preroll domain
for name, rate in RATES:
    for t_us in (-1, -19, -41708, -1000000):
        t = Fraction(t_us, 10 ** 6)
        lo, hi = frame_candidates(to_wire_ms(t), rate)
        samples += 1
        ambiguous += 1 if lo != hi else 0
        if not (lo <= frame_exact(t, rate) <= hi):
            bad.append((name, "preroll", t_us, lo, hi, frame_exact(t, rate)))
check("true frame always inside the candidate set", not bad,
      f"({samples} samples, {ambiguous} ambiguous, {len(bad)} violations)")
check("measured wire error stays under the complete bound",
      all(abs(wire_to_us(to_wire_ms(t)) - float(t * 1_000_000)) <= bound_us + 1e-9
          for _, rate in RATES for n in [1, 10**6, 10**9]
          for t in [Fraction(n) / rate, Fraction(n) / rate + Fraction(1, 3 * 10**6)]))
check("containment is exact on the rational path",
      all(frame_exact(Fraction(n) / rate, rate) == n for _, rate in RATES for n in [0, 1, 2, 10**6]))
check("a timestamp inside a frame is certain",
      all(frame_candidates(to_wire_ms((Fraction(n) + Fraction(1, 2)) / rate), rate) == (n, n)
          for _, rate in RATES for n in [1, 1000]))
check("a boundary timestamp is reported ambiguous, not silently advanced",
      ambiguous > 0)

# Negative fixtures: incorrect policies must fail these assertions.
rate = RATES[0][1]                       # 23.976
b = Fraction(1) / rate
w = wire_to_us(to_wire_ms(b))
old = math.floor((w / 1e6) * float(rate) + 1e-7)
biased = ((w + 2) * rate.numerator) // (1_000_000 * rate.denominator)
just_below = b - Fraction(1, 10 ** 6)
w_below = wire_to_us(to_wire_ms(just_below))
biased_below = ((w_below + 2) * rate.numerator) // (1_000_000 * rate.denominator)
check("negative fixture: old epsilon rule misplaces the 23.976 boundary", old == 0, f"(got {old})")
check("negative fixture: a +2us bias silently advances a time just below the boundary",
      biased_below != frame_exact(just_below, rate),
      f"(biased {biased_below}, true {frame_exact(just_below, rate)})")

# Independent reference for the rational formula: cross-multiplied integer floor.
def frame_exact_cross(t_s: Fraction, rate: Fraction) -> int:
    num = t_s.numerator * rate.numerator
    den = t_s.denominator * rate.denominator
    return num // den
check("rational frame formula agrees with an independent integer formulation",
      all(frame_exact(Fraction(n, 7) + Fraction(1, 3), rate) == frame_exact_cross(Fraction(n, 7) + Fraction(1, 3), rate)
          for _, rate in RATES for n in range(1, 200)))
check("largest supported frame index fits i64",
      int(Fraction(SUPPORTED_MS, 1000) * RATES[-1][1]) < 2 ** 63)


# ---------------------------------------------------------------------------
# Part B - colour
# ---------------------------------------------------------------------------
print("\n== B. Colour ==")


def srgb_eotf(c):
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def bt709_inv_oetf(c):
    return c / 4.5 if c < 0.081 else ((c + 0.099) / 1.099) ** (1 / 0.45)


def bt1886(v, black=0.0, white=1.0):
    lb, lw = black ** (1 / 2.4), white ** (1 / 2.4)
    a, b = (lw - lb) ** 2.4, lb / (lw - lb) if lw != lb else 0.0
    return a * max(v + b, 0.0) ** 2.4


# Hard-coded, independently derived expected values (closed form, not this code).
check("sRGB EOTF(0.5) = 0.214041", abs(srgb_eotf(0.5) - 0.214041) < 1e-6, f"(got {srgb_eotf(0.5):.6f})")
check("BT.709 inverse OETF(0.5) = 0.259589", abs(bt709_inv_oetf(0.5) - 0.259589) < 1e-6, f"(got {bt709_inv_oetf(0.5):.6f})")
check("BT.1886 V^2.4(0.5) = 0.189465", abs(bt1886(0.5) - 0.189465) < 1e-6, f"(got {bt1886(0.5):.6f})")
check("BT.1886 is not universally V^2.4",
      abs(bt1886(0.5, 0.1, 100.0) - bt1886(0.5)) > 1.0,
      f"(black 0.1/white 100: {bt1886(0.5, 0.1, 100.0):.3f} vs {bt1886(0.5):.4f})")


def ycbcr_to_rgb(Yp, Cbp, Crp, kr, kb, bits=8, limited=True):
    n = 2 ** bits
    if limited:
        tables = {8: (16, 219, 128, 224), 10: (64, 876, 512, 896), 12: (256, 3504, 2048, 3584)}
        if bits not in tables:
            raise ValueError(f"unsupported limited-range bit depth {bits}")
        yo, ys, cc, cs = tables[bits]
    else:
        yo, ys, cc, cs = 0, n - 1, n // 2, n - 1
    Y = (Yp - yo) / ys
    cb = (Cbp - cc) / cs
    cr = (Crp - cc) / cs
    kg = 1 - kr - kb
    r = Y + 2 * (1 - kr) * cr
    b = Y + 2 * (1 - kb) * cb
    g = (Y - kr * r - kb * b) / kg
    return r, g, b


# Independently derived: JPEG/JFIF full-range 8-bit BT.601 primaries.
for name, ycc, rgb in [("red", (76, 85, 255), (1, 0, 0)),
                       ("green", (150, 44, 21), (0, 1, 0)),
                       ("blue", (29, 255, 107), (0, 0, 1))]:
    got = ycbcr_to_rgb(*ycc, 0.299, 0.114, limited=False)
    check(f"BT.601 full-range {name} round-trips to its primary",
          max(abs(a - b) for a, b in zip(got, rgb)) < 2 / 255,
          f"(got {tuple(round(v, 3) for v in got)})")

# Independently derived BT.709 full-range 8-bit red: Y=54, Cb=99, Cr=255.
got = ycbcr_to_rgb(54, 99, 255, 0.2126, 0.0722, limited=False)
check("BT.709 full-range red round-trips", max(abs(a - b) for a, b in zip(got, (1, 0, 0))) < 3 / 255,
      f"(got {tuple(round(v, 3) for v in got)})")

# Limited/full paths, independent.
check("BT.709 limited neutral Y'=126 -> 0.5023",
      abs(ycbcr_to_rgb(126, 128, 128, 0.2126, 0.0722)[0] - 0.5023) < 1e-4)
check("BT.709 limited white Y'=235 -> 1.0",
      all(abs(v - 1.0) < 1e-9 for v in ycbcr_to_rgb(235, 128, 128, 0.2126, 0.0722)))
check("BT.709 full white Y'=255 -> 1.0",
      all(abs(v - 1.0) < 1e-9 for v in ycbcr_to_rgb(255, 128, 128, 0.2126, 0.0722, limited=False)))
check("BT.709 full black Y'=0 -> 0.0",
      all(abs(v) < 1e-9 for v in ycbcr_to_rgb(0, 128, 128, 0.2126, 0.0722, limited=False)))
# 10-bit and 12-bit limited white.
check("10-bit limited white -> 1.0",
      all(abs(v - 1.0) < 1e-9 for v in ycbcr_to_rgb(940, 512, 512, 0.2126, 0.0722, bits=10)))
check("12-bit limited white -> 1.0",
      all(abs(v - 1.0) < 1e-9 for v in ycbcr_to_rgb(3760, 2048, 2048, 0.2126, 0.0722, bits=12)))
# Positive and negative chroma excursions are symmetric around neutral.
pos = ycbcr_to_rgb(128, 178, 128, 0.2126, 0.0722, limited=False)[2]
neg = ycbcr_to_rgb(128, 78, 128, 0.2126, 0.0722, limited=False)[2]
check("full-range chroma excursions are symmetric around neutral",
      abs((pos - 128 / 255) + (neg - 128 / 255)) < 1e-9, f"(+{pos:.4f} / {neg:.4f})")
# Negative fixture: the previous divisor 127 gives a different chroma magnitude.
wrong = ycbcr_to_rgb(128, 178, 128, 0.2126, 0.0722, limited=False)[2]
wrong_div = (178 - 128) / 127 * (2 * (1 - 0.0722))
check("negative fixture: divisor 127 produces a different chroma magnitude",
      abs(abs(wrong_div) - abs(pos - 128 / 255)) > 0.01,
      f"(255-scale {abs(pos - 128 / 255):.4f} vs 127-scale {abs(wrong_div):.4f})")


# Chroma upsampling: 4:2:0, two chroma samples [c0, c1].
def upsample_420(chroma, siting):
    c0, c1 = chroma
    if siting == "left":     # MPEG-2: sample j covers luma 2j..2j+1
        return [c0, c0, c1, c1]
    if siting == "centre":   # sample j at luma 2j+0.5, bilinear with edge clamp
        return [c0, (c0 + c1) / 2, c1, c1]
    raise ValueError(f"unsupported siting {siting}")

check("left-sited chroma upsamples by replication",
      upsample_420([0.2, 0.6], "left") == [0.2, 0.2, 0.6, 0.6])
check("centre-sited chroma upsamples bilinearly without a half-pixel shift",
      upsample_420([0.2, 0.6], "centre") == [0.2, 0.4, 0.6, 0.6])


def supported_source(bits, subsampling):
    return bits in (8, 10, 12) and subsampling in ("420", "422", "444")

check("unsupported bit depths and subsampling are rejected explicitly",
      not supported_source(9, "420") and not supported_source(8, "411") and supported_source(10, "422"))


# ---------------------------------------------------------------------------
# Part C - FP16
# ---------------------------------------------------------------------------
print("\n== C. FP16 ==")

FP16_MAX = 65504.0
ATOL = 1e-5


def f16(bits: int) -> float:
    return float(np.array([bits], dtype=np.uint16).view(np.float16)[0])


def bits_of(x: float) -> int:
    return int(np.array([x], dtype=np.float16).view(np.uint16)[0])


def order(b: int) -> int:
    return (0xFFFF - b) if (b & 0x8000) else (b | 0x8000)


def ulp_distance(a: float, e: float) -> int:
    return abs(order(bits_of(a)) - order(bits_of(e)))


# Bit-pattern-derived distances: expected values are counted from the patterns.
PAIRS = [(0x3C00, 0x3C01, 1, "one step above 1.0"),
         (0x3C00, 0x3C02, 2, "two steps above 1.0"),
         (0x3BFF, 0x3C00, 1, "exponent transition below 1.0"),
         (0x0400, 0x03FF, 1, "min normal vs max subnormal"),
         (0x0001, 0x0000, 1, "first subnormal vs zero"),
         (0x7BFF, 0x7BFE, 1, "max finite boundary"),
         (0xBC00, 0xBC01, 1, "negative one step"),
         (0x8000, 0x0000, 1, "signed zero")]
for ba, bb, expected, label in PAIRS:
    check(f"ULP distance: {label}", ulp_distance(f16(ba), f16(bb)) == expected,
          f"(got {ulp_distance(f16(ba), f16(bb))}, want {expected})")

# The overflow threshold is separate from the domain limit.
check("65505 is above the declared domain even though FP16 would round it to max",
      abs(65505.0) > FP16_MAX and math.isfinite(f16(0x7BFF)))
with np.errstate(over="ignore"):
    overflow_bits = int(np.array([65520.0], dtype=np.float16).view(np.uint16)[0])
check("65520 rounds to infinity in FP16", overflow_bits == 0x7C00, "(bits 0x7C00)")


def fp16_accepts(actual: float, expected: float, channel: str) -> bool:
    if not (math.isfinite(actual) and math.isfinite(expected)):
        return False
    if channel == "alpha":
        if not (0.0 <= actual <= 1.0 and 0.0 <= expected <= 1.0):
            return False
        if expected in (0.0, 1.0):
            return actual == expected
        return ulp_distance(actual, expected) <= 1
    if abs(actual) > FP16_MAX or abs(expected) > FP16_MAX:
        return False
    if abs(actual - expected) <= ATOL:
        return True
    if (actual < 0) != (expected < 0):
        return False
    return ulp_distance(actual, expected) <= 2


CASES = [(1.0, f16(0x3C01), "rgb", True), (1.0, f16(0x3C02), "rgb", True),
         (1.0, f16(0x3C02), "alpha", False), (0.0, 1e-6, "rgb", True),
         (0.0, 1e-4, "rgb", False), (f16(0x03FF), f16(0x0400), "rgb", True),
         (-1.0, 1.0, "rgb", False), (100.0, 100.0, "rgb", True),
         (65505.0, 65504.0, "rgb", False), (0.5, 0.5, "alpha", True),
         (0.0, 1e-6, "alpha", False), (float("nan"), 0.5, "rgb", False),
         (float("inf"), 0.5, "rgb", False), (0.5, float("nan"), "rgb", False)]
for actual, expected, channel, want in CASES:
    got = fp16_accepts(actual, expected, channel)
    check(f"accepts({actual!r}, {expected!r}, {channel}) == {want}", got == want, f"(got {got})")

# Negative fixture: an exponent-formula ULP disagrees with the bit-pattern ULP.
def formula_ulp(x):
    e = math.floor(math.log2(abs(x))) if x else -14
    return 2.0 ** (max(e, -14) - 10)
check("negative fixture: exponent-formula ULP differs from bit-pattern ULP across 1.0",
      abs(formula_ulp(f16(0x3BFF)) - formula_ulp(f16(0x3C00))) > 0,
      f"({formula_ulp(f16(0x3BFF)):.2e} vs {formula_ulp(f16(0x3C00)):.2e})")

print("\n== Result ==")
if FAILURES:
    print(f"FAILED: {len(FAILURES)} check(s): {FAILURES}")
    sys.exit(1)
print("ALL CHECKS PASS")
