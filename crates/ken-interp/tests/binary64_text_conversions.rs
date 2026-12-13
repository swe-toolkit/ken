//! `SPEC-JSON-FLOAT-NUMBERS` increment A: the binary64 text conversions
//! (`spec/10-kernel/18a-primitive-registry.md` §5.7.1) on the interpreter.
//!
//! Every row runs through `prim_reduce_elaborated`, the evaluator entry that
//! selects the registered primitive by its checked identity and builds the
//! prelude's real `Option` constructors. The expectations are independent of
//! the production pair in two ways:
//!
//! - the rows of `conformance/stdlib/serialization/seed-json-float-numbers.md`
//!   are known answers stated as exact binary64 bit patterns and exact ASCII
//!   strings, not values obtained by calling either conversion;
//! - a population check compares both conversions with an exact-rational
//!   oracle written here (big-integer decimal-to-binary64 rounding, ties to
//!   even). It never calls the production parser or renderer to decide what
//!   is right.
//!
//! The seed itself has no executable runner; these tests realize its
//! conversion rows, they do not execute the corpus.

use std::cmp::Ordering;

use ken_interp::eval::{prim_reduce_elaborated, EvalStore, EvalVal};
use num_bigint::{BigInt, BigUint, Sign};
use num_traits::{One, Signed, ToPrimitive, Zero};

// ── the production seam ─────────────────────────────────────────────────────

struct Seam {
    env: ken_elaborator::ElabEnv,
    store: EvalStore,
}

impl Seam {
    fn new() -> Self {
        let env = ken_elaborator::ElabEnv::new().expect("base env");
        let store = EvalStore::for_prelude(&env.prelude_env);
        Self { env, store }
    }

    /// `Option` payload of a registered primitive's result, checking that
    /// the constructor is the prelude's exact `None`/`Some` identity.
    fn option(&self, symbol: &str, value: EvalVal) -> Option<EvalVal> {
        let EvalVal::Ctor { id, args, .. } = value else {
            panic!("{symbol} must reduce to an Option constructor, got {value:?}");
        };
        if id == self.env.prelude_env.none_id {
            None
        } else if id == self.env.prelude_env.some_id {
            Some(args.last().cloned().expect("Some carries its payload"))
        } else {
            panic!("{symbol} returned a constructor that is neither None nor Some");
        }
    }

    fn to_float(&mut self, text: &str) -> Option<u64> {
        let input = EvalVal::Str(ken_elaborator::NfcString::new(text));
        let value = prim_reduce_elaborated("string_to_float", &[input], &self.env, &mut self.store);
        self.option("string_to_float", value)
            .map(|payload| match payload {
                EvalVal::Float(x) => x.to_bits(),
                other => panic!("String.toFloat payload must be a Float, got {other:?}"),
            })
    }

    fn to_string(&mut self, bits: u64) -> Option<String> {
        let input = EvalVal::Float(f64::from_bits(bits));
        let value = prim_reduce_elaborated("float_to_string", &[input], &self.env, &mut self.store);
        self.option("float_to_string", value)
            .map(|payload| match payload {
                EvalVal::Str(s) => s.as_str().to_string(),
                other => panic!("Float.toString payload must be a String, got {other:?}"),
            })
    }
}

// ── seed rows: parsing ──────────────────────────────────────────────────────

const POS_ZERO: u64 = 0x0000_0000_0000_0000;
const NEG_ZERO: u64 = 0x8000_0000_0000_0000;

