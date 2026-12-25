// SPDX-License-Identifier: GPL-3.0-or-later

use kalk_engine::{Error, Value};

/// Operators that need something after them.
const OPERATORS: [char; 5] = ['+', '-', '×', '÷', '^'];

/// The expression being typed, with a cursor and a live result.
///
/// Cursor positions count characters, from zero to the length of the text.
#[derive(Debug, Clone, Default)]
pub struct Input {
    text: String,
    cursor: usize,
    answer: Option<Answer>,
    error: Option<Error>,
}

/// An accepted result at the start of the text. The text shows it rounded;
/// keeping the value lets `1÷3 =` followed by `×3` give exactly 1.
#[derive(Debug, Clone)]
struct Answer {
    value: Value,
    /// How many characters of the text display the value.
    length: usize,
}

impl Input {
    /// The expression as displayed.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The position where the next key takes effect.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// Moves the cursor, stopping at the end of the text.
    pub fn set_cursor(&mut self, position: usize) {
        self.cursor = position.min(self.length());
    }

    /// Why the last [`equals`](Self::equals) failed, until the next edit.
    #[must_use]
    pub fn error(&self) -> Option<Error> {
        self.error
    }

    /// The live result. `None` while there is nothing useful to show: the
    /// expression is a plain number, unfinished or invalid.
    #[must_use]
    pub fn preview(&self) -> Option<Value> {
        let expression = self.finished();
        if self.is_operand(expression) {
            return None;
        }
        self.evaluate(expression).ok()
    }

    /// The value to copy: the live result, or the result just accepted.
    #[must_use]
    pub fn result(&self) -> Option<Value> {
        self.preview().or_else(|| {
            let answer = self.answer.as_ref()?;
            self.shows_only_answer().then(|| answer.value.clone())
        })
    }

    /// Inserts a typed key or pasted text at the cursor.
    ///
    /// A number typed straight after an accepted result starts a new
    /// calculation; anything else continues from the result.
    pub fn insert(&mut self, text: &str) {
        let addition: String = text.trim().chars().map(displayed).collect();
        let Some(first) = addition.chars().next() else {
            return;
        };
        if self.repeats_operator(&addition) {
            return;
        }

        self.error = None;
        if starts_number(first) && self.shows_only_answer() && self.cursor == self.length() {
            self.clear();
        }
        self.adjust_answer(first);

        let offset = byte_offset(&self.text, self.cursor);
        self.text.insert_str(offset, &addition);
        self.cursor += addition.chars().count();
    }

    /// Deletes the character before the cursor.
    pub fn backspace(&mut self) {
        let Some(position) = self.cursor.checked_sub(1) else {
            return;
        };
        self.error = None;
        if self.answer.as_ref().is_some_and(|a| position < a.length) {
            self.answer = None;
        }
        self.text.remove(byte_offset(&self.text, position));
        self.cursor = position;
    }

    /// Deletes everything.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Accepts the live result, which then replaces the text. If there is no
    /// result, [`error`](Self::error) says why and the cursor moves to where
    /// the mistake can be fixed.
    pub fn equals(&mut self) {
        if self.text.is_empty() {
            return;
        }
        let expression = self.finished();
        if self.is_operand(expression) {
            if expression.len() < self.text.len() {
                self.fail(Error::Incomplete);
            }
            return;
        }
        match self.evaluate(expression) {
            Ok(value) => {
                self.text = value.to_string();
                self.cursor = self.length();
                self.answer = Some(Answer {
                    value,
                    length: self.cursor,
                });
                self.error = None;
            }
            Err(error) => self.fail(error),
        }
    }

    fn fail(&mut self, error: Error) {
        match error {
            // After the character, so that backspace removes it.
            Error::Unexpected { position, .. } => self.set_cursor(position + 1),
            Error::Incomplete => self.cursor = self.length(),
            _ => {}
        }
        self.error = Some(error);
    }

    fn length(&self) -> usize {
        self.text.chars().count()
    }

    /// The text without trailing operators: `5+3×` is worth previewing as `5+3`.
    fn finished(&self) -> &str {
        self.text
            .trim_end_matches(|c: char| c.is_whitespace() || OPERATORS.contains(&c))
    }

    /// Whether `expression`, the start of the text, is a number or the
    /// accepted result, so that evaluating it would tell the user nothing.
    fn is_operand(&self, expression: &str) -> bool {
        is_number(expression)
            || self
                .answer
                .as_ref()
                .is_some_and(|answer| expression.chars().count() <= answer.length)
    }

    fn shows_only_answer(&self) -> bool {
        self.answer
            .as_ref()
            .is_some_and(|answer| answer.length == self.length())
    }

    fn evaluate(&self, expression: &str) -> Result<Value, Error> {
        match &self.answer {
            Some(answer) => {
                kalk_engine::evaluate_from(answer.value.clone(), answer.length, expression)
            }
            None => kalk_engine::evaluate(expression),
        }
    }

    fn repeats_operator(&self, addition: &str) -> bool {
        // "-" may repeat, because "5--3" is valid.
        ["+", "×", "÷", "^"].contains(&addition)
            && self.text[..byte_offset(&self.text, self.cursor)].ends_with(addition)
    }

    /// Keeps the accepted result consistent with an insertion at the cursor
    /// that begins with `first`.
    fn adjust_answer(&mut self, first: char) {
        let Some(answer) = &mut self.answer else {
            return;
        };
        let touches_end = self.cursor == answer.length;
        let extends_number = starts_number(first) || matches!(first, 'e' | 'E');
        if self.cursor < answer.length || (touches_end && extends_number) {
            // The displayed number itself changes, so its text is what counts.
            self.answer = None;
        } else if touches_end && first == '^' && self.text.starts_with('-') {
            // "-4^2" would read as -(4^2), but this squares the whole result.
            let end = byte_offset(&self.text, answer.length);
            self.text.insert(end, ')');
            self.text.insert(0, '(');
            answer.length += 2;
            self.cursor += 2;
        }
    }
}

/// The form in which a typed or pasted character is shown.
fn displayed(character: char) -> char {
    match character {
        '*' => '×',
        '/' => '÷',
        '−' => '-',
        // A pasted line break must not join two numbers into one.
        c if c.is_control() => ' ',
        c => c,
    }
}

fn starts_number(character: char) -> bool {
    character.is_ascii_digit() || character == '.'
}

/// Whether the text is one number such as `-1.5` or `2e-30`.
fn is_number(text: &str) -> bool {
    let unsigned = text.trim().trim_start_matches(['+', '-']);
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let exponent = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
    !mantissa.is_empty()
        && mantissa.chars().all(starts_number)
        && !exponent.is_empty()
        && exponent.chars().all(|c| c.is_ascii_digit())
}

/// Where the character at `position` starts, or the end of the text.
fn byte_offset(text: &str, position: usize) -> usize {
    text.char_indices()
        .nth(position)
        .map_or(text.len(), |(offset, _)| offset)
}
