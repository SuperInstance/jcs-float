//! Frozen 10k differential vector replay (deterministic, offline).
//!
//! tests/vectors/differential_10k.tsv was generated ONCE by
//! scripts/gen_frozen.py (seed 8785) from CPython `repr` digits re-spelled
//! through the ECMAScript bands (jcs_python.py, self-tested against the RFC
//! 8785 Appendix B table). This test replays every row so the differential
//! evidence is checked by `cargo test` on any machine, no Python needed.

use jcs_float::format_f64;

const VECTORS: &str = include_str!("vectors/differential_10k.tsv");

#[test]
fn frozen_10k_differential_replay() {
    let mut count = 0usize;
    for line in VECTORS.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut it = line.split('\t');
        let hex = it.next().unwrap();
        let want = it.next().unwrap();
        let bits = u64::from_str_radix(hex, 16).unwrap();
        let v = f64::from_bits(bits);
        let got = format_f64(v).unwrap();
        assert_eq!(got, want, "row {} ({}): frozen differential mismatch", count, hex);
        count += 1;
    }
    assert_eq!(count, 10000, "frozen vector file must hold exactly 10k rows");
}

#[test]
fn frozen_roundtrip_property() {
    // Every frozen expected string must parse back to its bit pattern.
    for line in VECTORS.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let mut it = line.split('\t');
        let hex = it.next().unwrap();
        let want = it.next().unwrap();
        let v = f64::from_bits(u64::from_str_radix(hex, 16).unwrap());
        assert_eq!(want.parse::<f64>().unwrap(), v, "{} does not round-trip", want);
    }
}