/// Promise class: normative compatibility vector (exact bit patterns are the
/// contract). MEASURED: `String.toFloat` on every parsing row of the seed —
/// grammar and whole input, `0.1`, the ties-to-even midpoint and its
/// neighbours, overflow and underflow, and exponents beyond 64 bits.
/// CLAIMED: the interpreter's registered primitive returns exactly the
/// seed's results. THE GAP: these rows do not exhaust every decimal; the
/// population oracle below widens coverage but is still a sample.
#[test]
fn seed_parse_rows_hold_on_the_registered_primitive() {
    let mut seam = Seam::new();
    let rows: &[(&str, Option<u64>)] = &[
        // json-float-parse-0.1-independent-known-answer
        ("0.1", Some(0x3fb9_9999_9999_999a)),
        // json-float-parse-rounds-once-ties-to-even
        (
            "1.00000000000000011102230246251565404236316680908203125",
            Some(0x3ff0_0000_0000_0000),
        ),
        (
            "1.00000000000000011102230246251565404236316680908203124",
            Some(0x3ff0_0000_0000_0000),
        ),
        (
            "1.00000000000000011102230246251565404236316680908203126",
            Some(0x3ff0_0000_0000_0001),
        ),
        // json-float-parse-overflow-and-underflow
        ("1.7976931348623157e308", Some(0x7fef_ffff_ffff_ffff)),
        ("1.7976931348623159e308", None),
        ("1e400", None),
        ("3e-324", Some(0x0000_0000_0000_0001)),
        ("1e-324", Some(POS_ZERO)),
        ("-1e-400", Some(NEG_ZERO)),
        ("0e999999", Some(POS_ZERO)),
        // json-float-parse-exponents-exceeding-64-bits
        ("1e99999999999999999999", None),
        ("1e-99999999999999999999", Some(POS_ZERO)),
        ("-1e-99999999999999999999", Some(NEG_ZERO)),
        ("-0e99999999999999999999", Some(NEG_ZERO)),
        // json-float-parse-grammar-and-whole-input: the two fixed values
        ("0", Some(POS_ZERO)),
        ("-0", Some(NEG_ZERO)),
        ("2.5", Some(0x4004_0000_0000_0000)),
    ];
    for (text, expected) in rows {
        assert_eq!(
            seam.to_float(text),
            *expected,
            "String.toFloat {text:?} (expected bits {expected:x?})"
        );
    }

    // The grammar row's other valid spellings are `Some`; their values are
    // fixed by the exact-rational oracle rather than by a second parser.
    for text in ["1e2", "1E+2", "-0.5e-3"] {
        let bits = seam
            .to_float(text)
            .unwrap_or_else(|| panic!("{text:?} must parse"));
        assert_eq!(Some(bits), oracle_parse(text), "{text:?}");
    }
    for text in [
        "", " 1", "1 ", "+1", "01", "1.", ".1", "0x1p0", "NaN", "Infinity", "1e", "1e+",
    ] {
        assert_eq!(
            seam.to_float(text),
            None,
            "String.toFloat {text:?} must refuse"
        );
    }
}

// ── seed rows: rendering ────────────────────────────────────────────────────

/// Promise class: normative compatibility vector (exact strings are the
/// contract). MEASURED: `Float.toString` on every rendering row of the seed —
/// known shortest values, the fixed/scientific thresholds at `k = -6/-7` and
/// `k = 20/21`, the equal-length candidate tie, both zeros and every
/// non-finite class. CLAIMED: the interpreter's registered primitive returns
/// exactly the seed's strings. THE GAP: the rows do not exhaust every
/// significand length or exponent; the population oracle samples further.
#[test]
fn seed_render_rows_hold_on_the_registered_primitive() {
    let mut seam = Seam::new();
    let rows: &[(u64, Option<&str>)] = &[
        // json-float-render-known-shortest-values
        (0x3fb9_9999_9999_999a, Some("0.1")),
        (0x4004_0000_0000_0000, Some("2.5")),
        (0x3ff0_0000_0000_0001, Some("1.0000000000000002")),
        (0x0000_0000_0000_0001, Some("5e-324")),
        // json-float-render-fixed-scientific-boundaries
        (0x3eb0_c6f7_a0b5_ed8d, Some("0.000001")),
        (0x3e7a_d7f2_9abc_af48, Some("1e-7")),
        (0x4415_af1d_78b5_8c40, Some("100000000000000000000")),
        (0x444b_1ae4_d6e2_ef50, Some("1e21")),
        (0xbe7a_d7f2_9abc_af48, Some("-1e-7")),
        // json-float-render-shortest-candidate-tie
        (0x3ff0_0008_0000_0000, Some("1.0000076293945312")),
        // json-float-render-zero-and-nonfinite
        (POS_ZERO, Some("0")),
        (NEG_ZERO, Some("-0")),
        (0x7ff8_0000_0000_0000, None),
        (0x7ff8_0000_0000_0001, None),
        (0xfff8_0000_0000_0000, None),
        (0x7ff0_0000_0000_0000, None),
        (0xfff0_0000_0000_0000, None),
    ];
    for (bits, expected) in rows {
        assert_eq!(
            seam.to_string(*bits).as_deref(),
            *expected,
            "Float.toString F64({bits:#018x})"
        );
    }
}

// ── population check against the exact-rational oracle ──────────────────────

