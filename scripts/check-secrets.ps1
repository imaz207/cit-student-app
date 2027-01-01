# Scans tracked files for accidentally committed signing material or private
# keys. Run locally and in CI before releasing.
#Requires -Version 5.1
$ErrorActionPreference = 'Stop'

$tracked = git ls-files
if ($LASTEXITCODE -ne 0) { throw 'git ls-files failed' }
$files = @($tracked | Where-Object { $_ })

$badExtensions = @(
    '.jks', '.keystore', '.p12', '.pfx', '.pem', '.key', '.ppk',
    '.mobileprovision', '.aab', '.apk'
)
$badNamePatterns = @(
    '(?i)(^|/)cit-student-keystore-password',
    '(?i)(^|/)keystore-password',
    '(?i)(^|/)id_rsa$',
    '(?i)(^|/)id_ed25519$'
)

$findings = New-Object System.Collections.Generic.List[string]
foreach ($file in $files) {
    $name = [IO.Path]::GetFileName($file)
    $ext = [IO.Path]::GetExtension($file).ToLowerInvariant()
    if ($badExtensions -contains $ext) {
        $findings.Add("forbidden file type: $file")
        continue
    }
    foreach ($pattern in $badNamePatterns) {
        if ($file -match $pattern -or $name -match $pattern) {
            $findings.Add("forbidden filename: $file")
            break
        }
    }
}

$keyMatches = git grep -I -n -E -e '-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----' -- . 2>$null
if ($LASTEXITCODE -eq 0 -and $keyMatches) {
    foreach ($line in @($keyMatches)) {
        $findings.Add("private key marker: $line")
    }
}

$secretAssignments = git grep -I -n -E -e 'CIT_ANDROID_KS_PASS[[:space:]]*=[[:space:]]*["'']?[A-Za-z0-9+/]{20,}' -- . 2>$null
if ($LASTEXITCODE -eq 0 -and $secretAssignments) {
    foreach ($line in @($secretAssignments)) {
        $findings.Add("hardcoded signing password: $line")
    }
}

if ($findings.Count -gt 0) {
    Write-Host 'FAILED: potential signing material or private keys found in tracked files:' -ForegroundColor Red
    foreach ($finding in $findings) { Write-Host "  - $finding" }
    exit 1
}
Write-Host 'OK: no tracked signing material or private keys found.' -ForegroundColor Green
