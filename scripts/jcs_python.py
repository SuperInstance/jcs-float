#!/usr/bin/env python3
"""Reference-side JCS number spelling for the differential harness.

Takes CPython's `repr(float)` shortest digits (correctly rounded, ties to
even -- David Gay dtoa, the same digit source ryu matches) and re-spells
them through the ECMAScript Number::toString notation bands (ECMA-262
7.1.12.1, RFC 8785 3.2.2.2). This is the Python-side independent
reimplementation the Rust core is differenced against; the rewriter
self-tests against all 24 RFC 8785 Appendix B vectors (see
self_test_rfc_appb()).
"""
import math


def repr_to_digits(v):
    """(digits, N) with value = 0.digits * 10**N, digits has no trailing zeros."""
    assert v > 0 and math.isfinite(v)
    s = repr(v)
    if "e" in s:
        mant, _, exp = s.partition("e")
        e = int(exp)
    else:
        mant, e = s, 0
    if "." in mant:
        ip, fp = mant.split(".")
    else:
        ip, fp = mant, ""
    D = ip + fp
    tz = len(D) - len(D.rstrip("0"))
    D = D.rstrip("0") or "0"
    D = D.lstrip("0") or "0"
    if D == "0":
        return ("0", 0)
    N = len(D) + (e - len(fp) + tz)
    return (D, N)


def es_spell(digits, N):
    """ECMAScript notation bands for digit string s (len k) and exponent n."""
    k = len(digits)
    if digits == "0":
        return "0"
    if k <= N <= 21:
        return digits + "0" * (N - k)
    if 0 < N < k:
        return digits[:N] + "." + digits[N:]
    if -6 < N <= 0:
        return "0." + "0" * (-N) + digits
    e = N - 1
    mant = digits if k == 1 else digits[0] + "." + digits[1:]
    return mant + ("e+" if e >= 0 else "e-") + str(abs(e))


def jcs_number(v):
    """RFC 8785 canonical number string for a Python float, or None if
    non-finite (RFC 8785 3.2.2.3 requires an error)."""
    if math.isnan(v):
        return None
    if math.isinf(v):
        return None
    if v == 0:
        return "0"  # both +0.0 and -0.0 (RFC 8785 Appendix B)
    d, N = repr_to_digits(abs(v))
    s = es_spell(d, N)
    return ("-" + s) if v < 0 else s


# (hex bits, expected) from RFC 8785 Appendix B; None = must error.
RFC_APPB = [
    ("0000000000000000", "0"),
    ("8000000000000000", "0"),
    ("0000000000000001", "5e-324"),
    ("8000000000000001", "-5e-324"),
    ("7fefffffffffffff", "1.7976931348623157e+308"),
    ("ffefffffffffffff", "-1.7976931348623157e+308"),
    ("4340000000000000", "9007199254740992"),
    ("c340000000000000", "-9007199254740992"),
    ("4430000000000000", "295147905179352830000"),
    ("7fffffffffffffff", None),
    ("7ff0000000000000", None),
    ("44b52d02c7e14af5", "9.999999999999997e+22"),
    ("44b52d02c7e14af6", "1e+23"),
    ("44b52d02c7e14af7", "1.0000000000000001e+23"),
    ("444b1ae4d6e2ef4e", "999999999999999700000"),
    ("444b1ae4d6e2ef4f", "999999999999999900000"),
    ("444b1ae4d6e2ef50", "1e+21"),
    ("3eb0c6f7a0b5ed8c", "9.999999999999997e-7"),
    ("3eb0c6f7a0b5ed8d", "0.000001"),
    ("41b3de4355555553", "333333333.3333332"),
    ("41b3de4355555554", "333333333.33333325"),
    ("41b3de4355555555", "333333333.3333333"),
    ("41b3de4355555556", "333333333.3333334"),
    ("41b3de4355555557", "333333333.33333343"),
    ("becbf647612f3696", "-0.0000033333333333333333"),
    ("43143ff3c1cb0959", "1424953923781206.2"),
]


def self_test_rfc_appb():
    """Validate THIS rewriter against the RFC's official table (the harness
    is only as good as its reference side)."""
    import struct

    bad = 0
    for hexbits, want in RFC_APPB:
        bits = int(hexbits, 16)
        v = struct.unpack(">d", struct.pack(">Q", bits))[0]
        got = jcs_number(v)
        if got != want:
            bad += 1
            print(f"SELF-TEST FAIL {hexbits}: want {want!r} got {got!r}")
    if bad:
        raise SystemExit(f"jcs_python self-test: {bad} RFC Appendix B mismatches")
    return len(RFC_APPB)


if __name__ == "__main__":
    print(f"RFC Appendix B self-test: {self_test_rfc_appb()} vectors OK")
