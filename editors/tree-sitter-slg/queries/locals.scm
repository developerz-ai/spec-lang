; Which names a declaration binds, so that a parameter keeps its colour where the body reads it. A name in a pattern is
; bound there or compared with what is in scope, which no parser can tell: it is left out.

[
  (declaration)
  (block)
  (arm)
  (lambda)
  (for_statement)
] @local.scope

(parameter name: (name) @local.definition.variable.parameter)
(lambda parameter: (identifier) @local.definition.variable.parameter)
(lambda parameter: (group (identifier) @local.definition.variable.parameter))
(let_statement name: (name) @local.definition.variable)
(for_statement name: (name) @local.definition.variable)

(identifier) @local.reference
