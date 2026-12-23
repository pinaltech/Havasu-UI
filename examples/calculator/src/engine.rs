//! Arithmetic, without any interface.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operator {
    pub fn sign(self) -> char {
        match self {
            Self::Add => '+',
            Self::Subtract => '−',
            Self::Multiply => '×',
            Self::Divide => '÷',
        }
    }

    fn binds_tightly(self) -> bool {
        matches!(self, Self::Multiply | Self::Divide)
    }

    fn apply(self, left: f64, right: f64) -> f64 {
        match self {
            Self::Add => left + right,
            Self::Subtract => left - right,
            Self::Multiply => left * right,
            Self::Divide => left / right,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Point,
    Operator(Operator),
    Negate,
    Percent,
    Equals,
    Delete,
    Clear,
}

/// A sum being typed, such as `8×5+`, or the result of one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calculator {
    /// The numbers and operators before the one being typed.
    terms: Vec<(String, Operator)>,
    /// The number being typed. Empty right after an operator.
    entry: String,
    /// The calculation `entry` is the result of.
    finished: Option<String>,
}

impl Calculator {
    /// More digits than this can't be told apart by the numbers used here.
    const MAX_DIGITS: usize = 15;

    pub fn press(&mut self, key: Key) {
        match key {
            Key::Digit(digit) => self.push(char::from(b'0' + digit)),
            Key::Point => self.push('.'),
            Key::Operator(operator) => self.push_operator(operator),
            Key::Negate => self.negate(),
            Key::Percent => self.percent(),
            Key::Equals => self.finish(),
            Key::Delete => self.delete(),
            Key::Clear => *self = Self::default(),
        }
    }

    /// Whether there is anything to clear.
    pub fn is_clear(&self) -> bool {
        *self == Self::default()
    }

    pub fn display(&self) -> String {
        let mut text = String::new();
        for (number, operator) in &self.terms {
            text.push_str(&group_thousands(number));
            text.push(operator.sign());
        }
        if self.entry.is_empty() && self.terms.is_empty() {
            text.push('0');
        } else {
            text.push_str(&group_thousands(&self.entry));
        }
        text
    }

    /// The calculation the display shows the result of.
    pub fn history(&self) -> Option<&str> {
        self.finished.as_deref()
    }

    fn push(&mut self, character: char) {
        // Typing after a result starts over.
        if self.finished.take().is_some() || self.entry.parse::<f64>().is_ok_and(|n| !n.is_finite())
        {
            self.entry.clear();
        }
        let digits = self.entry.chars().filter(char::is_ascii_digit).count();
        match character {
            '.' if self.entry.contains('.') => return,
            '.' if digits == 0 => self.entry.push('0'),
            '0'..='9' if digits >= Self::MAX_DIGITS => return,
            '0'..='9' if self.entry == "0" => self.entry.clear(),
            '0'..='9' if self.entry == "-0" => self.entry.truncate(1),
            _ => {}
        }
        self.entry.push(character);
    }

    fn push_operator(&mut self, operator: Operator) {
        self.finished = None;
        if self.entry.is_empty() {
            if let Some((_, last)) = self.terms.last_mut() {
                *last = operator;
                return;
            }
            self.entry.push('0');
        }
        self.terms.push((std::mem::take(&mut self.entry), operator));
    }

    fn negate(&mut self) {
        self.finished = None;
        if self.entry.is_empty() {
            self.entry.push('0');
        }
        self.entry = match self.entry.strip_prefix('-') {
            Some(positive) => positive.to_owned(),
            None => format!("-{}", self.entry),
        };
    }

    fn percent(&mut self) {
        if let Ok(number) = self.entry.parse::<f64>() {
            self.finished = None;
            self.entry = format_number(number / 100.);
        }
    }

    fn delete(&mut self) {
        if self.finished.take().is_some() {
            self.entry.clear();
        } else if self.entry.pop().is_none() {
            if let Some((number, _)) = self.terms.pop() {
                self.entry = number;
            }
        } else if self.entry == "-" || self.entry.parse::<f64>().is_err() {
            // What is left of "-5", or of an error.
            self.entry.clear();
        }
    }

