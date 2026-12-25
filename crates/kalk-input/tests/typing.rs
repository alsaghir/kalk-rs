// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks what the user sees after pressing keys.

use kalk_engine::Error;
use kalk_input::Input;

/// Presses one key per character, where `=` accepts the result.
fn press(input: &mut Input, keys: &str) {
    for key in keys.chars() {
        if key == '=' {
            input.equals();
        } else {
            input.insert(&key.to_string());
        }
    }
}

fn typed(keys: &str) -> Input {
    let mut input = Input::default();
    press(&mut input, keys);
    input
}

fn preview(input: &Input) -> Option<String> {
    input.preview().map(|value| value.to_string())
}

#[test]
fn preview_ignores_trailing_operators() {
    for (keys, expected) in [("5+3", "8"), ("5+3×", "8"), ("5+3×-", "8"), ("(5+3", "8")] {
        assert_eq!(preview(&typed(keys)).as_deref(), Some(expected), "{keys}");
    }
}

#[test]
fn preview_is_hidden_when_it_would_not_help() {
    let cases = [
        "", "5", "-5", "1.50", "2e-30", "5+", "5×(", "8+√", "1÷0", "1+x", "5+3=", "5+3=×",
    ];
    for keys in cases {
        let input = typed(keys);
        assert_eq!(preview(&input), None, "{keys}");
        assert_eq!(input.error(), None, "{keys}");
    }
}

#[test]
fn shows_calculator_symbols() {
    assert_eq!(typed("6*4/3−2").text(), "6×4÷3-2");
}

#[test]
fn ignores_repeated_operators() {
    for (keys, expected) in [
        ("5++3", "5+3"),
        ("5**3", "5×3"),
        ("2^^3", "2^3"),
        ("5--3", "5--3"),
    ] {
        assert_eq!(typed(keys).text(), expected);
    }
}

#[test]
fn equals_accepts_the_result() {
    let input = typed("5+3×=");
    assert_eq!((input.text(), input.cursor()), ("8", 1));
}

#[test]
fn number_after_equals_starts_again() {
    assert_eq!(typed("5+3=2").text(), "2");
    assert_eq!(typed("5+3=.5").text(), ".5");
}

#[test]
fn operator_after_equals_continues() {
    let input = typed("5+3=×2");
    assert_eq!(input.text(), "8×2");
    assert_eq!(preview(&input).as_deref(), Some("16"));
}

#[test]
fn continuing_keeps_the_exact_value() {
    for (keys, expected) in [("1/3=*3", "1"), ("1/3=/2=*6", "1"), ("√2=^2", "2")] {
        assert_eq!(preview(&typed(keys)).as_deref(), Some(expected), "{keys}");
    }
}

#[test]
fn editing_a_result_uses_the_visible_digits() {
    let mut input = typed("1/3=");
    input.backspace();
    press(&mut input, "*3");
    assert_eq!(input.text(), "0.33333333333×3");
    assert_eq!(preview(&input).as_deref(), Some("0.99999999999"));

    let mut input = typed("5+3=×2");
    input.set_cursor(1);
    press(&mut input, "0");
    assert_eq!(preview(&input).as_deref(), Some("160"));
}

#[test]
fn power_applies_to_a_whole_negative_result() {
    let input = typed("3-7=^2");
    assert_eq!((input.text(), input.cursor()), ("(-4)^2", 6));
    assert_eq!(preview(&input).as_deref(), Some("16"));
}

#[test]
fn errors_appear_on_equals_and_go_on_edit() {
    for (keys, expected) in [
        ("1/0=", Error::DivisionByZero),
        ("5+=", Error::Incomplete),
        ("√=", Error::Incomplete),
        ("√(0-1)=", Error::Undefined),
    ] {
        let mut input = typed(keys);
        assert_eq!(input.error(), Some(expected), "{keys}");
        input.backspace();
        assert_eq!(input.error(), None, "{keys}");
    }
}

#[test]
fn error_position_counts_from_the_start_after_continuing() {
    let expected = Error::Unexpected {
        character: 'x',
        position: 2,
    };
    assert_eq!(typed("5+3=+x=").error(), Some(expected));
}

#[test]
fn cursor_moves_to_the_mistake() {
    // The cursor starts at 1, so an unmoved cursor stays there.
    for (keys, expected) in [("12+x+3", 4), ("12+", 3), ("12+√", 4), ("12÷0", 1)] {
        let mut input = typed(keys);
        input.set_cursor(1);
        input.equals();
        assert_eq!(input.cursor(), expected, "{keys}");
    }
}

#[test]
fn backspace_removes_an_unexpected_character() {
    let mut input = typed("5+3=+x+1=");
    input.backspace();
    assert_eq!(input.text(), "8++1");
}

#[test]
fn equals_does_nothing_without_a_calculation() {
    for (keys, text) in [("", ""), ("5", "5"), ("5+3=", "8")] {
        let mut input = typed(keys);
        input.equals();
        assert_eq!((input.text(), input.error()), (text, None));
    }
}

#[test]
fn edits_happen_at_the_cursor() {
    let mut input = typed("5×3");
    input.set_cursor(2);
    press(&mut input, "1");
    assert_eq!((input.text(), input.cursor()), ("5×13", 3));

    input.set_cursor(2);
    input.backspace();
    assert_eq!((input.text(), input.cursor()), ("513", 1));

    input.set_cursor(0);
    input.backspace();
    assert_eq!(input.text(), "513");

    input.set_cursor(99);
    assert_eq!(input.cursor(), 3);
}

#[test]
fn pastes_whole_expressions() {
    let mut input = Input::default();
    input.insert(" 2*(3+4)\n");
    assert_eq!((input.text(), input.cursor()), ("2×(3+4)", 7));
    assert_eq!(preview(&input).as_deref(), Some("14"));
}

#[test]
fn pasting_separate_lines_does_not_join_numbers() {
    let mut input = Input::default();
    input.insert("1\n2");
    input.equals();
    assert!(matches!(input.error(), Some(Error::Unexpected { .. })));
}

#[test]
fn result_to_copy_is_live_or_accepted() {
    let copied = |keys| typed(keys).result().map(|value| value.to_string());
    assert_eq!(copied("5+3").as_deref(), Some("8"));
    assert_eq!(copied("5+3=").as_deref(), Some("8"));
    assert_eq!(copied("5"), None);
}

#[test]
fn clear_forgets_everything() {
    let mut input = typed("5+3=");
    input.clear();
    press(&mut input, "+2");
    assert_eq!((input.text(), input.cursor()), ("+2", 2));
}
