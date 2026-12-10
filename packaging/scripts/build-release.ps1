param(
    [string]$Configuration = "release",
    [string]$Version = "0.2.0"
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path "$PSScriptRoot\..\..").Path
$OutDir = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "=== Octavius Studio Native - Release Build $Version ($Configuration) ===" -ForegroundColor Cyan

# 1. Build desktop binary. The Cargo manifest lives in src-tauri and the bin
# target is octavius-tauri-shell (the shipped file is renamed on staging).
Write-Host "[1/6] Building OctaviusStudio.exe ($Configuration)..." -ForegroundColor Yellow
$TauriDir = Join-Path $Root "apps\desktop\src-tauri"
$Manifest = Join-Path $TauriDir "Cargo.toml"
if ($env:CARGO_TARGET_DIR) {
    $TargetDir = $env:CARGO_TARGET_DIR
} else {
    $TargetDir = Join-Path $TauriDir "target"
}
$ProfileDir = if ($Configuration -eq "release") { "release" } else { "debug" }
if ($Configuration -eq "release") {
    cargo build --release --manifest-path $Manifest --bin octavius-tauri-shell --features tauri/custom-protocol
} else {
    cargo build --manifest-path $Manifest --bin octavius-tauri-shell
}
$Exe = Join-Path $TargetDir "$ProfileDir\octavius-tauri-shell.exe"
if (-not (Test-Path $Exe)) { throw "Build failed - $Exe not found" }
Copy-Item $Exe -Destination (Join-Path $OutDir "OctaviusStudio.exe") -Force
Write-Host "  OK: $Exe -> dist\OctaviusStudio.exe" -ForegroundColor Green

# 2. Locate or stage FFmpeg
Write-Host "[2/6] Staging FFmpeg..." -ForegroundColor Yellow
$Ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
$Ffprobe = (Get-Command ffprobe -ErrorAction SilentlyContinue).Source
if (-not $Ffmpeg -or -not $Ffprobe) {
    Write-Host "  WARNING: ffmpeg/ffprobe not on PATH - ZIP/MSI will NOT bundle them." -ForegroundColor Yellow
    Write-Host "  A clean machine then needs ffmpeg.exe/ffprobe.exe next to OctaviusStudio.exe." -ForegroundColor Yellow
} else {
    Write-Host "  Found ffmpeg:  $Ffmpeg"
    Write-Host "  Found ffprobe: $Ffprobe"
}

# 2b. Stage the GStreamer runtime. It is MANDATORY: GStreamer is the only
# video decoder in the program-monitor preview path and there is no FFmpeg
# fallback. A clean machine must not need a globally installed SDK.
Write-Host "[2b/6] Staging GStreamer runtime (required)..." -ForegroundColor Yellow
$GstRoot = $env:GSTREAMER_ROOT_X86_64
if (-not $GstRoot) {
    $GstRoot = 'C:\Users\jishu\AppData\Local\Programs\gstreamer\1.0\msvc_x86_64'
}
if (-not (Test-Path (Join-Path $GstRoot 'bin\gstreamer-1.0-0.dll'))) {
    throw "GStreamer SDK not found at $GstRoot - the preview decoder is GStreamer-only"
}
$GstStage = Join-Path $TauriDir "gstreamer-runtime"
foreach ($sub in @('bin', 'lib\gstreamer-1.0', 'libexec\gstreamer-1.0')) {
    $src = Join-Path $GstRoot $sub
    $dst = Join-Path $GstStage $sub
    if (-not (Test-Path $src)) { throw "GStreamer SDK incomplete: missing $src" }
    New-Item -ItemType Directory -Force -Path $dst | Out-Null
    Copy-Item (Join-Path $src '*') -Destination $dst -Recurse -Force
}
$GstRequired = @(
    'bin\gstreamer-1.0-0.dll',
    'lib\gstreamer-1.0\gstcoreelements.dll',
    'lib\gstreamer-1.0\gstplayback.dll',
    'lib\gstreamer-1.0\gstapp.dll',
    'lib\gstreamer-1.0\gstvideoconvertscale.dll',
    'libexec\gstreamer-1.0\gst-plugin-scanner.exe'
)
foreach ($rel in $GstRequired) {
    if (-not (Test-Path (Join-Path $GstStage $rel))) {
        throw "staged GStreamer runtime is incomplete: missing $rel"
    }
}
Write-Host "  OK: GStreamer runtime staged from $GstRoot" -ForegroundColor Green