    fn finish(&mut self) {
        if self.terms.is_empty() {
            return;
        }
        if self.entry.is_empty() {
            // Ignore an operator with nothing after it.
            if let Some((number, _)) = self.terms.pop() {
                self.entry = number;
            }
        }
        let calculation = self.display();
        self.entry = format_number(self.evaluate());
        self.terms.clear();
        self.finished = Some(calculation);
    }

    /// Multiplies and divides first, and then adds and subtracts, each from left to right.
    fn evaluate(&self) -> f64 {
        let parse = |number: &str| number.parse::<f64>().unwrap_or(f64::NAN);
        let mut sum: Option<(f64, Operator)> = None;
        let mut product: Option<(f64, Operator)> = None;
        for (number, operator) in &self.terms {
            let number = parse(number);
            let value = product
                .take()
                .map_or(number, |(left, by)| by.apply(left, number));
            if operator.binds_tightly() {
                product = Some((value, *operator));
            } else {
                let total = sum.map_or(value, |(left, by)| by.apply(left, value));
                sum = Some((total, *operator));
            }
        }
        let last = parse(&self.entry);
        let value = product.map_or(last, |(left, by)| by.apply(left, last));
        sum.map_or(value, |(left, by)| by.apply(left, value))
    }
}

fn format_number(number: f64) -> String {
    if !number.is_finite() {
        return "Undefined".to_owned();
    }
    // Rounding hides that 0.1 + 0.2 isn't quite 0.3.
    let rounded: f64 = format!("{number:.11e}").parse().unwrap_or(number);
    if rounded == 0. {
        "0".to_owned()
    } else if (1e-9..1e15).contains(&rounded.abs()) {
        format!("{rounded}")
    } else {
        format!("{rounded:e}")
    }
}

fn group_thousands(number: &str) -> String {
    let (sign, digits) = match number.strip_prefix('-') {
        Some(digits) => ("−", digits),
        None => ("", number),
    };
    let end = digits
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(digits.len());
    let (whole, rest) = digits.split_at(end);
    let mut text = sign.to_owned();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses the key for each character. `<` deletes, `n` negates.
    fn calculate(keys: &str) -> Calculator {
        let mut calculator = Calculator::default();
        for key in keys.chars() {
            calculator.press(match key {
                '0'..='9' => Key::Digit(key as u8 - b'0'),
                '.' => Key::Point,
                '+' => Key::Operator(Operator::Add),
                '-' => Key::Operator(Operator::Subtract),
                '*' => Key::Operator(Operator::Multiply),
                '/' => Key::Operator(Operator::Divide),
                'n' => Key::Negate,
                '%' => Key::Percent,
                '=' => Key::Equals,
                '<' => Key::Delete,
                'c' => Key::Clear,
                _ => panic!("there is no key {key}"),
            });
        }
        calculator
    }

    #[test]
    fn shows_what_was_typed_and_calculates() {
        for (keys, display) in [
            ("", "0"),
            ("007", "7"),
            ("8*5", "8×5"),
            ("8*5=", "40"),
            ("2+3*4=", "14"),
            ("2*3+4*5-6/3=", "24"),
            ("10-4-3=", "3"),
            (".1+.2=", "0.3"),
            ("1..5", "1.5"),
            ("1234567.891", "1,234,567.891"),
            ("5n", "−5"),
            ("5nn", "5"),
            ("n5", "−5"),
            ("50%", "0.5"),
            ("1/3=", "0.333333333333"),
            ("1/0=", "Undefined"),
            ("1/0=7", "7"),
            ("5+*3=", "15"),
            ("5+=", "5"),
            ("8*5=2", "2"),
            ("8*5=+2=", "42"),
            ("999999999999999*10=", "1e16"),
        ] {
            assert_eq!(calculate(keys).display(), display, "after {keys:?}");
        }
    }

    #[test]
    fn deletes_backwards_through_everything() {
        for (keys, display) in [
            ("12<", "1"),
            ("12<<<", "0"),
            ("5+3<", "5+"),
            ("5+3<<", "5"),
            ("5n<", "0"),
            ("8*5=<", "0"),
        ] {
            assert_eq!(calculate(keys).display(), display, "after {keys:?}");
        }
    }

    #[test]
    fn remembers_the_calculation_until_the_next_key() {
        assert_eq!(calculate("8*5=").history(), Some("8×5"));
        assert_eq!(calculate("8*5=1").history(), None);
        assert!(calculate("8*5=c").is_clear());
    }
}