/// Promise class: durable invariant. MEASURED: over a fixed population of
/// binary64 values (every seed pattern, the subnormal/normal/overflow
/// boundaries, powers of ten, and 1500 pseudo-random finite patterns of both
/// signs):
/// - `Float.toString x` rounds back to `x` under the oracle, uses the fewest
///   significant digits the oracle admits, and among equally short
///   neighbours is the closest, ties to even;
/// - its layout is fixed exactly for `-6 <= k < 21` and scientific otherwise;
/// - `String.toFloat` agrees with the oracle on the exact midpoint between
///   each value and its successor (ties to even), on decimals just below and
///   just above that midpoint, in fixed and exponent spellings, and on the
///   overflow midpoint `2^1024 - 2^970`.
///
/// CLAIMED: both conversions meet §5.7.1's selection and rounding rules on
/// values whose answers no production call decided. THE GAP: a sample, not
/// every binary64 value; shortest candidates are checked on the grids of
/// `k - 1`, `k` and `k + 1`.
#[test]
fn both_conversions_agree_with_an_exact_rational_oracle() {
    let mut seam = Seam::new();
    let mut population = vec![
        0x0000_0000_0000_0001,
        0x0000_0000_0000_0002,
        0x000f_ffff_ffff_ffff,
        0x0010_0000_0000_0000,
        0x0010_0000_0000_0001,
        0x3fef_ffff_ffff_ffff,
        0x3ff0_0000_0000_0000,
        0x3ff0_0000_0000_0001,
        0x3ff0_0008_0000_0000,
        0x3fb9_9999_9999_999a,
        0x4004_0000_0000_0000,
        0x7fef_ffff_ffff_fffe,
        0x7fef_ffff_ffff_ffff,
    ];
    for exponent in -330..=310 {
        let text = format!("1e{exponent}");
        if let Some(bits) = oracle_parse(&text) {
            if bits != POS_ZERO {
                population.extend([bits.saturating_sub(1), bits, bits + 1]);
            }
        }
    }
    let mut state = 0x9e37_79b9_7f4a_7c15_u64;
    for _ in 0..1500 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let bits = state & !(1 << 63);
        if bits >> 52 != 0x7ff && bits != 0 {
            population.push(bits);
        }
    }
    population.retain(|bits| bits >> 52 != 0x7ff && *bits != 0);
    population.sort_unstable();
    population.dedup();

    for bits in &population {
        for sign in [0, 1u64 << 63] {
            check_rendering(&mut seam, bits | sign);
        }
        check_parse_midpoints(&mut seam, *bits);
    }

    // Overflow boundary: the midpoint between the largest finite value and
    // 2^1024 rounds to even, which is infinity, so it refuses; one unit in
    // the last decimal place below it rounds to the largest finite value.
    let max = Rational::from_bits(0x7fef_ffff_ffff_ffff);
    let limit = Rational::pow2(1024);
    let midpoint = max.add(&limit).half();
    let text = decimal_string(&midpoint, 0);
    assert_eq!(seam.to_float(&text), None, "overflow midpoint must refuse");
    let below = midpoint.sub(&Rational::one_over_pow10(1));
    assert_eq!(
        seam.to_float(&decimal_string(&below, 1)),
        Some(0x7fef_ffff_ffff_ffff),
        "just below the overflow midpoint is the largest finite value"
    );
}

fn check_rendering(seam: &mut Seam, bits: u64) {
    let text = seam
        .to_string(bits)
        .unwrap_or_else(|| panic!("finite F64({bits:#018x}) must render"));
    let (negative, digits, k) = read_layout(&text)
        .unwrap_or_else(|| panic!("F64({bits:#018x}) rendered {text:?} outside the §5.7.1 layout"));
    assert_eq!(negative, bits >> 63 == 1, "sign of {text:?}");
    let magnitude_bits = bits & !(1 << 63);
    let d = digits.len() as i64;
    let q = k - d + 1;
    let c = BigInt::parse_bytes(digits.as_bytes(), 10).expect("digits");
    let candidate = Rational::decimal(&c, q);
    assert_eq!(
        oracle_round(&candidate),
        Some(magnitude_bits),
        "{text:?} does not round back to F64({bits:#018x})"
    );

    // Fewest digits: no decimal with fewer significant digits rounds back.
    let target = Rational::from_bits(magnitude_bits);
    for n in 1..d {
        for kk in [k - 1, k, k + 1] {
            let grid = kk - n + 1;
            let below = target.floor_on_decimal_grid(grid);
            for c2 in [below.clone(), below + BigInt::one()] {
                if c2.is_zero() || significant_digits(&c2) >= d {
                    continue;
                }
                assert_ne!(
                    oracle_round(&Rational::decimal(&c2, grid)),
                    Some(magnitude_bits),
                    "{text:?} is not shortest: {c2}e{grid} also rounds back"
                );
            }
        }
    }

    // Closest among equally short neighbours on the same grid, ties to even.
    let distance = candidate.sub(&target).abs();
    for c2 in [&c - BigInt::one(), &c + BigInt::one()] {
        if c2.is_zero() || significant_digits(&c2) != d {
            continue;
        }
        let other = Rational::decimal(&c2, q);
        if oracle_round(&other) != Some(magnitude_bits) {
            continue;
        }
        match other.sub(&target).abs().cmp(&distance) {
            Ordering::Less => panic!("{text:?} is not the closest: {c2}e{q} is closer"),
            Ordering::Equal => assert!(
                (&c % 2u8).is_zero(),
                "{text:?} breaks an exact tie toward an odd significand"
            ),
            Ordering::Greater => {}
        }
    }
}

