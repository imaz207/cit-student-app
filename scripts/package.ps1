#Requires -Version 5.1
<#
.SYNOPSIS
  Builds the CIT Student release (Windows x64), creates the NSIS installer, and
  collects the distribution artifacts (installer + portable exe + optional
  universal Android APK + SHA256SUMS.txt) in release\v<version>.

.DESCRIPTION
  Run from anywhere in the repository:

      powershell -ExecutionPolicy Bypass -File scripts\package.ps1

  Checks (svelte-check, cargo test, clippy) run first. Releases are unsigned by
  project decision; Windows SmartScreen may warn on first run. Pass -Android to
  also build the signed universal Android APK (requires Android SDK/NDK/JDK 17
  and the local keystore from scripts\android-keystore.ps1). See
  docs\PACKAGING.md.

.PARAMETER SkipChecks
  Skip svelte-check, cargo test and clippy (faster local packaging).

.PARAMETER Android
  Also build the signed universal Android APK and include it in the release
  folder and SHA256SUMS.txt.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipChecks
  powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -Android
#>
[CmdletBinding()]
param(
    [switch]$SkipChecks,
    [switch]$Android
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

# ---------------------------------------------------------- release build
Write-Step 'Building the release binary and NSIS installer (LTO; may take several minutes)'
Invoke-Checked { npm --prefix ui run tauri -- build } 'tauri build'

$androidApkSource = $null
if ($Android) {
    Write-Step 'Building the universal Android APK (signed locally; may take several minutes)'
    $androidScript = Join-Path $root 'scripts\android-build.ps1'
    Invoke-Checked { & powershell -NoProfile -ExecutionPolicy Bypass -File $androidScript -SkipChecks -NoCopy } 'android-build.ps1'
    $androidApkSource = Join-Path $root 'src-tauri\gen\android\app\build\outputs\apk\universal\release\app-universal-release.apk'
    if (-not (Test-Path -LiteralPath $androidApkSource)) {
        Stop-Packaging "Universal Android APK not found at $androidApkSource"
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
$artifacts = @($installerOut, $portableOut)
$apkName = "CIT-Student_${version}_universal.apk"
if ($androidApkSource) {
    $apkOut = Join-Path $outDir $apkName
    Copy-Item -LiteralPath $androidApkSource -Destination $apkOut -Force
    $artifacts += $apkOut
}

Write-Step 'Collecting artifacts and SHA-256 checksums'
$sumLines = @()
foreach ($file in $artifacts) {
    $item = Get-Item -LiteralPath $file
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    $sumLines += "$hash  $($item.Name)"
    $sizeMb = [math]::Round($item.Length / 1MB, 2)
    Write-Host ("  {0}  ({1} MB)" -f $item.Name, $sizeMb)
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
if ($androidApkSource) { Write-Host "  - $apkName" }
Write-Host "  - SHA256SUMS.txt"
Write-Host 'Note: the installer is unsigned (project decision) - Windows SmartScreen may warn on first run.' -ForegroundColor DarkYellow
