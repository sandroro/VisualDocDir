-- VisualDocDir für Neovim (ab 0.10): Language Server und Strukturbefehle (PLT-003).
-- dd:urn:uuid:4745bde1-6f9e-4248-9d46-a3791c3a2cc5?rel=implement
--
-- Einbinden: diese Datei nach ~/.config/nvim/lua/ kopieren (Windows:
-- %LOCALAPPDATA%\nvim\lua\) und in init.lua
--
--   require('visualdocdir').setup({ cmd = { 'C:/Programme/VisualDocDir/vdd-lsp.exe' } })
--
-- Der Server startet für Dateien in Fragmenten (ein übergeordneter Ordner
-- enthält name.txt) und für Quellcode (Links in Kommentaren) unterhalb eines
-- Ordners mit flake.nix oder .git. Befehle:
--
--   :VddSection Titel     neuer Abschnitt nach dem aktuellen Fragment
--   :VddSubsection Titel  neuer Abschnitt als letztes Unterfragment
--   :VddNew Typ [Titel]   neues Fragment eines Fragmenttyps (.vdd/types, SCH-009)
--   :VddUp / :VddDown     auf derselben Ebene verschieben
--   :VddIndent / :VddOutdent
--   :VddSplit             text.md ab der Zeile der Schreibmarke teilen
--   :VddMerge             mit dem folgenden Fragment zusammenführen
--   :VddDelete [remove|break]  löschen; Links darauf entfernen oder unaufgelöst lassen
--   :VddWidenIds          IDs der Ebene um eine Stelle erweitern
--   :VddSwapUp / :VddSwapDown [replace|keep]  ID mit der vorherigen/nächsten
--                         tauschen; ohne Argument zuerst die Vorschau (STR-016)
--   :VddLink              DocDir-Link im Kommentar per Suche einfügen
--
-- Dieselben Operationen stehen als Code-Aktionen bereit (vim.lsp.buf.code_action()).
--
-- Links im Quellcode (TRC-006): Wer in einem Kommentar `dd:` tippt, bekommt
-- eine Suche über alle Fragmente (vim.ui.select, mit Telescope, fzf-lua oder
-- snacks als Freitextsuche; ohne solches Plugin zuerst eine Eingabe der
-- Suchwörter). Die Auswahl wird zu `dd:urn:uuid:…?rel=implement`.
-- dd:urn:uuid:45809673-dc72-43b6-a0ba-791033bf8438?rel=implement

local M = {}

local defaults = {
  -- Programm des Language Servers mit Argumenten.
  cmd = { 'vdd-lsp' },
  -- Sprache der Meldungen: 'de' oder 'en'; nil: aus der Sprache von Neovim.
  lang = nil,
  -- Dateitypen, in denen DocDir-Links in Kommentaren erkannt werden (TRC-006);
  -- dieselben Sprachen, die der Server standardmäßig durchsucht.
  code_filetypes = {
    'c', 'cpp', 'rust', 'python', 'java', 'kotlin', 'go', 'cs', 'swift', 'scala',
    'javascript', 'javascriptreact', 'typescript', 'typescriptreact', 'vue',
    'nix', 'sh', 'bash', 'lua', 'ruby', 'sql', 'ps1', 'jq', 'xslt',
  },
  -- Weitere initializationOptions (externalUrns, additionalRoots, configDirs –
  -- persönliche Ordner mit templates/ und types/, SCH-008 –, docdir – verwendetes
  -- DocDir, wenn nicht das der flake.lock, etwa { docdir = '/pfad/DocDir' }, CHK-005 –, …).
  init_options = {},
  -- Anzeigenamen hinter Links als Inlay Hints.
  inlay_hints = true,
  -- Suche öffnen, sobald in einem Kommentar `dd:` getippt wird.
  link_picker = true,
  -- Beziehung neuer Links im Quellcode (`?rel=…`); '' lässt sie weg.
  link_rel = 'implement',
}