fn check_parse_midpoints(seam: &mut Seam, bits: u64) {
    let low = Rational::from_bits(bits);
    let next = bits + 1;
    let high = if next >> 52 == 0x7ff {
        Rational::pow2(1024)
    } else {
        Rational::from_bits(next)
    };
    let midpoint = low.add(&high).half();
    let even = if bits % 2 == 0 {
        Some(bits)
    } else if next >> 52 == 0x7ff {
        None
    } else {
        Some(next)
    };
    let places = midpoint.decimal_places() + 3;
    let nudge = Rational::one_over_pow10(places);
    let cases = [
        (midpoint.clone(), even),
        (midpoint.sub(&nudge), Some(bits)),
        (midpoint.add(&nudge), (next >> 52 != 0x7ff).then_some(next)),
    ];
    for (value, expected) in cases {
        let text = decimal_string(&value, places);
        assert_eq!(
            oracle_round(&value),
            expected,
            "oracle self-check at {text}"
        );
        assert_eq!(seam.to_float(&text), expected, "String.toFloat {text}");
        let negated = format!("-{text}");
        assert_eq!(
            seam.to_float(&negated),
            expected.map(|b| b | (1 << 63)),
            "String.toFloat {negated}"
        );
        let scientific = to_exponent_spelling(&text);
        assert_eq!(
            seam.to_float(&scientific),
            expected,
            "String.toFloat {scientific}"
        );
    }
}

/// Inverse of the §5.7.1 layout, written from the rule's statement:
/// returns `(negative, digits of c, k)` or `None` if the string is not a
/// layout the rule can produce.
fn read_layout(text: &str) -> Option<(bool, String, i64)> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    if let Some((mantissa, exponent)) = body.split_once('e') {
        let k: i64 = exponent.parse().ok()?;
        if exponent.starts_with('+') || exponent.trim_start_matches('-').starts_with('0') {
            return None;
        }
        if (-6..21).contains(&k) {
            return None;
        }
        let digits: String = match mantissa.split_once('.') {
            Some((lead, rest)) if lead.len() == 1 && !rest.is_empty() => format!("{lead}{rest}"),
            None if mantissa.len() == 1 => mantissa.to_string(),
            _ => return None,
        };
        valid_significand(&digits).then_some((negative, digits, k))
    } else if let Some(rest) = body.strip_prefix("0.") {
        let zeros = rest.len() - rest.trim_start_matches('0').len();
        let digits = rest[zeros..].to_string();
        let k = -(zeros as i64) - 1;
        ((-6..0).contains(&k) && valid_significand(&digits)).then_some((negative, digits, k))
    } else if let Some((int, frac)) = body.split_once('.') {
        let digits = format!("{int}{frac}");
        let k = int.len() as i64 - 1;
        ((0..21).contains(&k) && !int.starts_with('0') && valid_significand(&digits))
            .then_some((negative, digits, k))
    } else {
        let digits = body.trim_end_matches('0').to_string();
        let k = body.len() as i64 - 1;
        ((0..21).contains(&k) && valid_significand(&digits)).then_some((negative, digits, k))
    }
}

fn valid_significand(digits: &str) -> bool {
    !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0')
        && !digits.ends_with('0')
}

fn significant_digits(c: &BigInt) -> i64 {
    c.to_string().trim_end_matches('0').len() as i64
}

