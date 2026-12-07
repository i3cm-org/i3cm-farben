//! Number helpers that make the results identical on every host: decimal rounding of the exact
//! binary value with ties to even, the floating-point remainder with the sign of the divisor, and
//! compensated summation.

/// Rounds `x` to `digits` decimal places (at most 15). The exact binary value of `x` is rounded;
/// a value exactly halfway between two decimals goes to the even one. The result is the double
/// nearest to that decimal.
///
/// # Panics
///
/// If `digits` is above 15. The crate calls it with fixed output precisions only (5, 2, 1).
pub fn round_to(x: f64, digits: u32) -> f64 {
    assert!(digits <= 15, "round_to supports at most 15 digits");
    if !x.is_finite() || x == 0.0 {
        return x;
    }
    let negative = x < 0.0;
    let bits = x.abs().to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    // x = mant * 2^exp exactly
    let (mant, exp) = if exp_bits == 0 {
        (frac, -1074)
    } else {
        (frac | (1u64 << 52), exp_bits - 1075)
    };
    let scale = 10u128.pow(digits);
    let q: u128 = if exp >= 0 {
        return x; // an integer already
    } else {
        let shift = (-exp) as u32;
        if shift >= 120 {
            0 // below 2^-67: far below half a unit of the 15th decimal
        } else {
            let scaled = mant as u128 * scale;
            let q = scaled >> shift;
            let rem = scaled - (q << shift);
            let half = 1u128 << (shift - 1);
            if rem > half || (rem == half && q & 1 == 1) {
                q + 1
            } else {
                q
            }
        }
    };
    let r = if q < (1u128 << 53) {
        q as f64 / scale as f64
    } else {
        // more than 53 bits: go through the decimal string, which parses correctly rounded
        format!("{q}e-{digits}").parse::<f64>().expect("decimal")
    };
    if negative { -r } else { r }
}

/// A hue for output: two decimals, and 360.00 becomes 0 (the range is 0 to below 360).
pub fn round_hue(h: f64) -> f64 {
    let r = round_to(h, 2);
    if r >= 360.0 { 0.0 } else { r }
}

/// Rounds to an integer, ties to even.
pub fn round_int(x: f64) -> f64 {
    x.round_ties_even()
}

/// Remainder with the sign of the divisor (as Python's `%` on floats).
pub fn modulo(x: f64, m: f64) -> f64 {
    let r = x % m;
    if r != 0.0 {
        if (m < 0.0) != (r < 0.0) { r + m } else { r }
    } else {
        0.0f64.copysign(m)
    }
}

/// Sum with Neumaier's compensation, as Python's `sum` over floats (from Python 3.12).
pub fn sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    for x in values {
        let t = s + x;
        if s.abs() >= x.abs() {
            c += (s - t) + x;
        } else {
            c += (x - t) + s;
        }
        s = t;
    }
    if c != 0.0 && c.is_finite() { s + c } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_follows_the_exact_value() {
        assert_eq!(round_to(0.015625, 5), 0.01562); // exact tie, to even
        assert_eq!(round_to(0.015635, 5), 0.01563); // binary value below the tie
        assert_eq!(round_to(2.675, 2), 2.67); // binary value below the tie
        assert_eq!(round_to(0.125, 2), 0.12);
        assert_eq!(round_to(0.375, 2), 0.38);
        assert_eq!(round_to(-0.125, 2), -0.12);
        assert_eq!(round_to(15.259999, 2), 15.26);
        assert_eq!(round_to(4.5, 0), 4.0);
        assert_eq!(round_to(350.771074843648, 2), 350.77);
        assert_eq!(round_to(1e-30, 5), 0.0);
        assert_eq!(round_int(2.5), 2.0);
        assert_eq!(round_int(3.5), 4.0);
        // halves of the fifth, second and first decimal (expectations from Python's round)
        assert_eq!(round_to(0.000025, 5), 0.00003); // binary value above the tie
        assert_eq!(round_to(0.5078125, 5), 0.50781); // exact tie 0.50781|25 -> even 1
        assert_eq!(round_to(0.5078375, 5), 0.50784); // not exact, above the tie
        assert_eq!(round_to(0.625, 2), 0.62);
        assert_eq!(round_to(0.25, 1), 0.2);
        assert_eq!(round_to(0.75, 1), 0.8);
        assert_eq!(round_to(4.55, 1), 4.5); // 4.55 is below the tie in binary
        assert_eq!(round_to(4.45, 1), 4.5); // 4.45 is above the tie in binary
    }

    #[test]
    fn hue_output_stays_below_360() {
        assert_eq!(round_hue(359.996), 0.0);
        assert_eq!(round_hue(359.994), 359.99);
        assert_eq!(round_hue(25.0), 25.0);
        assert_eq!(modulo(-1e-17, 360.0), 360.0); // as Python's %; output goes through round_hue
        assert_eq!(round_hue(modulo(-1e-17, 360.0)), 0.0);
    }

    #[test]
    fn modulo_has_the_sign_of_the_divisor() {
        assert_eq!(modulo(-30.0, 360.0), 330.0);
        assert_eq!(modulo(370.0, 360.0), 10.0);
        assert_eq!(modulo(-0.0, 360.0).to_bits(), 0.0f64.to_bits());
    }

    #[test]
    fn compensated_sum() {
        assert_eq!(sum([0.1, 0.2, 0.3]), 0.6);
        assert_eq!(sum([1e100, 1.0, -1e100]), 1.0);
    }
}