local config = vim.deepcopy(defaults)

local function norm(path)
  local p = vim.fs.normalize(path)
  if vim.fn.has('win32') == 1 then
    p = p:lower()
  end
  return p
end

-- Liegt die Datei in einem Fragment (name.txt im Ordner oder darüber)?
local function in_fragment(path, root)
  local stop = norm(root)
  for dir in vim.fs.parents(path) do
    if vim.uv.fs_stat(dir .. '/name.txt') then
      return true
    end
    if norm(dir) == stop then
      break
    end
  end
  return false
end

-- Wendet die Änderung an wie Neovim und speichert danach die geänderten
-- Puffer: Strukturbefehle ändern Dateien, die nicht geöffnet sein müssen.
local function apply_edit(err, result, ctx, cfg)
  local res = vim.lsp.handlers['workspace/applyEdit'](err, result, ctx, cfg)
  if not (res and res.applied and result and result.edit) then
    return res
  end
  local touched = {}
  for _, change in ipairs(result.edit.documentChanges or {}) do
    local uri = (change.textDocument and change.textDocument.uri) or change.newUri
    if uri and change.kind ~= 'delete' then
      touched[norm(vim.uri_to_fname(uri))] = true
    end
  end
  for _, buf in ipairs(vim.api.nvim_list_bufs()) do
    if vim.api.nvim_buf_is_loaded(buf) and vim.bo[buf].modified and touched[norm(vim.api.nvim_buf_get_name(buf))] then
      -- DocDir runs on Linux: new files get LF, also on Windows.
      vim.bo[buf].fileformat = 'unix'
      vim.api.nvim_buf_call(buf, function()
        vim.cmd('silent noautocmd write ++p')
      end)
    end
  end
  return res
end

local function lang()
  if config.lang then
    return config.lang
  end
  return (vim.v.lang or ''):sub(1, 2):lower() == 'de' and 'de' or 'en'
end

local function request(client, method, params, handler, buf)
  if vim.fn.has('nvim-0.11') == 1 then
    client:request(method, params, handler, buf)
  else
    client.request(method, params, handler, buf)
  end
end

--- Startet den Language Server für einen Puffer, wenn er dazugehört.
function M.attach(buf)
  if vim.bo[buf].buftype ~= '' then
    return
  end
  local name = vim.api.nvim_buf_get_name(buf)
  if name == '' then
    return
  end
  local path = vim.fs.normalize(name)
  local root = vim.fs.root(path, { 'flake.nix', '.git' })
  if not root then
    return
  end
  local code = vim.tbl_contains(config.code_filetypes, vim.bo[buf].filetype)
  if not code and not in_fragment(path, root) then
    return
  end
  vim.lsp.start({
    name = 'visualdocdir',
    cmd = config.cmd,
    root_dir = root,
    init_options = vim.tbl_extend('force', { structureCommands = true }, config.init_options),
    before_init = function(params)
      params.locale = lang()
    end,
    handlers = { ['workspace/applyEdit'] = apply_edit },
  }, { bufnr = buf })
end

--- Führt einen Strukturbefehl für das Fragment des aktuellen Puffers aus.
function M.run(command, extra)
  local buf = vim.api.nvim_get_current_buf()
  local client = vim.lsp.get_clients({ bufnr = buf, name = 'visualdocdir' })[1]
  if not client then
    vim.notify('VisualDocDir: Dieser Puffer gehört zu keinem Fragment.', vim.log.levels.WARN)
    return
  end
  if vim.bo[buf].modified then
    vim.cmd('silent update')
  end
  local args = vim.tbl_extend('force', {
    uri = vim.uri_from_bufnr(buf),
    line = vim.api.nvim_win_get_cursor(0)[1] - 1,
  }, extra or {})
  local params = { command = command, arguments = { args } }
  local function done(err)
    if err then
      vim.notify('VisualDocDir: ' .. err.message, vim.log.levels.ERROR)
    end
  end
  request(client, 'workspace/executeCommand', params, done, buf)
