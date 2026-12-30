# Generates the Android release keystore used to sign CIT Student APKs.
# The keystore and its password live outside the repository, under
# %USERPROFILE%\.android\. Never commit them. Back both files up: losing them
# means future APK updates can no longer be signed for the same app id.

$ErrorActionPreference = 'Stop'

$outDir = Join-Path $env:USERPROFILE '.android'
$keystore = Join-Path $outDir 'cit-student-release.jks'
$passwordFile = Join-Path $outDir 'cit-student-keystore-password.txt'
$alias = 'cit-student'

if ((Test-Path $keystore) -or (Test-Path $passwordFile)) {
    Write-Host "Keystore or password file already exists under $outDir; refusing to overwrite."
    Write-Host "  $keystore"
    Write-Host "  $passwordFile"
    exit 1
}

$keytool = $null
if ($env:JAVA_HOME) {
    $candidate = Join-Path $env:JAVA_HOME 'bin\keytool.exe'
    if (Test-Path $candidate) { $keytool = $candidate }
}
if (-not $keytool) {
    $cmd = Get-Command keytool.exe -ErrorAction SilentlyContinue
    if ($cmd) { $keytool = $cmd.Source }
}
if (-not $keytool) {
    throw 'keytool.exe not found. Install JDK 17 and set JAVA_HOME first.'
}

New-Item -ItemType Directory -Force -Path $outDir | Out-Null

# 40 characters, alphanumeric only, generated from the OS CSPRNG.
$bytes = New-Object byte[] 40
$rng = [Security.Cryptography.RandomNumberGenerator]::Create()
$rng.GetBytes($bytes)
$rng.Dispose()
$alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789'
$chars = New-Object char[] 40
for ($i = 0; $i -lt $chars.Length; $i++) {
    $chars[$i] = $alphabet[$bytes[$i] % $alphabet.Length]
}
$password = -join $chars

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[IO.File]::WriteAllText($passwordFile, $password + "`n", $utf8NoBom)

$env:CIT_ANDROID_KS_PASS = $password
try {
    & $keytool -genkeypair -v `
        -keystore $keystore `
        -storetype PKCS12 `
        -alias $alias `
        -keyalg RSA `
        -keysize 4096 `
        -validity 10000 `
        -dname 'CN=CIT Student, O=CIT Student, C=LY' `
        -storepass:env CIT_ANDROID_KS_PASS `
        -keypass:env CIT_ANDROID_KS_PASS
    if ($LASTEXITCODE -ne 0) { throw "keytool failed with exit code $LASTEXITCODE" }
}
finally {
    Remove-Item Env:CIT_ANDROID_KS_PASS -ErrorAction SilentlyContinue
}

# Restrict both files to the current user (SID avoids domain/name parsing issues).
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
& icacls $keystore /inheritance:r /grant:r "*$sid`:(F)" | Out-Null
& icacls $passwordFile /inheritance:r /grant:r "*$sid`:(F)" | Out-Null

Write-Host "Keystore:     $keystore"
Write-Host "Password file: $passwordFile"
Write-Host "Alias:        $alias"
Write-Host "Back up BOTH files to offline storage. Do not commit or upload them."