# 3. Create portable ZIP
Write-Host "[3/6] Creating portable ZIP..." -ForegroundColor Yellow
$StageDir = Join-Path $OutDir "OctaviusStudio-$Version-windows-x64"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
Copy-Item $Exe -Destination $StageDir
if ($Ffmpeg)  { Copy-Item $Ffmpeg  -Destination $StageDir }
if ($Ffprobe) { Copy-Item $Ffprobe -Destination $StageDir }
$GstStage = Join-Path $TauriDir "gstreamer-runtime"
if (-not (Test-Path (Join-Path $GstStage 'bin\gstreamer-1.0-0.dll'))) {
    throw "staged GStreamer runtime missing before ZIP packaging: $GstStage"
}
Copy-Item $GstStage -Destination (Join-Path $StageDir 'gstreamer-runtime') -Recurse -Force
# Windows resolves the executable's static GStreamer DLL imports before main.
# Co-locate the runtime DLLs with the executable so a clean machine does not
# need a globally installed SDK or a modified PATH.
Get-ChildItem (Join-Path $GstStage 'bin') -Filter '*.dll' | ForEach-Object {
    Copy-Item $_.FullName -Destination $StageDir -Force
}
$Readme = Join-Path $Root "docs\release\README.txt"
if (Test-Path $Readme) { Copy-Item $Readme -Destination $StageDir }

# The pinned Chromium browser runtime must ship inside the product. It is an
# internal runtime of Octavius Studio, not a second application: no Start Menu
# entry, no second taskbar icon, no shortcut. The build FAILS if it is
# incomplete or unpinned — a release whose browser is missing is a release
# whose entire Agent X browser feature is dead.
$BrowserRuntime = Join-Path $Root "apps\desktop\src-tauri\browser-runtime"
$BrowserManifest = Join-Path $BrowserRuntime "manifest.json"
if (-not (Test-Path $BrowserManifest)) {
    throw "browser runtime manifest missing: $BrowserManifest"
}
$Manifest = Get-Content $BrowserManifest -Raw | ConvertFrom-Json
foreach ($field in @("version", "chromiumVersion", "executable", "sha256", "license")) {
    $value = $Manifest.browser.$field
    if ([string]::IsNullOrWhiteSpace($value) -or $value -eq "REPLACE_ME") {
        throw "browser runtime manifest is not pinned: browser.$field is '$value'"
    }
}
foreach ($required in $Manifest.requiredFiles) {
    $path = Join-Path $BrowserRuntime $required
    if (-not (Test-Path $path)) {
        throw "browser runtime is incomplete: missing $required under apps\desktop\src-tauri\browser-runtime"
    }
}
$BrowserStage = Join-Path $StageDir "browser"
New-Item -ItemType Directory -Force -Path $BrowserStage | Out-Null
Get-ChildItem $BrowserRuntime | Where-Object { $_.Name -ne "manifest.json" -and $_.Name -ne "README.txt" } | ForEach-Object {
    Copy-Item $_.FullName -Destination $BrowserStage -Recurse
}
Copy-Item $BrowserManifest -Destination $BrowserStage
Write-Host "  OK: browser runtime $($Manifest.browser.product) $($Manifest.browser.version) staged" -ForegroundColor Green
$ZipPath = Join-Path $OutDir "OctaviusStudio-$Version-windows-x64.zip"
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath -Force
Write-Host "  OK: $ZipPath" -ForegroundColor Green

