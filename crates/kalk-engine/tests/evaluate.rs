// SPDX-FileCopyrightText: 2023 Gabriel Barrantes <gabriel.barrantes.dev@outlook.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks results and errors through the public API.
//!
//! Many cases come from `KCalc`'s `kcalc_parser_core_test.cpp`
//! (GPL-2.0-or-later).

use std::time::{Duration, Instant};

use kalk_engine::{Error, evaluate, evaluate_from};

fn check(cases: &[(&str, &str)]) {
    for (expression, expected) in cases {
        let result = evaluate(expression).map(|value| value.to_string());
        assert_eq!(result.as_deref(), Ok(*expected), "{expression}");
    }
}

fn check_errors(cases: &[(&str, Error)]) {
    for (expression, expected) in cases {
        assert_eq!(evaluate(expression), Err(*expected), "{expression}");
    }
}

#[test]
fn arithmetic_and_precedence() {
    check(&[
        ("1+2", "3"),
        ("50×2", "100"),
        ("7−2", "5"),
        ("50÷12", "4.16666666667"),
        ("8-3*2+1", "3"),
        ("8-(3*2+1)+1", "2"),
        ("--10-1+1-1+1-1+1/5", "9.2"),
        ("5×---5", "-25"),
        ("+7----1", "8"),
        (".5+5", "5.5"),
        ("5.", "5"),
        (" 1 + 2 ", "3"),
    ]);
}

#[test]
fn arithmetic_is_exact() {
    check(&[
        ("0.1+0.2", "0.3"),
        ("1/3*3", "1"),
        ("1e30+1-1e30", "1"),
        ("√2×√2-2", "0"),
    ]);
}

#[test]
fn percentages() {
    check(&[
        ("50%", "0.5"),
        ("50%+10+10", "20.5"),
        ("10+50%", "15"),
        ("10-50%", "5"),
        ("10+-50%", "5"),
        ("1985-19.2%", "1603.88"),
        ("10+10+10+5%", "31.5"),
        ("11+10+100%-10", "32"),
        ("10×50%", "5"),
        ("10÷50%", "20"),
        ("10+10×50%", "15"),
        ("10+(50%)", "10.5"),
        ("(7%", "0.07"),
    ]);
}

#[test]
fn powers_and_roots() {
    check(&[
        ("5×3^3+2×3^2", "153"),
        ("2^3^2", "512"),
        ("-2^2", "-4"),
        ("(-2)^2", "4"),
        ("2^-2", "0.25"),
        ("4^0.5", "2"),
        ("(-1)^99999999999999999999", "-1"),
        ("0^0", "1"),
        ("√5", "2.2360679775"),
        ("√(9/4)", "1.5"),
        ("8-√4-1", "5"),
        ("√(1+2+6+91)", "10"),
    ]);
}

#[test]
fn implicit_multiplication() {
    check(&[
        ("2(5×(1+3)-2)", "36"),
        ("(1)(2)(3)", "6"),
        ("(2)3", "6"),
        ("2√9", "6"),
        ("6÷2(1+2)", "9"),
        ("5(-3)", "-15"),
        ("5(1+3)^2", "80"),
    ]);
}

#[test]
fn formatting() {
    check(&[
        ("12345678901234567890", "12345678901234567890"),
        ("1e30+1e30", "2e30"),
        ("1E-30+1E-30", "2e-30"),
        ("-1/3", "-0.333333333333"),
        ("2/3", "0.666666666667"),
        ("0.0000001", "0.0000001"),
        ("0.00000001", "1e-8"),
        ("0.9999999999999", "1"),
        ("999999999999.9", "1e12"),
        ("1234567890123.5", "1.23456789012e12"),
        ("100.5", "100.5"),
        ("√2×100000", "141421.356237"),
    ]);
}

#[test]
fn formatted_results_can_be_evaluated_again() {
    for expression in ["1e30+1e30", "-1/3", "1/3e20", "√2"] {
        let first = evaluate(expression).unwrap().to_string();
        assert_eq!(evaluate(&first).unwrap().to_string(), first);
    }
}

#[test]
fn continues_from_an_exact_value() {
    for (start, shown, rest, expected) in [
        ("1/3", "0.333", "×3", "1"),
        ("0-4", "-4", "^2", "16"),
        ("10", "10", "+50%", "15"),
        ("8", "8", "-3", "5"),
        ("8", "8", "", "8"),
    ] {
        let value = evaluate(start).unwrap();
        let expression = format!("{shown}{rest}");
        let result = evaluate_from(value, shown.len(), &expression).map(|value| value.to_string());
        assert_eq!(result.as_deref(), Ok(expected), "{expression}");
    }
}

#[test]
fn unfinished_input() {
    for expression in ["", " ", "5+", "5×-", "(", "2^", "√", "."] {
        assert_eq!(evaluate(expression), Err(Error::Incomplete), "{expression}");
    }
}

#[test]
fn invalid_input() {
    let unexpected = |character, position| Error::Unexpected {
        character,
        position,
    };
    check_errors(&[
        ("1××5", unexpected('×', 2)),
        ("1+x", unexpected('x', 2)),
        ("2 3", unexpected('3', 2)),
        ("1.2.3", unexpected('.', 3)),
        ("(1+2))", unexpected(')', 5)),
        ("()", unexpected(')', 1)),
        ("1,5", unexpected(',', 1)),
    ]);
}

#[test]
fn impossible_results() {
    check_errors(&[
        ("1/0", Error::DivisionByZero),
        ("1/(√2-√2)", Error::DivisionByZero),
        ("0^-1", Error::DivisionByZero),
        ("√(-1)", Error::Undefined),
        ("√-4", Error::Undefined),
        ("(-8)^0.5", Error::Undefined),
    ]);
}

#[test]
fn huge_input_is_rejected_quickly() {
    let start = Instant::now();
    check_errors(&[
        ("9^9^9", Error::OutOfRange),
        ("2^99999999999999999999", Error::OutOfRange),
        ("1e99999999999", Error::OutOfRange),
    ]);
    for symbol in ["(", "-", "√"] {
        let expression = symbol.repeat(100_000) + "1";
        assert_eq!(evaluate(&expression), Err(Error::TooComplex), "{symbol}");
    }
    assert!(start.elapsed() < Duration::from_secs(2));
}
