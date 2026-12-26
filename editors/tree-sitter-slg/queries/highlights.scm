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

; Names, by their case: CAP, Seat, then lower case by where it stands. An (identifier) is a value, a type or a pattern;
; a (name) declares, labels, selects or calls, so what `none` means elsewhere it does not mean there.
; A capital is one of Latin-1, `Élan`: Neovim reads these as patterns of Vim, which have no \p{Lu}. A type that begins with any
; other, `Čas` or `Дом`, has the colour of a name in lower case.

([(identifier) (name)] @constant
  (#match? @constant "^[A-Z][A-Z0-9_]+$"))

([(identifier) (name)] @type
  (#match? @type "^[A-ZÀ-ÖØ-Þ]")
  (#not-match? @type "^[A-Z][A-Z0-9_]+$"))

((identifier) @type.builtin
  (#any-of? @type.builtin "u8" "u16" "u32" "u64" "i8" "i16" "i32" "i64"))

((identifier) @constant.builtin
  (#any-of? @constant.builtin "true" "false" "none"))

((identifier) @variable.builtin
  (#any-of? @variable.builtin "it" "self" "_"))

; Declarations

(note "@" @attribute)
((note name: (path (name) @attribute))
  (#not-match? @attribute "^[A-ZÀ-ÖØ-Þ]"))

(visibility) @keyword.modifier
((declaration kind: (path (name) @keyword))
  (#not-match? @keyword "^[A-ZÀ-ÖØ-Þ]"))

; What a name is depends on its kind. A helper capture on the kind would take its colour away in Helix, so the kind is
; captured again under the name it already has.
((declaration
  kind: (path . (name) @keyword .)
  name: (name) @constant)
  (#eq? @keyword "const")
  (#not-match? @constant "^[A-ZÀ-ÖØ-Þ]"))

((declaration
  kind: (path . (name) @keyword .)
  name: (name) @function)
  (#not-any-of? @keyword "const" "state")
  (#not-match? @keyword "^[A-ZÀ-ÖØ-Þ]")
  (#not-match? @function "^[A-ZÀ-ÖØ-Þ]"))

((declaration
  kind: (path (name) (name))
  name: (name) @function)
  (#not-match? @function "^[A-ZÀ-ÖØ-Þ]"))

((parameter name: (name) @variable.parameter)
  (#not-match? @variable.parameter "^[A-ZÀ-ÖØ-Þ]"))

((named_argument name: (name) @variable.parameter)
  (#not-match? @variable.parameter "^[A-ZÀ-ÖØ-Þ]"))

((foreign_body language: (name) @module)
  (#not-match? @module "^[A-ZÀ-ÖØ-Þ]"))

((use_declaration path: (path (name) @module))
  (#not-match? @module "^[A-ZÀ-ÖØ-Þ]"))

; Expressions

((call function: (name) @type.builtin)
  (#any-of? @type.builtin "u8" "u16" "u32" "u64" "i8" "i16" "i32" "i64"))

((call function: (name) @function)
  (#not-match? @function "^[A-ZÀ-ÖØ-Þ]")
  (#not-any-of? @function "u8" "u16" "u32" "u64" "i8" "i16" "i32" "i64"))

((method_call name: (name) @function.method)
  (#not-match? @function.method "^[A-ZÀ-ÖØ-Þ]"))

((member name: (name) @property)
  (#not-match? @property "^[A-ZÀ-ÖØ-Þ]"))

(hole "?" @punctuation.special)
((hole name: (name) @label)
  (#not-match? @label "^[A-ZÀ-ÖØ-Þ]"))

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
