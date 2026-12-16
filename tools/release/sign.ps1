# Authenticode signature of the Windows binaries of a release (NFR-007):
#   pwsh -File tools/release/sign.ps1 <file.exe> [...]
#
# The code-signing certificate comes only from the environment (GitHub
# secrets in the release workflow), never from the repository or settings:
#   WINDOWS_CERT_PFX        PFX file, base64 encoded
#   WINDOWS_CERT_PASSWORD   its password
#   WINDOWS_TIMESTAMP_URL   RFC 3161 timestamp server (default DigiCert)
# The certificate is loaded in memory only; no key file is written.
# Without WINDOWS_CERT_PFX the files stay unsigned and a warning is printed.
# A certificate that Windows does not trust (self-signed, for tests) is
# refused unless WINDOWS_CERT_ALLOW_UNTRUSTED=1.
#
# dd:urn:uuid:f70380de-c6bf-4139-a0f1-747c6440a2e0?rel=implement

param([Parameter(Mandatory = $true, ValueFromRemainingArguments = $true)][string[]]$Files)
$ErrorActionPreference = 'Stop'

if (-not $env:WINDOWS_CERT_PFX) {
  Write-Host '::warning::WINDOWS_CERT_PFX is not set - Windows binaries stay unsigned'
  exit 0
}
$flags = [System.Security.Cryptography.X509Certificates.X509KeyStorageFlags]::EphemeralKeySet
$cert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new(
  [Convert]::FromBase64String($env:WINDOWS_CERT_PFX), $env:WINDOWS_CERT_PASSWORD, $flags)
if (-not $cert.HasPrivateKey) { throw 'The certificate in WINDOWS_CERT_PFX has no private key' }
$ts = if ($env:WINDOWS_TIMESTAMP_URL) { $env:WINDOWS_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }

foreach ($f in $Files) {
  $sig = Set-AuthenticodeSignature -FilePath $f -Certificate $cert -HashAlgorithm SHA256 -TimestampServer $ts
  if ($sig.Status -ne 'Valid' -and -not ($env:WINDOWS_CERT_ALLOW_UNTRUSTED -eq '1' -and $sig.SignerCertificate)) {
    throw "Signing $f failed: $($sig.Status) $($sig.StatusMessage)"
  }
  Write-Host "signed $f ($($sig.Status), $($cert.Subject))"
}
$cert.Dispose()
