# DEVLOG \u2014 jcs-float 0.1.0 (witnessed decisions & negatives)

1. **serdt.se testfloat.json unreachable** (witnessed negative): the mission
   suggested fetching the official development-portal number corpus;
   `web_fetch` to serdt.se failed from this host while rfc-editor.org worked.
   Substituted the normative source itself: all 26 rows of RFC 8785 Appendix B
   transcribed from the fetched RFC text into `tests/kat.rs` (one test per
   row) and `scripts/jcs_python.py` (reference self-test).

2. **Mantissa extraction kept exponent bits** (witnessed negative, caught by
   unit tests in the first run): `bits | (1<<52)` without masking the
   exponent field first \u2014 the exact shortcut fleet-cell's `tie_even_digit`
   uses, where it is SAFE because only `trailing_zeros` is consumed. Here the
   full mantissa VALUE feeds exact decimal expansion, so `f(1.0)` came out
   `"1023"`-class garbage. Fix: mask, then set the implicit bit.

3. **cmp_bn padded alignment zeros at the front instead of the back**
   (witnessed negative, caught by unit tests): scaling both sides by 10^t
   appends zeros AFTER the digit strings. The front-padding made most
   interval comparisons wrong; 13 tests failed loudly.

4. **Power-of-two lower midpoint is HALF width** (witnessed negative, caught
   by RFC Appendix B row 8, `2^68`): the first interval model used
   `(2m\u22121)\u00d72^(e2\u22121)` everywhere, but below a power of two (raw_exp \u2265 2)
   the binade spacing halves \u2014 the RFC demands 17 digits there even though a
   16-digit string parses back (it lands below the true midpoint). Fix:
   `(4m\u22121)\u00d72^(e2\u22122)` for power-of-two normals; smallest normal keeps the
   standard formula (subnormals continue the same spacing).

5. **Trailing-zero stripping broke the neighbor grid** (witnessed negative,
   caught by the FRESH 100k differential AFTER the frozen 10k passed \u2014 the
   lesson of this crate): `round_half_even` normalized candidates to ES form
   (no trailing zeros) before the \u00b11-neighbor search, silently moving the
   search onto a coarser decimal grid. For `0xa160000000000000` (= \u22122^\u2212489,
   asymmetric power-of-two interval) the nearest 16-digit candidate misses
   below, and the accepted value is the upper NEIGHBOR `...447191e-148` \u2014
   CPython's answer \u2014 while the stripped-grid search emitted 17 digits
   (`...4471904e-148`). 12/100k mismatches, 0/10k frozen. Fix: keep the
   k-digit grid intact through the search; normalize only the accepted
   candidate (`normalize_digits`). Re-runs: 100k seed 8785 \u2192 0 mismatches;
   1M seed 20261231 \u2192 0 mismatches (2m54s). **Frozen vectors are a replay
   of yesterday's sample; fresh sampling is the discovery instrument. Keep
   both, and never publish on frozen alone.**

6. **Bignum expansion perf** (decision): per-digit \u00d75/\u00d72 loops made the
   frozen-10k replay take 47s. Chunked multipliers (5^13 = 1220703125 and
   2^31 per pass, u64 accumulator: 9k + carry < 2^36, exact) cut it to 4.8s
   (\u224810\u00d7) with identical results \u2014 the whole frozen file re-verified
   bit-for-bit after the change.

7. **Algorithm choice: exact decimal bignum, not ry\u016b tables, not
   std-`{:e}`+patch** (decision): the crate is `no_std`-core, which rules out
   `format!("{:e}")` (std-only) and hence the fleet-cell patch-on-std
   approach; a from-scratch ry\u016b is ~1k lines of tables. A double's exact
   decimal expansion is a TERMINATING dyadic rational (`m\u00d75^L` or `m\u00d72^L`,
   \u2264 770 digits), so expand-exactly + round-half-even + exact interval
   comparison gives David Gay mode-0 semantics with zero tables, zero float
   parsing, and the tie rule for free. Cost: ~\u00b5s\u2013ms per format (worst at
   deep subnormals) \u2014 acceptable for canonicalization workloads; documented
   honestly in README.

8. **\u22120 confirmation** (verification): mission asked to confirm \u22120 \u2192 "0"
   against RFC vectors. RFC 8785 Appendix B row `8000000000000000` \u2192 `0`:
   confirmed; pinned by test. (Note the contrast with Python-repr-parity
   canonicalizers like fleet-cell, which preserve `-0.0` \u2014 different spec,
   different byte: JCS is ES `Number::toString`, which drops the sign.)

9. **Differential methodology** (decision): CPython `repr` cannot be compared
   string-to-string against JCS output (repr uses Python bands: `1e-05` vs
   JCS `0.00001`, padded exponents). The harness compares (a) full JCS
   strings against `repr` digits re-spelled through an INDEPENDENT Python
   implementation of the ES bands (`jcs_python.py`, self-tested on the RFC
   table every run) and (b) the raw `(digits, n)` shortest pair. Both layers
   must agree; 0 mismatches required.

10. **Test count**: 72 (29 lib unit + 40 KAT + 2 frozen replay + 1 doc).
    Publish gate: tests green, zero warnings (`cargo build --release`,
    `cargo test`), publish logs to /tmp (eval-seal DEVLOG 7b lesson),
    file-list check `cargo package --list` vs shipped .crate.
