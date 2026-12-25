# Test of sign-packages.ps1 on Windows with a certificate made for the test:
# every Windows program in every package carries its signature, and the
# packages contain the same files as before. Also with programs signed
# elsewhere (-Programs), which must be signed and the same programs.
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
  $version = (Select-String -Path (Join-Path $PSScriptRoot '../../Cargo.toml') -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value

  function Files([string]$archive) {
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try { ($zip.Entries.FullName | Sort-Object) -join "`n" } finally { $zip.Dispose() }
  }
  function Check([string]$signed) {
    $source = (Resolve-Path $Packages).Path
    $programs = @(Get-ChildItem $signed -Filter '*.exe')
    foreach ($package in Get-ChildItem $signed -File -Recurse -Include '*.zip', '*.vsix') {
      $relative = [IO.Path]::GetRelativePath($signed, $package.FullName)
      if ((Files $package.FullName) -ne (Files (Join-Path $source $relative))) { throw "$relative contains other files than before" }
      $folder = Join-Path $work "x-$([guid]::NewGuid())"
      [IO.Compression.ZipFile]::ExtractToDirectory($package.FullName, $folder)
      $programs += Get-ChildItem $folder -Recurse -Filter '*.exe'
    }
    # Server alone, app and server in the zip, server in the VSIX and in the store package for Windows.
    if ($programs.Count -ne 5) { throw "5 programs expected, found $($programs.Count)" }
    foreach ($program in $programs) {
      $thumbprint = (Get-AuthenticodeSignature $program.FullName).SignerCertificate.Thumbprint
      if ($thumbprint -ne $cert.Thumbprint) { throw "$($program.FullName) is not signed with the test certificate" }
      # What the SignPath configuration asks for (.signpath/artifact-configurations).
      $info = (Get-Item $program.FullName).VersionInfo
      if ($info.ProductName -ne 'VisualDocDir' -or $info.ProductVersion -ne $version) {
        throw "$($program.FullName): product '$($info.ProductName)' '$($info.ProductVersion)', expected VisualDocDir $version"
      }
    }
    Write-Host "$($programs.Count) programs signed, contents unchanged"
  }

  $signed = Join-Path $work 'signed'
  & (Join-Path $PSScriptRoot 'sign-packages.ps1') $Packages $signed
  Check $signed

  # Programs signed elsewhere, as SignPath returns them.
  $programs = New-Item -ItemType Directory -Path (Join-Path $work 'programs')
  Copy-Item (Join-Path $signed 'vdd-lsp-*-windows-x64.exe') (Join-Path $programs 'vdd-lsp.exe')
  $app = Join-Path $work 'app'
  [IO.Compression.ZipFile]::ExtractToDirectory((Get-Item (Join-Path $signed '*-windows-x64.zip')).FullName, $app)
  Copy-Item (Get-ChildItem $app -Recurse -Filter 'VisualDocDir.exe').FullName $programs
  $again = Join-Path $work 'signed-elsewhere'
  & (Join-Path $PSScriptRoot 'sign-packages.ps1') $Packages $again -Programs $programs
  Check $again

  function Refused([string]$what, [string]$message) {
    $refused = $null
    try { & (Join-Path $PSScriptRoot 'sign-packages.ps1') $Packages (Join-Path $work ([guid]::NewGuid())) -Programs $programs } catch { $refused = "$_" }
    if ($refused -notmatch $message) { throw "$what was not refused: $refused" }
    Write-Host "refused: $what"
  }
  $env:WINDOWS_CERT_ALLOW_UNTRUSTED = '0'
  Refused 'untrusted certificate' 'no valid signature'
  $env:WINDOWS_CERT_ALLOW_UNTRUSTED = '1'
  Copy-Item (Join-Path $programs 'VisualDocDir.exe') (Join-Path $programs 'vdd-lsp.exe') -Force
  Refused 'other program' 'not the program of the packages'
  Copy-Item (Join-Path $Packages 'vdd-lsp-*-windows-x64.exe') (Join-Path $programs 'vdd-lsp.exe') -Force
  Refused 'unsigned program' 'no valid signature'
} finally {
  Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)"
  Remove-Item Env:WINDOWS_CERT_PFX, Env:WINDOWS_CERT_PASSWORD, Env:WINDOWS_CERT_ALLOW_UNTRUSTED -ErrorAction SilentlyContinue
  Remove-Item -Recurse -Force $work
}
