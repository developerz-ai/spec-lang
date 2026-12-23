; Every node gets one name at most, so it does not matter whether an editor prefers the first pattern or the last.
; Names with a dot fall back to what stands before it: a theme that has no keyword.repeat uses keyword.
; A name in lower case that nothing here captures is a variable, and keeps the colour of plain text.

(comment) @comment

; Texts

(text "\"" @string)
(text_prefix) @string.special
(text_content) @string
(escape) @string.escape
(interpolation ["{" "}"] @punctuation.special)

(number) @constant.numeric

; Names, by their case: CAP, Seat, then lower case by where it stands

((identifier) @constant
  (#match? @constant "^[A-Z][A-Z0-9_]+$"))

((identifier) @type
  (#match? @type "^[A-Z]")
  (#not-match? @type "^[A-Z][A-Z0-9_]+$"))

((identifier) @type.builtin
  (#any-of? @type.builtin "u8" "u16" "u32" "u64" "i8" "i16" "i32" "i64"))

((identifier) @constant.builtin
  (#any-of? @constant.builtin "true" "false" "none"))

((identifier) @variable.builtin
  (#any-of? @variable.builtin "it" "self" "_"))

; Declarations

(note "@" @attribute)
(note name: (path (identifier) @attribute))

(visibility) @keyword.modifier
(declaration kind: (path (identifier) @keyword))

; What a name is depends on its kind. A helper capture on the kind would take its colour away in Helix, so the kind is
; captured again under the name it already has.
((declaration
  kind: (path . (identifier) @keyword .)
  name: (identifier) @constant)
  (#eq? @keyword "const")
  (#not-match? @constant "^[A-Z]"))

((declaration
  kind: (path . (identifier) @keyword .)
  name: (identifier) @function)
  (#not-any-of? @keyword "const" "state")
  (#not-match? @function "^[A-Z]"))

((declaration
  kind: (path (identifier) (identifier))
  name: (identifier) @function)
  (#not-match? @function "^[A-Z]"))

((parameter name: (identifier) @variable.parameter)
  (#not-match? @variable.parameter "^[A-Z]"))

((named_argument name: (identifier) @variable.parameter)
  (#not-match? @variable.parameter "^[A-Z]"))

(foreign_body language: (identifier) @module)

((use_declaration path: (path (identifier) @module))
  (#not-match? @module "^[A-Z]"))

; Expressions

((call function: (identifier) @function)
  (#not-match? @function "^[A-Z]")
  (#not-any-of? @function "u8" "u16" "u32" "u64" "i8" "i16" "i32" "i64"))

((method_call name: (identifier) @function.method)
  (#not-match? @function.method "^[A-Z]"))

((member name: (identifier) @property)
  (#not-match? @property "^[A-Z]"))

(hole "?" @punctuation.special)
(hole name: (identifier) @label)

; Words

["use"] @keyword.import
["machine" "foreign" "let" "var" "where" "assert"] @keyword
["own" "ref" "mut"] @keyword.modifier
["if" "then" "else" "match"] @keyword.conditional
["for" "while"] @keyword.repeat
["return" "fail"] @keyword.return
["and" "or" "not" "implies" "in" "mod" "band" "bor" "bxor" "shl" "shr"] @keyword.operator

; Signs

[
  "=" "=>" "->" "→" "|"
  "==" "!=" "<=" ">=" "<" ">" "≠" "≤" "≥" "∈"
  "∧" "∨" "¬" "⇒"
  "+" "-" "*" "/" "×" "÷" "±" "^" "²" "³"
  "..=" "..<"
] @operator

(arguments ["(" ")"] @punctuation.bracket)
(parameters ["(" ")"] @punctuation.bracket)
(group ["(" ")"] @punctuation.bracket)
(index ["[" "]"] @punctuation.bracket)
(list ["[" "]"] @punctuation.bracket)
(generics ["[" "]"] @punctuation.bracket)
(block ["{" "}"] @punctuation.bracket)
(members ["{" "}"] @punctuation.bracket)
(arms ["{" "}"] @punctuation.bracket)

["," ";" ":" "."] @punctuation.delimiter
