#Requires -Version 5.1
<#
.SYNOPSIS
  Builds the CIT Student release (Windows x64), creates the NSIS installer,
  optionally signs every binary with Authenticode, and collects the release
  artifacts (installer + portable exe + SHA256SUMS.txt) in release\v<version>.

.DESCRIPTION
  Run from anywhere:

      powershell -ExecutionPolicy Bypass -File scripts\package.ps1

  Checks (svelte-check, cargo test, clippy) run first. Use -SkipChecks to skip them.

  Code signing is optional. To sign, install your code-signing certificate
  (with its private key) in Cert:\CurrentUser\My and pass its SHA-1 thumbprint,
  either with -CertThumbprint or the CIT_SIGN_THUMBPRINT environment variable:

      $env:CIT_SIGN_THUMBPRINT = "A1B2C3..."
      powershell -ExecutionPolicy Bypass -File scripts\package.ps1

  signtool.exe (Windows SDK Signing Tools) is required for signing.

.PARAMETER SkipChecks
  Skip svelte-check, cargo test and clippy (faster local packaging).

.PARAMETER CertThumbprint
  SHA-1 thumbprint of the Authenticode certificate in Cert:\CurrentUser\My.
  Defaults to the CIT_SIGN_THUMBPRINT environment variable.

.PARAMETER TimestampUrl
  RFC 3161 timestamp server used while signing.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipChecks
