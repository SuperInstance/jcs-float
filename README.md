# jcs-float

**The float corner of RFC 8785 (JSON Canonicalization Scheme), differentially
proven.** `f64` \u2192 canonical JSON number string with ECMAScript
`Number::toString` semantics \u2014 shortest round-trip digits, the exact-midpoint
even-tie rule, and the ES notation bands. Zero dependencies, `no_std` core,
72 tests green, validated against CPython `repr` on **1.1M fresh doubles with
0 mismatches** plus a frozen 10k vector file replayed by `cargo test`.

## The convergence story: two fleets, one byte, exact midpoints

Our fleet's J-B conformance differential caught a silent divergence in the
wild: at the double nearest `574536394552473.2` \u2014 whose exact value is the
decimal midpoint `574536394552473.25` \u2014 Rust's std float formatting emits
`574536394552473.3` while ry\u016b, CPython `repr`, and ECMAScript all emit the
EVEN digit `...473.2` ("case 40" of the quilt conformance vectors). An
independent project (quilt) converged on the same even-digit rule from the
opposite direction and pinned it in their public vector file; RFC 8785's own
Appendix B carries the rule too (`43143ff3c1cb0959` = 1424953923781206.25
\u2192 `1424953923781206.2`, "Round to even"). When two fleets independently
fight over the same byte, that byte is where implementations diverge. This
crate ships the corner case as a first-class, documented, tested algorithm.

Signing bugs at exact midpoints are silent chain forks: JWS/JWT signatures,
VC data-integrity proofs, in-toto attestations, Merkle-over-JSON, and
blockchain tx canonicalization all hash these strings.

## What this crate does \u2014 and does NOT

