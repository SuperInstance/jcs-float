//! RFC 8785 (JSON Canonicalization Scheme, "JCS") NUMBER serialization for `f64`.
//!
//! JCS serializes IEEE 754 doubles with ECMAScript `Number::toString` semantics
//! (ECMA-262 section 7.1.12.1 including "Note 2"): shortest round-trip decimal
//! digits, ties at exact decimal midpoints resolved to the EVEN last digit, and
//! the ECMAScript plain/exponential notation bands. This crate implements the
//! NUMBER corner only \u2014 documents are composed by a key-sorting canonicalizer
//! (`json-canon`, `canonical_json`, ...); see README.
//!
//! # The exact-midpoint tie rule (the case-40 corner)
//!
//! When a double's exact value sits precisely halfway between two shortest-form
//! candidates (e.g. the double nearest `574536394552473.2` is exactly
//! `574536394552473.25`), the two candidates `...473.2` and `...473.3` BOTH
//! round-trip. ECMAScript Note 2 / David Gay dtoa / ryu / CPython `repr` all
//! pick the candidate whose last digit is EVEN (`...473.2`). Rust's std float
//! formatting historically picked the odd digit here \u2014 the divergence our
//! fleet's conformance differential caught in the wild (case 40:
//! `574536394552473.3` vs CPython's `...473.2`), and the same rule quilt
//! pinned independently from the opposite direction. RFC 8785 Appendix B
//! carries its own instance: `43143ff3c1cb0959` (= 1424953923781206.25)
//! serializes as `1424953923781206.2`, "Round to even".
//!
//! This implementation gets the tie rule structurally right: digits come from
//! exact decimal expansion of the double (a terminating dyadic rational) plus
//! round-half-to-even at the shortest digit count that round-trips \u2014 validated
//! differentially against CPython `repr` (see README, `scripts/`).
//!
//! # NaN / Infinity
//!
//! RFC 8785 section 3.2.2.3: NaN and Infinity MUST cause a compliant
//! implementation to terminate with an error. They do: [`JcsFloatError`].
//!
//! # `-0.0`
//!
//! RFC 8785 Appendix B: `8000000000000000` (minus zero) serializes as `0`.
//!
//! # Examples
//!
//! ```
//! use jcs_float::format_f64;
//! assert_eq!(format_f64(1.0).unwrap(), "1");            // integers: no ".0" marker
//! assert_eq!(format_f64(-0.0).unwrap(), "0");            // minus zero -> "0"
//! assert_eq!(format_f64(1e21).unwrap(), "1e+21");        // band boundary
//! assert_eq!(format_f64(0.000001).unwrap(), "0.000001"); // plain down to 1e-6
//! assert_eq!(format_f64(1e-7).unwrap(), "1e-7");         // exponential, no zero pad
//! assert_eq!(format_f64(574536394552473.2).unwrap(), "574536394552473.2"); // the tie
//! assert!(format_f64(f64::NAN).is_err());
//! ```
//!
//! # no_std
//!
//! The crate core is `no_std` (needs `alloc` for [`format_f64`]).
//! [`write_f64`] targets any `core::fmt::Write`, and [`write_f64_slice`]
//! writes into a caller-provided byte slice with no allocation at all.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::fmt;

/// Longest possible JCS number string: `-0.0000099999999999999999` (25 bytes).
pub const MAX_JCS_NUMBER_LEN: usize = 25;

/// Why a value cannot be JCS-serialized.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JcsFloatError {
    /// RFC 8785 3.2.2.3: NaN has no JSON representation.
    NotANumber,
    /// RFC 8785 3.2.2.3: \u00b1Infinity has no JSON representation.
    Infinite,
    /// [`write_f64_slice`] buffer smaller than the output.
    BufferTooSmall,
}

impl fmt::Display for JcsFloatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JcsFloatError::NotANumber => f.write_str("NaN is not permitted in JSON (RFC 8785 3.2.2.3)"),
            JcsFloatError::Infinite => f.write_str("Infinity is not permitted in JSON (RFC 8785 3.2.2.3)"),
            JcsFloatError::BufferTooSmall => f.write_str("output buffer too small"),
        }
    }
}

#[cfg(feature = "std")]
impl std::error::Error for JcsFloatError {}