end

-- Spalte einer Zeile: Byte (Neovim) ↔ Zeichen in der Kodierung des Servers.
local function to_lsp_col(line, byte, enc)
  if enc == 'utf-8' then
    return byte
  end
  local ok, n = pcall(vim.str_utfindex, line, enc, byte, false) -- ab 0.11
  if ok and type(n) == 'number' then
    return n
  end
  local u32, u16 = vim.str_utfindex(line, byte)
  return enc == 'utf-32' and u32 or u16
end

local function from_lsp_col(line, idx, enc)
  if enc == 'utf-8' then
    return idx
  end
  local ok, b = pcall(vim.str_byteindex, line, enc, idx, false) -- ab 0.11
  if ok and type(b) == 'number' then
    return b
  end
  return vim.str_byteindex(line, idx, enc == 'utf-16')
end

-- Ist vim.ui.select die eingebaute Liste ohne Suche (kein Telescope & Co.)?
local function builtin_select()
  local info = debug.getinfo(vim.ui.select, 'S')
  return info ~= nil and info.source:match('vim[/\\]ui%.lua$') ~= nil
end

local function link_label(item)
  if item.detail and item.detail ~= '' then
    return item.label .. '  ·  ' .. item.detail
  end
  return item.label
end

-- Auswahl eines Ziels; ohne Such-Plugin erst Suchwörter abfragen (alle
-- müssen vorkommen, Groß-/Kleinschreibung egal), dann die Treffer zeigen.
local function choose_target(items, on_choice)
  local function select(list)
    vim.ui.select(list, { prompt = 'DocDir-Link', format_item = link_label, kind = 'visualdocdir.link' }, on_choice)
  end
  if not builtin_select() or #items <= 15 then
    return select(items)
  end
  vim.ui.input({ prompt = 'DocDir-Link suchen: ' }, function(query)
    if query == nil then
      return on_choice(nil)
    end
    local words = vim.split(query:lower(), '%s+', { trimempty = true })
    local hits = vim.tbl_filter(function(item)
      local hay = (link_label(item) .. ' ' .. (item.filterText or '')):lower()
      for _, w in ipairs(words) do
        if not hay:find(w, 1, true) then
          return false
        end
      end
      return true
    end, items)
    if #hits == 0 then
      vim.notify('VisualDocDir: Kein Fragment passt zu „' .. query .. '“.', vim.log.levels.WARN)
      return on_choice(nil)
    end
    if #hits == 1 then
      return on_choice(hits[1])
    end
    select(hits)
  end)
end

-- Text des Links aus dem Vervollständigungseintrag des Servers
-- (`dd:<urn>?rel=${1:implement}`), Beziehung nach `link_rel`.
local function link_text(item)
  local text = item.textEdit.newText:gsub('%$%{%d+:([^}]*)%}', '%1'):gsub('%$%d+', '')
  text = text:gsub('%?rel=[^%s]*$', '')
  if config.link_rel and config.link_rel ~= '' then
    text = text .. '?rel=' .. config.link_rel
  end
  return text
end

