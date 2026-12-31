#!/usr/bin/env python3
"""Fresh differential receipt: jcs-float vs CPython repr, N samples.

Method (the jb0-conformance-differential.md recipe, productized):
  1. Generate N finite doubles (uniform random bits + structured families).
  2. Reference side: CPython repr shortest digits (David Gay dtoa: correctly
     rounded, ties-to-even) re-spelled through the ECMAScript bands by
     jcs_python.py -- self-tested against all 24 RFC 8785 Appendix B vectors
     before use.
  3. Subject side: examples/diffcheck (the published crate) formats the same
     bit patterns.
  4. Compare full canonical strings AND the (digits, n) shortest pair.

Any mismatch is a publish blocker. The 2026-12-31 fleet run of the
predecessor algorithm (fleet-cell 0.2.1 py_float digits) was 2.4M doubles,
0 mismatches; this script reproduces the receipt for the crate at any N.

Usage: python3 scripts/diff_cpython.py [N] (default 100000)
"""
import math
import os
import random
import struct
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from jcs_python import jcs_number, repr_to_digits, self_test_rfc_appb

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")


def gen_values(rng, n):
    vals = []
    n_rand = n * 70 // 100
    while len(vals) < n_rand:
        b = rng.getrandbits(64)
        v = struct.unpack(">d", struct.pack(">Q", b))[0]
        if math.isfinite(v) and v != 0:
            vals.append(v)
    # structured remainder: midpoints, band boundaries, subnormals, powers of two
    while len(vals) < n:
        pick = rng.randrange(4)
        if pick == 0:
            v = (rng.randrange(1, 10**16) + rng.choice([0.5, 0.25, 0.75, 0.125])) * rng.choice([1, 1e-3, 1e3, 1e-6, 1e6])
        elif pick == 1:
            v = float(f"1e{rng.randrange(-323, 309)}") * rng.choice([1, -1]) * rng.choice([1, 1 + 1e-16, 1 - 1e-16])
        elif pick == 2:
            b = rng.randrange(1, 1 << 52) | rng.choice([0, 1 << 63])
            v = struct.unpack(">d", struct.pack(">Q", b))[0]
        else:
            k = rng.randrange(-1074, 1024)
            v = math.ldexp(1.0, k) if k >= -1022 else math.ldexp(1.0, -1022) / 2 ** (-1022 - k) * rng.choice([1, 3, 7])
            v = v * rng.choice([1, -1])
        if math.isfinite(v) and v != 0:
            vals.append(v)
    return vals[:n]


def main():
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 100000
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else random.SystemRandom().randrange(2**31)
    print(f"differential: N={n} seed={seed}")
    n_rfc = self_test_rfc_appb()
    print(f"reference self-test: {n_rfc}/{n_rfc} RFC Appendix B vectors OK")
    rng = random.Random(seed)
    vals = gen_values(rng, n)
    hexes = [f"{struct.unpack('>Q', struct.pack('>d', v))[0]:016x}" for v in vals]
    proc = subprocess.run(
        ["cargo", "run", "--quiet", "--release", "--example", "diffcheck"],
        input="\n".join(hexes) + "\n", capture_output=True, text=True, cwd=ROOT)
    if proc.returncode != 0:
        raise SystemExit(f"diffcheck failed: {proc.stderr}")
    lines = [l for l in proc.stdout.splitlines() if l.strip()]
    assert len(lines) == n, f"expected {n} lines, got {len(lines)}"
    mismatch_str = mismatch_sn = 0
    for v, h, line in zip(vals, hexes, lines):
        parts = line.split("\t")
        assert parts[0] == h, f"line order broken: {parts[0]} != {h}"
        got_str, got_d, got_n = parts[1], parts[2], parts[3]
        want_str = jcs_number(v)
        want_d, want_n = repr_to_digits(abs(v)) if v != 0 else ("0", 0)
        if got_str != want_str:
            mismatch_str += 1
            if mismatch_str <= 10:
                print(f"MISMATCH string {h} ({v!r}): want {want_str!r} got {got_str!r}")
        if got_d != want_d or int(got_n) != want_n:
            mismatch_sn += 1
            if mismatch_sn <= 10:
                print(f"MISMATCH shortest {h} ({v!r}): want ({want_d!r},{want_n}) got ({got_d!r},{got_n})")
    print(f"RESULT N={n} seed={seed} string_mismatches={mismatch_str} shortest_mismatches={mismatch_sn}")
    if mismatch_str or mismatch_sn:
        raise SystemExit("DIFFERENTIAL FAILED")
    print("DIFFERENTIAL PASS: 0 mismatches")


if __name__ == "__main__":
    main()