# 4. MSI (requires WiX v3 candle/light)
Write-Host "[4/6] Building MSI (requires WiX v3)..." -ForegroundColor Yellow
$WixProduct = Join-Path $Root "packaging\wix\Product.wxs"
$MsiPath = Join-Path $OutDir "OctaviusStudio-$Version-windows-x64.msi"
$candle = (Get-Command candle.exe -ErrorAction SilentlyContinue)
$light  = (Get-Command light.exe  -ErrorAction SilentlyContinue)
if ($candle -and $light -and $Ffmpeg -and $Ffprobe) {
    if (Test-Path $MsiPath) { Remove-Item -Force $MsiPath }
    $WixOut = Join-Path $OutDir "wixobj"
    New-Item -ItemType Directory -Force -Path $WixOut | Out-Null
    & $candle.Source $WixProduct -o (Join-Path $WixOut "Product.wixobj") `
        "-dSourceDir=$StageDir" "-dProductVersion=$Version"
    if ($LASTEXITCODE -ne 0) { throw "candle.exe failed ($LASTEXITCODE)" }
    & $light.Source (Join-Path $WixOut "Product.wixobj") -o $MsiPath -ext WixUIExtension -cultures:en-us `
        -sice:ICE08 2> $null
    if ($LASTEXITCODE -ne 0) { throw "light.exe failed ($LASTEXITCODE)" }
    Write-Host "  OK: $MsiPath" -ForegroundColor Green
} elseif (-not ($candle -and $light)) {
    Write-Host "  SKIP: WiX v3 (candle/light) not on PATH - install WiX Toolset v3.11+ to build MSI. ZIP still valid." -ForegroundColor Yellow
} else {
    Write-Host "  SKIP: ffmpeg/ffprobe missing - MSI requires them staged. ZIP still valid." -ForegroundColor Yellow
}

# 5. Version info & checksums
Write-Host "[5/6] Writing version info + SHA256SUMS..." -ForegroundColor Yellow
$Commit = (git -C $Root rev-parse --short HEAD 2>$null); if (-not $Commit) { $Commit = "unknown" }
$ExeHash    = (Get-FileHash $Exe -Algorithm SHA256).Hash
$ZipHash    = (Get-FileHash $ZipPath -Algorithm SHA256).Hash
$FfmpegHash = if ($Ffmpeg)  { (Get-FileHash $Ffmpeg  -Algorithm SHA256).Hash } else { "(absent)" }
$FfprobeHash= if ($Ffprobe) { (Get-FileHash $Ffprobe -Algorithm SHA256).Hash } else { "(absent)" }

@"
Octavius Studio Native $Version
Build:    $Configuration
Date:     $(Get-Date -Format "yyyy-MM-dd HH:mm:ss")
Commit:   $Commit
Exe:      $(Split-Path $Exe -Leaf)
Exe SHA256:      $ExeHash
ZIP SHA256:      $ZipHash
FFmpeg SHA256:   $FfmpegHash
FFprobe SHA256:  $FfprobeHash
"@ | Set-Content (Join-Path $OutDir "VERSION.txt") -Encoding UTF8

# Fresh (overwrite, never append) standard two-space SHA256SUMS for every shipped artifact.
$s = @()
$s += "$ExeHash     OctaviusStudio.exe"
$s += "$ZipHash     $(Split-Path $ZipPath -Leaf)"
if ($Ffmpeg)  { $s += "$FfmpegHash     ffmpeg.exe" }
if ($Ffprobe) { $s += "$FfprobeHash     ffprobe.exe" }
if (Test-Path $MsiPath) { $s += "$((Get-FileHash $MsiPath -Algorithm SHA256).Hash)     $(Split-Path $MsiPath -Leaf)" }
$s | Set-Content (Join-Path $OutDir "SHA256SUMS.txt") -Encoding UTF8
Write-Host "  OK: VERSION.txt + SHA256SUMS.txt" -ForegroundColor Green

# 6. Summary
Write-Host "[6/6] Artifacts in $OutDir" -ForegroundColor Cyan
Get-ChildItem $OutDir | Where-Object { -not $_.PSIsContainer } | Format-Table Name, Length, LastWriteTime -AutoSize
