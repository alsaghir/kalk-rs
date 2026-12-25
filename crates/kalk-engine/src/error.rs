// SPDX-License-Identifier: GPL-3.0-or-later

/// Why an expression has no result. The messages are shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The input stops where a number was expected. This is normal while the
    /// user is still typing, so a live preview should not report it.
    #[error("Incomplete expression")]
    Incomplete,
    /// A character that cannot appear where it was found.
    #[error("Unexpected “{character}”")]
    Unexpected {
        /// The character exactly as typed.
        character: char,
        /// Zero-based offset into the expression, counted in characters.
        position: usize,
    },
    /// Division by zero, including zero raised to a negative power.
    #[error("Cannot divide by zero")]
    DivisionByZero,
    /// No real-number result, such as the square root of a negative number.
    #[error("Result is undefined")]
    Undefined,
    /// A number too large or too small to calculate with.
    #[error("Result is out of range")]
    OutOfRange,
    /// Brackets, signs or roots nested too deeply.
    #[error("Expression is too complex")]
    TooComplex,
}
