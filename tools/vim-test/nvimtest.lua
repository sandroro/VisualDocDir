-- Headless test of editors/vim/nvim/visualdocdir.lua against a scratch collection.
-- nvim --headless --clean -l nvimtest.lua <repo> <collection> <server>
local repo, coll, server = arg[1], arg[2], arg[3]
package.path = repo .. '/editors/vim/nvim/?.lua;' .. package.path
local out = {}
local function log(...) local s = table.concat(vim.tbl_map(tostring, { ... }), ' '); table.insert(out, s); io.stdout:write(s .. '\n') end
local function fail(msg) log('FAIL: ' .. msg); os.exit(1) end

vim.o.hidden = true
local notes = {}
vim.notify = function(msg, level) table.insert(notes, msg); log('notify', level, msg) end
local shown = 0
local show_document = vim.lsp.handlers['window/showDocument']
vim.lsp.handlers['window/showDocument'] = function(...) shown = shown + 1; return show_document(...) end
require('visualdocdir').setup({ cmd = { server }, lang = 'de' })

local function order()
  local dirs = {}
  for name, t in vim.fs.dir(coll .. '/Doc') do if t == 'directory' then table.insert(dirs, name) end end
  table.sort(dirs)
  local urns = {}
  for _, d in ipairs(dirs) do
    local f = io.open(coll .. '/Doc/' .. d .. '/name.txt'); if f then
      table.insert(urns, (f:read('*l') or ''):sub(-1) .. '=' .. d); f:close() end
  end
  return table.concat(urns, ' ')
end
local function dir_of(n)
  for name, t in vim.fs.dir(coll .. '/Doc') do
    if t == 'directory' then
      local f = io.open(coll .. '/Doc/' .. name .. '/name.txt'); local l = f and f:read('*l') or ''; if f then f:close() end
      -- Only the fixture's URNs: new fragments have random ones.
      if l:match('0d3a6c1e%-') and l:sub(-1) == n then return coll .. '/Doc/' .. name end
    end
  end
end
local function read(p) local f = io.open(p, 'rb'); if not f then return nil end local s = f:read('*a'); f:close(); return s end

