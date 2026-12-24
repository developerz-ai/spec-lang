-- What a .slg buffer has: comments, indentation, colours and folds where the parser is built, and the language server
-- where `spec-lang` is on the PATH.

vim.bo.commentstring = "// %s"
vim.bo.comments = "://"
vim.bo.expandtab = true
vim.bo.shiftwidth = 2
vim.bo.softtabstop = 2
vim.bo.indentexpr = "v:lua.require'spec-lang'.indent(v:lnum)"
vim.bo.indentkeys = "0{,0},0),0],!^F,o,O"
vim.b.undo_ftplugin = "setlocal commentstring< comments< expandtab< shiftwidth< softtabstop< indentexpr< indentkeys<"

if pcall(vim.treesitter.start) then
  vim.wo.foldmethod = "expr"
  vim.wo.foldexpr = "v:lua.vim.treesitter.foldexpr()"
  -- Everything is open to begin with.
  vim.wo.foldlevel = 99
end

if vim.fn.executable("spec-lang") == 1 then
  require("spec-lang").attach(0)
end