/// `123.45` → `12345e-2`; integers gain `e0`.
fn to_exponent_spelling(text: &str) -> String {
    match text.split_once('.') {
        Some((int, frac)) => {
            let digits = format!("{int}{frac}");
            let digits = digits.trim_start_matches('0');
            let digits = if digits.is_empty() { "0" } else { digits };
            format!("{digits}e-{}", frac.len())
        }
        None => format!("{text}e0"),
    }
}

// ── the oracle: exact rationals and IEEE binary64 rounding ──────────────────

/// A non-negative-denominator rational `num / den`.
#[derive(Clone, Debug)]
struct Rational {
    num: BigInt,
    den: BigUint,
}

impl Rational {
    /// Reduced by the gcd, so decimal spellings stay as short as the value.
    fn new(num: BigInt, den: BigUint) -> Self {
        let mut a = num.magnitude().clone();
        let mut b = den.clone();
        while !b.is_zero() {
            let r = &a % &b;
            a = b;
            b = r;
        }
        if a.is_zero() || a == BigUint::one() {
            return Self { num, den };
        }
        Self {
            num: num / BigInt::from(a.clone()),
            den: den / a,
        }
    }

    fn pow2(n: u32) -> Self {
        Self::new(BigInt::one() << n, BigUint::one())
    }

    fn one_over_pow10(places: u32) -> Self {
        Self::new(BigInt::one(), BigUint::from(10u8).pow(places))
    }

    /// `c × 10^q`.
    fn decimal(c: &BigInt, q: i64) -> Self {
        let ten = BigUint::from(10u8);
        if q >= 0 {
            Self::new(c * BigInt::from(ten.pow(q as u32)), BigUint::one())
        } else {
            Self::new(c.clone(), ten.pow((-q) as u32))
        }
    }

    /// The exact value of a finite non-negative binary64 bit pattern.
    fn from_bits(bits: u64) -> Self {
        let field = (bits >> 52) & 0x7ff;
        let fraction = bits & ((1 << 52) - 1);
        let (m, e) = if field == 0 {
            (fraction, -1074i64)
        } else {
            (fraction | (1 << 52), field as i64 - 1075)
        };
        let m = BigInt::from(m);
        if e >= 0 {
            Self::new(m << e as u32, BigUint::one())
        } else {
            Self::new(m, BigUint::one() << (-e) as u32)
        }
    }

    fn add(&self, other: &Self) -> Self {
        Self::new(
            &self.num * BigInt::from(other.den.clone())
                + &other.num * BigInt::from(self.den.clone()),
            &self.den * &other.den,
        )
    }

    fn sub(&self, other: &Self) -> Self {
        self.add(&Self::new(-other.num.clone(), other.den.clone()))
    }

    fn half(&self) -> Self {
        Self::new(self.num.clone(), &self.den * 2u8)
    }

    fn abs(&self) -> Self {
        Self::new(self.num.abs(), self.den.clone())
    }

    fn cmp(&self, other: &Self) -> Ordering {
        (&self.num * BigInt::from(other.den.clone()))
            .cmp(&(&other.num * BigInt::from(self.den.clone())))
    }

    /// `floor(self / 10^grid)` for a non-negative value.
    fn floor_on_decimal_grid(&self, grid: i64) -> BigInt {
        let ten = BigUint::from(10u8);
        let (num, den) = if grid >= 0 {
            (
                self.num.clone(),
                BigInt::from(&self.den * ten.pow(grid as u32)),
            )
        } else {
            (
                &self.num * BigInt::from(ten.pow((-grid) as u32)),
                BigInt::from(self.den.clone()),
            )
        };
        num / den
    }

    /// Decimal places needed to write the value exactly (the denominator
    /// is always `2^a × 5^b` here).
    fn decimal_places(&self) -> u32 {
        let twos = self.den.trailing_zeros().unwrap_or(0);
        let mut rest = &self.den >> twos;
        let mut fives = 0u64;
        while (&rest % 5u8).is_zero() {
            rest /= 5u8;
            fives += 1;
        }
        assert!(rest == BigUint::one(), "denominator is not 2^a × 5^b");
        twos.max(fives) as u32
    }
}

/// Exact decimal spelling with at least `min_places` fractional digits
/// (trailing zeros trimmed down to that minimum) of a non-negative value.
fn decimal_string(value: &Rational, min_places: u32) -> String {
    let places = value.decimal_places().max(min_places);
    let scale = BigUint::from(10u8).pow(places);
    let scaled = (&value.num * BigInt::from(scale)) / BigInt::from(value.den.clone());
    assert!(
        scaled.sign() != Sign::Minus,
        "decimal_string takes a non-negative value"
    );
    let digits = scaled.to_string();
    if places == 0 {
        return digits;
    }
    let digits = format!("{digits:0>width$}", width = places as usize + 1);
    let (int, frac) = digits.split_at(digits.len() - places as usize);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        int.to_string()
    } else {
        format!("{int}.{frac}")
    }
}

