#!/usr/bin/env python3
"""Generate the frozen differential vector file tests/vectors/differential_10k.tsv.

10,000 (bit pattern -> expected JCS string) rows, expected values computed
from CPython `repr` digits re-spelled through the ECMAScript bands
(jcs_python.py, self-tested against RFC 8785 Appendix B). Deterministic:
seed 8785, value mix documented below. Regeneration should reproduce the
file byte-for-byte on any CPython 3.x (repr semantics are stable since 3.1).

Usage: python3 scripts/gen_frozen.py [outfile]
"""
import hashlib
import math
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from jcs_python import jcs_number, self_test_rfc_appb

SEED = 8785
COUNT = 10000


def gen_values(rng):
    vals = []
    # Family 1 (50%): uniform random bit patterns, filtered to finite nonzero.
    while len(vals) < COUNT * 50 // 100:
        b = rng.getrandbits(64)
        v = struct.unpack(">d", struct.pack(">Q", b))[0]
        if math.isfinite(v) and v != 0:
            vals.append(v)
    # Family 2 (10%): 2^k and 2^k +/- 1 ulp.
    for k in range(-1074, 1024, 44):
        p = math.ldexp(1.0, k) if k >= -1022 else math.ldexp(1.0, -1022) * 2 ** (k + 1022)
        if not math.isfinite(p) or p == 0:
            continue
        for v in (p, struct.unpack(">d", struct.pack(">Q", struct.unpack(">Q", struct.pack(">d", p))[0] + 1))[0],
                  struct.unpack(">d", struct.pack(">Q", struct.unpack(">Q", struct.pack(">d", p))[0] - 1))[0]):
            if math.isfinite(v) and v != 0:
                vals.append(v)
    # Family 3 (15%): exact decimal midpoints x.5, x.25, x.0625 and tie
    # candidates around them (the case-40 class).
    while len(vals) < COUNT * 75 // 100:
        base = rng.randrange(1, 10**16)
        frac = rng.choice([0.5, 0.25, 0.125, 0.0625, 0.75, 0.375])
        scale = rng.choice([1, 1e-3, 1e3, 1e-9, 1e9])
        v = (base + frac) * scale
        if math.isfinite(v) and v != 0:
            vals.append(v)
            vals.append(-v)
    # Family 4 (15%): powers of ten +/- few ulps (notation band boundaries).
    for e in range(-323, 309):
        try:
            p = float(f"1e{e}")
        except (OverflowError, ValueError):
            continue
        if not math.isfinite(p) or p == 0:
            continue
        bits = struct.unpack(">Q", struct.pack(">d", p))[0]
        for d in (-2, -1, 0, 1, 2):
            v = struct.unpack(">d", struct.pack(">Q", bits + d))[0]
            if math.isfinite(v) and v != 0:
                vals.append(v)
    # Family 5 (10%): subnormals and extremes.
    while len(vals) < COUNT:
        b = rng.randrange(1, 1 << 52)
        for sign in (0, 1 << 63):
            v = struct.unpack(">d", struct.pack(">Q", b | sign))[0]
            if math.isfinite(v) and v != 0:
                vals.append(v)
    return vals[:COUNT]


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(
        os.path.dirname(os.path.abspath(__file__)), "..", "tests", "vectors", "differential_10k.tsv")
    n_rfc = self_test_rfc_appb()
    rng = random.Random(SEED)
    vals = gen_values(rng)
    assert len(vals) == COUNT
    rows = []
    for v in vals:
        bits = struct.unpack(">Q", struct.pack(">d", v))[0]
        want = jcs_number(v)
        assert want is not None
        rows.append(f"{bits:016x}\t{want}")
    data = "\n".join(rows) + "\n"
    with open(out, "w") as f:
        f.write(data)
    print(f"RFC Appendix B self-test: {n_rfc} OK")
    print(f"wrote {COUNT} rows -> {os.path.abspath(out)}")
    print(f"sha256 {hashlib.sha256(data.encode()).hexdigest()}")


if __name__ == "__main__":
    main()