-- Schreibmarke auf Byte `col` der Zeile `row` (1-basiert) setzen und, wenn
-- vorher eingefügt wurde, dort weiter einfügen.
local function resume(win, row, col, insert)
  local line = vim.api.nvim_buf_get_lines(vim.api.nvim_win_get_buf(win), row - 1, row, false)[1] or ''
  vim.api.nvim_win_set_cursor(win, { row, math.min(col, #line) })
  if insert then
    vim.cmd(col >= #line and 'startinsert!' or 'startinsert')
  end
end

--- Fügt an der Schreibmarke einen DocDir-Link ein, ausgewählt per Suche
--- über alle Fragmente (nur in Kommentaren von Quellcode, TRC-006). Steht
--- vor der Schreibmarke schon `dd:`, wird es ersetzt. `opts.auto`: vom
--- Tippen von `dd:` ausgelöst (keine Meldung, wenn kein Kommentar).
function M.link(opts)
  opts = opts or {}
  local buf = vim.api.nvim_get_current_buf()
  local win = vim.api.nvim_get_current_win()
  local client = vim.lsp.get_clients({ bufnr = buf, name = 'visualdocdir' })[1]
  if not client then
    if not opts.auto then
      vim.notify('VisualDocDir: Für diesen Puffer läuft kein Language Server.', vim.log.levels.WARN)
    end
    return
  end
  local insert = vim.api.nvim_get_mode().mode:sub(1, 1) == 'i'
  local row, col = unpack(vim.api.nvim_win_get_cursor(win))
  local line = vim.api.nvim_get_current_line()
  if not insert and line ~= '' then
    -- Im Normalmodus nach dem Zeichen unter der Schreibmarke (wie `a`).
    col = col + #(line:sub(col + 1):match('^[%z\1-\127\194-\244][\128-\191]*') or '')
  end
  -- `dd:` ergänzen, wenn es nicht schon vor der Schreibmarke steht.
  local added = ''
  local before = line:sub(1, col)
  if not (before:match('^dd:$') or before:match('[%s%(%[<"\'`]dd:$')) then
    added = (before == '' or before:match('[%s%(%[<"\'`]$')) and 'dd:' or ' dd:'
    vim.api.nvim_buf_set_text(buf, row - 1, col, row - 1, col, { added })
    col = col + #added
    line = vim.api.nvim_get_current_line()
  end
  local function undo_added()
    if added ~= '' then
      vim.api.nvim_buf_set_text(buf, row - 1, col - #added, row - 1, col, { '' })
      col = col - #added
    end
  end
  local enc = client.offset_encoding or 'utf-16'
  local tick = vim.api.nvim_buf_get_changedtick(buf)
  local params = {
    textDocument = { uri = vim.uri_from_bufnr(buf) },
    position = { line = row - 1, character = to_lsp_col(line, col, enc) },
  }
  request(client, 'textDocument/completion', params, function(err, result)
    if vim.api.nvim_buf_get_changedtick(buf) ~= tick or vim.api.nvim_get_current_buf() ~= buf then
      return -- inzwischen weitergetippt
    end
    local items = vim.tbl_filter(function(item)
      return item.textEdit ~= nil and item.textEdit.newText:match('^dd:urn:') ~= nil
    end, (result and (result.items or result)) or {})
    if err or #items == 0 then
      undo_added()
      if not opts.auto then
        vim.notify('VisualDocDir: Links lassen sich nur in Kommentaren von Quellcode einfügen.', vim.log.levels.WARN)
      end
      return
    end
    -- Das Vervollständigungsmenü (nvim-cmp, blink) schließen, die Suche übernimmt.
    if package.loaded['cmp'] then
      pcall(function() require('cmp').close() end)
    end
    if package.loaded['blink.cmp'] then
      pcall(function() require('blink.cmp').hide() end)
    end
    if insert then
      vim.cmd('stopinsert')
    end
    vim.schedule(function()
      choose_target(items, function(item)
        vim.schedule(function()
          if not vim.api.nvim_buf_is_valid(buf) or not vim.api.nvim_win_is_valid(win) then
            return
          end
          if vim.api.nvim_win_get_buf(win) ~= buf then
            return
          end
          vim.api.nvim_set_current_win(win)
          if not item then
            if not insert then
              undo_added()
            end
            return resume(win, row, col, insert)
          end
          local edit = item.textEdit
          local range = edit.range or edit.replace
          local text = link_text(item)
          vim.lsp.util.apply_text_edits({ { range = range, newText = text } }, buf, enc)
          local cur = vim.api.nvim_buf_get_lines(buf, range.start.line, range.start.line + 1, false)[1] or ''
          resume(win, range.start.line + 1, from_lsp_col(cur, range.start.character, enc) + #text, insert)
        end)
      end)
    end)
  end, buf)
end

local function commands()
  local cmd = vim.api.nvim_create_user_command
  local simple = {
    VddUp = 'vdd.moveUp',
    VddDown = 'vdd.moveDown',
    VddIndent = 'vdd.indent',
    VddOutdent = 'vdd.outdent',
    VddSplit = 'vdd.split',
    VddMerge = 'vdd.merge',
    VddWidenIds = 'vdd.widenIds',
  }
  for name, command in pairs(simple) do
    cmd(name, function()
      M.run(command)
    end, { desc = 'VisualDocDir: ' .. command })
  end
  cmd('VddSection', function(o)
    M.run('vdd.insertSection', { title = o.args })
  end, { nargs = '+', desc = 'VisualDocDir: neuer Abschnitt danach' })
  cmd('VddSubsection', function(o)
    M.run('vdd.insertSubsection', { title = o.args })
  end, { nargs = '+', desc = 'VisualDocDir: neuer Unterabschnitt' })
  for name, direction in pairs({ VddSwapUp = 'up', VddSwapDown = 'down' }) do
    cmd(name, function(o)
      M.run('vdd.swapIds', { direction = direction, mentions = o.args ~= '' and o.args or nil })
    end, {
      nargs = '?',
      complete = function()
        return { 'replace', 'keep' }
      end,
      desc = 'VisualDocDir: ID tauschen (ohne Argument: Vorschau)',
    })
  end
  cmd('VddNew', function(o)
    M.run('vdd.insertTyped', { type = o.args })
  end, { nargs = '+', desc = 'VisualDocDir: neues Fragment eines Fragmenttyps' })
  cmd('VddDelete', function(o)
    M.run('vdd.delete', { links = o.args ~= '' and o.args or nil })
  end, {
    nargs = '?',
    complete = function()
      return { 'remove', 'break' }
    end,
    desc = 'VisualDocDir: Fragment löschen',
  })
  cmd('VddLink', function()
    M.link()
  end, { desc = 'VisualDocDir: DocDir-Link im Kommentar per Suche einfügen' })
end

function M.setup(opts)
  config = vim.tbl_deep_extend('force', vim.deepcopy(defaults), opts or {})
  local group = vim.api.nvim_create_augroup('visualdocdir', { clear = true })
  vim.api.nvim_create_autocmd({ 'BufReadPost', 'BufNewFile', 'FileType' }, {
    group = group,
    callback = function(ev)
      M.attach(ev.buf)
    end,
  })
  -- `dd:` in einem Kommentar getippt → Suche (M.link prüft über den Server,
  -- ob die Stelle ein Kommentar ist).
  vim.api.nvim_create_autocmd('InsertCharPre', {
    group = group,
    callback = function(ev)
      if not config.link_picker or vim.v.char ~= ':' then
        return
      end
      if not vim.tbl_contains(config.code_filetypes, vim.bo[ev.buf].filetype) then
        return
      end
      local col = vim.api.nvim_win_get_cursor(0)[2]
      local before = vim.api.nvim_get_current_line():sub(1, col)
      if before:match('^dd$') or before:match('[%s%(%[<"\'`]dd$') then
        vim.schedule(function()
          M.link({ auto = true })
        end)
      end
    end,
  })
  vim.api.nvim_create_autocmd('LspAttach', {
    group = group,
    callback = function(ev)
      local client = vim.lsp.get_client_by_id(ev.data.client_id)
      if client and client.name == 'visualdocdir' and config.inlay_hints then
        vim.lsp.inlay_hint.enable(true, { bufnr = ev.buf })
      end
    end,
  })
  commands()
end

return M
