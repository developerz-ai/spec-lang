//! An operation as source writes it: text with places for other terms, and how tightly each place binds.

/// How tightly a text binds, in the order of the grammar's levels (`crates/syntax/src/parser/expr.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// `x else y`, `if c then a else b`: what stands alone, as an argument or a body.
    Any,
    /// Everything that is no `else` and no `if`.
    Implies,
    Or,
    And,
    Not,
    Compare,
    Bar,
    Sum,
    Product,
    Unary,
    /// `x.f`, `f(x)`.
    Post,
    Atom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    /// The term with this number, in brackets where it binds less tightly than this.
    Slot(usize, Level),
    /// An argument by the name of its parameter: `until: t`. One that is called so itself needs no name.
    Named(String, usize),
}

/// `{0} + {1}` as parts, and how tightly the whole binds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    parts: Vec<Part>,
    level: Level,
}

/// A piece of source, and how tightly it binds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Written {
    pub text: String,
    pub level: Level,
}

impl Written {
    /// A name, or what binds as one.
    pub fn word(text: &str) -> Written {
        Written { text: text.to_string(), level: Level::Atom }
    }
}

impl Form {
    /// Text without a place.
    pub fn word(text: impl Into<String>, level: Level) -> Form {
        Form { parts: vec![Part::Text(text.into())], level }
    }

    /// `head(a, second: b)`: the arguments behind the first have the names of their parameters.
    pub fn call(head: &str, params: &[&str]) -> Form {
        let mut parts = vec![Part::Text(format!("{head}("))];
        for (i, name) in params.iter().enumerate() {
            if i == 0 {
                parts.push(Part::Slot(0, Level::Any));
            } else {
                parts.extend([Part::Text(", ".into()), Part::Named((*name).to_string(), i)]);
            }
        }
        parts.push(Part::Text(")".into()));
        Form { parts, level: Level::Post }
    }

    /// `{0}.name(b, third: c)`: a member of the first term, called with the others.
    pub fn member(name: &str, params: &[&str]) -> Form {
        let Form { parts, level } = Form::call(&format!(".{name}"), params);
        let moved = parts.into_iter().map(|part| match part {
            Part::Slot(i, least) => Part::Slot(i + 1, least),
            Part::Named(name, i) => Part::Named(name, i + 1),
            text => text,
        });
        Form { parts: [Part::Slot(0, Level::Post)].into_iter().chain(moved).collect(), level }
    }

    /// `pattern` has `{0}` where the first term stands; `slots` say how tightly each has to bind there.
    pub fn of(pattern: &str, slots: &[Level], level: Level) -> Form {
        let mut parts = Vec::new();
        let mut rest = pattern;
        while let Some(open) = rest.find('{') {
            let number = rest[open + 1..].split('}').next().unwrap_or_default();
            let Ok(slot) = number.parse::<usize>() else { break };
            if open > 0 {
                parts.push(Part::Text(rest[..open].to_string()));
            }
            parts.push(Part::Slot(slot, slots.get(slot).copied().unwrap_or(Level::Any)));
            rest = &rest[open + number.len() + 2..];
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_string()));
        }
        Form { parts, level }
    }

    /// `{0} op {1}`, a chain to the left.
    pub fn infix(op: &str, level: Level, right: Level) -> Form {
        Form::of(&format!("{{0}} {op} {{1}}"), &[level, right], level)
    }

    /// The same text, binding as tightly as this.
    pub fn at(self, level: Level) -> Form {
        Form { level, ..self }
    }

    /// With these terms in its places.
    pub fn with(&self, terms: &[Written]) -> Written {
        let mut text = String::new();
        for part in &self.parts {
            match part {
                Part::Text(t) => text += t,
                Part::Slot(i, least) => match terms.get(*i) {
                    Some(t) if t.level < *least => text += &format!("({})", t.text),
                    Some(t) => text += &t.text,
                    None => {}
                },
                Part::Named(name, i) => match terms.get(*i) {
                    Some(t) if t.text == *name => text += name,
                    Some(t) => text += &format!("{name}: {}", t.text),
                    None => {}
                },
            }
        }
        Written { text, level: self.level }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackets_stand_where_the_grammar_needs_them() {
        let word = |t: &str| Form::word(t, Level::Atom).with(&[]);
        let sum = Form::infix("+", Level::Sum, Level::Product);
        let product = Form::infix("*", Level::Product, Level::Unary);
        let or_else = Form::of("{0} else {1}", &[Level::Implies, Level::Post], Level::Any);
        let ab = sum.with(&[word("a"), word("b")]);
        assert_eq!(product.with(&[ab.clone(), word("c")]).text, "(a + b) * c");
        assert_eq!(sum.with(&[product.with(&[word("c"), word("d")]), ab.clone()]).text, "c * d + (a + b)");
        assert_eq!(sum.with(&[ab.clone(), word("c")]).text, "a + b + c");
        assert_eq!(sum.with(&[or_else.with(&[word("m[k]"), word("0")]), word("1")]).text, "(m[k] else 0) + 1");
        assert_eq!(or_else.with(&[ab.clone(), ab.clone()]).text, "a + b else (a + b)");
        let held = Form::call("Held", &["by", "until"]);
        assert_eq!(held.with(&[word("ana"), ab.clone()]).text, "Held(ana, until: a + b)");
        assert_eq!(held.with(&[word("ana"), word("until")]).text, "Held(ana, until)");
        assert_eq!(
            Form::member("clamp", &["lo", "hi"]).with(&[ab, word("x"), word("y")]).text,
            "(a + b).clamp(x, hi: y)"
        );
    }
}
