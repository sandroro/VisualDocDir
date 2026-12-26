# Test of sign-packages.ps1 on Windows with a certificate made for the test:
# every Windows program in every package carries its signature, and the
# packages contain the same files as before, are sound archives
# (check-packages.mjs, needs Node.js), and those without a Windows program
# are byte for byte the same.
#   pwsh -File tools/release/sign-packages.test.ps1 <folder with the unsigned packages>
param([Parameter(Mandatory = $true)][string]$Packages)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem

$work = Join-Path ([IO.Path]::GetTempPath()) "vdd-sign-test-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $work
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=VisualDocDir signing test' -CertStoreLocation Cert:\CurrentUser\My
try {
  $password = [guid]::NewGuid().ToString()
  $pfx = Join-Path $work 'test.pfx'
  $null = Export-PfxCertificate -Cert $cert -FilePath $pfx -Password (ConvertTo-SecureString $password -AsPlainText -Force)
  $env:WINDOWS_CERT_PFX = [Convert]::ToBase64String([IO.File]::ReadAllBytes($pfx))
  $env:WINDOWS_CERT_PASSWORD = $password
  $env:WINDOWS_CERT_ALLOW_UNTRUSTED = '1'
  $signed = Join-Path $work 'signed'
  & (Join-Path $PSScriptRoot 'sign-packages.ps1') $Packages $signed

  function Files([string]$archive) {
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try { ($zip.Entries.FullName | Sort-Object) -join "`n" } finally { $zip.Dispose() }
  }
  $source = (Resolve-Path $Packages).Path
  $programs = @(Get-ChildItem $signed -Filter '*.exe')
  $unchanged = 0
  foreach ($package in Get-ChildItem $signed -File -Recurse -Include '*.zip', '*.vsix') {
    $relative = [IO.Path]::GetRelativePath($signed, $package.FullName)
    if ((Files $package.FullName) -ne (Files (Join-Path $source $relative))) { throw "$relative contains other files than before" }
    $folder = Join-Path $work "x-$($package.BaseName)"
    [IO.Compression.ZipFile]::ExtractToDirectory($package.FullName, $folder)
    $inside = @(Get-ChildItem $folder -Recurse -Filter '*.exe')
    $programs += $inside
    if ($inside.Count -eq 0) {
      if ((Get-FileHash $package.FullName).Hash -ne (Get-FileHash (Join-Path $source $relative)).Hash) { throw "$relative was changed, but has nothing to sign" }
      $unchanged++
    }
  }
  # The store packages for Linux and Alpine.
  if ($unchanged -ne 2) { throw "2 packages without Windows programs expected, found $unchanged" }
  node (Join-Path $PSScriptRoot 'check-packages.mjs') $signed
  if ($LASTEXITCODE -ne 0) { throw 'Damaged packages after signing' }
  # Server alone, app and server in the zip, server in the VSIX and in the store package for Windows.
  if ($programs.Count -ne 5) { throw "5 programs expected, found $($programs.Count)" }
  foreach ($program in $programs) {
    $thumbprint = (Get-AuthenticodeSignature $program.FullName).SignerCertificate.Thumbprint
    if ($thumbprint -ne $cert.Thumbprint) { throw "$($program.FullName) is not signed with the test certificate" }
  }
  Write-Host "$($programs.Count) programs signed, contents unchanged"
} finally {
  Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)"
  Remove-Item Env:WINDOWS_CERT_PFX, Env:WINDOWS_CERT_PASSWORD, Env:WINDOWS_CERT_ALLOW_UNTRUSTED -ErrorAction SilentlyContinue
  Remove-Item -Recurse -Force $work
}
