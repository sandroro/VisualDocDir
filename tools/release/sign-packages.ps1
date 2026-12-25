# Signs the Windows programs in the finished packages of `nix build`
# (NFR-007, PLT-010) – a step after the build, which needs no secret:
#
#   nix build
#   pwsh -File tools/release/sign-packages.ps1 result signed
#
# Copies the packages from <Source> to <Destination> (new folder), signs
# VisualDocDir.exe and vdd-lsp.exe with sign.ps1 (certificate and options
# there; without WINDOWS_CERT_PFX they stay unsigned) and replaces them in the
# zip, the VSIX and the store packages. Everything else stays as built.
# With -Programs <folder> it takes VisualDocDir.exe and vdd-lsp.exe from there,
# already signed (by SignPath), and refuses them without a valid signature or
# with another content than in the packages.
# Runs on Windows (Authenticode), the packages may come from any machine.
#
# dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement

param(
  [Parameter(Mandatory = $true)][string]$Source,
  [Parameter(Mandatory = $true)][string]$Destination,
  [string]$Programs
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

# SHA-256 of a program without what a signature changes: checksum and
# certificate table entry in the header (64-bit PE), the certificates at the end.
function Content([string]$file) {
  $bytes = [IO.File]::ReadAllBytes($file)
  $optional = [BitConverter]::ToInt32($bytes, 0x3c) + 24
  $table = $optional + 144
  $start = [BitConverter]::ToInt32($bytes, $table)
  $length = if ($start -gt 0) { $start } else { $bytes.Length }
  [Array]::Clear($bytes, $optional + 64, 4)
  [Array]::Clear($bytes, $table, 8)
  # Signing pads the file with zeros to a multiple of 8.
  $padded = [byte[]]::new([Math]::Ceiling($length / 8) * 8)
  [Array]::Copy($bytes, $padded, $length)
  [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($padded))
}

if (Test-Path $Destination) { throw "$Destination exists already" }
$null = New-Item -ItemType Directory -Path (Join-Path $Destination 'store')
Get-ChildItem $Source -File | Copy-Item -Destination $Destination
Get-ChildItem (Join-Path $Source 'store') -File | Copy-Item -Destination (Join-Path $Destination 'store')
$Destination = (Resolve-Path $Destination).Path
Get-ChildItem $Destination -File -Recurse | ForEach-Object { $_.IsReadOnly = $false }

$work = Join-Path ([IO.Path]::GetTempPath()) "vdd-sign-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $work
try {
  # The programs to sign: the app from the zip, the server lies next to it.
  $zip = @(Get-ChildItem $Destination -Filter '*-windows-x64.zip')
  $server = @(Get-ChildItem $Destination -Filter 'vdd-lsp-*-windows-x64.exe')
  if ($zip.Count -ne 1 -or $server.Count -ne 1) { throw "One zip and one vdd-lsp for Windows expected in $Source" }
  $files = @{ 'VisualDocDir.exe' = (Join-Path $work 'VisualDocDir.exe'); 'vdd-lsp.exe' = $server[0].FullName }
  $archive = [IO.Compression.ZipFile]::OpenRead($zip[0].FullName)
  try {
    $entry = $archive.Entries | Where-Object { $_.Name -eq 'VisualDocDir.exe' }
    [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $files['VisualDocDir.exe'])
  } finally { $archive.Dispose() }

  if ($Programs) {
    foreach ($name in @($files.Keys)) {
      $signed = Join-Path $Programs $name
      $sig = Get-AuthenticodeSignature $signed
      if ($sig.Status -ne 'Valid' -and -not ($env:WINDOWS_CERT_ALLOW_UNTRUSTED -eq '1' -and $sig.SignerCertificate -and $sig.Status -ne 'HashMismatch')) {
        throw "$signed has no valid signature: $($sig.Status) $($sig.StatusMessage)"
      }
      if ((Content $signed) -ne (Content $files[$name])) { throw "$signed is not the program of the packages" }
      Copy-Item $signed $files[$name] -Force
      Write-Host "$name signed by $($sig.SignerCertificate.Subject) ($($sig.Status))"
    }
  } else {
    & (Join-Path $PSScriptRoot 'sign.ps1') $files['VisualDocDir.exe'] $files['vdd-lsp.exe']
  }

  foreach ($package in Get-ChildItem $Destination -File -Recurse -Include '*.zip', '*.vsix') {
    $archive = [IO.Compression.ZipFile]::Open($package.FullName, 'Update')
    try {
      foreach ($entry in @($archive.Entries | Where-Object { $files.ContainsKey($_.Name) })) {
        $name = $entry.FullName
        $entry.Delete()
        $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $files[$entry.Name], $name)
        Write-Host "$($package.Name): $name"
      }
    } finally { $archive.Dispose() }
  }
} finally {
  Remove-Item -Recurse -Force $work
}