- DOES: serialize one IEEE 754 double to its RFC 8785 canonical number token.
- DOES NOT: parse JSON, sort object keys, escape strings, or compose
  documents. Whole-document JCS canonicalizers are the complement, not the
  competition: use [`json-canon`](https://crates.io/crates/json-canon) or
  [`canonical_json`](https://crates.io/crates/canonical_json) for the
document layer \u2014 and if you audit their number corner, audit it against
  this crate's vectors. (Neither publishes a float-corner differential story;
  that gap is why this crate exists.)

## Use

```rust
use jcs_float::{format_f64, write_f64, write_f64_slice, MAX_JCS_NUMBER_LEN};

assert_eq!(format_f64(1.0).unwrap(), "1");            // integer: no ".0" marker
assert_eq!(format_f64(-0.0).unwrap(), "0");            // RFC 8785 Appendix B
assert_eq!(format_f64(1e21).unwrap(), "1e+21");        // band boundary
assert_eq!(format_f64(0.000001).unwrap(), "0.000001"); // plain down to 1e-6
assert_eq!(format_f64(1e-7).unwrap(), "1e-7");         // minimal exponent width
assert_eq!(format_f64(574536394552473.2).unwrap(), "574536394552473.2");
assert!(format_f64(f64::NAN).is_err());                // RFC 8785 3.2.2.3: error

// no_std, no alloc: write into a caller slice.
let mut buf = [0u8; MAX_JCS_NUMBER_LEN];
let n = write_f64_slice(3.25, &mut buf).unwrap();
assert_eq!(&buf[..n], b"3.25");
```

`write_f64(v, &mut impl core::fmt::Write)` is the allocation-free core;
`format_f64` wraps it into a `String`; `shortest(v)` exposes the ECMAScript
`(s, n)` pair (shortest digits + decimal exponent) directly.

NaN and \u00b1Infinity return `Err(JcsFloatError)` \u2014 never a panic, never a
silent `null`: RFC 8785 \u00a73.2.2.3 requires termination with an error.

## The exact-midpoint tie rule (documented precisely)

A double is a dyadic rational `m \u00d7 2^e2`; its exact decimal expansion
TERMINATES. The shortest form is the smallest digit count `k \u2264 17` whose
correctly-rounded candidate still round-trips \u2014 i.e. falls inside the
interval between the midpoints to the neighboring doubles,
`(2m\u00b11) \u00d7 2^(e2\u22121)`, with the IEEE ties-to-even boundary rule. When the
exact value sits precisely halfway between two `k`-digit candidates (both
round-trip), round-half-to-EVEN picks the even last digit \u2014 the ECMAScript
"Note 2" choice, David Gay dtoa's choice, ry\u016b's choice, CPython's choice.

Two subtleties this crate handles that naive "shortest that parses back"
implementations get wrong (both caught by our own differentials, both pinned
by tests):

1. **Powers of two have asymmetric intervals.** Just below `2^j` the binade
   spacing halves, so the lower midpoint is `ax \u2212 2^(e2\u22122)`, not
   `ax \u2212 2^(e2\u22121)`. The RFC's own `2^68` vector
   (`295147905179352830000`, 17 digits \u2014 although a 16-digit string parses
   back!) exercises exactly this.
2. **The neighbor search must stay on the k-digit grid.** When the nearest
   candidate misses an asymmetric interval, the accepted candidate can be the
   k-digit value ONE STEP AWAY (`2^-489` \u2192 `...447191e-148`, not the nearer
   `...447190e-148` and not 17 digits). Stripping trailing zeros before that
   search silently moves it to the wrong grid.

## Differential validation (the receipt)

- Reference side: CPython `repr` shortest digits (David Gay dtoa: correctly
  rounded, ties-to-even) re-spelled through the ES bands by
  `scripts/jcs_python.py` \u2014 itself self-tested against all 26 RFC 8785
  Appendix B rows before every run.
- Subject side: this crate via `examples/diffcheck`.
- Fresh runs (this host, 2026-12-31, Jetson Thor / CPython 3.12.3):
  **N=100,000 (seed 8785): 0 string + 0 shortest mismatches**;
  **N=1,000,000 (seed 20261231): 0 + 0** (2m54s). Recipe:
  `python3 scripts/diff_cpython.py [N] [seed]`.
- Frozen: `tests/vectors/differential_10k.tsv` (seed 8785, CPython-generated,
  sha256 `2dc0b0ceb6de8a98eeb5e7b45c312cb4d4b6d09519af68a251af526546fe8739`)
  replays in `cargo test` with no Python needed.
- Lineage: the predecessor algorithm (fleet-cell 0.2.1 `py_float` +
  `tie_even_digit`) was validated on 2.4M doubles, 0 mismatches, after the
  case-40 fix (`jb0-conformance-differential.md` \u00a73.1).
- The fresh 100k run caught a real bug the frozen 10k missed (DEVLOG #5).
  Keep both.

## KAT suite

- All 26 RFC 8785 Appendix B rows (one `#[test]` per row, transcribed from
  the RFC text; NaN/Inf rows assert the error).
- Case-40 tie + mined tie family + RFC's `1424953923781206.2` round-to-even.
- Midpoint families: `2^k \u00b1 1 ulp` for k \u2208 [0,60), decimal halves
  (0.5/1.5/2.5/0.125/0.375 \u2014 exact dyadics with unique shortest forms).
- Band boundaries: 1e21/1e20, 1e-6/1e-7, 1e\u00b1100, 5e-324, MAX, MIN_POSITIVE,
  EPSILON, `999999999999999900000` (ES Note 2 all-nines case).
- Integer-valued doubles (`1` not `1.0`), `\u22120` \u2192 `0`, unpadded exponents.
- Round-trip property over powers of two and their ulp neighbors.

## Guarantees

- Zero dependencies. `no_std` + `alloc` core (`std` feature only adds
  `std::error::Error`); `write_f64`/`write_f64_slice` need no alloc at all.
- `#![forbid(unsafe_code)]`, MSRV 1.75, panic-free on every input (finite or
  not): errors are values.
- Exact arithmetic only: no float parsing, no std formatting, no lookup
  tables of magic constants \u2014 the digits come from the terminating decimal
  expansion of the dyadic rational itself.

## License

MIT OR Apache-2.0. Born from the SuperInstance fleet's J-B conformance
differential; the even-tie rule is the same one quilt pinned independently.
