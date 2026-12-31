//! KAT suite: RFC 8785 Appendix B official vectors, the case-40 exact-midpoint
//! tie, midpoint/boundary families, integer-valued doubles, and error policy.
//!
//! Appendix B rows are transcribed from the RFC text (rfc-editor.org/rfc/
//! rfc8785.txt, fetched 2026-12-31; serdt.se testfloat.json was unreachable
//! from the build host — witnessed negative, DEVLOG.md). IEEE 754 column =
//! f64 bit pattern (hex); JSON column = required canonical serialization.
//! NaN/Infinity rows have an empty JSON column: RFC 8785 3.2.2.3 requires an
//! error, which the `errors` test below pins.

use jcs_float::{format_f64, shortest, JcsFloatError, MAX_JCS_NUMBER_LEN};

/// (hex bits, expected JCS string or None for must-error).
const RFC_APPB: &[(&str, Option<&str>)] = &[
    ("0000000000000000", Some("0")),                          // Zero
    ("8000000000000000", Some("0")),                          // Minus zero -> "0"
    ("0000000000000001", Some("5e-324")),                     // Min pos number
    ("8000000000000001", Some("-5e-324")),                    // Min neg number
    ("7fefffffffffffff", Some("1.7976931348623157e+308")),    // Max pos number
    ("ffefffffffffffff", Some("-1.7976931348623157e+308")),   // Max neg number
    ("4340000000000000", Some("9007199254740992")),           // Max pos int (2^53)
    ("c340000000000000", Some("-9007199254740992")),          // Max neg int
    ("4430000000000000", Some("295147905179352830000")),      // ~2^68
    ("7fffffffffffffff", None),                                // NaN
    ("7ff0000000000000", None),                                // Infinity
    ("44b52d02c7e14af5", Some("9.999999999999997e+22")),
    ("44b52d02c7e14af6", Some("1e+23")),
    ("44b52d02c7e14af7", Some("1.0000000000000001e+23")),
    ("444b1ae4d6e2ef4e", Some("999999999999999700000")),
    ("444b1ae4d6e2ef4f", Some("999999999999999900000")),      // ES "Note 2" case
    ("444b1ae4d6e2ef50", Some("1e+21")),                      // n = 22 boundary
    ("3eb0c6f7a0b5ed8c", Some("9.999999999999997e-7")),
    ("3eb0c6f7a0b5ed8d", Some("0.000001")),                   // n = -5 plain boundary
    ("41b3de4355555553", Some("333333333.3333332")),
    ("41b3de4355555554", Some("333333333.33333325")),
    ("41b3de4355555555", Some("333333333.3333333")),
    ("41b3de4355555556", Some("333333333.3333334")),
    ("41b3de4355555557", Some("333333333.33333343")),
    ("becbf647612f3696", Some("-0.0000033333333333333333")),
    ("43143ff3c1cb0959", Some("1424953923781206.2")),         // Round to even (note 4)
];

fn bits(hex: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(hex, 16).unwrap())
}

// One test per RFC Appendix B row so a failure names the vector.
macro_rules! appb {
    ($name:ident, $row:expr) => {
        #[test]
        fn $name() {
            let (hex, want) = RFC_APPB[$row];
            let v = bits(hex);
            match want {
                Some(w) => assert_eq!(format_f64(v).unwrap(), w, "row {} ({})", $row, hex),
                None => assert!(format_f64(v).is_err(), "row {} ({}) must error", $row, hex),
            }
        }
    };
}

appb!(rfc_b00_zero, 0);
appb!(rfc_b01_minus_zero, 1);
appb!(rfc_b02_min_pos, 2);
appb!(rfc_b03_min_neg, 3);
appb!(rfc_b04_max_pos, 4);
appb!(rfc_b05_max_neg, 5);
appb!(rfc_b06_max_pos_int, 6);
appb!(rfc_b07_max_neg_int, 7);
appb!(rfc_b08_2pow68, 8);
appb!(rfc_b09_nan, 9);
appb!(rfc_b10_inf, 10);
appb!(rfc_b11_below_1e23, 11);
appb!(rfc_b12_1e23, 12);
appb!(rfc_b13_above_1e23, 13);
appb!(rfc_b14_below_1e21, 14);
appb!(rfc_b15_note2_9999s, 15);
appb!(rfc_b16_1e21_boundary, 16);
appb!(rfc_b17_below_1e6, 17);
appb!(rfc_b18_1e6_plain, 18);
appb!(rfc_b19_thirds_a, 19);
appb!(rfc_b20_thirds_b, 20);
appb!(rfc_b21_thirds_c, 21);
appb!(rfc_b22_thirds_d, 22);
appb!(rfc_b23_thirds_e, 23);
appb!(rfc_b24_neg_thirds, 24);
appb!(rfc_b25_round_to_even, 25);

