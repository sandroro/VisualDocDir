# Test of sign-packages.ps1 on Windows with a certificate made for the test:
# every Windows program in every package carries its signature, and the
# packages contain the same files as before.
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
  foreach ($package in Get-ChildItem $signed -File -Recurse -Include '*.zip', '*.vsix') {
    $relative = [IO.Path]::GetRelativePath($signed, $package.FullName)
    if ((Files $package.FullName) -ne (Files (Join-Path $source $relative))) { throw "$relative contains other files than before" }
    $folder = Join-Path $work "x-$($package.BaseName)"
    [IO.Compression.ZipFile]::ExtractToDirectory($package.FullName, $folder)
    $programs += Get-ChildItem $folder -Recurse -Filter '*.exe'
  }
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