/// Shortest round-trip decimal form of a finite, nonzero double:
/// `value = digits * 10^(exp10 - digits.len())`, `digits` has no trailing zeros.
///
/// This is ECMAScript's `(s, n)` pair: `s` is the digit string, `n` is `exp10`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortest {
    /// Decimal digits (ASCII `'0'..='9'`), most significant first, never
    /// empty, no trailing `'0'` (except the digit `0` itself for zero).
    pub digits: Vec<u8>,
    /// Decimal exponent position `n` (ECMA-262 7.1.12.1).
    pub exp10: i32,
}

/// Serialize `v` to its RFC 8785 / ECMAScript canonical number string.
pub fn format_f64(v: f64) -> Result<String, JcsFloatError> {
    let mut s = String::with_capacity(MAX_JCS_NUMBER_LEN);
    write_f64(v, &mut s)?;
    Ok(s)
}

/// Write `v`'s RFC 8785 number form into any `core::fmt::Write` sink.
///
/// Allocation-free for fixed buffers; the core API for `no_std` users.
pub fn write_f64<W: fmt::Write>(v: f64, w: &mut W) -> Result<(), JcsFloatError> {
    if v.is_nan() {
        return Err(JcsFloatError::NotANumber);
    }
    if v.is_infinite() {
        return Err(JcsFloatError::Infinite);
    }
    if v == 0.0 {
        // Both +0.0 and -0.0 serialize as "0" (RFC 8785 Appendix B).
        return w.write_str("0").map_err(JcsFloatError::from);
    }
    if v < 0.0 {
        w.write_char('-')?;
    }
    let s = shortest_digits(v.abs());
    write_es_notation(&s.digits, s.exp10, w)
}

/// Write `v`'s RFC 8785 number form into a byte slice; returns bytes written.
///
/// No allocation. `MAX_JCS_NUMBER_LEN` bytes always suffice.
pub fn write_f64_slice(v: f64, buf: &mut [u8]) -> Result<usize, JcsFloatError> {
    let mut bw = SliceWriter { buf, len: 0 };
    write_f64(v, &mut bw)?;
    Ok(bw.len)
}

/// The shortest round-trip digits + decimal exponent of a finite nonzero `|v|`.
///
/// Exposed for differential testing and for canonicalizers that want the
/// `(s, n)` pair itself.
pub fn shortest(v: f64) -> Result<Shortest, JcsFloatError> {
    if v.is_nan() {
        return Err(JcsFloatError::NotANumber);
    }
    if v.is_infinite() {
        return Err(JcsFloatError::Infinite);
    }
    let ax = v.abs();
    if ax == 0.0 {
        return Ok(Shortest { digits: Vec::from(&[b'0'][..]), exp10: 0 });
    }
    let mut s = shortest_digits(ax);
    for d in s.digits.iter_mut() {
        *d += b'0';
    }
    Ok(s)
}

// ---------------------------------------------------------------------------
// Exact-arithmetic shortest digits (no_std: no float parsing, no std {:e}).
//
// A positive double is the dyadic rational ax = m * 2^e2 (m a u64 with the
// implicit bit for normals, raw significand for subnormals). Its exact decimal
// expansion TERMINATES: for e2 < 0 it is (m * 5^-e2) * 10^e2; for e2 >= 0 it
// is the integer m * 2^e2. We expand it exactly into decimal digits once, then
// search the shortest digit count k (1..=17) whose round-half-even truncation
// still round-trips to ax. Round-trip is decided by EXACT integer comparison
// against the neighboring-double midpoints (2m\u00b11) * 2^(e2-1), with the
// IEEE half-to-even boundary rule (a candidate exactly on a midpoint
// round-trips iff m is even). At an exact decimal midpoint between two
// k-digit candidates, half-even rounding emits the even digit and the
// interval test accepts it \u2014 the ECMAScript Note 2 / ryu / CPython repr
// tie rule, structurally.
// ---------------------------------------------------------------------------

