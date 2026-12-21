//! Printed code with how tightly it binds, so an operand gets parentheses exactly when it needs them.

/// What never needs parentheses: a name, a literal, a call.
pub const ATOM: u8 = u8::MAX;

/// A printed expression. Each printer has its language's levels as constants, loosest first, below [`ATOM`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text {
    pub s: String,
    pub prec: u8,
}

impl Text {
    pub fn new(s: impl Into<String>, prec: u8) -> Text {
        Text { s: s.into(), prec }
    }

    pub fn atom(s: impl Into<String>) -> Text {
        Text::new(s, ATOM)
    }

    /// The text where an operand must bind at least as tightly as `min`: in parentheses when it does not.
    pub fn at(&self, min: u8) -> String {
        if self.prec < min { format!("({})", self.s) } else { self.s.clone() }
    }
}

/// Every line two spaces deeper; an empty line stays empty.
pub fn indent(text: &str) -> String {
    let deeper = |l: &str| if l.is_empty() { String::new() } else { format!("  {l}") };
    text.split('\n').map(deeper).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operand_gets_parentheses_when_it_binds_looser() {
        let (add, mul) = (11, 12);
        let sum = Text::new("a + b", add);
        assert_eq!((sum.at(mul).as_str(), sum.at(add).as_str()), ("(a + b)", "a + b"));
        assert_eq!(Text::atom("f(x)").at(ATOM), "f(x)");
    }

    #[test]
    fn an_empty_line_is_not_indented() {
        assert_eq!(indent("a\n\n  b"), "  a\n\n    b");
    }
}