#[test]
fn rfc_appendix_b_full_table() {
    // Belt-and-braces: the whole table in one pass with row attribution.
    for (i, (hex, want)) in RFC_APPB.iter().enumerate() {
        let v = bits(hex);
        match want {
            Some(w) => assert_eq!(format_f64(v).unwrap(), *w, "row {} ({})", i, hex),
            None => assert!(format_f64(v).is_err(), "row {} ({})", i, hex),
        }
    }
}

// ---------------------------------------------------------------------------
// The case-40 corner: exact-midpoint shortest-form tie takes the EVEN digit.
// jb0-conformance-differential.md §3.1 / quilt canonical-vectors case 40:
// Rust std formatting emitted 574536394552473.3; ryu/CPython/quilt emit .2.
// ---------------------------------------------------------------------------

#[test]
fn case40_tie_even() {
    // The double nearest 574536394552473.2 is exactly 574536394552473.25:
    // a midpoint between the two 16-digit candidates ...473.2 / ...473.3.
    assert_eq!(format_f64(574536394552473.2).unwrap(), "574536394552473.2");
    assert_eq!(format_f64(-574536394552473.8).unwrap(), "-574536394552473.8");
}

#[test]
fn case40_family_mined_ties() {
    // Additional exact-midpoint ties mined by the fleet's 2.4M-double
    // CPython-repr differential scan (all repr-cross-verified).
    assert_eq!(format_f64(1658206780088562.2).unwrap(), "1658206780088562.2");
    assert_eq!(format_f64(662936471232937.2).unwrap(), "662936471232937.2");
    assert_eq!(format_f64(13804445983131.062).unwrap(), "13804445983131.062");
}

#[test]
fn midpoint_decimal_halves_are_exact() {
    // x.5 values are exact dyadic rationals with UNIQUE shortest forms (no
    // tie at the shortest-digit step) — they must not be perturbed.
    assert_eq!(format_f64(0.5).unwrap(), "0.5");
    assert_eq!(format_f64(1.5).unwrap(), "1.5");
    assert_eq!(format_f64(2.5).unwrap(), "2.5");
    assert_eq!(format_f64(-2.5).unwrap(), "-2.5");
    assert_eq!(format_f64(100.5).unwrap(), "100.5");
    assert_eq!(format_f64(0.125).unwrap(), "0.125");
    assert_eq!(format_f64(0.375).unwrap(), "0.375");
}

#[test]
fn two_pow_k_pm_ulp_midpoints() {
    // 2^k ± 1 ulp: shortest forms near powers of two; the +1ulp of 2^53 is
    // the first integer with no exact representation (spacing 2).
    for k in 0i32..60 {
        let p = 2f64.powi(k);
        // Neighbors via bit stepping (p is finite and positive here).
        let up = f64::from_bits(p.to_bits() + 1);
        let down = f64::from_bits(p.to_bits() - 1);
        for v in [p, up, down] {
            let s = format_f64(v).unwrap();
            assert_eq!(s.parse::<f64>().unwrap(), v, "2^{} neighbor {}", k, s);
            assert!(s.len() <= MAX_JCS_NUMBER_LEN);
        }
    }
}

#[test]
fn band_boundaries_1e21_and_1e7() {
    // ES notation band edges around 1e21 and 1e-7.
    assert_eq!(format_f64(1e21).unwrap(), "1e+21");
    assert_eq!(format_f64(1e20).unwrap(), "100000000000000000000");
    assert_eq!(format_f64(1e-7).unwrap(), "1e-7");
    assert_eq!(format_f64(1e-6).unwrap(), "0.000001");
    assert_eq!(format_f64(1e-5).unwrap(), "0.00001"); // NOT Python's 1e-05
}

