# Signs the Windows programs in the finished packages of `nix build`
# (NFR-007, PLT-010) – a step after the build, which needs no secret:
#
#   nix build
#   pwsh -File tools/release/sign-packages.ps1 result signed
#
# Copies the packages from <Source> to <Destination> (new folder), signs
# VisualDocDir.exe and vdd-lsp.exe with sign.ps1 (certificate and options
# there) and replaces them in the zip, the VSIX and the store packages.
# Packages without a Windows program, and all without WINDOWS_CERT_PFX, stay
# as built, byte for byte: .NET 10 damages an archive that is only opened for
# update and closed again (dotnet/runtime#126344; 26.3.0 for Linux was
# refused by the VS Code Marketplace).
# Runs on Windows (Authenticode), the packages may come from any machine.
#
# dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement

param(
  [Parameter(Mandatory = $true)][string]$Source,
  [Parameter(Mandatory = $true)][string]$Destination
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

if (Test-Path $Destination) { throw "$Destination exists already" }
$null = New-Item -ItemType Directory -Path (Join-Path $Destination 'store')
Get-ChildItem $Source -File | Copy-Item -Destination $Destination
Get-ChildItem (Join-Path $Source 'store') -File | Copy-Item -Destination (Join-Path $Destination 'store')
$Destination = (Resolve-Path $Destination).Path
Get-ChildItem $Destination -File -Recurse | ForEach-Object { $_.IsReadOnly = $false }

if (-not $env:WINDOWS_CERT_PFX) {
  Write-Host '::warning::WINDOWS_CERT_PFX is not set - packages stay as built, Windows programs unsigned'
  return
}

$work = Join-Path ([IO.Path]::GetTempPath()) "vdd-sign-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $work
try {
  # The programs to sign: the app from the zip, the server lies next to it.
  $zip = @(Get-ChildItem $Destination -Filter '*-windows-x64.zip')
  $server = @(Get-ChildItem $Destination -Filter 'vdd-lsp-*-windows-x64.exe')
  if ($zip.Count -ne 1 -or $server.Count -ne 1) { throw "One zip and one vdd-lsp for Windows expected in $Source" }
  $programs = @{ 'VisualDocDir.exe' = (Join-Path $work 'VisualDocDir.exe'); 'vdd-lsp.exe' = $server[0].FullName }
  $archive = [IO.Compression.ZipFile]::OpenRead($zip[0].FullName)
  try {
    $entry = $archive.Entries | Where-Object { $_.Name -eq 'VisualDocDir.exe' }
    [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $programs['VisualDocDir.exe'])
  } finally { $archive.Dispose() }

  & (Join-Path $PSScriptRoot 'sign.ps1') $programs['VisualDocDir.exe'] $programs['vdd-lsp.exe']

  foreach ($package in Get-ChildItem $Destination -File -Recurse -Include '*.zip', '*.vsix') {
    $archive = [IO.Compression.ZipFile]::OpenRead($package.FullName)
    try { $signs = @($archive.Entries | Where-Object { $programs.ContainsKey($_.Name) }).Count -gt 0 } finally { $archive.Dispose() }
    if (-not $signs) { Write-Host "$($package.Name): nothing to sign, unchanged"; continue }
    $archive = [IO.Compression.ZipFile]::Open($package.FullName, 'Update')
    try {
      foreach ($entry in @($archive.Entries | Where-Object { $programs.ContainsKey($_.Name) })) {
        $name = $entry.FullName
        $entry.Delete()
        $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $programs[$entry.Name], $name)
        Write-Host "$($package.Name): $name"
      }
    } finally { $archive.Dispose() }
  }
} finally {
  Remove-Item -Recurse -Force $work
}
