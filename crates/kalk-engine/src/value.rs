// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Pow, Signed, ToPrimitive, Zero, pow};

use crate::Error;

/// Significant digits shown by default.
pub const DEFAULT_PRECISION: u16 = 12;

/// Exact integers up to this many digits are always written out in full.
const MAX_INTEGER_DIGITS: i64 = 20;
/// Smallest power of ten shown without scientific notation.
const MIN_PLAIN_EXPONENT: i64 = -7;
/// Keeps inputs such as `9^9^9` from exhausting memory.
const MAX_BITS: u64 = 100_000;

/// The result of a calculation, exact wherever possible.
#[derive(Debug, Clone, PartialEq)]
pub struct Value(Number);

#[derive(Debug, Clone, PartialEq)]
enum Number {
    Exact(BigRational),
    Approximate(f64),
}

use Number::{Approximate, Exact};

impl From<i64> for Value {
    fn from(value: i64) -> Self {
        Self(Exact(BigRational::from_integer(value.into())))
    }
}

impl Value {
    pub(crate) fn exact(value: BigRational) -> Result<Self, Error> {
        if value.numer().bits().max(value.denom().bits()) > MAX_BITS {
            return Err(Error::OutOfRange);
        }
        Ok(Self(Exact(value)))
    }

    fn approximate(value: f64) -> Result<Self, Error> {
        if value.is_nan() {
            Err(Error::Undefined)
        } else if value.is_infinite() {
            Err(Error::OutOfRange)
        } else {
            Ok(Self(Approximate(value)))
        }
    }

    /// Whether the value was rounded because it has no exact representation.
    #[must_use]
    pub fn is_approximate(&self) -> bool {
        matches!(self.0, Approximate(_))
    }

    fn is_zero(&self) -> bool {
        match &self.0 {
            Exact(value) => value.is_zero(),
            Approximate(value) => *value == 0.0,
        }
    }

    fn is_negative(&self) -> bool {
        match &self.0 {
            Exact(value) => value.is_negative(),
            Approximate(value) => *value < 0.0,
        }
    }

    fn to_f64(&self) -> Result<f64, Error> {
        match &self.0 {
            Approximate(value) => Ok(*value),
            Exact(value) => match value.to_f64() {
                Some(float) if float.is_finite() && (float != 0.0 || value.is_zero()) => Ok(float),
                _ => Err(Error::OutOfRange),
            },
        }
    }

    pub(crate) fn negate(self) -> Self {
        Self(match self.0 {
            Exact(value) => Exact(-value),
            Approximate(value) => Approximate(-value),
        })
    }

    pub(crate) fn add(&self, other: &Self) -> Result<Self, Error> {
        if let (Exact(a), Exact(b)) = (&self.0, &other.0) {
            return Self::exact(a + b);
        }
        let (a, b) = (self.to_f64()?, other.to_f64()?);
        let sum = a + b;
        // Rounding noise must not turn √2×√2−2 into 4.4e-16.
        let noise = 8.0 * f64::EPSILON * a.abs().max(b.abs());
        Self::approximate(if sum.abs() <= noise { 0.0 } else { sum })
    }

    pub(crate) fn subtract(&self, other: &Self) -> Result<Self, Error> {
        self.add(&other.clone().negate())
    }

    pub(crate) fn multiply(&self, other: &Self) -> Result<Self, Error> {
        match (&self.0, &other.0) {
            (Exact(a), Exact(b)) => Self::exact(a * b),
            _ => Self::approximate(self.to_f64()? * other.to_f64()?),
        }
    }

    pub(crate) fn divide(&self, other: &Self) -> Result<Self, Error> {
        if other.is_zero() {
            return Err(Error::DivisionByZero);
        }
        match (&self.0, &other.0) {
            (Exact(a), Exact(b)) => Self::exact(a / b),
            _ => Self::approximate(self.to_f64()? / other.to_f64()?),
        }
    }

    pub(crate) fn square_root(&self) -> Result<Self, Error> {
        if self.is_negative() {
            return Err(Error::Undefined);
        }
        if let Exact(value) = &self.0 {
            let root = BigRational::new(value.numer().sqrt(), value.denom().sqrt());
            if &root * &root == *value {
                return Self::exact(root);
            }
        }
        Self::approximate(self.to_f64()?.sqrt())
    }

