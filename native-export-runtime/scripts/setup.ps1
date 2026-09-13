#Requires -Version 5.1
<#
.SYNOPSIS
    Validates all prerequisites for building the Native Export Runtime.

.DESCRIPTION
    Checks Rust, toolchain, C++ compiler, FFmpeg, and Node.js.
    Optionally runs a full build.

.PARAMETER Build
    Run "cargo build" after validation (slower but confirms everything works).

.EXAMPLE
    .\setup.ps1
    .\setup.ps1 -Build
#>
param(
    [switch]$Build
)

$ErrorActionPreference = "Continue"
$passCount = 0
$failCount = 0
$totalChecks = 8

function Write-Check {
    param([int]$Num, [string]$Label, [string]$Status, [string]$Detail)
    $numStr = "[{0}/{1}]" -f $Num, $totalChecks
    if ($Status -eq "OK") {
        Write-Host "$numStr $Label" -NoNewline -ForegroundColor White
        Write-Host " ..... " -NoNewline -ForegroundColor DarkGray
        Write-Host "OK" -ForegroundColor Green -NoNewline
        if ($Detail) { Write-Host " ($Detail)" -ForegroundColor DarkGray }
        else { Write-Host "" }
        $script:passCount++
    } else {
        Write-Host "$numStr $Label" -NoNewline -ForegroundColor White
        Write-Host " ..... " -NoNewline -ForegroundColor DarkGray
        Write-Host "FAIL" -ForegroundColor Red -NoNewline
        if ($Detail) { Write-Host " ($Detail)" -ForegroundColor DarkGray }
        else { Write-Host "" }
        $script:failCount++
    }
}

function Find-ClExe {
    # 1. vswhere (most reliable - ships with VS Installer)
    $vswhere = "C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vsPath = & $vswhere -latest -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath 2>$null
        if ($vsPath) {
            $cl = Get-ChildItem "$vsPath\VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($cl) { return $cl.FullName }
        }
    }

    # 2. VCINSTALLDIR environment variable
    if ($env:VCINSTALLDIR) {
        $cl = Get-ChildItem "$env:VCINSTALLDIR\Tools\MSVC\*\bin\Hostx64\x64\cl.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($cl) { return $cl.FullName }
    }

    # 3. Get-Command (if cl.exe is on PATH via Developer Command Prompt)
    $cl = Get-Command cl.exe -ErrorAction SilentlyContinue
    if ($cl) { return $cl.Source }

    # 4. Known installation paths
    $searchPaths = @(
        "C:\Program Files\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe",
        "C:\Program Files (x86)\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\bin\Hostx64\x64\cl.exe"
    )
    foreach ($pattern in $searchPaths) {
        $cl = Get-ChildItem $pattern -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($cl) { return $cl.FullName }
    }

    return $null
}

Write-Host ""
Write-Host "=== Native Export Runtime - Setup ===" -ForegroundColor Cyan
Write-Host ""

# 1. rustc
$rustcVersion = $null
try { $rustcVersion = & rustc --version 2>&1 | Select-String -Pattern "rustc (\S+)" | ForEach-Object { $_.Matches.Groups[1].Value } } catch {}
if ($rustcVersion) {
    Write-Check 1 "rustc" "OK" $rustcVersion
} else {
    Write-Check 1 "rustc" "FAIL" "not found"
    Write-Host "    Install: https://rustup.rs" -ForegroundColor Yellow
}

# 2. cargo
$cargoVersion = $null
try { $cargoVersion = & cargo --version 2>&1 | Select-String -Pattern "cargo (\S+)" | ForEach-Object { $_.Matches.Groups[1].Value } } catch {}
if ($cargoVersion) {
    Write-Check 2 "cargo" "OK" $cargoVersion
} else {
    Write-Check 2 "cargo" "FAIL" "not found"
    Write-Host "    Reinstall Rust from https://rustup.rs" -ForegroundColor Yellow
}

# 3. rustup
$rustupVersion = $null
try { $rustupVersion = & rustup --version 2>&1 | Select-String -Pattern "rustup (\S+)" | ForEach-Object { $_.Matches.Groups[1].Value } } catch {}
if ($rustupVersion) {
    Write-Check 3 "rustup" "OK" $rustupVersion
} else {
    Write-Check 3 "rustup" "FAIL" "not found"
    Write-Host "    Install: https://rustup.rs" -ForegroundColor Yellow
}

