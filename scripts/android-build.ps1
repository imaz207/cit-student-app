#Requires -Version 5.1
<#
.SYNOPSIS
  Builds the CIT Student Android APK (universal: arm64-v8a, armeabi-v7a, x86_64).

.DESCRIPTION
  Prepares the generated Tauri Android project (src-tauri/gen/android), applies
  the local build patches (path check for non-ASCII checkout folders, bundling
  the private exports folder in the app FileProvider, Android launcher icons and
  splash colours from icons/logo-1024.png, release signing via environment
  variables so the keystore password never touches the repository), then runs
  the Tauri CLI.

  Release builds require the keystore created by scripts\android-keystore.ps1
  under %USERPROFILE%\.android. The keystore and password are never committed
  or uploaded to CI.

.PARAMETER DebugBuild
  Build a debug APK (x86_64 emulator testing) without release signing.

.PARAMETER SkipChecks
  Skip svelte-check / cargo tests before building.

.PARAMETER NoCopy
  Do not copy the finished APK into release\v<version>\.

.PARAMETER VerifyReleaseManifestOnly
  Prepare the generated Android project, merge the universal release manifest
  with Gradle and verify that cleartext traffic and backup are disabled, without
  requiring signing keys or building an APK.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File scripts\android-build.ps1 -DebugBuild
  powershell -ExecutionPolicy Bypass -File scripts\android-build.ps1 -SkipChecks