/// Exact decimal expansion of `m * 2^e2` (m > 0): digits big-endian without
/// leading zeros, and `dec` = number of fractional digits, so the value is
/// `digits * 10^-dec`.
fn decimal_expand(m: u64, e2: i32) -> (Vec<u8>, i32) {
    let mut d = u64_to_digits(m);
    if e2 >= 0 {
        // Chunked doubling: 2^31 per pass, remainder singly (same result,
        // ~31x fewer passes over the digit vector).
        let full = (e2 / 31) as u32;
        for _ in 0..full {
            mul_small64(&mut d, 1u64 << 31);
        }
        for _ in 0..(e2 % 31) {
            mul_small(&mut d, 2);
        }
        (d, 0)
    } else {
        // Chunked x5: 5^13 = 1220703125 per pass, remainder singly.
        let l = -e2;
        let full = (l / 13) as u32;
        for _ in 0..full {
            mul_small64(&mut d, 1220703125);
        }
        for _ in 0..(l % 13) {
            mul_small(&mut d, 5);
        }
        (d, l)
    }
}

fn u64_to_digits(mut m: u64) -> Vec<u8> {
    let mut d = Vec::with_capacity(20);
    if m == 0 {
        d.push(0);
        return d;
    }
    while m > 0 {
        d.push((m % 10) as u8);
        m /= 10;
    }
    d.reverse();
    d
}

/// In-place `d *= k` (k <= 9), big-endian decimal digits.
fn mul_small(d: &mut Vec<u8>, k: u32) {
    let mut carry = 0u32;
    for i in (0..d.len()).rev() {
        let t = d[i] as u32 * k + carry;
        d[i] = (t % 10) as u8;
        carry = t / 10;
    }
    while carry > 0 {
        d.insert(0, (carry % 10) as u8);
        carry /= 10;
    }
}

/// In-place `d *= k` for chunk multipliers (k < 2^32), big-endian digits.
/// Carry stays < k, and 9*k + k < 2^36, so u64 arithmetic is exact.
fn mul_small64(d: &mut Vec<u8>, k: u64) {
    let mut carry = 0u64;
    for i in (0..d.len()).rev() {
        let t = d[i] as u64 * k + carry;
        d[i] = (t % 10) as u8;
        carry = t / 10;
    }
    while carry > 0 {
        d.insert(0, (carry % 10) as u8);
        carry /= 10;
    }
}

/// Round the exact expansion `(d, dec)` to `k` significant digits,
/// half-to-even. Returns `(digits, dec')` with the SAME value invariant
/// (`digits * 10^-dec'`). Trailing zeros are NOT stripped here: the k-digit
/// grid must stay intact for the neighbor search (stripping early moves the
/// +/-1 neighbor onto the wrong decimal grid \u2014 caught by the fresh 100k
/// CPython differential at 0xa160000000000000, a power of two where the
/// asymmetric interval rejects the nearest candidate). Callers normalize the
/// accepted candidate via [`normalize_digits`].
fn round_half_even(d: &[u8], dec: i32, k: usize) -> (Vec<u8>, i32) {
    let l = d.len();
    if k >= l {
        // Exact: no rounding needed.
        return (d.to_vec(), dec);
    }
    let mut keep: Vec<u8> = d[..k].to_vec();
    let rd = d[k];
    let rest_nonzero = d[k + 1..].iter().any(|&x| x != 0);
    let up = rd > 5 || (rd == 5 && (rest_nonzero || keep[k - 1] % 2 == 1));
    let nd = dec - (l - k) as i32;
    if up {
        let mut i = k;
        loop {
            if i == 0 {
                keep.insert(0, 1);
                break;
            }
            i -= 1;
            if keep[i] == 9 {
                keep[i] = 0;
            } else {
                keep[i] += 1;
                break;
            }
        }
    }
    (keep, nd)
}

/// Strip trailing zeros, preserving the value `digits * 10^-cdec`.
fn normalize_digits(mut c: Vec<u8>, mut cdec: i32) -> (Vec<u8>, i32) {
    while c.len() > 1 && *c.last().unwrap() == 0 {
        c.pop();
        cdec -= 1;
    }
    (c, cdec)
}

