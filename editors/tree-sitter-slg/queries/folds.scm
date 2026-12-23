; What opens a bracket folds, and so does a declaration whose body is an expression on the lines below it.

[
  (block)
  (members)
  (arms)
  (parameters)
  (arguments)
  (group)
  (list)
  (declaration)
] @fold

; Lines that belong together: the names a file uses, a comment of several lines
(use_declaration)+ @fold
(comment)+ @fold
