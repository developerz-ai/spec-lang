; TODO and FIXME, where the editor has a grammar for comments
((comment) @injection.content
  (#set! injection.language "comment"))

((text
  prefix: (text_prefix) @_prefix
  (text_content) @injection.content)
  (#eq? @_prefix "re\"")
  (#set! injection.language "regex"))