    pub(crate) fn power(&self, exponent: &Self) -> Result<Self, Error> {
        if self.is_zero() && exponent.is_negative() {
            return Err(Error::DivisionByZero);
        }
        if let (Exact(base), Exact(exponent)) = (&self.0, &exponent.0)
            && exponent.is_integer()
        {
            return Self::exact_power(base, exponent.numer());
        }
        Self::approximate(self.to_f64()?.powf(exponent.to_f64()?))
    }

    fn exact_power(base: &BigRational, exponent: &BigInt) -> Result<Self, Error> {
        if base.is_zero() || base.abs().is_one() {
            let odd = exponent.bit(0);
            let value = if exponent.is_zero() || (base.is_negative() && !odd) {
                BigRational::one()
            } else {
                base.clone()
            };
            return Self::exact(value);
        }
        let bits = base.numer().bits().max(base.denom().bits());
        let magnitude = exponent
            .magnitude()
            .to_u64()
            .filter(|n| bits.saturating_mul(*n) <= MAX_BITS)
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(Error::OutOfRange)?;
        let result = pow(base.clone(), magnitude);
        Self::exact(if exponent.is_negative() {
            result.recip()
        } else {
            result
        })
    }

    /// Formats with at most `precision` significant digits. The output can be
    /// passed back to [`evaluate`](crate::evaluate).
    #[must_use]
    #[expect(
        clippy::missing_panics_doc,
        reason = "approximate values are always finite"
    )]
    pub fn format(&self, precision: u16) -> String {
        let precision = precision.max(1);
        let significant = i64::from(precision);
        let (value, max_plain) = match &self.0 {
            Exact(value) if value.is_integer() => {
                (value.clone(), significant.max(MAX_INTEGER_DIGITS))
            }
            Exact(value) => (value.clone(), significant),
            Approximate(value) => (
                BigRational::from_float(*value).expect("approximate values are finite"),
                significant,
            ),
        };
        if value.is_zero() {
            return "0".into();
        }

        let sign = if value.is_negative() { "-" } else { "" };
        let value = value.abs();
        let mut exponent = decimal_exponent(&value);
        if value.is_integer() && exponent < max_plain && !self.is_approximate() {
            return format!("{sign}{}", value.numer());
        }

        let mut digits = scale(&value, significant - 1 - exponent)
            .round()
            .to_integer()
            .to_string();
        // Rounding up can add a digit: 9.99 becomes 10.0.
        if digits.len() > usize::from(precision) {
            exponent += 1;
        }
        digits.truncate(digits.trim_end_matches('0').len());

        if !(MIN_PLAIN_EXPONENT..max_plain).contains(&exponent) {
            let (first, rest) = digits.split_at(1);
            let point = if rest.is_empty() { "" } else { "." };
            return format!("{sign}{first}{point}{rest}e{exponent}");
        }
        let Ok(last_integer_digit) = usize::try_from(exponent) else {
            let zeros: String = (exponent + 1..0).map(|_| '0').collect();
            return format!("{sign}0.{zeros}{digits}");
        };
        let whole = last_integer_digit + 1;
        if digits.len() <= whole {
            format!("{sign}{digits:0<whole$}")
        } else {
            let (integer, fraction) = digits.split_at(whole);
            format!("{sign}{integer}.{fraction}")
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format(DEFAULT_PRECISION))
    }
}

/// The `e` for which `10^e <= value < 10^(e+1)`, for a positive value.
fn decimal_exponent(value: &BigRational) -> i64 {
    let digits =
        |n: &BigInt| i64::try_from(n.to_string().len()).expect("MAX_BITS keeps digit counts small");
    let estimate = digits(value.numer()) - digits(value.denom());
    if scale(value, -estimate) < BigRational::one() {
        estimate - 1
    } else {
        estimate
    }
}

fn scale(value: &BigRational, power: i64) -> BigRational {
    let factor = BigRational::from_integer(Pow::pow(BigInt::from(10), power.unsigned_abs()));
    if power < 0 {
        value / factor
    } else {
        value * factor
    }
}
