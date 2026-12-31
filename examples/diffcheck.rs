//! Differential harness helper: reads f64 bit patterns (hex, one per line)
//! from stdin, writes `hex \t jcs_string \t digits \t exp10` per line.
//! Non-finite inputs emit `ERR:NotANumber` / `ERR:Infinite` in the string
//! column. Used by scripts/diff_cpython.py and scripts/gen_frozen.py; not
//! part of the published library surface.

use std::io::{self, BufRead, Write};

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let hex = line.trim();
        if hex.is_empty() {
            continue;
        }
        let bits = u64::from_str_radix(hex, 16).expect("bad hex");
        let v = f64::from_bits(bits);
        let s = match jcs_float::format_f64(v) {
            Ok(s) => s,
            Err(jcs_float::JcsFloatError::NotANumber) => "ERR:NotANumber".to_string(),
            Err(jcs_float::JcsFloatError::Infinite) => "ERR:Infinite".to_string(),
            Err(e) => format!("ERR:{}", e),
        };
        let (digits, exp10) = match jcs_float::shortest(v) {
            Ok(sh) => (
                String::from_utf8(sh.digits).unwrap(),
                sh.exp10.to_string(),
            ),
            Err(_) => ("-".to_string(), "-".to_string()),
        };
        writeln!(out, "{}\t{}\t{}\t{}", hex, s, digits, exp10).unwrap();
    }
    out.flush().unwrap();
}
