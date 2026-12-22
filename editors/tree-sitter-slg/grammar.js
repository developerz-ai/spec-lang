/**
 * spec-lang for tree-sitter: the rules of docs/idea/25-grammar.md, level by level, so what parses there parses here.
 * A rule that starts with `_` is a level of the reference grammar that has no node of its own.
 *
 * Text differs on purpose: the reference takes a text as one token, this grammar opens it to find `{expr}` and escapes.
 */
/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

/** `[^\W\d²³](?:(?![²³])\w)*` where `\w` is Python's: letters, numbers and `_`. */
const NAME = "[\\p{L}\\p{N}_&&[^\\p{Nd}²³]][\\p{L}\\p{N}_&&[^²³]]*";

/**
 * A word that declares, labels, selects or calls. Any other is an `identifier`: only there do `none`, `it` and `true`
 * have a meaning of their own, and a rule may well be called `none`.
 * @param {any} $
 */
const named = ($) => alias($.identifier, $.name);

/** @param {RuleOrLiteral} rule */
const list = (rule) => seq(rule, repeat(seq(",", rule)), optional(","));

/** @param {RuleOrLiteral} rule */
const block = (rule) => seq("{", repeat(rule), "}");

/**
 * An operator between two operands.
 * @param {RuleOrLiteral} left
 * @param {RuleOrLiteral} operator
 * @param {RuleOrLiteral} right
 */
const infix = (left, operator, right) => seq(field("left", left), field("operator", operator), field("right", right));