#>
[CmdletBinding()]
param(
    [switch]$DebugBuild,
    [switch]$SkipChecks,
    [switch]$NoCopy,
    [switch]$VerifyReleaseManifestOnly
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$env:PATH = $env:PATH -replace '"', ''

function Write-Step([string]$Text) {
    Write-Host ""
    Write-Host "==> $Text" -ForegroundColor Cyan
}

function Stop-Build([string]$Text) {
    Write-Host ""
    Write-Host "FAILED: $Text" -ForegroundColor Red
    exit 1
}

function Invoke-Checked([scriptblock]$Block, [string]$What) {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & $Block
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    if ($code -ne 0) { Stop-Build "$What exited with code $code" }
}

function Write-Utf8([string]$Path, [string]$Text) {
    $dir = Split-Path -Parent $Path
    if ($dir -and -not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
    }
    [IO.File]::WriteAllText($Path, $Text, (New-Object Text.UTF8Encoding($false)))
}

function Add-LineIfMissing([string]$Path, [string]$Line) {
    $text = ''
    if (Test-Path -LiteralPath $Path) { $text = [IO.File]::ReadAllText($Path) }
    if ($text -notmatch [regex]::Escape($Line)) {
        if ($text.Length -gt 0 -and -not $text.EndsWith("`n")) { $text += "`n" }
        $text += $Line + "`n"
        Write-Utf8 $Path $text
    }
}

function Assert-SecureManifest([string]$Path, [string]$ExpectedCleartext) {
    if (-not (Test-Path -LiteralPath $Path)) { Stop-Build "Merged manifest not found: $Path" }
    $doc = New-Object System.Xml.XmlDocument
    $doc.LoadXml([IO.File]::ReadAllText($Path))
    $app = $doc.SelectSingleNode('/manifest/application')
    if (-not $app) { Stop-Build "Manifest lacks <application>: $Path" }
    $ns = 'http://schemas.android.com/apk/res/android'
    if ($app.GetAttribute('allowBackup', $ns) -ne 'false') {
        Stop-Build "Manifest does not disable Android backup (allowBackup=false): $Path"
    }
    if ($app.GetAttribute('fullBackupContent', $ns) -notmatch 'backup_rules') {
        Stop-Build "Manifest lacks fullBackupContent backup rules: $Path"
    }
    if ($app.GetAttribute('dataExtractionRules', $ns) -notmatch 'data_extraction_rules') {
        Stop-Build "Manifest lacks dataExtractionRules: $Path"
    }
    $cleartext = $app.GetAttribute('usesCleartextTraffic', $ns)
    if ($cleartext -ne $ExpectedCleartext) {
        Stop-Build "Manifest usesCleartextTraffic='$cleartext' (expected '$ExpectedCleartext'): $Path"
    }
}

function Get-GradleBlock([string]$Text, [string]$Pattern, [string]$What) {
    $m = [regex]::Match($Text, $Pattern)
    if (-not $m.Success) {
        Stop-Build "Could not find $What in app/build.gradle.kts (Android template shape changed)"
    }
    $open = $Text.IndexOf('{', $m.Index)
    if ($open -lt 0) {
        Stop-Build "Could not find opening brace for $What in app/build.gradle.kts"
    }
    $depth = 0
    for ($i = $open; $i -lt $Text.Length; $i++) {
        $ch = $Text[$i]
        if ($ch -eq '{') {
            $depth++
        } elseif ($ch -eq '}') {
            $depth--
            if ($depth -eq 0) {
                return @{ ContentStart = $open + 1; ContentEnd = $i }
            }
        }
    }
    Stop-Build "Could not find closing brace for $What in app/build.gradle.kts"
}

function Set-GradleManifestPlaceholder([string]$Text, [string]$Pattern, [string]$Value, [string]$Indent, [string]$What) {
    $range = Get-GradleBlock $Text $Pattern $What
    $block = $Text.Substring($range.ContentStart, $range.ContentEnd - $range.ContentStart)
    $assignmentPattern = 'manifestPlaceholders\s*\[\s*"usesCleartextTraffic"\s*\]\s*=\s*"[^"]*"'
    $assignmentLine = 'manifestPlaceholders["usesCleartextTraffic"] = "' + $Value + '"'
    if ($block -match $assignmentPattern) {
        $block = [regex]::Replace($block, $assignmentPattern, $assignmentLine)
    } else {
        $block = "`n" + $Indent + $assignmentLine + $block
    }
    return $Text.Substring(0, $range.ContentStart) + $block + $Text.Substring($range.ContentEnd)
}

# ------------------------------------------------------------ environment
$jdk = $env:JAVA_HOME
if (-not $jdk -or -not (Test-Path -LiteralPath (Join-Path $jdk 'bin\java.exe'))) {
    $jdk = 'C:\Android\jdk\jdk-17.0.21.1+2'
}
if (-not (Test-Path -LiteralPath (Join-Path $jdk 'bin\java.exe'))) {
    Stop-Build 'JDK 17 not found. Set JAVA_HOME first.'
}
$env:JAVA_HOME = $jdk

$sdk = $env:ANDROID_HOME
if (-not $sdk -or -not (Test-Path -LiteralPath $sdk)) { $sdk = $env:ANDROID_SDK_ROOT }
if (-not $sdk -or -not (Test-Path -LiteralPath $sdk)) { $sdk = 'C:\Android\sdk' }
if (-not (Test-Path -LiteralPath $sdk)) { Stop-Build 'Android SDK not found. Set ANDROID_HOME first.' }
$env:ANDROID_HOME = $sdk
$env:ANDROID_SDK_ROOT = $sdk

$ndk = $env:NDK_HOME
if (-not $ndk -or -not (Test-Path -LiteralPath (Join-Path $ndk 'source.properties'))) {
    $ndk = $null
    $ndkRoot = Join-Path $sdk 'ndk'
    if (Test-Path -LiteralPath $ndkRoot) {
        $candidate = Get-ChildItem -LiteralPath $ndkRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($candidate) { $ndk = $candidate.FullName }
    }
}
if (-not $ndk) { Stop-Build 'Android NDK not found. Set NDK_HOME first.' }
$env:NDK_HOME = $ndk

$nodeDir = 'C:\Program Files\nodejs'
if ((Test-Path -LiteralPath (Join-Path $nodeDir 'node.exe')) -and -not (Get-Command node -ErrorAction SilentlyContinue)) {
    $env:PATH = "$nodeDir;$env:PATH"
}
$buildTools = Get-ChildItem -LiteralPath (Join-Path $sdk 'build-tools') -Directory -ErrorAction SilentlyContinue |
    Sort-Object Name -Descending | Select-Object -First 1
$pathParts = @(
    (Join-Path $jdk 'bin'),
    (Join-Path $sdk 'platform-tools'),
    (Join-Path $sdk 'cmdline-tools\latest\bin')
)
if ($buildTools) { $pathParts += $buildTools.FullName }
$env:PATH = ($pathParts -join ';') + ';' + $env:PATH

# Non-ASCII checkout paths break the NDK linker on Windows; route Cargo's
# intermediate artifacts to an ASCII directory when needed.
$hasNonAscii = [bool]($root -match '[^\x00-\x7F]')
if ($hasNonAscii) {
    $targetDir = $env:CARGO_TARGET_DIR
    if (-not $targetDir -or ($targetDir -match '[^\x00-\x7F]')) {
        $local = $env:LOCALAPPDATA
        if (-not $local) { $local = $env:USERPROFILE }
        $targetDir = Join-Path $local 'cit-android-target'
        $env:CARGO_TARGET_DIR = $targetDir
    }
    Write-Host "Non-ASCII project path detected; CARGO_TARGET_DIR=$targetDir" -ForegroundColor DarkYellow
}

if (-not (Test-Path -LiteralPath (Join-Path $root 'ui\node_modules\@tauri-apps\cli\tauri.js'))) {
    Stop-Build 'Frontend dependencies missing. Run: npm --prefix ui ci'
}

$conf = Get-Content -LiteralPath (Join-Path $root 'src-tauri\tauri.conf.json') -Raw -Encoding UTF8 | ConvertFrom-Json
$version = [string]$conf.version
if (-not $version) { Stop-Build 'Could not read the version from src-tauri\tauri.conf.json' }

Write-Host "CIT Student Android build - version $version" -ForegroundColor White

# ------------------------------------------------------------------ checks
if (-not $SkipChecks -and -not $VerifyReleaseManifestOnly) {
    Write-Step 'Frontend type check (svelte-check)'
    Invoke-Checked { npm --prefix ui run check } 'svelte-check'
    Write-Step 'Workspace tests (cargo test)'
    Invoke-Checked { cargo test --workspace } 'cargo test'
}

# ------------------------------------------------------- generated project
$androidDir = Join-Path $root 'src-tauri\gen\android'
if (-not (Test-Path -LiteralPath (Join-Path $androidDir 'app\build.gradle.kts'))) {
    Write-Step 'Generating Android Studio project (tauri android init)'
    Invoke-Checked { node ui\node_modules\@tauri-apps\cli\tauri.js android init --ci } 'tauri android init'
}

Write-Step 'Preparing Android project (clean native libs, patches, icons)'
# Remove stale native libraries from previous builds/flavors so a universal
# APK never packages an old debug .so or an unintended ABI.
if (-not $VerifyReleaseManifestOnly) {
    $jniLibs = Join-Path $androidDir 'app\src\main\jniLibs'
    if (Test-Path -LiteralPath $jniLibs) {
        Remove-Item -LiteralPath $jniLibs -Recurse -Force
    }
    New-Item -ItemType Directory -Force -Path $jniLibs | Out-Null
}

# 1. Gradle path check + Kotlin compiler in-process fallback.
$gradleProps = Join-Path $androidDir 'gradle.properties'
Add-LineIfMissing $gradleProps 'android.overridePathCheck=true'

# 2. FileProvider paths: let the app FileProvider share private exports and
#    the in-app PDF preview (authority <applicationId>.fileprovider).
$filePaths = Join-Path $androidDir 'app\src\main\res\xml\file_paths.xml'
if (Test-Path -LiteralPath $filePaths) {
    $fp = [IO.File]::ReadAllText($filePaths)
    if ($fp -notmatch 'cit_exports') {
        $fp = $fp -replace '</paths>', ('  <files-path name="cit_exports" path="cit-exports/" />' + "`n</paths>")
        Write-Utf8 $filePaths $fp
    }
}

# 2b. Disable Android backup and device-to-device transfer of all local data.
#     The generated project is gitignored, so re-apply the manifest attributes
#     and exclusion rules on every build (in addition to the tracked manifest
#     and resources in crates/cit-mobile/android).
$backupRulesXml = @'
<?xml version="1.0" encoding="utf-8"?>
<!-- Disable all Android Auto Backup of local app data (Android 11 and lower). -->
<full-backup-content>
    <exclude domain="root" path="." />
    <exclude domain="file" path="." />
    <exclude domain="database" path="." />
    <exclude domain="sharedpref" path="." />
    <exclude domain="external" path="." />
</full-backup-content>
'@
$dataExtractionRulesXml = @'
<?xml version="1.0" encoding="utf-8"?>
<!-- Disable cloud backup and device-to-device transfer of local app data (Android 12+). -->
<data-extraction-rules>
    <cloud-backup>
        <exclude domain="root" path="." />
        <exclude domain="file" path="." />
        <exclude domain="database" path="." />
        <exclude domain="sharedpref" path="." />
        <exclude domain="external" path="." />
    </cloud-backup>
    <device-transfer>
        <exclude domain="root" path="." />
        <exclude domain="file" path="." />
        <exclude domain="database" path="." />
        <exclude domain="sharedpref" path="." />
        <exclude domain="external" path="." />
    </device-transfer>
</data-extraction-rules>
'@
$xmlResDir = Join-Path $androidDir 'app\src\main\res\xml'
Write-Utf8 (Join-Path $xmlResDir 'backup_rules.xml') $backupRulesXml
Write-Utf8 (Join-Path $xmlResDir 'data_extraction_rules.xml') $dataExtractionRulesXml
$manifestPath = Join-Path $androidDir 'app\src\main\AndroidManifest.xml'
if (-not (Test-Path -LiteralPath $manifestPath)) {
    Stop-Build "Android manifest not found: $manifestPath"
}
if (Test-Path -LiteralPath $manifestPath) {
    $manifestText = [IO.File]::ReadAllText($manifestPath)
    $manifestAttrs = @(
        @{ Name = 'android:allowBackup'; Value = 'false' },
        @{ Name = 'android:fullBackupContent'; Value = '@xml/backup_rules' },
        @{ Name = 'android:dataExtractionRules'; Value = '@xml/data_extraction_rules' },
        @{ Name = 'android:banner'; Value = '@mipmap/ic_launcher' }
    )
    $patchedManifest = [regex]::Replace($manifestText, '(?s)<application\b[^>]*>', {
        param($m)
        $tag = $m.Value
        foreach ($attr in $manifestAttrs) {
            if ($tag -notmatch ('\b' + [regex]::Escape($attr.Name) + '\s*=')) {
                $tag = $tag -replace '\s*>$', ("`n        " + $attr.Name + '="' + $attr.Value + '">')
            }
        }
        # Cleartext is controlled per build type via the Gradle placeholder
        # (false for release, true for debug), never hardcoded in the source
        # manifest.
        if ($tag -match 'android:usesCleartextTraffic\s*=') {
            $tag = [regex]::Replace($tag, 'android:usesCleartextTraffic\s*=\s*"[^"]*"', 'android:usesCleartextTraffic="${usesCleartextTraffic}"')
        } else {
            $tag = $tag -replace '\s*>$', ("`n        " + 'android:usesCleartextTraffic="${usesCleartextTraffic}"' + '>')
        }
        return $tag
    })
    # The template declares optional AndroidTV support (LEANBACK_LAUNCHER);
    # Android lint requires a TV banner (added above) and an explicit optional
    # touchscreen feature for shared phone/TV manifests.
    if ($patchedManifest -notmatch 'android\.hardware\.touchscreen') {
        $touchFeature = '<uses-feature android:name="android.hardware.touchscreen" android:required="false" />' + "`n    "
        $patchedManifest = $patchedManifest -replace '<application\b', ($touchFeature + '<application')
    }
    # Write unconditionally so Gradle always re-runs the manifest merger and
    # the post-build check below verifies a fresh merged/packaged manifest.
    Write-Utf8 $manifestPath $patchedManifest
}

# 3. Gradle Rust build task: Gradle calls back into the running Tauri CLI via
#    node for every target (the CLI builds the Rust library and copies it into
#    jniLibs). Make sure the generated task invokes node.exe explicitly with
#    the absolute path, since the template may record `node` without `.exe`.
$buildTask = Join-Path $androidDir 'buildSrc\src\main\java\ly\edu\cit\student\kotlin\BuildTask.kt'
if (Test-Path -LiteralPath $buildTask) {
    $nodeCmd = Get-Command node.exe -ErrorAction SilentlyContinue
    if (-not $nodeCmd) { $nodeCmd = Get-Command node -ErrorAction SilentlyContinue }
    if ($nodeCmd) {
        $nodeEscaped = $nodeCmd.Source -replace '\\', '\\'
        $bt = [IO.File]::ReadAllText($buildTask)
        $bt2 = [regex]::Replace($bt, 'val executable = """[^"]*"""', ('val executable = """' + $nodeEscaped + '"""'), 1)
        if ($bt2 -ne $bt) { Write-Utf8 $buildTask $bt2 }
    }
}

# 4. Release signing via environment variables (no secrets in the repo).
$appGradle = Join-Path $androidDir 'app\build.gradle.kts'
if (-not (Test-Path -LiteralPath $appGradle)) {
    Stop-Build "Android Gradle file not found: $appGradle"
}
# Cleartext HTTP is disabled for release and enabled only for debug builds.
# The generated project is gitignored, so enforce the manifest placeholders
# on every build.
$ag = [IO.File]::ReadAllText($appGradle)
$agBeforeCleartext = $ag
$ag = Set-GradleManifestPlaceholder $ag '(?m)^[ \t]*defaultConfig[ \t]*\{' 'false' '        ' 'defaultConfig block'
$ag = Set-GradleManifestPlaceholder $ag '(?m)^[ \t]*getByName\("debug"\)[ \t]*\{' 'true' '            ' 'debug buildType block'
if ($ag -ne $agBeforeCleartext) { Write-Utf8 $appGradle $ag }

if (Test-Path -LiteralPath $appGradle) {
    $ag = [IO.File]::ReadAllText($appGradle)
    if ($ag -notmatch 'CIT_ANDROID_KEYSTORE') {
        $signingVars = @'
val citKeystorePath = System.getenv("CIT_ANDROID_KEYSTORE") ?: ""
val citKeystorePass = System.getenv("CIT_ANDROID_KS_PASS") ?: ""
val citKeystoreAlias = System.getenv("CIT_ANDROID_KEY_ALIAS") ?: "cit-student"

'@
        $ag = $ag -replace '(?m)^android \{', ($signingVars + 'android {')
        $signingConfig = @'
    signingConfigs {
        create("release") {
            if (citKeystorePath.isNotEmpty()) {
                storeFile = file(citKeystorePath)
                storePassword = citKeystorePass
                keyAlias = citKeystoreAlias
                keyPassword = citKeystorePass
            }
        }
    }
    buildTypes {
'@
        $ag = $ag -replace '(?m)^    buildTypes \{', $signingConfig
        $ag = $ag -replace '(?m)^        getByName\("release"\) \{', "        getByName(`"release`") {`n            signingConfig = signingConfigs.getByName(`"release`")"
        Write-Utf8 $appGradle $ag
    }
    # Disable R8 shrinking/obfuscation for the release variant: the template
    # enables it by default, but JNI classes, Tauri plugin reflection, Android
    # Keystore helpers, WorkManager/Room and the android.print helpers rely on
    # class names and are safer and more predictable unminified.
    $ag = [IO.File]::ReadAllText($appGradle)
    $ag2 = [regex]::Replace($ag, 'optimization\s*\{\s*enable\s*=\s*true\s*\}', "optimization {`n                enable = false`n            }")
    if ($ag2 -ne $ag) { Write-Utf8 $appGradle $ag2 }
}

# 5. Launcher icons, adaptive icon and splash colours from the app logo.
$logoSrc = Join-Path $root 'src-tauri\icons\logo-1024.png'
if (-not (Test-Path -LiteralPath $logoSrc)) { Stop-Build "Logo not found: $logoSrc" }
Add-Type -AssemblyName System.Drawing
$resDir = Join-Path $androidDir 'app\src\main\res'
$densities = @(
    @{ name = 'mdpi'; legacy = 48; adaptive = 108 },
    @{ name = 'hdpi'; legacy = 72; adaptive = 162 },
    @{ name = 'xhdpi'; legacy = 96; adaptive = 216 },
    @{ name = 'xxhdpi'; legacy = 144; adaptive = 324 },
    @{ name = 'xxxhdpi'; legacy = 192; adaptive = 432 }
)
$logo = [System.Drawing.Image]::FromFile($logoSrc)
try {
    foreach ($d in $densities) {
        $folder = Join-Path $resDir ("mipmap-" + $d.name)
        New-Item -ItemType Directory -Force -Path $folder | Out-Null

        # Legacy square launcher icon.
        $bmp = New-Object System.Drawing.Bitmap $d.legacy, $d.legacy
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.DrawImage($logo, 0, 0, $d.legacy, $d.legacy)
        $g.Dispose()
        $bmp.Save((Join-Path $folder 'ic_launcher.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()

        # Legacy round launcher icon: circle crop of the logo (fills with the
        # logo's brand orange and keeps the graduation cap centred).
        $bmp = New-Object System.Drawing.Bitmap $d.legacy, $d.legacy
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath
        $path.AddEllipse(0, 0, $d.legacy, $d.legacy)
        $g.SetClip($path)
        $g.DrawImage($logo, 0, 0, $d.legacy, $d.legacy)
        $g.ResetClip()
        $path.Dispose()
        $g.Dispose()
        $bmp.Save((Join-Path $folder 'ic_launcher_round.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()

        # Adaptive icon foreground (full 108dp canvas; the orange background
        # colour blends with the logo so any launcher mask looks clean).
        $bmp = New-Object System.Drawing.Bitmap $d.adaptive, $d.adaptive
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.DrawImage($logo, 0, 0, $d.adaptive, $d.adaptive)
        $g.Dispose()
        $bmp.Save((Join-Path $folder 'ic_launcher_foreground.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
    }
} finally {
    $logo.Dispose()
}

$adaptiveXml = @'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
</adaptive-icon>
'@
$anydpi = Join-Path $resDir 'mipmap-anydpi-v26'
New-Item -ItemType Directory -Force -Path $anydpi | Out-Null
Write-Utf8 (Join-Path $anydpi 'ic_launcher.xml') $adaptiveXml
Write-Utf8 (Join-Path $anydpi 'ic_launcher_round.xml') $adaptiveXml

Write-Utf8 (Join-Path $resDir 'values\cit_app_colors.xml') @'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#EE7B34</color>
    <color name="cit_splash_background">#F6F3EE</color>
</resources>
'@
Write-Utf8 (Join-Path $resDir 'values-night\cit_app_colors.xml') @'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="ic_launcher_background">#EE7B34</color>
    <color name="cit_splash_background">#131519</color>
</resources>
'@

$themeXml = @'
<?xml version="1.0" encoding="utf-8"?>
<resources xmlns:tools="http://schemas.android.com/tools">
    <style name="Theme.cit_student_app" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:windowBackground">@color/cit_splash_background</item>
    </style>
</resources>
'@
Write-Utf8 (Join-Path $resDir 'values\themes.xml') $themeXml
Write-Utf8 (Join-Path $resDir 'values-night\themes.xml') $themeXml

$themeV31 = @'
<?xml version="1.0" encoding="utf-8"?>
<resources xmlns:tools="http://schemas.android.com/tools">
    <style name="Theme.cit_student_app" parent="Theme.Material3.DayNight.NoActionBar">
        <item name="android:windowSplashScreenBackground">@color/cit_splash_background</item>
        <item name="android:windowSplashScreenAnimatedIcon">@mipmap/ic_launcher_foreground</item>
        <item name="android:windowBackground">@color/cit_splash_background</item>
    </style>
</resources>
'@
$v31 = Join-Path $resDir 'values-v31'
$v31Night = Join-Path $resDir 'values-night-v31'
New-Item -ItemType Directory -Force -Path $v31 | Out-Null
New-Item -ItemType Directory -Force -Path $v31Night | Out-Null
Write-Utf8 (Join-Path $v31 'themes.xml') $themeV31
Write-Utf8 (Join-Path $v31Night 'themes.xml') $themeV31

if ($VerifyReleaseManifestOnly) {
    Write-Step 'Verifying universal release merged manifest (cleartext and backup disabled)'
    Push-Location $androidDir
    try {
        Invoke-Checked { .\gradlew.bat :app:processUniversalReleaseManifest --no-daemon } 'Gradle processUniversalReleaseManifest'
    } finally {
        Pop-Location
    }
    $releaseManifestRoot = Join-Path $androidDir 'app\build\intermediates\merged_manifests'
    $releaseManifest = Get-ChildItem -LiteralPath $releaseManifestRoot -Recurse -Filter 'AndroidManifest.xml' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -like '*universalRelease*' } |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    if (-not $releaseManifest) {
        Stop-Build "No universalRelease merged manifest found under $releaseManifestRoot"
    }
    Assert-SecureManifest $releaseManifest.FullName 'false'
    Write-Host ("  OK: " + $releaseManifest.FullName)
    exit 0
}

# ----------------------------------------------------------------- signing
$keystore = Join-Path $env:USERPROFILE '.android\cit-student-release.jks'
$passwordFile = Join-Path $env:USERPROFILE '.android\cit-student-keystore-password.txt'
$prevKeystore = $env:CIT_ANDROID_KEYSTORE
$prevKsPass = $env:CIT_ANDROID_KS_PASS
$prevKeyAlias = $env:CIT_ANDROID_KEY_ALIAS

function Assert-OutsideRepo([string]$Path, [string]$What) {
    $full = [IO.Path]::GetFullPath($Path)
    $rootFull = [IO.Path]::GetFullPath($root).TrimEnd('\', '/') + [IO.Path]::DirectorySeparatorChar
    if ($full.StartsWith($rootFull, [StringComparison]::OrdinalIgnoreCase)) {
        Stop-Build "$What must not be stored inside the repository."
    }
}

if (-not $DebugBuild) {
    # Prefer signing secrets supplied by the environment (e.g. CI secrets);
    # otherwise use the local files created by android-keystore.ps1.
    if ($env:CIT_ANDROID_KEYSTORE -and $env:CIT_ANDROID_KS_PASS) {
        if (-not (Test-Path -LiteralPath $env:CIT_ANDROID_KEYSTORE)) {
            Stop-Build "CIT_ANDROID_KEYSTORE does not exist: $($env:CIT_ANDROID_KEYSTORE)"
        }
        Assert-OutsideRepo $env:CIT_ANDROID_KEYSTORE 'Signing keystore'
        if (-not $env:CIT_ANDROID_KEY_ALIAS) { $env:CIT_ANDROID_KEY_ALIAS = 'cit-student' }
    } else {
        if (-not (Test-Path -LiteralPath $keystore) -or -not (Test-Path -LiteralPath $passwordFile)) {
            Stop-Build 'Release keystore not found. Set CIT_ANDROID_KEYSTORE/CIT_ANDROID_KS_PASS or run scripts\android-keystore.ps1 first (and back up both files).'
        }
        Assert-OutsideRepo $keystore 'Signing keystore'
        Assert-OutsideRepo $passwordFile 'Keystore password file'
        $pass = ([IO.File]::ReadAllText($passwordFile)).Trim()
        if (-not $pass) { Stop-Build "Keystore password file is empty: $passwordFile" }
        $env:CIT_ANDROID_KEYSTORE = $keystore
        $env:CIT_ANDROID_KS_PASS = $pass
        $env:CIT_ANDROID_KEY_ALIAS = 'cit-student'
    }
}

$expectedCertSha256 = $null
if (-not $DebugBuild) {
    $keytool = Join-Path $jdk 'bin\keytool.exe'
    if (-not (Test-Path -LiteralPath $keytool)) {
        Stop-Build "keytool.exe not found under JDK: $jdk"
    }
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $ktOut = (& $keytool '-J-Duser.language=en' '-J-Duser.country=US' -list -v `
            -keystore $env:CIT_ANDROID_KEYSTORE `
            -alias $env:CIT_ANDROID_KEY_ALIAS `
            -storepass:env CIT_ANDROID_KS_PASS 2>&1 | Out-String)
        $ktCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $previous
    }
    if ($ktCode -ne 0) { Stop-Build 'Could not read the signing certificate from the keystore.' }
    $m = [regex]::Match($ktOut, 'SHA256:\s*([0-9A-Fa-f:]+)')
    if ($m.Success) { $expectedCertSha256 = ($m.Groups[1].Value -replace ':','').ToLowerInvariant() }
    if (-not $expectedCertSha256) { Stop-Build 'Could not determine the expected signing certificate SHA-256.' }
}

try {
    $targets = @('aarch64', 'armv7', 'x86_64')
    if ($DebugBuild) { $targets = @('x86_64') }
    $cliArgs = @('ui\node_modules\@tauri-apps\cli\tauri.js', 'android', 'build', '--apk', '--ci', '--target') + $targets
    if ($DebugBuild) { $cliArgs += '--debug' }
    Write-Step ("Building Android APK (" + ($(if ($DebugBuild) { 'debug' } else { 'release' })) + "; targets: " + ($targets -join ', ') + ")")
    Invoke-Checked { & node @cliArgs } 'tauri android build'
} finally {
    if ($null -eq $prevKeystore) { Remove-Item Env:CIT_ANDROID_KEYSTORE -ErrorAction SilentlyContinue } else { $env:CIT_ANDROID_KEYSTORE = $prevKeystore }
    if ($null -eq $prevKsPass) { Remove-Item Env:CIT_ANDROID_KS_PASS -ErrorAction SilentlyContinue } else { $env:CIT_ANDROID_KS_PASS = $prevKsPass }
    if ($null -eq $prevKeyAlias) { Remove-Item Env:CIT_ANDROID_KEY_ALIAS -ErrorAction SilentlyContinue } else { $env:CIT_ANDROID_KEY_ALIAS = $prevKeyAlias }
}

$profileDir = if ($DebugBuild) { 'debug' } else { 'release' }
$profilePattern = if ($DebugBuild) { '*Debug*' } else { '*Release*' }
$expectedCleartext = if ($DebugBuild) { 'true' } else { 'false' }
$apk = Join-Path $androidDir ("app\build\outputs\apk\universal\$profileDir\app-universal-$profileDir.apk")
if (-not (Test-Path -LiteralPath $apk)) {
    Stop-Build "APK not found at $apk"
}

# Verify the freshly merged + packaged manifests (not just the source
# manifest) disable Android backup/device transfer and set the expected
# cleartext policy.
Write-Step 'Verifying freshly merged manifest backup and cleartext settings'
foreach ($manifestRootName in @('merged_manifests', 'packaged_manifests')) {
    $manifestRoot = Join-Path $androidDir ("app\build\intermediates\" + $manifestRootName)
    $freshManifest = Get-ChildItem -LiteralPath $manifestRoot -Recurse -Filter 'AndroidManifest.xml' -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -like $profilePattern } |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    if (-not $freshManifest) {
        Stop-Build "No $manifestRootName manifest found for the $profileDir build"
    }
    # Gradle may legitimately skip the manifest-merger task on incremental
    # builds when the source manifest content is unchanged, so validate the
    # generated merged/packaged output rather than relying on its mtime.
    Assert-SecureManifest $freshManifest.FullName $expectedCleartext
    Write-Host ("  OK: " + $freshManifest.FullName)
}

# ------------------------------------------------------------ verification
Write-Step 'Verifying APK (minSdk, ABIs, signature)'
$aapt = $null
if ($buildTools) {
    $candidate = Join-Path $buildTools.FullName 'aapt.exe'
    if (Test-Path -LiteralPath $candidate) { $aapt = $candidate }
}
# aapt is a native tool that cannot open paths containing non-ASCII
# characters on Windows, so verify a temporary ASCII-path copy.
$verifyApk = Join-Path $env:TEMP ("cit-student-verify-" + [guid]::NewGuid().ToString('N') + ".apk")
Copy-Item -LiteralPath $apk -Destination $verifyApk -Force
try {
    if ($aapt) {
        $badging = & $aapt dump badging $verifyApk 2>&1 | Out-String
        if ($badging -notmatch "sdkVersion:'24'") { Stop-Build 'APK minSdk is not 24' }
        $nativeLine = ''
        if ($badging -match "native-code:([^\r\n]*)") { $nativeLine = $Matches[1] }
        $expectedAbis = @('arm64-v8a', 'armeabi-v7a', 'x86_64')
        if ($DebugBuild) { $expectedAbis = @('x86_64') }
        foreach ($abi in $expectedAbis) {
            if ($nativeLine -notmatch ("'" + [regex]::Escape($abi) + "'")) {
                Stop-Build "APK is missing ABI $abi"
            }
        }
        if (-not $DebugBuild -and $nativeLine -match "'x86'") {
            Stop-Build 'Universal APK unexpectedly contains x86 libraries'
        }
    }
    if ($buildTools) {
        $aapt2 = Join-Path $buildTools.FullName 'aapt2.exe'
        if (Test-Path -LiteralPath $aapt2) {
            $xmltree = & $aapt2 dump xmltree $verifyApk --file AndroidManifest.xml 2>&1 | Out-String
            if ($LASTEXITCODE -ne 0) { Stop-Build 'aapt2 dump xmltree failed' }
            if ($xmltree -notmatch 'android:allowBackup\([^)]*\)=false') {
                Stop-Build 'APK manifest does not set allowBackup=false'
            }
            if ($xmltree -notmatch 'android:fullBackupContent\([^)]*\)=@0x[0-9a-fA-F]+') {
                Stop-Build 'APK manifest lacks fullBackupContent rules'
            }
            if ($xmltree -notmatch 'android:dataExtractionRules\([^)]*\)=@0x[0-9a-fA-F]+') {
                Stop-Build 'APK manifest lacks dataExtractionRules'
            }
            if ($xmltree -notmatch ('android:usesCleartextTraffic\([^)]*\)=' + $expectedCleartext)) {
                Stop-Build "APK manifest does not set usesCleartextTraffic=$expectedCleartext"
            }
        }
    }
    if (-not $DebugBuild -and $buildTools) {
        $apksigner = Join-Path $buildTools.FullName 'apksigner.bat'
        if (-not (Test-Path -LiteralPath $apksigner)) { Stop-Build "apksigner not found: $apksigner" }
        $previous = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $apksignerOut = (& $apksigner verify --verbose --print-certs $verifyApk 2>&1 | Out-String)
            $apksignerCode = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $previous
        }
        Write-Host $apksignerOut
        if ($apksignerCode -ne 0) { Stop-Build 'apksigner verify failed.' }
        if ($apksignerOut -notmatch 'Verified using v2 scheme \(APK Signature Scheme v2\): true') {
            Stop-Build 'APK is not verified with the v2 signature scheme.'
        }
        $signerMatch = [regex]::Match($apksignerOut, 'certificate SHA-256 digest:\s*([0-9a-fA-F]+)')
        if (-not $signerMatch.Success) { Stop-Build 'Could not read the APK signing certificate SHA-256 digest.' }
        $actualSha256 = $signerMatch.Groups[1].Value.ToLowerInvariant()
        if ($actualSha256 -ne $expectedCertSha256) {
            Stop-Build "APK signing certificate mismatch (expected $expectedCertSha256, got $actualSha256)."
        }
        Write-Host "  signing certificate SHA-256 verified: $actualSha256"
    }
} finally {
    Remove-Item -LiteralPath $verifyApk -Force -ErrorAction SilentlyContinue
}

$sizeMb = [math]::Round((Get-Item -LiteralPath $apk).Length / 1MB, 2)
$hash = (Get-FileHash -LiteralPath $apk -Algorithm SHA256).Hash.ToLowerInvariant()
Write-Host ("  APK: {0} ({1} MB)" -f $apk, $sizeMb)
Write-Host ("  sha256: {0}" -f $hash)

if (-not $DebugBuild -and -not $NoCopy) {
    $outDir = Join-Path $root "release\v$version"
    New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    $apkName = "CIT-Student_${version}_universal.apk"
    $apkOut = Join-Path $outDir $apkName
    Copy-Item -LiteralPath $apk -Destination $apkOut -Force
    Write-Host "Copied to release\v$version\$apkName" -ForegroundColor Green
}
