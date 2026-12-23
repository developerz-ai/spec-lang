; Where a new line goes in: behind an open bracket, and below the `=` of a declaration.

[
  (block)
  (members)
  (arms)
  (parameters)
  (generics)
  (arguments)
  (group)
  (list)
  (index)
] @indent

(_ ["}" ")" "]"] @outdent)

; A declaration that begins on the line of its `=`: everything below that line is inside.
((declaration "=" @equals) @indent
  (#same-line? @indent @equals))

; One that begins with its notes: the body alone, where it is below the `=`.
((declaration
  "=" @equals
  body: [
    (binary_expression)
    (call)
    (comparison)
    (else_expression)
    (identifier)
    (if_expression)
    (index)
    (lambda)
    (member)
    (method_call)
    (range)
    (unary_expression)
    (union)
    (where_expression)
  ] @indent) @whole
  (#not-same-line? @whole @equals)
  (#not-same-line? @equals @indent)
  (#set! "scope" "all"))
