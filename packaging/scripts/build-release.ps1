param(
    [string]$Configuration = "release",
    [string]$Version = "0.2.0"
)

$ErrorActionPreference = "Stop"
$Root = (Resolve-Path "$PSScriptRoot\..\..").Path
$OutDir = Join-Path $Root "dist"
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Write-Host "=== Octavius Studio Native — Release Build $Version ($Configuration) ===" -ForegroundColor Cyan

# 1. Build desktop binary
Write-Host "[1/5] Building OctaviusStudio.exe ($Configuration)..." -ForegroundColor Yellow
Push-Location "$Root\apps\desktop"
if ($Configuration -eq "release") {
    cargo build --release --bin OctaviusStudio
    $Exe = Join-Path $Root "apps\desktop\target\release\OctaviusStudio.exe"
} else {
    cargo build --bin OctaviusStudio
    $Exe = Join-Path $Root "apps\desktop\target\debug\OctaviusStudio.exe"
}
Pop-Location
if (-not (Test-Path $Exe)) { throw "Build failed — $Exe not found" }
Write-Host "  OK: $Exe" -ForegroundColor Green

# 2. Locate or stage FFmpeg
Write-Host "[2/5] Staging FFmpeg..." -ForegroundColor Yellow
$Ffmpeg = (Get-Command ffmpeg -ErrorAction SilentlyContinue).Source
$Ffprobe = (Get-Command ffprobe -ErrorAction SilentlyContinue).Source
if (-not $Ffmpeg) {
    Write-Host "  WARNING: ffmpeg not on PATH — installer will not include it. Place ffmpeg.exe/ffprobe.exe next to OctaviusStudio.exe for non-dev installs." -ForegroundColor Yellow
} else {
    Write-Host "  Found: $Ffmpeg"
    Write-Host "  Found: $Ffprobe"
}

# 3. Create portable ZIP
Write-Host "[3/5] Creating portable ZIP..." -ForegroundColor Yellow
$StageDir = Join-Path $OutDir "OctaviusStudio-$Version-portable"
if (Test-Path $StageDir) { Remove-Item -Recurse -Force $StageDir }
New-Item -ItemType Directory -Force -Path $StageDir | Out-Null
Copy-Item $Exe -Destination $StageDir
if ($Ffmpeg) { Copy-Item $Ffmpeg -Destination $StageDir }
if ($Ffprobe) { Copy-Item $Ffprobe -Destination $StageDir }
Copy-Item "$Root\docs\release\README.txt" -Destination $StageDir -ErrorAction SilentlyContinue
$ZipPath = Join-Path $OutDir "OctaviusStudio-$Version-windows-x64.zip"
if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
Compress-Archive -Path "$StageDir\*" -DestinationPath $ZipPath -Force
Write-Host "  OK: $ZipPath" -ForegroundColor Green

# 4. MSI (requires WiX Toolset)
Write-Host "[4/5] Building MSI (requires WiX)..." -ForegroundColor Yellow
$WixProduct = Join-Path $Root "packaging\wix\Product.wxs"
if ((Get-Command candle.exe -ErrorAction SilentlyContinue) -and (Get-Command light.exe -ErrorAction SilentlyContinue)) {
    $WixOut = Join-Path $OutDir "wixobj"
    New-Item -ItemType Directory -Force -Path $WixOut | Out-Null
    & candle.exe $WixProduct -o (Join-Path $WixOut "Product.wixobj") -dSourceDir=$StageDir
    & light.exe (Join-Path $WixOut "Product.wixobj") -o (Join-Path $OutDir "OctaviusStudio-$Version-windows-x64.msi")
    Write-Host "  OK: MSI built" -ForegroundColor Green
} else {
    Write-Host "  SKIP: WiX not installed — install WiX Toolset v3.11 to build MSI. ZIP is still valid." -ForegroundColor Yellow
}

# 5. Version info & checksums
Write-Host "[5/5] Writing version info..." -ForegroundColor Yellow
$Hash = (Get-FileHash $Exe -Algorithm SHA256).Hash
@"
Octavius Studio Native $Version
Build: $Configuration
Date: $(Get-Date -Format "yyyy-MM-dd HH:mm:ss")
Commit: $(git -C $Root rev-parse --short HEAD 2>$null || "unknown")
Exe SHA256: $Hash
"@ | Set-Content (Join-Path $OutDir "VERSION.txt")
Get-FileHash $ZipPath -Algorithm SHA256 | Format-List | Out-File (Join-Path $OutDir "SHA256SUMS.txt") -Append
Write-Host "  OK: VERSION.txt + SHA256SUMS.txt" -ForegroundColor Green

Write-Host "`n=== Done. Artifacts in $OutDir ===" -ForegroundColor Cyan
Get-ChildItem $OutDir | Format-Table Name, Length, LastWriteTime