#>
[CmdletBinding()]
param(
    [switch]$SkipChecks,
    [string]$CertThumbprint = $env:CIT_SIGN_THUMBPRINT,
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
# Tauri CLI occasionally fails to find cargo when PATH contains a stray quote.
$env:PATH = $env:PATH -replace '"', ''

function Write-Step([string]$Text) {
    Write-Host ""
    Write-Host "==> $Text" -ForegroundColor Cyan
}

function Stop-Packaging([string]$Text) {
    Write-Host ""
    Write-Host "FAILED: $Text" -ForegroundColor Red
    exit 1
}

function Invoke-Checked([scriptblock]$Block, [string]$What) {
    # Native tools (cargo, npm, tauri) write progress to stderr. With
    # ErrorActionPreference=Stop, Windows PowerShell 5.1 would turn those lines
    # into terminating errors when the caller redirects output, so relax it
    # while the tool runs and rely on the exit code instead.
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Block
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    if ($code -ne 0) { Stop-Packaging "$What exited with code $code" }
}

$confPath = Join-Path $root 'src-tauri\tauri.conf.json'
$conf = Get-Content -LiteralPath $confPath -Raw -Encoding UTF8 | ConvertFrom-Json
$version = [string]$conf.version
if (-not $version) { Stop-Packaging 'Could not read the version from src-tauri\tauri.conf.json' }

Write-Host "CIT Student packaging - version $version" -ForegroundColor White

# ------------------------------------------------------------------ checks
if (-not $SkipChecks) {
    Write-Step 'Frontend type check (svelte-check)'
    Invoke-Checked { npm --prefix ui run check } 'svelte-check'

    Write-Step 'Workspace tests (cargo test)'
    Invoke-Checked { cargo test --workspace } 'cargo test'

    Write-Step 'Lints (cargo clippy)'
    Invoke-Checked { cargo clippy --workspace --all-targets -- -D warnings } 'cargo clippy'
} else {
    Write-Host 'Skipping checks (-SkipChecks).' -ForegroundColor Yellow
}

# ------------------------------------------------------- optional signing
$thumb = ''
$signing = $false
if ($CertThumbprint) {
    $thumb = ($CertThumbprint -replace '\s', '').ToUpperInvariant()
    Write-Step "Code signing certificate $thumb"
    $cert = Get-ChildItem 'Cert:\CurrentUser\My' |
        Where-Object { $_.Thumbprint -eq $thumb } |
        Select-Object -First 1
    if (-not $cert) {
        Stop-Packaging "Certificate $thumb was not found in Cert:\CurrentUser\My (current user's personal store)."
    }
    if (-not $cert.HasPrivateKey) {
        Stop-Packaging "Certificate $thumb has no private key and cannot sign."
    }
    $signtoolCmd = Get-Command 'signtool.exe' -ErrorAction SilentlyContinue
    if ($signtoolCmd) {
        $signtoolPath = $signtoolCmd.Source
    } else {
        $signtoolPath = $null
        $kitsRoot = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
        if (Test-Path -LiteralPath $kitsRoot) {
            $candidate = Get-ChildItem -LiteralPath $kitsRoot -Recurse -Filter 'signtool.exe' -ErrorAction SilentlyContinue |
                Where-Object { $_.FullName -match '\\x64\\' } |
                Sort-Object FullName -Descending |
                Select-Object -First 1
            if ($candidate) {
                $signtoolPath = $candidate.FullName
                $env:PATH = "$($candidate.Directory.FullName);$env:PATH"
            }
        }
    }
    if (-not $signtoolPath) {
        Stop-Packaging 'signtool.exe was not found. Install the Windows SDK Signing Tools (or add signtool.exe to PATH) and retry.'
    }
    Write-Host "  Subject:  $($cert.Subject)"
    Write-Host "  Expires:  $($cert.NotAfter)"
    Write-Host "  signtool: $signtoolPath"
    Write-Host "  Timestamp: $TimestampUrl"
    $signing = $true
} else {
    Write-Host 'Code signing: skipped (project releases are unsigned; pass -CertThumbprint only if you ever want to sign).' -ForegroundColor Yellow
}

# ---------------------------------------------------------- release build
$buildArgs = @('build')
$overridePath = $null
if ($signing) {
    # Passed as a temporary --config patch so tauri.conf.json itself never
    # contains certificate details.
    $override = @{
        bundle = @{
            windows = @{
                certificateThumbprint = $thumb
                digestAlgorithm       = 'sha256'
                timestampUrl          = $TimestampUrl
                tsp                   = $true
            }
        }
    } | ConvertTo-Json -Depth 6
    $overridePath = Join-Path $env:TEMP ("cit-signing-" + [guid]::NewGuid().ToString('N') + '.json')
    [IO.File]::WriteAllText($overridePath, $override, (New-Object Text.UTF8Encoding($false)))
    $buildArgs += @('--config', $overridePath)
}

Write-Step 'Building the release binary and NSIS installer (LTO; may take several minutes)'
try {
    Invoke-Checked { & npm --prefix ui run tauri -- @buildArgs } 'tauri build'
} finally {
    if ($overridePath -and (Test-Path -LiteralPath $overridePath)) {
        Remove-Item -LiteralPath $overridePath -Force -ErrorAction SilentlyContinue
    }
}

# ------------------------------------------------------------- artifacts
$releaseExe = Join-Path $root 'target\release\cit-student-app.exe'
$nsisDir = Join-Path $root 'target\release\bundle\nsis'
if (-not (Test-Path -LiteralPath $releaseExe)) {
    Stop-Packaging "Release binary not found at $releaseExe"
}
$installer = Get-ChildItem -LiteralPath $nsisDir -Filter "CIT Student_${version}_*-setup.exe" -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
if (-not $installer) {
    Stop-Packaging "NSIS installer for version $version was not found in $nsisDir"
}

$outDir = Join-Path $root "release\v$version"
if (Test-Path -LiteralPath $outDir) {
    Remove-Item -LiteralPath $outDir -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

# Artifact names use hyphens (no spaces) so download URLs and GitHub release
# assets stay clean.
$installerName = "CIT-Student_${version}_x64-setup.exe"
$installerOut = Join-Path $outDir $installerName
$portableName = "CIT-Student_${version}_x64-portable.exe"
$portableOut = Join-Path $outDir $portableName
Copy-Item -LiteralPath $installer.FullName -Destination $installerOut -Force
Copy-Item -LiteralPath $releaseExe -Destination $portableOut -Force

Write-Step 'Collecting artifacts, hashes and signature status'
$sumLines = @()
$signatureBroken = $false
foreach ($file in @($installerOut, $portableOut)) {
    $item = Get-Item -LiteralPath $file
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    $sumLines += "$hash  $($item.Name)"
    $sig = Get-AuthenticodeSignature -LiteralPath $file
    $status = [string]$sig.Status
    if ($signing -and $status -ne 'Valid') { $signatureBroken = $true }
    $sizeMb = [math]::Round($item.Length / 1MB, 2)
    Write-Host ("  {0}  ({1} MB, signature: {2})" -f $item.Name, $sizeMb, $status)
    Write-Host ("    sha256: {0}" -f $hash)
}

$sumPath = Join-Path $outDir 'SHA256SUMS.txt'
[IO.File]::WriteAllText($sumPath, (($sumLines -join "`n") + "`n"), (New-Object Text.UTF8Encoding($false)))

$exeVersion = (Get-Item -LiteralPath $portableOut).VersionInfo
if ($exeVersion.FileVersion -and ($exeVersion.FileVersion -notlike "$version*")) {
    Stop-Packaging "Built binary reports version '$($exeVersion.FileVersion)' but tauri.conf.json says $version"
}

Write-Host ""
Write-Host "Release artifacts are in: $outDir" -ForegroundColor Green
Write-Host "  - $installerName  ->  release\v$version\"
Write-Host "  - $portableName"
Write-Host "  - SHA256SUMS.txt"

if ($signatureBroken) {
    Stop-Packaging 'Signing was requested but at least one artifact is not validly signed (see status above).'
}
if (-not $signing) {
    Write-Host 'Note: the installer is unsigned (project decision) - Windows SmartScreen may warn on first run.' -ForegroundColor DarkYellow
}
