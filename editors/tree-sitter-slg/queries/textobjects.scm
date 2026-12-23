; Whole declarations, their bodies, parameters and comments, each under the names of the editors that read this file:
; `around` and `inside` for Helix and Zed, `outer` and `inner` for nvim-treesitter-textobjects.

((declaration
  kind: (path . (name) @_kind .)
  body: (_)? @class.inside @class.inner) @class.around @class.outer
  (#eq? @_kind "type"))

((declaration
  kind: (path . (name) @_kind .)
  body: (_) @function.inside @function.inner) @function.around @function.outer
  (#not-any-of? @_kind "type" "const" "state"))

((declaration
  kind: (path . (name) @_kind .)
  body: (_) @test.inside @test.inner) @test.around @test.outer
  (#any-of? @_kind "test" "law"))

; A parameter is around with the comma behind it.
(parameters
  (parameter) @parameter.inside @parameter.inner @parameter.around @parameter.outer
  .
  ","? @parameter.around @parameter.outer)

(arguments
  (_) @parameter.inside @parameter.inner @parameter.around @parameter.outer
  .
  ","? @parameter.around @parameter.outer)

(arm
  value: (_) @entry.inside) @entry.around

(comment) @comment.inside @comment.inner
(comment)+ @comment.around @comment.outer