/// IEEE binary64 round-to-nearest, ties to even, of a non-negative exact
/// value. `None` exactly when the result is infinity.
fn oracle_round(value: &Rational) -> Option<u64> {
    assert!(value.num.sign() != Sign::Minus);
    if value.num.is_zero() {
        return Some(0);
    }
    let num = value.num.magnitude().clone();
    let den = value.den.clone();
    let scaled = |e: i64| -> (BigUint, BigUint) {
        if e >= 0 {
            (num.clone(), &den << e as u32)
        } else {
            (&num << (-e) as u32, den.clone())
        }
    };
    let two52 = BigUint::one() << 52u32;
    let two53 = BigUint::one() << 53u32;
    let mut e = num.bits() as i64 - den.bits() as i64 - 53;
    loop {
        let (n, d) = scaled(e);
        let q = &n / &d;
        if q >= two53 {
            e += 1;
        } else if q < two52 && e > -1074 {
            e -= 1;
        } else {
            break;
        }
    }
    let e = e.max(-1074);
    let (n, d) = scaled(e);
    let mut q = &n / &d;
    let twice_remainder = (&n % &d) << 1u32;
    match twice_remainder.cmp(&d) {
        Ordering::Greater => q += 1u8,
        Ordering::Equal if (&q % 2u8) == BigUint::one() => q += 1u8,
        _ => {}
    }
    let (q, e) = if q == two53 {
        (two52.clone(), e + 1)
    } else {
        (q, e)
    };
    let q = q.to_u64().expect("53-bit significand");
    if e == -1074 {
        return Some(q);
    }
    let field = e + 1075;
    if field > 2046 {
        return None;
    }
    Some(((field as u64) << 52) | (q & ((1 << 52) - 1)))
}

/// The oracle's reading of a valid JSON number spelling, for values small
/// enough to build exactly.
fn oracle_parse(text: &str) -> Option<u64> {
    let (negative, body) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(at) => (
            &body[..at],
            body[at + 1..].parse::<i64>().expect("small exponent"),
        ),
        None => (body, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let c = BigInt::parse_bytes(format!("{int}{frac}").as_bytes(), 10).expect("digits");
    let bits = oracle_round(&Rational::decimal(&c, exponent - frac.len() as i64))?;
    Some(if negative { bits | (1 << 63) } else { bits })
}

/// Promise class: durable invariant. MEASURED: the oracle on values whose
/// binary64 answers follow from IEEE-754 structure alone. CLAIMED: the
/// oracle used above rounds correctly at the boundaries it is trusted for.
/// THE GAP: an oracle self-check; the seed rows are the independent anchor.
#[test]
fn the_oracle_matches_ieee_structure() {
    assert_eq!(
        oracle_round(&Rational::pow2(0)),
        Some(0x3ff0_0000_0000_0000)
    );
    assert_eq!(oracle_round(&Rational::from_bits(1)), Some(1));
    assert_eq!(
        oracle_round(&Rational::from_bits(1).half()),
        Some(0),
        "2^-1075 ties to zero"
    );
    assert_eq!(
        oracle_round(&Rational::from_bits(1).add(&Rational::from_bits(1).half())),
        Some(2),
        "1.5 × 2^-1074 ties to even 2"
    );
    assert_eq!(oracle_round(&Rational::pow2(1024)), None);
    assert_eq!(
        oracle_round(&Rational::from_bits(0x7fef_ffff_ffff_ffff)),
        Some(0x7fef_ffff_ffff_ffff)
    );
    assert_eq!(oracle_parse("0.1"), Some(0x3fb9_9999_9999_999a));
    assert_eq!(oracle_parse("3e-324"), Some(1));
    assert_eq!(oracle_parse("1e-324"), Some(0));
    assert_eq!(oracle_parse("1e400"), None);
    assert_eq!(
        Rational::from_bits(0x3ff0_0008_0000_0000).cmp(&Rational::decimal(
            &BigInt::from(100_000_762_939_453_125_u64),
            -17
        )),
        Ordering::Equal
    );
    let _ = Signed::is_negative(&BigInt::from(-1));
}
