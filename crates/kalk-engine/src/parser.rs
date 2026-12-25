// SPDX-License-Identifier: GPL-3.0-or-later

//! Recursive-descent parser that evaluates as it reads.
//!
//! ```text
//! sum     = product (("+" | "-") product)*
//! product = signed (("*" | "/") signed | implicit)*
//! signed  = ("+" | "-") signed | power
//! power   = postfix ("^" signed)?
//! postfix = primary "%"*
//! primary = number | "(" sum ")" | "√" ("+" | "-")* primary
//! ```

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::pow;

use crate::{Error, Value};

const MAX_DEPTH: usize = 100;
const MAX_LITERAL_EXPONENT: usize = 10_000;

pub fn parse(expression: &str) -> Result<Value, Error> {
    Parser {
        chars: expression.chars().collect(),
        position: 0,
        depth: 0,
        known: None,
    }
    .run()
}

pub fn parse_from(value: Value, length: usize, expression: &str) -> Result<Value, Error> {
    Parser {
        chars: expression.chars().collect(),
        position: length,
        depth: 0,
        known: Some(value),
    }
    .run()
}

fn normalize(character: char) -> char {
    match character {
        '×' | '·' | '⋅' => '*',
        '÷' | '∕' => '/',
        '−' | '–' => '-',
        other => other,
    }
}

struct Term {
    value: Value,
    /// A bare percentage such as `50%`, which `+` and `-` apply to the
    /// running total: `10+50%` is 15.
    is_percentage: bool,
}

impl Term {
    fn plain(value: Value) -> Self {
        Self {
            value,
            is_percentage: false,
        }
    }
}

struct Parser {
    chars: Vec<char>,
    position: usize,
    depth: usize,
    /// The first operand, when it is already calculated.
    known: Option<Value>,
}

impl Parser {
    fn run(mut self) -> Result<Value, Error> {
        let value = self.sum()?;
        match self.peek() {
            None => Ok(value),
            Some(_) => Err(self.unexpected()),
        }
    }

    /// The character at the current position, exactly as typed.
    fn current(&self) -> Option<char> {
        self.chars.get(self.position).copied()
    }

    /// Skips whitespace and returns the next character in its ASCII form.
    fn peek(&mut self) -> Option<char> {
        while self.current().is_some_and(char::is_whitespace) {
            self.position += 1;
        }
        self.current().map(normalize)
    }

    fn accept(&mut self, expected: char) -> bool {
        let found = self.peek() == Some(expected);
        if found {
            self.position += 1;
        }
        found
    }

    fn unexpected(&self) -> Error {
        match self.current() {
            Some(character) => Error::Unexpected {
                character,
                position: self.position,
            },
            None => Error::Incomplete,
        }
    }

    fn nested<T>(&mut self, parse: impl FnOnce(&mut Self) -> Result<T, Error>) -> Result<T, Error> {
        if self.depth == MAX_DEPTH {
            return Err(Error::TooComplex);
        }
        self.depth += 1;
        let result = parse(self);
        self.depth -= 1;
        result
    }

    fn sum(&mut self) -> Result<Value, Error> {
        let mut total = self.product()?.value;
        loop {
            let subtract = match self.peek() {
                Some('+') => false,
                Some('-') => true,
                _ => return Ok(total),
            };
            self.position += 1;
            let term = self.product()?;
            let amount = if term.is_percentage {
                total.multiply(&term.value)?
            } else {
                term.value
            };
            total = if subtract {
                total.subtract(&amount)?
            } else {
                total.add(&amount)?
            };
        }
    }

    fn product(&mut self) -> Result<Term, Error> {
        let mut term = self.signed()?;
        loop {
            term = match self.peek() {
                Some('*') => {
                    self.position += 1;
                    let right = self.signed()?;
                    Term::plain(term.value.multiply(&right.value)?)
                }
                Some('/') => {
                    self.position += 1;
                    let right = self.signed()?;
                    Term::plain(term.value.divide(&right.value)?)
                }
                Some(next) if self.multiplies_implicitly(next) => {
                    let right = self.power()?;
                    Term::plain(term.value.multiply(&right.value)?)
                }
                _ => return Ok(term),
            };
        }
    }

