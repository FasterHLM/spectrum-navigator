# Windows package of Spectrum Navigator: dist\spectrum-navigator_<ver>_windows-x86_64.zip
# with sn.exe signed by a self-signed code signing certificate (publisher "Spectrum
# Navigator") and sn.toml (portable settings), plus the guide and the format descriptions.
# Run: powershell -ExecutionPolicy Bypass -File packaging\windows.ps1
# Builds with build.ps1 first (the same toolchain and gnu-tools). The certificate is made
# once and kept in the current user's personal store (Cert:\CurrentUser\My), so every
# package is signed by the same one; Windows trusts it only once it is installed.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
& powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'build.ps1')
if ($LASTEXITCODE -ne 0) { throw "build.ps1 failed (exit code $LASTEXITCODE)" }

# The package version is the program's own; 2.0.0 is published as 2.0, 2.0.10 stays.
$ver = (Select-String -Path (Join-Path $root 'gui\Cargo.toml') -Pattern '^version = "(.*)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value -replace '^(\d+\.\d+)\.0$', '$1'

$subject = 'CN=Spectrum Navigator'
$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $subject -and $_.NotAfter -gt (Get-Date).AddDays(30) } |
    Sort-Object NotAfter -Descending | Select-Object -First 1
if (-not $cert) {
    $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $subject `
        -CertStoreLocation Cert:\CurrentUser\My -KeyAlgorithm RSA -KeyLength 3072 -NotAfter (Get-Date).AddYears(5)
    Write-Host "OK: new code signing certificate $($cert.Thumbprint)"
}

$dist = Join-Path $root 'dist'
# In the file names: 2.0 is published as 2_0f (SN_SUFFIX, as in release.yml).
$suffix = if ($null -ne $env:SN_SUFFIX) { $env:SN_SUFFIX } else { 'f' }
$tag = ($ver -replace '\.', '_') + $suffix
$name = "spectrum-navigator_${tag}_windows-x86_64"
$dir = Join-Path $dist $name
if (Test-Path $dir) { Remove-Item -Recurse -Force $dir }
New-Item -ItemType Directory -Force $dir | Out-Null
$exe = Join-Path $dir 'sn.exe'
Copy-Item (Join-Path $root 'target\release\sn.exe') $exe
$sig = Set-AuthenticodeSignature -FilePath $exe -Certificate $cert -HashAlgorithm SHA256 `
    -TimestampServer 'http://timestamp.digicert.com'
if (-not $sig.SignerCertificate) { throw "signing failed: $($sig.StatusMessage)" }
Copy-Item (Join-Path $root 'assets\sn.toml') $dir
Copy-Item (Join-Path $root 'LICENSE') $dir
# The guide and the format descriptions in four languages, as in bin\.
Copy-Item (Join-Path $root 'docs\read_me.ru.md') $dir
Copy-Item (Join-Path $root 'docs\formats.ru.md') $dir
Copy-Item (Join-Path $root 'docs\formats-spec.ru.md') $dir
foreach ($l in 'en', 'es', 'it', 'sk', 'cz', 'pl') {
    foreach ($d in 'read_me', 'formats', 'formats-spec') {
        Copy-Item (Join-Path $root "docs\$d.$l.md") $dir
    }
}
$zip = Join-Path $dist "$name.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path $dir -DestinationPath $zip
Remove-Item -Recurse -Force $dir
Write-Host "OK: $zip ($((Get-Item $zip).Length) bytes)"
