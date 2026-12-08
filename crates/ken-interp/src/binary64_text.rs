//! Binary64 text conversions (`18a §5.7.1`, `SPEC-JSON-FLOAT-NUMBERS` A).
//!
//! The registry's `String.toFloat` and `Float.toString` are realized as the
//! ambient primitives `string_to_float` and `float_to_string`. The operator
//! ruled the platform's text-to-float and float-to-text conversions
//! axiomatic (2026-12-06). This module is the interpreter's realization of
//! that contract. It owns the parts the contract fixes exactly and the host
//! does not: the whole-string RFC 8259 grammar, the refusal of results that
//! round to infinity, the signed-zero spellings, and the fixed/scientific
//! layout. Correct rounding of the validated decimal and the shortest
//! significand length come from Rust's `core` float conversions, which are
//! the platform capability the ruling admits.
//!
//! **Host disagreement, reported rather than inherited.** Rust's shortest
//! formatter does not follow §5.7.1's tie rule. For `F64(0x3ff0000800000000)`
//! (exactly `1.00000762939453125`) it prints `1.0000076293945313`, while the
//! contract selects the even significand, `1.0000076293945312`. So the host
//! supplies only the significand length `d` and the decimal exponent; the
//! significand itself is selected here with exact integer arithmetic: the
//! closest `d`-digit candidate whose value lies in the input's binary64
//! rounding interval, ties to even, then to the smaller magnitude.
//!
//! Both functions are total. Neither is reachable from kernel conversion:
//! the primitives are `PrimReduction::Op`, opaque to the checker.

use num_bigint::BigUint;
use num_traits::{One, Zero};

/// `String.toFloat`. `Some` exactly when `text` is a whole RFC 8259 number
/// whose correctly rounded binary64 value is finite.
pub fn string_to_float(text: &str) -> Option<f64> {
    if !is_json_number(text.as_bytes()) {
        return None;
    }
    // The grammar check above is the contract's acceptance set. The host
    // parser accepts a superset of it (`inf`, `+1`, `.5`, ...), so it is
    // reached only with a string the contract already accepts.
    let value: f64 = text.parse().ok()?;
    value.is_finite().then_some(value)
}

/// `Float.toString`. `None` for any NaN and both infinities; otherwise the
/// shortest round-tripping decimal in the §5.7.1 layout.
pub fn float_to_string(value: f64) -> Option<String> {
    if !value.is_finite() {
        return None;
    }
    let negative = value.is_sign_negative();
    if value == 0.0 {
        return Some(if negative { "-0" } else { "0" }.to_string());
    }
    let (digits, k) = shortest_digits(value.abs());
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&layout(&digits, k));
    Some(out)
}

/// RFC 8259 §6 `number`, over the whole input:
/// `-? (0 | [1-9][0-9]*) (. [0-9]+)? ([eE] [+-]? [0-9]+)?`.
fn is_json_number(bytes: &[u8]) -> bool {
    let mut i = 0;
    let digits_from = |mut j: usize| {
        while bytes.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        j
    };
    if bytes.get(i) == Some(&b'-') {
        i += 1;
    }
    match bytes.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => i = digits_from(i + 1),
        _ => return false,
    }
    if bytes.get(i) == Some(&b'.') {
        let end = digits_from(i + 1);
        if end == i + 1 {
            return false;
        }
        i = end;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let end = digits_from(i);
        if end == i {
            return false;
        }
        i = end;
    }
    i == bytes.len()
}

/// The selected decimal significand `c` (as its ASCII digits, no trailing
/// zero) and the adjusted exponent `k = q + d - 1` for a finite positive
/// `magnitude`.
fn shortest_digits(magnitude: f64) -> (String, i32) {
    let (host_digits, host_k) = host_shortest(magnitude);
    let d = host_digits.len() as i32;
    let q = host_k - d + 1;
    let c = select_on_grid(magnitude, q).unwrap_or_else(|| {
        BigUint::parse_bytes(host_digits.as_bytes(), 10).expect("host digits are decimal")
    });
    let written = c.to_string();
    let k = q + written.len() as i32 - 1;
    let digits = written.trim_end_matches('0').to_string();
    (digits, k)
}

/// Rust's `{:e}` formatting without a precision is the platform's shortest
/// round-trip conversion. Returns its significand digits and exponent.
fn host_shortest(magnitude: f64) -> (String, i32) {
    let rendered = format!("{magnitude:e}");
    let (mantissa, exponent) = rendered
        .split_once('e')
        .expect("LowerExp output always carries an exponent");
    let k: i32 = exponent
        .parse()
        .expect("LowerExp exponent is a decimal integer");
    let mut digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    // `c` has no trailing zero by definition; removing one changes neither
    // the value nor `k`.
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    (digits, k)
}

/// The exact rounding interval of a finite positive binary64 value, in units
/// of `2^unit_exp`: `[low, high]`, closed exactly when the significand is
/// even (ties to even round such endpoints back to the value).
struct RoundingInterval {
    value: BigUint,
    low: BigUint,
    high: BigUint,
    unit_exp: i32,
    closed: bool,
}

