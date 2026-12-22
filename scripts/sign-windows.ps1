# Authenticode signing for Windows release binaries.
#   sign-windows.ps1 <files>              sign with the certificate in WINDOWS_CERTIFICATE_BASE64
#                                         (a .pfx file, base64) and WINDOWS_CERTIFICATE_PASSWORD
#   sign-windows.ps1 -VerifyOnly <files>  fail unless every file has a trusted, timestamped signature
# -AllowUntrusted accepts a self-signed certificate (the signing check in CI).
param(
  [switch]$VerifyOnly,
  [switch]$AllowUntrusted,
  [Parameter(Mandatory, ValueFromRemainingArguments)][string[]]$Files
)
$ErrorActionPreference = "Stop"

if ($VerifyOnly) {
  foreach ($f in $Files) {
    $s = Get-AuthenticodeSignature -LiteralPath $f
    if (-not $s.SignerCertificate) { throw "$f is not signed." }
    if (-not $s.TimeStamperCertificate) { throw "$f has no timestamp, so the signature expires with the certificate." }
    if ($s.Status -ne "Valid" -and -not $AllowUntrusted) { throw "$f signature is $($s.Status): $($s.StatusMessage)" }
    Write-Host "$f signed by $($s.SignerCertificate.Subject) ($($s.Status))"
  }
  exit 0
}

if (-not $env:WINDOWS_CERTIFICATE_BASE64 -or -not $env:WINDOWS_CERTIFICATE_PASSWORD) {
  throw "Set WINDOWS_CERTIFICATE_BASE64 and WINDOWS_CERTIFICATE_PASSWORD to sign."
}
$signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\signtool.exe" |
  Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $signtool) { throw "signtool.exe not found (install the Windows SDK)." }
$pfx = Join-Path ([IO.Path]::GetTempPath()) "alder-sign-$PID.pfx"
[IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE_BASE64))
try {
  & $signtool.FullName sign /f $pfx /p $env:WINDOWS_CERTIFICATE_PASSWORD /fd SHA256 `
    /tr http://timestamp.digicert.com /td SHA256 /d ALDER @Files
  if ($LASTEXITCODE -ne 0) { throw "signtool failed with exit code $LASTEXITCODE." }
}
finally {
  Remove-Item -LiteralPath $pfx -Force
}