local function client() return vim.lsp.get_clients({ name = 'visualdocdir' })[1] end
local function open(path)
  vim.cmd('edit ' .. vim.fn.fnameescape(path))
  if not vim.wait(10000, function() return #vim.lsp.get_clients({ bufnr = 0, name = 'visualdocdir' }) > 0 end) then fail('no client for ' .. path) end
end
local function settle(pred, what)
  if not vim.wait(10000, pred, 50) then fail('timeout: ' .. what .. ' | order: ' .. order()) end
  vim.wait(300)
end
-- Runs a :Vdd… command and waits for its change and for the jump to the
-- focused fragment (window/showDocument), so later steps do not race it.
local function command(cmd, pred, what)
  local n = shown
  vim.cmd(cmd)
  settle(pred, what)
  if not vim.wait(10000, function() return shown > n end, 50) then fail('no showDocument after ' .. what) end
  vim.wait(100)
end

-- 1. Attach, inlay hints, code actions.
open(coll .. '/Doc/30_C/text.md')
log('attached', client().name, 'root', client().config.root_dir)
local hints
settle(function()
  local r = client():request_sync('textDocument/inlayHint', { textDocument = { uri = vim.uri_from_bufnr(0) }, range = { start = { line = 0, character = 0 }, ['end'] = { line = 9, character = 0 } } }, 5000, 0)
  hints = r and r.result
  return hints and #hints > 0
end, 'inlay hints')
log('inlay hint', hints[1].label)
open(coll .. '/Doc/10_A/text.md')
local r = client():request_sync('textDocument/codeAction', { textDocument = { uri = vim.uri_from_bufnr(0) }, range = { start = { line = 4, character = 0 }, ['end'] = { line = 4, character = 0 } }, context = { diagnostics = {} } }, 5000, 0)
for _, a in ipairs(r.result or {}) do log('action', a.title, a.command and a.command.command) end

-- 2. :VddDown on A.
local before = order()
command('VddDown', function() return order() ~= before end, 'move down')
log('after VddDown:', order())
if not order():match('^2=10_B 1=20_A 3=30_C') and not order():match('^2=%S+ 1=%S+ 3=') then fail('order after move') end
log('current buffer:', vim.api.nvim_buf_get_name(0))

-- 3. :VddSection after B.
open(dir_of('2') .. '/text.md')
before = order()
command('VddSection Neuer Teil', function() return order() ~= before end, 'insert section')
log('after VddSection:', order())
log('current buffer:', vim.api.nvim_buf_get_name(0))
local new_text
for name, t in vim.fs.dir(coll .. '/Doc') do
  local s = read(coll .. '/Doc/' .. name .. '/text.md')
  if t == 'directory' and s and s:match('Neuer Teil') then new_text = s; log('new section dir', name, 'name.txt', read(coll .. '/Doc/' .. name .. '/name.txt'):gsub('\r', '<CR>')) end
end
if new_text ~= '# Neuer Teil\n' then fail('new text.md: ' .. vim.inspect(new_text)) end

-- 4. :VddSplit in A at line 4 (0-based 4 = "Zweiter Absatz.").
open(dir_of('1') .. '/text.md')
vim.api.nvim_win_set_cursor(0, { 5, 0 })
before = order()
command('VddSplit', function() return order() ~= before end, 'split')
log('after VddSplit:', order())
log('A text:', vim.inspect(read(dir_of('1') .. '/text.md')))

-- 5. :VddDelete on B without decision → error message; then remove.
open(dir_of('2') .. '/text.md')
local n = #notes
vim.cmd('VddDelete')
settle(function() return #notes > n end, 'delete refusal')
before = order()
vim.cmd('VddDelete remove')
settle(function() return order() ~= before end, 'delete')
log('after VddDelete:', order())
local c = read(dir_of('3') .. '/text.md')
log('C text:', vim.inspect(c))
if c:match('dd:') then fail('link not removed') end


-- 5b. Indent, outdent, merge.
local function dir_with(text)
  for name, t in vim.fs.dir(coll .. '/Doc', { depth = 2 }) do
    local s = read(coll .. '/Doc/' .. name .. '/text.md')
    if t == 'directory' and s and s:match(text) then return coll .. '/Doc/' .. name end
  end
end
open(dir_with('Zweiter Absatz') .. '/text.md')
command('VddIndent', function() local d = dir_with('Zweiter Absatz'); return d and vim.fs.normalize(d):match('25_A/') end, 'indent')
log('after VddIndent:', dir_with('Zweiter Absatz'))
open(dir_with('Zweiter Absatz') .. '/text.md')
command('VddOutdent', function() local d = dir_with('Zweiter Absatz'); return d and not vim.fs.normalize(d):match('25_A/') end, 'outdent')
log('after VddOutdent:', order())
open(dir_of('1') .. '/text.md')
before = order()
command('VddMerge', function() return order() ~= before end, 'merge')
log('after VddMerge:', order(), vim.inspect(read(dir_of('1') .. '/text.md')))

-- 5c. :VddNew with a fragment type of .vdd/types (SCH-009).
open(dir_with('Gamma') .. '/text.md')
before = order()
command('VddNew Notiz Wichtiger Hinweis', function() return order() ~= before end, 'insert typed')
local typed
for name, t in vim.fs.dir(coll .. '/Doc') do
  local m = read(coll .. '/Doc/' .. name .. '/meta.yaml')
  if t == 'directory' and m and m:match('shortText: Wichtiger Hinweis') then typed = name .. '\n' .. m .. (read(coll .. '/Doc/' .. name .. '/text.md') or '') end
end
log('after VddNew:', vim.inspect(typed))
if not typed or not typed:match('type: note') or not typed:match('Hinweis: …') then fail('typed fragment: ' .. vim.inspect(typed)) end

-- 6. No unsaved buffers, no CRLF anywhere.
for _, b in ipairs(vim.api.nvim_list_bufs()) do
  if vim.api.nvim_buf_is_loaded(b) and vim.bo[b].modified then fail('unsaved buffer ' .. vim.api.nvim_buf_get_name(b)) end
end
for name, t in vim.fs.dir(coll, { depth = 4 }) do
  if t == 'file' and not name:match('^%.git') then
    local s = read(coll .. '/' .. name)
    if s and s:find('\r') and not name:match('flake.nix') and not name:match('^Doc/[^/]*$') and not name:match('^Doc\\[^\\]*$') then log('CRLF in', name) end
  end
end
log('lineage:', vim.inspect(read(coll .. '/.vdd/lineage.jsonl')))

-- 7. Links im Quellcode per Suche (TRC-006): :VddLink und getipptes `dd:`.
vim.fn.mkdir(coll .. '/src', 'p')
local f = io.open(coll .. '/src/main.c', 'wb'); f:write('// Gamma: \nint main(void) { return 0; } // x\n'); f:close()
open(coll .. '/src/main.c')
local picked = {}
vim.ui.select = function(items, o, cb)
  table.insert(picked, #items)
  for _, it in ipairs(items) do
    if o.format_item(it):match('Gamma') then return cb(it) end
  end
  cb(nil)
end
local gamma = read(dir_of('3') .. '/name.txt'):gsub('%s+$', '')
vim.api.nvim_win_set_cursor(0, { 1, 9 })
vim.cmd('VddLink')
settle(function() return vim.api.nvim_get_current_line():match('dd:urn') end, ':VddLink')
log('after VddLink:', vim.api.nvim_get_current_line())
if vim.api.nvim_get_current_line() ~= '// Gamma: dd:' .. gamma .. '?rel=implement' then fail(':VddLink text') end
-- Getippt am Ende der Code-Zeile 2 (Kommentar nach Code).
vim.api.nvim_win_set_cursor(0, { 2, 0 })
vim.api.nvim_feedkeys('A dd:', 'tx!', false)
settle(function() return vim.fn.getline(2):match('dd:urn') end, 'typed dd:')
log('after typing:', vim.fn.getline(2), 'mode', vim.api.nvim_get_mode().mode)
if vim.fn.getline(2) ~= 'int main(void) { return 0; } // x dd:' .. gamma .. '?rel=implement' then fail('typed dd: text') end
vim.cmd('stopinsert')
-- Außerhalb eines Kommentars: keine Suche, nichts eingefügt.
local n_pick = #picked
vim.api.nvim_win_set_cursor(0, { 2, 3 })
vim.cmd('VddLink')
vim.wait(1500)
if #picked ~= n_pick or vim.fn.getline(2):match('^int dd:') then fail(':VddLink outside of a comment') end
log('VddLink outside comment: refused, line', vim.fn.getline(2))
vim.cmd('silent! write')
log('OK')
vim.cmd('qa!')