/// The adjacent k-digit grid value `digits +/- 1` at the same decimal scale
/// (`cdec` unchanged by the step; trailing-zero strip adjusts it back).
/// Returns None when the result would be zero (or negative). `step` is +1/-1.
fn digit_neighbor(c: &[u8], cdec: i32, step: i32) -> Option<(Vec<u8>, i32)> {
    let mut out = c.to_vec();
    if step > 0 {
        let mut i = out.len();
        loop {
            if i == 0 {
                out.insert(0, 1);
                break;
            }
            i -= 1;
            if out[i] == 9 {
                out[i] = 0;
            } else {
                out[i] += 1;
                break;
            }
        }
    } else {
        let mut i = out.len();
        loop {
            if i == 0 {
                return None; // candidate was 1000...0 -> below is 0999...9
            }
            i -= 1;
            if out[i] == 0 {
                out[i] = 9;
            } else {
                out[i] -= 1;
                break;
            }
        }
        // Strip leading zeros (0999 -> 999; the value is unchanged, only the
        // digit count shrinks -- ES allows any s with 10^(k-1) <= s < 10^k).
        while out.len() > 1 && out[0] == 0 {
            out.remove(0);
        }
        if out.iter().all(|&x| x == 0) {
            return None;
        }
    }
    // Normalize trailing zeros: value = digits * 10^-cdec must stay fixed.
    let mut nd = cdec;
    while out.len() > 1 && *out.last().unwrap() == 0 {
        out.pop();
        nd -= 1;
    }
    Some((out, nd))
}

/// Compare two decimal big numbers `(a, adec)` vs `(b, bdec)` (value =
/// digits * 10^-dec) without allocating: align decimal points logically.
fn cmp_bn(a: &[u8], adec: i32, b: &[u8], bdec: i32) -> Ordering {
    let t = if adec > bdec { adec } else { bdec };
    // Scaling both values by 10^t makes them integers: `pa`/`pb` zeros are
    // APPENDED after each digit string (they shift the decimal point right).
    let pa = (t - adec) as usize;
    let pb = (t - bdec) as usize;
    let la = a.len() + pa;
    let lb = b.len() + pb;
    if la != lb {
        return la.cmp(&lb);
    }
    for i in 0..la {
        let da = if i < a.len() { a[i] } else { 0 };
        let db = if i < b.len() { b[i] } else { 0 };
        if da != db {
            return da.cmp(&db);
        }
    }
    Ordering::Equal
}

/// Shortest round-trip digits of a finite positive nonzero double.
fn shortest_digits(ax: f64) -> Shortest {
    let bits = ax.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mant_mask = (1u64 << 52) - 1;
    let (m, e2) = if raw_exp == 0 {
        (bits & mant_mask, -1074) // subnormal: no implicit bit
    } else {
        ((bits & mant_mask) | (1u64 << 52), raw_exp - 1075) // normal: implicit bit
    };
    debug_assert!(m > 0);
    let (d, dec) = decimal_expand(m, e2);
    // Round-trip interval: midpoints to the neighboring doubles.
    // Upper neighbor is always at distance 2^e2. The lower neighbor is at
    // distance 2^e2 EXCEPT when ax is a power of two in a normal binade
    // (raw_exp >= 2, m == 2^52): there the binade below has half spacing, so
    // the lower midpoint is (4m-1) * 2^(e2-2) = ax - 2^(e2-2). For the
    // smallest normal (raw_exp == 1) the subnormals below continue the same
    // 2^-1074 spacing, so the standard formula holds.
    let (lom, loe) = if raw_exp >= 2 && m == (1u64 << 52) {
        (4 * m - 1, e2 - 2)
    } else {
        (2 * m - 1, e2 - 1)
    };
    let (lod, ldec) = decimal_expand(lom, loe);
    let (hid, hdec) = decimal_expand(2 * m + 1, e2 - 1);
    let m_even = m & 1 == 0;
    // Is the exact value of (c, cdec) inside ax's round-trip interval?
    fn in_interval(c: &[u8], cdec: i32, lod: &[u8], ldec: i32, hid: &[u8], hdec: i32, m_even: bool) -> bool {
        let ge_lo = match cmp_bn(c, cdec, lod, ldec) {
            Ordering::Greater => true,
            Ordering::Equal => m_even,
            Ordering::Less => false,
        };
        let le_hi = match cmp_bn(hid, hdec, c, cdec) {
            Ordering::Greater => true,
            Ordering::Equal => m_even,
            Ordering::Less => false,
        };
        ge_lo && le_hi
    }
    let mut best: Option<Shortest> = None;
    'search: for k in 1..=17usize {
        let (c, cdec) = round_half_even(&d, dec, k);
        // Nearest k-digit value first (this is the ECMAScript Note 2 choice,
        // ties-to-even included). If it falls outside the interval, try the
        // two adjacent grid values: at powers of two the interval is
        // ASYMMETRIC (half-width below), so the nearest candidate can miss
        // while a neighbor still round-trips (2^378 -> ...638e+113, caught
        // by the frozen 10k CPython differential). By convexity at most one
        // neighbor can be inside when the nearest is not.
        let cands: [Option<(Vec<u8>, i32)>; 3] = [
            Some((c.clone(), cdec)),
            digit_neighbor(&c, cdec, -1),
            digit_neighbor(&c, cdec, 1),
        ];
        for cand in cands.into_iter().flatten() {
            let (cc, ccdec) = cand;
            if in_interval(&cc, ccdec, &lod, ldec, &hid, hdec, m_even) {
                let (cn, cndec) = normalize_digits(cc, ccdec);
                let exp10 = cn.len() as i32 - cndec;
                best = Some(Shortest { digits: cn, exp10 });
                break 'search;
            }
        }
    }
    // k = 17 always round-trips for IEEE doubles (classic result), so this is
    // unreachable; fall back to the 17-digit rounding rather than panic to
    // keep the crate panic-free on every input.
    best.unwrap_or_else(|| {
        let (c, cdec) = round_half_even(&d, dec, 17);
        let (cn, cndec) = normalize_digits(c, cdec);
        let exp10 = cn.len() as i32 - cndec;
        Shortest { digits: cn, exp10 }
    })
}

