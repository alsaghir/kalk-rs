// SPDX-License-Identifier: GPL-3.0-or-later

//! Expression parser and arithmetic for kalk-rs.
//!
//! Arithmetic is exact wherever possible, so `0.1+0.2` is `0.3` and `1/3*3`
//! is `1`. Only irrational results, such as `√2`, are approximated.

mod error;
mod parser;
mod value;

pub use error::Error;
pub use value::{DEFAULT_PRECISION, Value};

/// Evaluates an expression such as `2(3+4)` or `10+50%`.
///
/// # Errors
///
/// Returns an [`Error`] if the expression is unfinished, invalid or has no
/// representable result.
pub fn evaluate(expression: &str) -> Result<Value, Error> {
    parser::parse(expression)
}

/// Evaluates an expression whose first `length` characters display `value`.
///
/// The value is used as it is, as if in brackets, whatever those characters
/// say. This continues from an earlier result without its rounding.
///
/// # Errors
///
/// As for [`evaluate`].
pub fn evaluate_from(value: Value, length: usize, expression: &str) -> Result<Value, Error> {
    parser::parse_from(value, length, expression)
}