impl RoundingInterval {
    fn of(magnitude: f64) -> Self {
        let bits = magnitude.to_bits();
        let field = ((bits >> 52) & 0x7ff) as i32;
        let fraction = bits & ((1 << 52) - 1);
        let (m, e) = if field == 0 {
            (fraction, -1074)
        } else {
            (fraction | (1 << 52), field - 1075)
        };
        // Units of 2^(e-2): the value is 4m, the gap above is 4, and the gap
        // below is 4 except at a power of two above the subnormal range,
        // where the next value down is half as far away.
        let value = BigUint::from(m) << 2u32;
        let lower_gap = if fraction == 0 && field > 1 { 1u8 } else { 2u8 };
        Self {
            low: &value - BigUint::from(lower_gap),
            high: &value + BigUint::from(2u8),
            value,
            unit_exp: e - 2,
            closed: m % 2 == 0,
        }
    }

    /// Compare `c × 10^q` with `n × 2^unit_exp`.
    fn compare(&self, c: &BigUint, q: i32, n: &BigUint) -> std::cmp::Ordering {
        let ten = BigUint::from(10u8);
        let mut left = c.clone();
        let mut right = n.clone();
        if q >= 0 {
            left *= ten.pow(q as u32);
        } else {
            right *= ten.pow((-q) as u32);
        }
        if self.unit_exp >= 0 {
            right <<= self.unit_exp as u32;
        } else {
            left <<= (-self.unit_exp) as u32;
        }
        left.cmp(&right)
    }

    fn contains(&self, c: &BigUint, q: i32) -> bool {
        use std::cmp::Ordering::{Greater, Less};
        let above_low = match self.compare(c, q, &self.low) {
            Greater => true,
            std::cmp::Ordering::Equal => self.closed,
            Less => false,
        };
        let below_high = match self.compare(c, q, &self.high) {
            Less => true,
            std::cmp::Ordering::Equal => self.closed,
            Greater => false,
        };
        above_low && below_high
    }

    /// `value / 10^q` as an exact fraction `(num, den)`.
    fn quotient(&self, q: i32) -> (BigUint, BigUint) {
        let ten = BigUint::from(10u8);
        let mut num = self.value.clone();
        let mut den = BigUint::one();
        if self.unit_exp >= 0 {
            num <<= self.unit_exp as u32;
        } else {
            den <<= (-self.unit_exp) as u32;
        }
        if q >= 0 {
            den *= ten.pow(q as u32);
        } else {
            num *= ten.pow((-q) as u32);
        }
        (num, den)
    }
}

/// §5.7.1's selection among candidates `c × 10^q` on one decimal grid: the
/// closest to the value that lies in its rounding interval; an exact
/// distance tie prefers an even `c`, then the smaller magnitude. `None` if
/// no candidate on the grid rounds back.
fn select_on_grid(magnitude: f64, q: i32) -> Option<BigUint> {
    let interval = RoundingInterval::of(magnitude);
    let (num, den) = interval.quotient(q);
    let floor = &num / &den;
    let remainder = &num % &den;
    let ceil = if remainder.is_zero() {
        floor.clone()
    } else {
        &floor + 1u8
    };
    // The interval is convex and contains the value, so if any grid point
    // rounds back, the floor or the ceiling of the exact quotient does. Try
    // the closer first; an exact tie prefers the even one (the ceiling is
    // the larger, so "then smaller magnitude" never decides between them).
    // The farther one wins only when the closer lies outside an asymmetric
    // interval at a power of two.
    let twice = &remainder << 1u32;
    let floor_first = match twice.cmp(&den) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        std::cmp::Ordering::Equal => (&floor % 2u8).is_zero(),
    };
    let order = if floor_first {
        [floor, ceil]
    } else {
        [ceil, floor]
    };
    order
        .into_iter()
        .filter(|c| !c.is_zero())
        .find(|c| interval.contains(c, q))
}

/// §5.7.1 layout for significand digits `digits` and adjusted exponent `k`.
fn layout(digits: &str, k: i32) -> String {
    let d = digits.len() as i32;
    if (-6..21).contains(&k) {
        if k < 0 {
            let mut out = String::from("0.");
            out.extend(std::iter::repeat('0').take((-k - 1) as usize));
            out.push_str(digits);
            out
        } else if k + 1 >= d {
            let mut out = digits.to_string();
            out.extend(std::iter::repeat('0').take((k + 1 - d) as usize));
            out
        } else {
            let split = (k + 1) as usize;
            format!("{}.{}", &digits[..split], &digits[split..])
        }
    } else {
        let mut out = digits[..1].to_string();
        if d > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push_str(&k.to_string());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Promise class: durable invariant. MEASURED: the grammar recognizer on
    /// one accepted and one refused spelling per production boundary.
    /// CLAIMED: acceptance is exactly RFC 8259 `number` over the whole input.
    /// THE GAP: the matrix does not enumerate every ASCII string.
    #[test]
    fn grammar_boundaries() {
        for ok in [
            "0", "-0", "7", "10", "0.5", "1e5", "1E+5", "1e-5", "-0.5e-3",
        ] {
            assert!(is_json_number(ok.as_bytes()), "{ok}");
        }
        for bad in [
            "", "-", "+1", "01", "-01", "1.", ".1", "1e", "1e+", "1.e1", "0x1", " 1", "1 ", "NaN",
            "inf", "Infinity", "1_0", "1e1.5", "--1", "١",
        ] {
            assert!(!is_json_number(bad.as_bytes()), "{bad:?}");
        }
    }
}