/// ECMAScript Number::toString notation bands (ECMA-262 7.1.12.1), given the
/// digit string `s` (no trailing zeros) and exponent `n`:
///
/// * `k <= n <= 21`     -> integer form: `s` followed by `n-k` zeros
/// * `0 < n < k`        -> point inside: `s[..n] . s[n..]`
/// * `-6 < n <= 0`      -> `0.` + `-n` zeros + `s`
/// * otherwise          -> exponential: `d[.dd] e (+|-)X` (X unpadded)
pub(crate) fn write_es_notation<W: fmt::Write>(s: &[u8], n: i32, w: &mut W) -> Result<(), JcsFloatError> {
    let k = s.len() as i32;
    if n >= k && n <= 21 {
        write_digits(w, s)?;
        write_zeros(w, (n - k) as usize)
    } else if n > 0 && n < k {
        write_digits(w, &s[..n as usize])?;
        w.write_char('.')?;
        write_digits(w, &s[n as usize..])
    } else if n > -6 && n <= 0 {
        w.write_str("0.")?;
        write_zeros(w, (-n) as usize)?;
        write_digits(w, s)
    } else {
        write_digits(w, &s[..1])?;
        if k > 1 {
            w.write_char('.')?;
            write_digits(w, &s[1..])?;
        }
        let e = n - 1;
        w.write_char('e')?;
        if e < 0 {
            w.write_char('-')?;
            write_u32(w, (-e) as u32)
        } else {
            w.write_char('+')?;
            write_u32(w, e as u32)
        }
    }
}

fn write_digits<W: fmt::Write>(w: &mut W, s: &[u8]) -> Result<(), JcsFloatError> {
    // Internal digits are raw 0..=9; emit ASCII. Chunked through a stack
    // buffer to keep sink writes coarse.
    let mut tmp = [0u8; 64];
    for chunk in s.chunks(64) {
        for (i, &d) in chunk.iter().enumerate() {
            tmp[i] = b'0' + d;
        }
        // tmp[..chunk.len()] is ASCII by construction; from_utf8 cannot fail,
        // but stay total and fall back to per-char writes.
        match core::str::from_utf8(&tmp[..chunk.len()]) {
            Ok(t) => w.write_str(t)?,
            Err(_) => {
                for &b in &tmp[..chunk.len()] {
                    w.write_char(b as char)?;
                }
            }
        }
    }
    Ok(())
}

fn write_zeros<W: fmt::Write>(w: &mut W, n: usize) -> Result<(), JcsFloatError> {
    const ZEROS: &str = "00000000000000000000";
    let mut left = n;
    while left > 0 {
        let c = if left > ZEROS.len() { ZEROS.len() } else { left };
        w.write_str(&ZEROS[..c])?;
        left -= c;
    }
    Ok(())
}

