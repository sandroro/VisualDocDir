# Starts the Windows programs of the finished packages on Windows (PLT-010):
# the language servers in the zip, the VSIX and next to them, and the app,
# whose start page must answer.
#   pwsh -File tools/release/smoke.ps1 <folder with the packages>
param([Parameter(Mandatory = $true)][string]$Packages)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$work = Join-Path ([IO.Path]::GetTempPath()) "vdd-smoke-$([guid]::NewGuid())"
$zip = Get-Item (Join-Path $Packages '*-windows-x64.zip')
$vsix = Get-Item (Join-Path $Packages '*.vsix')
[IO.Compression.ZipFile]::ExtractToDirectory($zip.FullName, (Join-Path $work 'app'))
[IO.Compression.ZipFile]::ExtractToDirectory($vsix.FullName, (Join-Path $work 'vsix'))

$servers = @(Get-Item (Join-Path $Packages 'vdd-lsp-*-windows-x64.exe')) + @(Get-ChildItem $work -Recurse -Filter 'vdd-lsp.exe')
if ($servers.Count -ne 3) { throw "3 language servers expected, found $($servers.Count)" }
foreach ($server in $servers) {
  $version = & $server.FullName --version
  if ($LASTEXITCODE -ne 0 -or $version -notmatch '^vdd-lsp \d') { throw "$server does not start (exit $LASTEXITCODE): $version" }
  Write-Host "$($server.Name): $version"
}

$app = Get-ChildItem $work -Recurse -Filter 'VisualDocDir.exe'
$collection = New-Item -ItemType Directory -Path (Join-Path $work 'collection')
$process = Start-Process $app.FullName -PassThru -ArgumentList "`"$($collection.FullName)`"", '--no-window', '--port', '47393', '--token', 'ci', '--idle-exit', '60'
try {
  $status = $null
  foreach ($i in 1..30) {
    if ($process.HasExited) { throw "VisualDocDir.exe ended with exit code $($process.ExitCode)" }
    try { $status = (Invoke-WebRequest 'http://127.0.0.1:47393/?token=ci' -TimeoutSec 5).StatusCode; break } catch { Start-Sleep 1 }
  }
  if ($status -ne 200) { throw "The start page does not answer (HTTP $status)" }
  Write-Host "VisualDocDir.exe: start page HTTP $status"
} finally {
  if (-not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
}
Remove-Item -Recurse -Force $work