export default grammar({
  name: "slg",

  word: ($) => $.identifier,

  extras: ($) => [/\s/, $.comment],

  supertypes: ($) => [$.statement],

  rules: {
    source_file: ($) => seq(repeat($.use_declaration), repeat($.declaration)),

    comment: () => token(seq("//", /[^\n]*/)),

    // Declarations

    use_declaration: ($) => seq("use", field("path", $.path), ";"),

    declaration: ($) =>
      seq(
        repeat($.note),
        optional($.visibility),
        field("kind", $.path),
        field("name", named($)),
        optional($.generics),
        optional($.parameters),
        optional(field("result", $.result)),
        $._tail,
      ),

    visibility: () => "pub",

    note: ($) => seq("@", field("name", $.path), optional($.arguments)),

    generics: ($) => seq("[", list($.parameter), "]"),

    parameters: ($) => seq("(", optional(list($.parameter)), ")"),

    parameter: ($) =>
      seq(
        repeat($.note),
        field("name", named($)),
        optional(seq(":", field("type", $._expr))),
        optional(seq("=", field("default", $._expr))),
      ),

    result: ($) => seq(choice(":", $._arrow), $._wexpr),

    _tail: ($) => choice(";", field("members", $.members), seq("=", field("body", $._body))),

    members: ($) => block($.declaration),

    _body: ($) => choice($._value, $.machine_body, $.foreign_body),

    machine_body: ($) => seq("machine", $.block),

    foreign_body: ($) => seq("foreign", field("language", named($)), field("symbol", $.text), ";"),

    _value: ($) => choice(seq($._expr, ";"), $.block, $.match),

    // Statements

    block: ($) => block($.statement),

    statement: ($) =>
      choice(
        $.let_statement,
        $.assignment,
        $.expression_statement,
        $.return_statement,
        $.assert_statement,
        $.for_statement,
        $.while_statement,
        $.if_statement,
        $.match,
      ),

    let_statement: ($) =>
      seq(choice("let", "var"), field("name", named($)), optional(seq(":", field("type", $._wexpr))), "=", field("value", $._value)),

    assignment: ($) => seq(field("place", $._expr), "=", field("value", $._value)),

    expression_statement: ($) => seq($._expr, ";"),

    return_statement: ($) => seq("return", choice($._value, ";")),

    assert_statement: ($) => seq("assert", $._expr, ";"),

    for_statement: ($) => seq("for", field("name", named($)), $._in, field("over", $._expr), field("body", $.block)),

    while_statement: ($) => seq("while", field("condition", $._expr), field("body", $.block)),

    if_statement: ($) =>
      seq("if", field("condition", $._expr), field("then", $.block), optional(seq("else", field("else", choice($.if_statement, $.block))))),

    match: ($) => seq("match", field("value", $._expr), field("arms", $.arms)),

    arms: ($) => block($.arm),

    arm: ($) => seq(field("pattern", $._bar), "=>", field("value", $._value)),

    // Expressions, loosest first

    _expr: ($) => choice($._edge, $.lambda),
    lambda: ($) => seq(field("parameter", $._edge), "=>", field("body", choice($._expr, $.block))),

    _edge: ($) => choice($._alt, $.arrow),
    arrow: ($) => infix($._edge, $._arrow, $._alt),

    _alt: ($) => choice($._wexpr, $.else_expression, $.fail_expression, $.if_expression),
    else_expression: ($) => infix($._alt, "else", $._last),

    _last: ($) => choice($._wexpr, $.fail_expression, $.if_expression),
    fail_expression: ($) => seq("fail", field("error", $._wexpr)),
    if_expression: ($) => seq("if", field("condition", $._wexpr), "then", field("then", $._wexpr), "else", field("else", $._last)),

    _wexpr: ($) => choice($._imp, $.where_expression),
    where_expression: ($) => infix($._wexpr, "where", $._imp),

    _imp: ($) => choice($._or, alias($._implies, $.binary_expression)),
    _implies: ($) => infix($._or, choice("implies", "⇒"), $._imp),

    _or: ($) => choice($._and, alias($._either, $.binary_expression)),
    _either: ($) => infix($._or, choice("or", "∨"), $._and),

    _and: ($) => choice($._not, alias($._both, $.binary_expression)),
    _both: ($) => infix($._and, choice("and", "∧"), $._not),

    _not: ($) => choice($._cmp, alias($._negation, $.unary_expression)),
    _negation: ($) => seq(field("operator", choice("not", "¬")), field("operand", $._not)),

    // `a <= b <= c` is one comparison of three
    _cmp: ($) => choice($._bar, $.comparison),
    comparison: ($) => seq($._bar, repeat1(seq(field("operator", choice($._compare, $._in)), $._bar))),

    _bar: ($) => choice($._bits, $.union),
    union: ($) => infix($._bar, "|", $._bits),

    _bits: ($) => choice($._range, alias($._bitwise, $.binary_expression)),
    _bitwise: ($) => infix($._range, choice("band", "bor", "bxor", "shl", "shr"), $._range),

    _range: ($) => choice($._sum, $.range),
    range: ($) => infix($._sum, choice("..=", "..<", "±"), $._sum),

    _sum: ($) => choice($._product, alias($._addition, $.binary_expression)),
    _addition: ($) => infix($._sum, choice("+", "-"), $._product),

    _product: ($) => choice($._unary, alias($._multiplication, $.binary_expression)),
    _multiplication: ($) => infix($._product, choice("*", "/", "×", "÷", "mod"), $._unary),

    _unary: ($) => choice($._power, $.unary_expression, $.ownership),
    unary_expression: ($) => seq(field("operator", choice("+", "-")), field("operand", $._unary)),
    ownership: ($) => seq(field("operator", choice("own", "ref", "mut")), field("operand", $._unary)),

    _power: ($) => choice($._postfix, alias($._raise, $.binary_expression), $.superscript),
    _raise: ($) => infix($._postfix, "^", $._unary),
    superscript: ($) => seq($._postfix, field("operator", choice("²", "³"))),

    _postfix: ($) => choice($._atom, $.member, $.method_call, $.call, $.index),
    member: ($) => seq(field("of", $._postfix), ".", field("name", named($))),
    // The same words as a call of a member; told apart so a query needs no order among its patterns
    method_call: ($) => prec(1, seq(field("of", $._postfix), ".", field("name", named($)), $.arguments)),
    call: ($) => choice(prec(1, seq(field("function", named($)), $.arguments)), seq(field("function", $._postfix), $.arguments)),
    index: ($) => seq(field("of", $._postfix), "[", list($._argument), "]"),

    arguments: ($) => seq("(", optional(list($._argument)), ")"),
    _argument: ($) => choice($._expr, $.named_argument),
    named_argument: ($) => seq(field("name", named($)), ":", field("value", $._expr)),

    _atom: ($) => choice($.identifier, $.number, $.text, $.hole, $.group, $.list),
    hole: ($) => seq("?", field("name", named($))),
    group: ($) => seq("(", optional(list($._argument)), ")"),
    list: ($) => seq("[", optional(list($._argument)), "]"),

    path: ($) => seq(named($), repeat(seq(".", named($)))),

    // Tokens

    _arrow: () => choice("->", "→"),
    _in: () => choice("in", "∈"),
    _compare: () => choice("==", "!=", "<=", ">=", "<", ">", "≠", "≤", "≥"),

    number: ($) => choice(/0x[0-9a-fA-F_]+/, seq(/[0-9][0-9_]*(\.[0-9]+)?(e-?[0-9]+)?/, optional($.unit))),
    unit: () => token.immediate(/[°µμ]?[A-Za-z][A-Za-z0-9]*|%/),

    text: ($) =>
      choice(
        seq('"', repeat(choice(alias($._chars, $.text_content), $.escape, $.interpolation)), token.immediate('"')),
        // A pattern keeps its escapes, so an editor can hand all of it to its grammar for regular expressions
        seq(field("prefix", alias('re"', $.text_prefix)), optional(alias($._pattern, $.text_content)), token.immediate('"')),
        seq(field("prefix", $.text_prefix), repeat(choice(alias($._raw_chars, $.text_content), $.escape)), token.immediate('"')),
      ),
    // A prefix and its quote are one token: `re"x"` is a text, `re "x"` is not
    text_prefix: () => /[a-z]+"/,
    _chars: () => token.immediate(prec(1, /[^"\\{\n]+/)),
    _raw_chars: () => token.immediate(prec(1, /[^"\\\n]+/)),
    _pattern: () => token.immediate(prec(1, /([^"\\\n]|\\[^\n])+/)),
    escape: () => token.immediate(/\\(u\{[0-9a-fA-F]+\}|[^\n])/),
    interpolation: ($) => seq(token.immediate("{"), $._expr, "}"),

    identifier: () => new RustRegex(NAME),
  },
});
