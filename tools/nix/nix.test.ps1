# Test of nix.cmd on Windows (PLT-010) with a stand-in for docker that prints
# its arguments: cmd finds Git's bash and hands over command and exit code.
#   pwsh -File tools/nix/nix.test.ps1
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$stub = Join-Path ([IO.Path]::GetTempPath()) "vdd-docker-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $stub
[IO.File]::WriteAllText((Join-Path $stub 'docker'), "#!/bin/sh`nfor a in `"`$@`"; do printf '<%s>\n' `"`$a`"; [ `"`$a`" != fail ] || exit 7; done`n")
$path = $env:PATH
try {
  $env:PATH = "$stub;$path"
  Set-Location $root
  function Run([string]$line, [int]$exit, [string[]]$expected) {
    $output = (cmd /d /c $line 2>&1 | Out-String)
    if ($LASTEXITCODE -ne $exit) { throw "$line`: exit code $LASTEXITCODE instead of $exit`n$output" }
    foreach ($e in $expected) { if (-not $output.Contains($e)) { throw "$line`: $e missing in`n$output" } }
    Write-Host "ok: $line"
  }
  $mount = '<' + $root.Replace('\', '/') + ':/src>'
  Run 'nix build' 0 @('<run>', $mount, '<vdd-nix:/nix>', '<out=result>', '<nixos/nix>', '<build>')
  Run 'nix build .#vsix -L --out-link result-vsix' 0 @('<out=result-vsix>', '<build>', '<.#vsix>', '<-L>')
  Run 'nix flake show' 0 @('<out=>', '<flake>', '<show>')
  Run 'nix build --out-link doc' 2 @('only names like')
  Run 'nix build fail' 7 @('<fail>')
} finally {
  $env:PATH = $path
  Remove-Item -Recurse -Force $stub
}
# Not the exit code of the last call, which failed on purpose.
exit 0