    /// `2(3)`, `2√9` and `(2)3` multiply, but `2 3` is a typing mistake.
    fn multiplies_implicitly(&self, next: char) -> bool {
        let previous = self.chars[..self.position]
            .iter()
            .rev()
            .find(|c| !c.is_whitespace());
        matches!(next, '(' | '√') || (starts_number(next) && previous == Some(&')'))
    }

    fn signed(&mut self) -> Result<Term, Error> {
        if self.known.is_some() {
            // What follows is an operator, not the sign of a first operand.
            self.power()
        } else if self.accept('+') {
            self.nested(Self::signed)
        } else if self.accept('-') {
            let term = self.nested(Self::signed)?;
            Ok(Term {
                value: term.value.negate(),
                ..term
            })
        } else {
            self.power()
        }
    }

    fn power(&mut self) -> Result<Term, Error> {
        let base = self.postfix()?;
        if !self.accept('^') {
            return Ok(base);
        }
        let exponent = self.nested(Self::signed)?;
        Ok(Term::plain(base.value.power(&exponent.value)?))
    }

    fn postfix(&mut self) -> Result<Term, Error> {
        let mut term = Term::plain(self.primary()?);
        while self.accept('%') {
            term = Term {
                value: term.value.divide(&Value::from(100))?,
                is_percentage: true,
            };
        }
        Ok(term)
    }

    fn primary(&mut self) -> Result<Value, Error> {
        if let Some(value) = self.known.take() {
            return Ok(value);
        }
        match self.peek() {
            Some('(') => {
                self.position += 1;
                let value = self.nested(Self::sum)?;
                // A missing ")" at the very end is closed automatically.
                if !self.accept(')') && self.peek().is_some() {
                    return Err(self.unexpected());
                }
                Ok(value)
            }
            Some('√') => {
                self.position += 1;
                let mut negative = false;
                while let Some(sign @ ('+' | '-')) = self.peek() {
                    self.position += 1;
                    negative ^= sign == '-';
                }
                let radicand = self.nested(Self::primary)?;
                if negative {
                    radicand.negate().square_root()
                } else {
                    radicand.square_root()
                }
            }
            Some(c) if starts_number(c) => self.number(),
            _ => Err(self.unexpected()),
        }
    }

    fn number(&mut self) -> Result<Value, Error> {
        let mut digits = self.digits();
        let mut decimals = 0;
        if self.current() == Some('.') {
            self.position += 1;
            let fraction = self.digits();
            decimals = fraction.len();
            digits.push_str(&fraction);
        }
        if digits.is_empty() {
            return Err(self.unexpected());
        }

        let mantissa: BigInt = digits.parse().expect("only ASCII digits were collected");
        let ten = BigInt::from(10);
        let mut value = BigRational::new(mantissa, pow(ten.clone(), decimals));
        if let Some((negative, exponent)) = self.exponent()? {
            let scale = BigRational::from_integer(pow(ten, exponent));
            value = if negative {
                value / scale
            } else {
                value * scale
            };
        }
        Value::exact(value)
    }

    fn digits(&mut self) -> String {
        let digits: String = self.chars[self.position..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        self.position += digits.len();
        digits
    }

    /// Reads the `e30` in `2e30`, leaving anything else untouched.
    fn exponent(&mut self) -> Result<Option<(bool, usize)>, Error> {
        let start = self.position;
        if !matches!(self.current(), Some('e' | 'E')) {
            return Ok(None);
        }
        self.position += 1;
        let sign = self.current().map(normalize);
        if matches!(sign, Some('+' | '-')) {
            self.position += 1;
        }
        let digits = self.digits();
        if digits.is_empty() {
            self.position = start;
            return Ok(None);
        }
        match digits.parse() {
            Ok(exponent) if exponent <= MAX_LITERAL_EXPONENT => {
                Ok(Some((sign == Some('-'), exponent)))
            }
            _ => Err(Error::OutOfRange),
        }
    }
}

fn starts_number(character: char) -> bool {
    character.is_ascii_digit() || character == '.'
}