# 4. Toolchain
$activeToolchain = $null
try { $activeToolchain = & rustup show active-toolchain 2>&1 | Out-String | ForEach-Object { $_.Trim() } } catch {}
if ($activeToolchain -match "msvc") {
    if ($activeToolchain -match "x86_64") {
        Write-Check 4 "Rust toolchain" "OK" $activeToolchain
    } else {
        Write-Check 4 "Rust toolchain" "FAIL" $activeToolchain
        Write-Host "    Wrong architecture. This project requires x86_64-pc-windows-msvc." -ForegroundColor Yellow
        Write-Host "    Fix: rustup default stable-x86_64-pc-windows-msvc" -ForegroundColor Yellow
    }
} elseif ($activeToolchain -match "gnu") {
    Write-Check 4 "Rust toolchain" "FAIL" $activeToolchain
    Write-Host "    Wrong toolchain. This project requires MSVC, not GNU." -ForegroundColor Yellow
    Write-Host "    Fix: rustup default stable-x86_64-pc-windows-msvc" -ForegroundColor Yellow
} else {
    Write-Check 4 "Rust toolchain" "FAIL" $(if ($activeToolchain) { $activeToolchain } else { "unknown" })
    Write-Host "    Fix: rustup default stable-x86_64-pc-windows-msvc" -ForegroundColor Yellow
}

# 5. Architecture
if ($activeToolchain -and $activeToolchain -match "x86_64") {
    Write-Check 5 "Architecture" "OK" "x86_64"
} else {
    Write-Check 5 "Architecture" "FAIL" $(if ($activeToolchain) { "not x86_64" } else { "unknown" })
    Write-Host "    This project requires x86_64-pc-windows-msvc." -ForegroundColor Yellow
}

# 6. C++ compiler
$clPath = Find-ClExe
if ($clPath) {
    Write-Check 6 "C++ compiler" "OK" "cl.exe found"
} else {
    Write-Check 6 "C++ compiler" "FAIL" "cl.exe not found"
    Write-Host ""
    Write-Host "    Visual Studio Build Tools are not installed." -ForegroundColor Yellow
    Write-Host ""
    Write-Host "    Install:" -ForegroundColor Yellow
    Write-Host "      1. Download Build Tools for Visual Studio 2022 from:" -ForegroundColor Yellow
    Write-Host "         https://visualstudio.microsoft.com/visual-cpp-build-tools/" -ForegroundColor Yellow
    Write-Host "      2. Select Desktop development with C++" -ForegroundColor Yellow
    Write-Host "      3. Complete installation" -ForegroundColor Yellow
    Write-Host "      4. Restart your terminal" -ForegroundColor Yellow
    Write-Host ""
    Write-Host "    Then run: .\scripts\setup.ps1" -ForegroundColor Yellow
}

# 7. FFmpeg
$ffmpegVersion = $null
try {
    $output = & ffmpeg -version 2>&1 | Select-Object -First 1
    if ($output -match "ffmpeg version (\S+)") { $ffmpegVersion = $Matches[1] }
} catch {}
if ($ffmpegVersion) {
    Write-Check 7 "FFmpeg" "OK" $ffmpegVersion
} else {
    Write-Check 7 "FFmpeg" "FAIL" "not found"
    Write-Host "    Install: https://ffmpeg.org and add to PATH" -ForegroundColor Yellow
}

# 8. Node.js
$nodeVersion = $null
try { $nodeVersion = & node --version 2>&1 } catch {}
if ($nodeVersion) {
    Write-Check 8 "Node.js" "OK" $nodeVersion
} else {
    Write-Check 8 "Node.js" "FAIL" "not found"
    Write-Host "    Install: https://nodejs.org" -ForegroundColor Yellow
}

# Summary
Write-Host ""
if ($failCount -eq 0) {
    Write-Host "All $totalChecks checks passed!" -ForegroundColor Green
} else {
    Write-Host "$passCount/$totalChecks checks passed, $failCount failed." -ForegroundColor Yellow
    Write-Host "Fix the issues above, then run this script again." -ForegroundColor Yellow
}

# Build (optional)
if ($Build -and $failCount -eq 0) {
    Write-Host ""
    Write-Host "Running cargo build..." -ForegroundColor Cyan
    Push-Location (Join-Path $PSScriptRoot "..")
    cargo build
    $buildExit = $LASTEXITCODE
    Pop-Location

    if ($buildExit -eq 0) {
        Write-Host "Build succeeded!" -ForegroundColor Green
    } else {
        Write-Host "Build failed (exit code $buildExit)." -ForegroundColor Red
    }
} elseif ($Build -and $failCount -gt 0) {
    Write-Host ""
    Write-Host "Skipping build - fix prerequisite failures first." -ForegroundColor Yellow
}

Write-Host ""