fn write_u32<W: fmt::Write>(w: &mut W, mut v: u32) -> Result<(), JcsFloatError> {
    let mut tmp = [0u8; 10];
    let mut i = tmp.len();
    if v == 0 {
        return w.write_char('0').map_err(JcsFloatError::from);
    }
    while v > 0 {
        i -= 1;
        tmp[i] = (v % 10) as u8;
        v /= 10;
    }
    write_digits(w, &tmp[i..])
}

/// fmt::Write adapter over a caller byte slice (no alloc).
struct SliceWriter<'a> {
    buf: &'a mut [u8],
    len: usize,
}

impl<'a> fmt::Write for SliceWriter<'a> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let b = s.as_bytes();
        let end = self.len.checked_add(b.len()).ok_or(fmt::Error)?;
        if end > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.len..end].copy_from_slice(b);
        self.len = end;
        Ok(())
    }
}

// write_f64_slice maps fmt::Error (only possible cause: buffer exhaustion)
// to BufferTooSmall: the core write_f64 propagates it via From below.
impl From<fmt::Error> for JcsFloatError {
    fn from(_: fmt::Error) -> Self {
        JcsFloatError::BufferTooSmall
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::string::ToString;
    use std::vec;

    fn f(v: f64) -> String {
        format_f64(v).unwrap()
    }

    #[test]
    fn expand_integer() {
        assert_eq!(decimal_expand(1, 0), (vec![1], 0));
        assert_eq!(decimal_expand(3, 2), (vec![1, 2], 0)); // 12
        assert_eq!(decimal_expand(1, 10), (vec![1, 0, 2, 4], 0));
    }

    #[test]
    fn expand_fraction() {
        assert_eq!(decimal_expand(5, -1), (vec![2, 5], 1)); // 2.5
        assert_eq!(decimal_expand(1, -3), (vec![1, 2, 5], 3)); // 0.125
    }

    #[test]
    fn mul_small_carries() {
        let mut d = vec![9, 9, 9];
        mul_small(&mut d, 5);
        assert_eq!(d, vec![4, 9, 9, 5]);
        let mut d = vec![1];
        mul_small(&mut d, 2);
        assert_eq!(d, vec![2]);
    }

    #[test]
    fn rounding_half_even_down_tie() {
        // 125 -> 2 digits: tie, keep digit 2 (even) stays.
        let (c, nd) = round_half_even(&[1, 2, 5], 0, 2);
        assert_eq!((c, nd), (vec![1, 2], -1)); // 12 * 10^1 = 120
    }

    #[test]
    fn rounding_half_even_up_tie() {
        // 135 -> 2 digits: tie, keep digit 3 (odd) -> up to 14.
        let (c, nd) = round_half_even(&[1, 3, 5], 0, 2);
        assert_eq!((c, nd), (vec![1, 4], -1)); // 14 * 10^1 = 140
    }

    #[test]
    fn rounding_above_half() {
        let (c, _) = round_half_even(&[1, 2, 5, 1], 0, 2);
        assert_eq!(c, vec![1, 3]);
        let (c, _) = round_half_even(&[1, 2, 4, 9], 0, 2);
        assert_eq!(c, vec![1, 2]);
    }

    #[test]
    fn rounding_carry_overflow() {
        // 995 -> 2 digits -> 1000 (unstripped grid form; normalize strips).
        let (c, nd) = round_half_even(&[9, 9, 5], 0, 2);
        assert_eq!((c.clone(), nd), (vec![1, 0, 0], -1));
        assert_eq!(normalize_digits(c, nd), (vec![1], -3));
    }

    #[test]
    fn rounding_exact_keeps_grid() {
        // k >= len: exact passthrough, NOT stripped (grid integrity).
        let (c, nd) = round_half_even(&[1, 2, 0, 0], 0, 5);
        assert_eq!((c.clone(), nd), (vec![1, 2, 0, 0], 0));
        assert_eq!(normalize_digits(c, nd), (vec![1, 2], -2));
    }

    #[test]
    fn cmp_bn_aligns() {
        assert_eq!(cmp_bn(&[1], 0, &[1, 0], 1), Ordering::Equal); // 1 vs 1.0
        assert_eq!(cmp_bn(&[1, 5], 1, &[1, 4], 1), Ordering::Greater); // 1.5 > 1.4
        assert_eq!(cmp_bn(&[9], 1, &[1], 0), Ordering::Less); // 0.9 < 1
        assert_eq!(cmp_bn(&[1], -2, &[1, 0, 0], 0), Ordering::Equal); // 100 vs 1*10^2
    }

    #[test]
    fn shortest_simple() {
        let s = shortest(0.1).unwrap();
        assert_eq!((s.digits, s.exp10), (b"1".to_vec(), 0));
        let s = shortest(1.0).unwrap();
        assert_eq!((s.digits, s.exp10), (b"1".to_vec(), 1));
        let s = shortest(1.5).unwrap();
        assert_eq!((s.digits, s.exp10), (b"15".to_vec(), 1));
        let s = shortest(100.0).unwrap();
        assert_eq!((s.digits, s.exp10), (b"1".to_vec(), 3));
    }

    #[test]
    fn shortest_zero() {
        let s = shortest(0.0).unwrap();
        assert_eq!(s.digits, vec![b'0']);
    }

    #[test]
    fn power_of_two_asymmetric_interval() {
        // The fresh-100k-differential find: 0xa160000000000000 = 2^-489, a
        // power of two whose 16-digit nearest candidate (...190) falls below
        // the HALF-WIDTH lower midpoint while the upper neighbor (...191) is
        // inside the interval. CPython repr: -6.256509672447191e-148. Before
        // the grid-integrity fix this emitted 17 digits (...1904e-148).
        let v = f64::from_bits(0xa160000000000000);
        assert_eq!(f(v), "-6.256509672447191e-148");
        assert_eq!(f(f64::from_bits(0x8e80000000000000)), "-7.678447687145631e-239");
        assert_eq!(f(6.156563468186638e113), "6.156563468186638e+113"); // 2^378
    }

    #[test]
    fn tie_case40_even_digit() {
        // The exact-midpoint corner: the double is exactly ...473.25.
        let s = shortest(574536394552473.2).unwrap();
        assert_eq!(s.digits, b"5745363945524732".to_vec()); // ASCII via public API
        assert_eq!(s.exp10, 15);
        assert_eq!(f(574536394552473.2), "574536394552473.2");
        assert_eq!(f(-574536394552473.8), "-574536394552473.8");
    }

    #[test]
    fn tie_rfc_appendix_b_round_to_even() {
        // RFC 8785 Appendix B row 43143ff3c1cb0959 = 1424953923781206.25.
        let v = f64::from_bits(0x43143ff3c1cb0959);
        assert_eq!(f(v), "1424953923781206.2");
    }

    #[test]
    fn tie_family_mined() {
        // Midpoint ties mined by the fleet's 2M-double scan (repr-verified).
        assert_eq!(f(1658206780088562.2), "1658206780088562.2");
        assert_eq!(f(662936471232937.2), "662936471232937.2");
        assert_eq!(f(13804445983131.062), "13804445983131.062");
    }

    #[test]
    fn notation_integer_form() {
        assert_eq!(f(1.0), "1");
        assert_eq!(f(40.0), "40");
        assert_eq!(f(1e15), "1000000000000000");
        assert_eq!(f(9007199254740992.0), "9007199254740992");
        assert_eq!(f(1e20), "100000000000000000000");
    }

    #[test]
    fn notation_point_inside() {
        assert_eq!(f(3.23), "3.23");
        assert_eq!(f(333333333.33333325), "333333333.33333325");
        assert_eq!(f(0.5), "0.5");
        assert_eq!(f(1.5), "1.5");
        assert_eq!(f(2.5), "2.5");
    }

    #[test]
    fn notation_small_plain_band() {
        assert_eq!(f(0.000001), "0.000001"); // n = -5: last plain decade
        assert_eq!(f(9.99999e-6), "0.00000999999");
        assert_eq!(f(0.002), "0.002");
    }

    #[test]
    fn notation_exponential_band() {
        assert_eq!(f(1e-7), "1e-7"); // n = -6: first exponential decade
        assert_eq!(f(1e21), "1e+21"); // n = 22: first exponential magnitude
        assert_eq!(f(1e-6 * 0.999999), "9.99999e-7");
        assert_eq!(f(5e-324), "5e-324");
        assert_eq!(f(-5e-324), "-5e-324");
        assert_eq!(f(1.7976931348623157e308), "1.7976931348623157e+308");
        assert_eq!(f(-1.7976931348623157e308), "-1.7976931348623157e+308");
        assert_eq!(f(1e30), "1e+30");
    }

    #[test]
    fn zeros_and_signs() {
        assert_eq!(f(0.0), "0");
        assert_eq!(f(-0.0), "0"); // RFC 8785 Appendix B: minus zero -> "0"
        assert_eq!(f(-1.0), "-1");
        assert_eq!(f(-0.5), "-0.5");
        assert_eq!(f(-1e-7), "-1e-7");
    }

    #[test]
    fn rejects_non_finite() {
        assert_eq!(format_f64(f64::NAN), Err(JcsFloatError::NotANumber));
        assert_eq!(format_f64(f64::INFINITY), Err(JcsFloatError::Infinite));
        assert_eq!(format_f64(f64::NEG_INFINITY), Err(JcsFloatError::Infinite));
        assert_eq!(shortest(f64::NAN), Err(JcsFloatError::NotANumber));
    }

    #[test]
    fn error_display() {
        let e = JcsFloatError::NotANumber;
        assert!(ToString::to_string(&e).contains("NaN"));
        assert!(ToString::to_string(&JcsFloatError::Infinite).contains("Infinity"));
        assert!(ToString::to_string(&JcsFloatError::BufferTooSmall).contains("buffer"));
    }

    #[test]
    fn slice_writer_roundtrip() {
        let mut buf = [0u8; MAX_JCS_NUMBER_LEN];
        for v in [0.0, -0.0, 1.0, -1e21, 5e-324, f64::MAX, f64::MIN, 574536394552473.2] {
            let n = write_f64_slice(v, &mut buf).unwrap();
            assert_eq!(&buf[..n], f(v).as_bytes());
            assert!(n <= MAX_JCS_NUMBER_LEN);
        }
    }

    #[test]
    fn slice_writer_too_small() {
        let mut buf = [0u8; 2];
        assert_eq!(write_f64_slice(123456.0, &mut buf), Err(JcsFloatError::BufferTooSmall));
        // Exactly-fitting buffer works.
        let mut buf = [0u8; 6];
        assert_eq!(write_f64_slice(123456.0, &mut buf).unwrap(), 6);
    }

    #[test]
    fn fmt_write_sink() {
        let mut s = String::new();
        write_f64(1e21, &mut s).unwrap();
        assert_eq!(s, "1e+21");
    }

    #[test]
    fn subnormal_precision() {
        assert_eq!(f(5e-324), "5e-324");
        assert_eq!(f(1e-323), "1e-323");
        assert_eq!(f(2.2250738585072014e-308), "2.2250738585072014e-308"); // min normal
        assert_eq!(f(2.2250738585072011e-308), "2.225073858507201e-308"); // max subnormal
    }

    #[test]
    fn max_length_bound() {
        // The longest outputs: small-plain band with 17 digits + sign.
        let v = -9.999999999999999e-6; // rounds toward -0.00001 band edge
        let s = f(v);
        assert!(s.len() <= MAX_JCS_NUMBER_LEN, "{} len {}", s, s.len());
    }

    #[test]
    fn powers_of_two_exact() {
        for k in [0i32, 1, 2, 10, 52, 53, 60, 100, 300, 1000] {
            let v = 2f64.powi(k);
            let s = f(v);
            // Must parse back (round-trip) via std.
            assert_eq!(s.parse::<f64>().unwrap(), v, "2^{} -> {}", k, s);
        }
    }

    #[test]
    fn roundtrip_property_sample() {
        // Every formatted value must parse back to the same double (std is a
        // test-only dependency of the property, not of the crate).
        let mut x = 1.0f64;
        for i in 0..2000 {
            x = x * 1.0000000001 + (i as f64) * 1e-300;
            if x.is_finite() && x != 0.0 {
                let s = f(x);
                assert_eq!(s.parse::<f64>().unwrap(), x, "{}", s);
            }
        }
    }
}
