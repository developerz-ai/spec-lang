-- The language server for a buffer, and the indentation of a line.
local M = {}

--- The project of a file: the nearest directory with a lock file, else the repository.
local function root(file)
  local found = vim.fs.find("spec-lang.lock", { upward = true, path = vim.fs.dirname(file) })[1]
    or vim.fs.find(".git", { upward = true, path = vim.fs.dirname(file) })[1]
  return vim.fs.dirname(found or file)
end

--- The lines above the checks are asked for again when the text rests.
local function on_attach(_, buffer)
  vim.api.nvim_create_autocmd({ "BufEnter", "CursorHold", "InsertLeave" }, {
    buffer = buffer,
    group = vim.api.nvim_create_augroup("spec-lang-" .. buffer, {}),
    callback = function()
      vim.lsp.codelens.refresh({ bufnr = buffer })
    end,
  })
end

function M.attach(buffer)
  local file = vim.api.nvim_buf_get_name(buffer)
  if file ~= "" then
    vim.lsp.start({ name = "spec-lang", cmd = { "spec-lang", "lsp" }, root_dir = root(file), on_attach = on_attach })
  end
end

--- Without its texts and its comment: what is in them opens nothing.
local function code(line)
  return (line:gsub('"[^"\\]*"', '""'):gsub('"[^"\\]*\\.-[^\\]"', '""'):gsub("//.*$", ""))
end

function M.indent(number)
  local above = vim.fn.prevnonblank(number - 1)
  if above == 0 then
    return 0
  end
  local before, now = code(vim.fn.getline(above)), vim.fn.getline(number)
  local indent, step = vim.fn.indent(above), vim.fn.shiftwidth()
  local opens = before:match("[%[{(]%s*$") or before:match("[^=<>!]=%s*$")
  -- A body below its `=` ends the declaration.
  local over = vim.fn.prevnonblank(above - 1)
  if not opens and over > 0 and code(vim.fn.getline(over)):match("[^=<>!]=%s*$") and before:match(";%s*$") then
    indent = vim.fn.indent(over)
  end
  if opens then
    indent = indent + step
  end
  if now:match("^%s*[%]})]") then
    indent = indent - step
  end
  return math.max(indent, 0)
end

return M
