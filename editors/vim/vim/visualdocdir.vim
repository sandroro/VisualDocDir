" VisualDocDir für Vim (ab 9.0) mit coc.nvim: Strukturbefehle (PLT-003).
" dd:urn:uuid:4745bde1-6f9e-4248-9d46-a3791c3a2cc5?rel=implement
"
" Den Language Server meldet coc-settings.json (daneben) bei coc.nvim an. Diese
" Datei nach ~/.vim/plugin/ kopieren (Windows: %USERPROFILE%\vimfiles\plugin\).
" Befehle wie in Neovim: :VddSection Titel, :VddSubsection Titel,
" :VddNew Typ [Titel], :VddSwapUp/:VddSwapDown [replace|keep], :VddUp,
" :VddDown, :VddIndent, :VddOutdent, :VddSplit, :VddMerge,
" :VddDelete [remove|break], :VddWidenIds. Code-Aktionen: <Plug>(coc-codeaction-cursor).

if exists('g:loaded_visualdocdir')
  finish
endif
let g:loaded_visualdocdir = 1

" Dateien eines Fragments ohne eigenen Dateityp: coc startet Server nur für Dateitypen.
augroup visualdocdir
  autocmd!
  autocmd BufRead,BufNewFile name.txt,alias.txt,type.txt,class.list,relations.list setfiletype text
augroup END

" file:-URI des aktuellen Puffers (Leerzeichen und % kodiert).
function! s:Uri() abort
  let l:path = substitute(expand('%:p'), '\\', '/', 'g')
  let l:path = substitute(l:path, '%', '%25', 'g')
  let l:path = substitute(l:path, ' ', '%20', 'g')
  return (l:path =~# '^/' ? 'file://' : 'file:///') . l:path
endfunction

function! s:Run(command, extra) abort
  if &modified
    silent update
  endif
  let l:args = extend({'uri': s:Uri(), 'line': line('.') - 1}, a:extra)
  call CocActionAsync('runCommand', a:command, l:args)
endfunction

command! -nargs=+ VddSection call s:Run('vdd.insertSection', {'title': <q-args>})
command! -nargs=+ VddSubsection call s:Run('vdd.insertSubsection', {'title': <q-args>})
command! -nargs=? -complete=customlist,s:SwapModes VddSwapUp
      \ call s:Run('vdd.swapIds', extend({'direction': 'up'}, empty(<q-args>) ? {} : {'mentions': <q-args>}))
command! -nargs=? -complete=customlist,s:SwapModes VddSwapDown
      \ call s:Run('vdd.swapIds', extend({'direction': 'down'}, empty(<q-args>) ? {} : {'mentions': <q-args>}))
command! -nargs=+ VddNew call s:Run('vdd.insertTyped', {'type': <q-args>})
command! VddUp call s:Run('vdd.moveUp', {})
command! VddDown call s:Run('vdd.moveDown', {})
command! VddIndent call s:Run('vdd.indent', {})
command! VddOutdent call s:Run('vdd.outdent', {})
command! VddSplit call s:Run('vdd.split', {})
command! VddMerge call s:Run('vdd.merge', {})
command! VddWidenIds call s:Run('vdd.widenIds', {})
command! -nargs=? -complete=customlist,s:DeleteModes VddDelete
      \ call s:Run('vdd.delete', empty(<q-args>) ? {} : {'links': <q-args>})

function! s:DeleteModes(...) abort
  return ['remove', 'break']
endfunction

function! s:SwapModes(...) abort
  return ['replace', 'keep']
endfunction
