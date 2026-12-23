; What has checks of its own gets a button that runs them.

((declaration
  kind: (path . (name) @_kind .)
  name: (name) @run @check)
  (#any-of? @_kind "test" "law")
  (#set! tag slg-check))

((declaration
  (note name: (path . (name) @_note .))
  name: (name) @run @check)
  (#eq? @_note "cases")
  (#set! tag slg-check))