#[test]
fn exponent_notation_no_zero_padding() {
    // ECMAScript writes minimal exponent width; Python pads to 2 digits.
    assert_eq!(format_f64(1e-7).unwrap(), "1e-7");
    assert_eq!(format_f64(9.99999e-6).unwrap(), "0.00000999999");
    assert_eq!(format_f64(1e100).unwrap(), "1e+100");
    assert_eq!(format_f64(1e-100).unwrap(), "1e-100");
}

#[test]
fn integer_valued_doubles_no_dot_zero() {
    // JCS number rule: integral values emit integer form, never "1.0".
    for v in [1.0f64, 2.0, 40.0, 85.0, 7.0, 1000.0, 1e15, -3.0, 2.0e18] {
        let s = format_f64(v).unwrap();
        assert!(!s.contains('.'), "{} -> {}", v, s);
        assert!(!s.contains('e') || v.abs() >= 1e21, "{} -> {}", v, s);
    }
    assert_eq!(format_f64(40.0).unwrap(), "40");
    assert_eq!(format_f64(85.0).unwrap(), "85");
}

#[test]
fn non_finite_rejected_per_rfc() {
    assert_eq!(format_f64(f64::NAN), Err(JcsFloatError::NotANumber));
    assert_eq!(format_f64(-f64::NAN), Err(JcsFloatError::NotANumber));
    assert_eq!(format_f64(f64::INFINITY), Err(JcsFloatError::Infinite));
    assert_eq!(format_f64(f64::NEG_INFINITY), Err(JcsFloatError::Infinite));
    assert_eq!(shortest(f64::INFINITY), Err(JcsFloatError::Infinite));
}

#[test]
fn zero_forms() {
    assert_eq!(format_f64(0.0).unwrap(), "0");
    assert_eq!(format_f64(-0.0).unwrap(), "0"); // RFC 8785 Appendix B
    assert_eq!(format_f64(f64::from_bits(0)).unwrap(), "0");
    assert_eq!(format_f64(f64::from_bits(1u64 << 63)).unwrap(), "0");
}

#[test]
fn subnormals_and_extremes() {
    assert_eq!(format_f64(5e-324).unwrap(), "5e-324");
    assert_eq!(format_f64(f64::MIN_POSITIVE).unwrap(), "2.2250738585072014e-308");
    assert_eq!(format_f64(f64::MAX).unwrap(), "1.7976931348623157e+308");
    assert_eq!(format_f64(f64::MIN).unwrap(), "-1.7976931348623157e+308");
    assert_eq!(format_f64(f64::EPSILON).unwrap(), "2.220446049250313e-16");
}

#[test]
fn shortest_struct_is_ecmascript_s_n() {
    let s = shortest(574536394552473.2).unwrap();
    assert_eq!(s.digits, b"5745363945524732".to_vec());
    assert_eq!(s.exp10, 15); // value = s * 10^(n-k), k = 16 digits
    let z = shortest(0.0).unwrap();
    assert_eq!(z.digits, b"0".to_vec());
}

#[test]
fn max_len_bound_over_families() {
    let mut max_seen = 0usize;
    for v in [1e-6, 9.999999999999999e-6, -9.999999999999999e-6, 1e21, f64::MAX, 5e-324, 0.1, 123456789.123456789] {
        let s = format_f64(v).unwrap();
        max_seen = max_seen.max(s.len());
        assert!(s.len() <= MAX_JCS_NUMBER_LEN, "{} len {}", s, s.len());
    }
    assert!(max_seen >= 20, "sanity: saw len {}", max_seen);
}

#[test]
fn jcs_rfc_body_example_numbers() {
    // RFC 8785 3.2.3 sample document numbers: 333333333.3333333, 1e+30,
    // 4.5, 0.002, 1e-27.
    assert_eq!(format_f64(333333333.3333333).unwrap(), "333333333.3333333");
    assert_eq!(format_f64(1e30).unwrap(), "1e+30");
    assert_eq!(format_f64(4.5).unwrap(), "4.5");
    assert_eq!(format_f64(0.002).unwrap(), "0.002");
    assert_eq!(format_f64(1e-27).unwrap(), "1e-27");
}
