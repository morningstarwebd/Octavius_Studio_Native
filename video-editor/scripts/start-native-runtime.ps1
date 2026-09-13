# start-native-runtime.ps1 — Build fresh, stop stale, start the native export
# runtime the editor's export flow connects to (ws://127.0.0.1:9876).
#
# Why this exists: the editor NEVER spawns the runtime — it connects to
# whatever process answers on port 9876. If an old binary is still running
# there, every export silently uses OLD code (missing transitions, old
# behavior). This script guarantees the freshly built binary is what serves.
#
# Usage:
#   powershell -ExecutionPolicy Bypass -File start-native-runtime.ps1
#   powershell -ExecutionPolicy Bypass -File start-native-runtime.ps1 -Port 9876 -Diag

param(
    [int]$Port = 9876,
    [switch]$Diag
)

$ErrorActionPreference = "Stop"
$repo = "D:\caption-tool-master\native-export-runtime"
$exe = Join-Path $repo "target\debug\native-export-runtime.exe"
$logDir = Join-Path $env:TEMP "native-export-runtime-logs"
New-Item -ItemType Directory -Path $logDir -Force | Out-Null

# 1. Build fresh (incremental — fast when unchanged)
Write-Host "[1/4] Building runtime..." -ForegroundColor Yellow
Push-Location $repo
cargo build -p ner-runtime
if ($LASTEXITCODE -ne 0) { Pop-Location; throw "cargo build failed" }
Pop-Location

# 2. Stop any stale instance (registration file or port holder)
Write-Host "[2/4] Stopping stale instances..." -ForegroundColor Yellow
& $exe --stop 2>$null | Out-Null
$svc = Join-Path $env:APPDATA "native-export-runtime\service.json"
if (Test-Path $svc) {
    try {
        $info = Get-Content $svc | ConvertFrom-Json
        if ($info.pid) {
            Stop-Process -Id $info.pid -Force -ErrorAction SilentlyContinue
            Write-Host "  killed stale PID $($info.pid)"
        }
    } catch {}
}
$conn = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
if ($conn) {
    Stop-Process -Id $conn[0].OwningProcess -Force -ErrorAction SilentlyContinue
    Write-Host "  killed port $Port holder PID $($conn[0].OwningProcess)"
    Start-Sleep -Seconds 1
}

# 3. Start fresh
Write-Host "[3/4] Starting runtime on port $Port..." -ForegroundColor Yellow
$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$args = @("--port", $Port)
if ($Diag) { $args += "--diag" }
$proc = Start-Process -FilePath $exe -ArgumentList $args -PassThru -NoNewWindow `
    -RedirectStandardOutput (Join-Path $logDir "runtime-$stamp-stdout.log") `
    -RedirectStandardError  (Join-Path $logDir "runtime-$stamp-stderr.log")
Start-Sleep -Seconds 2

# 4. Verify the NEW binary is the one listening
Write-Host "[4/4] Verifying..." -ForegroundColor Yellow
$listener = Get-NetTCPConnection -LocalPort $Port -State Listen -ErrorAction SilentlyContinue
if (-not $listener) { throw "Runtime failed to start on port $Port — check $logDir" }
$lproc = Get-Process -Id $listener[0].OwningProcess -ErrorAction SilentlyContinue
$build = (Get-Item $exe).LastWriteTime
Write-Host "  OK: PID $($listener[0].OwningProcess) path=$($lproc.Path)" -ForegroundColor Green
Write-Host "  binary built: $build" -ForegroundColor Green
Write-Host ""
Write-Host "Native Export Runtime is ready. The editor will connect to ws://127.0.0.1:$Port" -ForegroundColor Cyan
Write-Host "Logs: $logDir" -ForegroundColor DarkGray
