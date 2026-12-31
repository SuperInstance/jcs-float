# Changelog \u2014 jcs-float

## 0.1.0 (2026-12-31)

Initial release.

- RFC 8785 / ECMAScript `Number::toString` number serialization for `f64`:
  `format_f64`, `write_f64` (any `core::fmt::Write`), `write_f64_slice`
  (no alloc), `shortest` (the `(s, n)` pair).
- Exact-arithmetic shortest digits: terminating decimal expansion of the
  dyadic rational, round-half-even at the shortest round-tripping digit
  count, exact interval comparison against `(2m\u00b11)\u00d72^(e2\u22121)` midpoints
  with the power-of-two half-width lower bound.
- The exact-midpoint even-tie rule (case-40 corner; RFC 8785 Appendix B
  "Round to even" row) documented and KAT-pinned.
- NaN/\u00b1Infinity \u2192 `Err(JcsFloatError)` per RFC 8785 \u00a73.2.2.3; `\u22120` \u2192 `0`.
- Zero dependencies, `no_std` + alloc core, `#![forbid(unsafe_code)]`,
  MSRV 1.75, panic-free.
- 72 tests: 26 RFC Appendix B rows, case-40 + tie families, midpoint and
  band-boundary families, integer-form and error-policy tests, frozen 10k
  CPython differential replay (sha256
  2dc0b0ceb6de8a98eeb5e7b45c312cb4d4b6d09519af68a251af526546fe8739).
- Fresh differential receipts (CPython 3.12.3, Jetson Thor, 2026-12-31):
  100k (seed 8785) and 1M (seed 20261231), 0 mismatches.
