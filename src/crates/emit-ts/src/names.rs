//! What TypeScript asks of a name and of a literal: the words a name may not be, how a text stands in quotes, how one
//! file names another.

use spec_lang_emit::{marks, names};
use spec_lang_ir::num::F64;
use spec_lang_lir::LTy;

/// `next_no` as `nextNo`, never a word of the language.
pub fn camel(name: &str) -> String {
    names::unreserved(started(names::camel(name)), RESERVED)
}

/// `task_no` as `TaskNo`, never a word of the language.
pub fn pascal(name: &str) -> String {
    names::unreserved(started(names::pascal(name)), RESERVED)
}

/// `_1` and `__` are names in spec-lang; without their underscores they are none in TypeScript.
fn started(name: String) -> String {
    if name.starts_with(char::is_alphabetic) { name } else { format!("x{name}") }
}

/// Words TypeScript reserves, and the global names: code that shadows one reads as if it used the global.
const RESERVED: &[&str] = &[
    "arguments",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "as",
    "any",
    "boolean",
    "number",
    "string",
    "symbol",
    "never",
    "unknown",
    "object",
    "bigint",
    "type",
    "of",
    // Before a `(` it begins a function, and before a `:` in a class a member.
    "async",
    "AggregateError",
    "Array",
    "ArrayBuffer",
    "Atomics",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "Boolean",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float32Array",
    "Float64Array",
    "Function",
    "Infinity",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "Intl",
    "JSON",
    "Map",
    "Math",
    "NaN",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "constructor",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "globalThis",
    "hasOwnProperty",
    "isFinite",
    "isNaN",
    "isPrototypeOf",
    "parseFloat",
    "parseInt",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "unescape",
    "valueOf",
];

/// A string literal, in the quotes the project's formatter gives it: double, unless the text holds more double quotes
/// than single ones.
pub fn string_literal(s: &str) -> String {
    let count = |q| s.chars().filter(|c| *c == q).count();
    let quote = if count('"') > count('\'') { '\'' } else { '"' };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(quote);
    for c in s.chars() {
        if c == quote {
            out.push('\\');
        }
        escaped(c, &mut out);
    }
    out.push(quote);
    out
}

/// Text inside a template literal: a backquote, a backslash and `${` escaped.
pub fn template_part(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '`' || c == '$' && chars.peek() == Some(&'{') {
            out.push('\\');
        }
        escaped(c, &mut out);
    }
    out
}

/// A character of a literal: a backslash, a control character, a line break of JavaScript's and a mark's character as
/// an escape, any other as it is.
fn escaped(c: char, out: &mut String) {
    match c {
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\t' => out.push_str("\\t"),
        '\r' => out.push_str("\\r"),
        '\0'..='\u{1f}' | '\u{7f}' | '\u{2028}' | '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
        c if marks::is_mark(c) => out.push_str(&format!("\\u{:04x}", c as u32)),
        c => out.push(c),
    }
}

/// A `bigint` literal. Nanoseconds are read in groups of three digits: `600_000_000_000n`.
pub fn int_literal(n: i128, ty: &LTy) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-" } else { "" });
    for (i, digit) in digits.chars().enumerate() {
        if *ty == LTy::Time && i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('_');
        }
        out.push(digit);
    }
    out + "n"
}

/// A `number` literal: the shortest digits that read back.
pub fn float_literal(x: F64) -> String {
    match x.get() {
        x if x.is_nan() => "Number.NaN".into(),
        x if x.is_infinite() => if x > 0.0 { "Number.POSITIVE_INFINITY" } else { "Number.NEGATIVE_INFINITY" }.into(),
        _ => x.to_string().trim_end_matches(".0").to_string(),
    }
}

/// The path from the directory of `from` to `to`, both relative to the project root, as an import specifier.
pub fn relative(from: &str, to: &str) -> String {
    let dir: Vec<&str> = from.split('/').collect();
    let dir = &dir[..dir.len().saturating_sub(1)];
    let to: Vec<&str> = to.split('/').collect();
    let common = dir.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let up = if common == dir.len() { "./".to_string() } else { "../".repeat(dir.len() - common) };
    up + &to[common..].join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_of_the_language_is_no_name() {
        assert_eq!(["next_no", "new", "class", "async"].map(camel), ["nextNo", "new_", "class_", "async_"]);
        assert_eq!(["task_no", "map", "World"].map(pascal), ["TaskNo", "Map_", "World"]);
        assert_eq!(["_1", "__", "_a"].map(camel), ["x1", "x", "a"]);
        assert_eq!(["value_of", "to_string", "is_nan"].map(camel), ["valueOf_", "toString_", "isNan"]);
    }

    #[test]
    fn a_text_takes_the_quotes_that_need_fewer_escapes() {
        assert_eq!(string_literal("it's"), "\"it's\"");
        assert_eq!(string_literal("say \"no\""), "'say \"no\"'");
        assert_eq!(string_literal("\"'"), "\"\\\"'\"");
        assert_eq!(string_literal("a\\\n\u{2028}"), "\"a\\\\\\n\\u2028\"");
    }

    #[test]
    fn a_literal_holds_no_character_of_a_mark() {
        assert_eq!(string_literal("\u{E000}"), "\"\\ue000\"");
        assert_eq!(template_part("\u{E002}"), "\\ue002");
    }

    #[test]
    fn a_template_keeps_a_text_from_opening_a_hole() {
        assert_eq!(template_part("a${b}` $5"), "a\\${b}\\` $5");
    }

    #[test]
    fn a_path_is_said_from_the_file_that_imports_it() {
        assert_eq!(relative("src/todo/board.ts", "src/runtime/index.ts"), "../runtime/index.ts");
        assert_eq!(relative("src/sums.ts", "src/runtime/index.ts"), "./runtime/index.ts");
        assert_eq!(relative("test/run.ts", "src/machine.ts"), "../src/machine.ts");
    }
}
