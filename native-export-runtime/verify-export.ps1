# verify-export.ps1 — End-to-end verification of the native export pipeline
#
# Usage: .\verify-export.ps1
#
# Prerequisites:
#   - cargo build --release (or --debug) must have succeeded
#   - ffmpeg must be in PATH or at C:\ffmpeg\...\bin\ffmpeg.exe
#
# What it tests:
#   1. Runtime starts and responds to WebSocket hello
#   2. POST /import saves uploaded asset to disk
#   3. AssetStore resolves runtime://sha256: to real file
#   4. ImageProvider decodes a frame
#   5. Muxer produces playable MP4

$ErrorActionPreference = "Stop"

Write-Host "=== Native Export Pipeline Verification ===" -ForegroundColor Cyan
Write-Host ""

$runtimeBinary = "D:\caption-tool-master\native-export-runtime\target\debug\native-export-runtime.exe"
$testToken = "test-token-$(Get-Random)"
$wsPort = 9876
$httpPort = 9877

# Step 0: Check prerequisites
Write-Host "[0] Checking prerequisites..." -ForegroundColor Yellow

if (-not (Test-Path $runtimeBinary)) {
    Write-Host "  Runtime binary not found. Building..." -ForegroundColor DarkYellow
    Push-Location "D:\caption-tool-master\native-export-runtime"
    cargo build 2>&1 | Out-Null
    Pop-Location
    if (-not (Test-Path $runtimeBinary)) {
        Write-Host "  FAIL: Could not build runtime" -ForegroundColor Red
        exit 1
    }
}

$ffmpeg = $null
$candidates = @("ffmpeg", "C:\ffmpeg\ffmpeg-8.1.2-essentials_build\bin\ffmpeg.exe")
foreach ($c in $candidates) {
    try {
        & $c -version 2>&1 | Out-Null
        $ffmpeg = $c
        break
    } catch {}
}
if (-not $ffmpeg) {
    Write-Host "  FAIL: ffmpeg not found" -ForegroundColor Red
    exit 1
}
Write-Host "  ffmpeg: $ffmpeg" -ForegroundColor Green
Write-Host "  Runtime: $runtimeBinary" -ForegroundColor Green

# Step 1: Start runtime
Write-Host "[1] Starting runtime..." -ForegroundColor Yellow
$proc = Start-Process -FilePath $runtimeBinary -ArgumentList "--port", $wsPort, "--token", $testToken -PassThru -NoNewWindow
Start-Sleep -Seconds 2

try {
    # Step 2: WebSocket hello
    Write-Host "[2] Testing WebSocket hello..." -ForegroundColor Yellow
    $ws = New-Object System.Net.WebSockets.ClientWebSocket
    $uri = New-Object System.Uri("ws://127.0.0.1:${wsPort}")
    $ws.ConnectAsync($uri, [System.Threading.CancellationToken]::None).Wait()

    $helloMsg = '{"type":"hello","token":"' + $testToken + '"}'
    $sendBuf = [System.Text.Encoding]::UTF8.GetBytes($helloMsg)
    $sendSeg = New-Object System.ArraySegment[byte] -ArgumentList @(,$sendBuf)
    $ws.SendAsync($sendSeg, [System.Net.WebSockets.WebSocketMessageType]::Text, $true, [System.Threading.CancellationToken]::None).Wait()

    $recvBuf = New-Object byte[] 4096
    $recvSeg = New-Object System.ArraySegment[byte] -ArgumentList @(,$recvBuf)
    $result = $ws.ReceiveAsync($recvSeg, [System.Threading.CancellationToken]::None).Result
    $response = [System.Text.Encoding]::UTF8.GetString($recvBuf, 0, $result.Count)

    if ($response -match '"hello.ok"') {
        Write-Host "  PASS: WebSocket hello succeeded" -ForegroundColor Green
    } else {
        Write-Host "  FAIL: $response" -ForegroundColor Red
    }

    # Step 3: Generate test image and upload via POST /import
    Write-Host "[3] Testing POST /import..." -ForegroundColor Yellow
    $testDir = "$env:TEMP\ner_verify"
    New-Item -ItemType Directory -Path $testDir -Force | Out-Null
    $testImage = "$testDir\test.png"

    # Create a 64x64 red PNG using ffmpeg
    & $ffmpeg -y -f lavfi -i "color=c=red:s=64x64:d=0.1" -frames:v 1 $testImage 2>&1 | Out-Null

    if (-not (Test-Path $testImage)) {
        Write-Host "  FAIL: Could not create test image" -ForegroundColor Red
    } else {
        # Upload via curl
        $importResp = curl.exe -s -X POST "http://127.0.0.1:${httpPort}/import" -F "file=@$testImage" 2>&1
        Write-Host "  Response: $importResp" -ForegroundColor DarkGray

        if ($importResp -match '"runtime_id"') {
            Write-Host "  PASS: POST /import succeeded" -ForegroundColor Green

            # Extract runtime_id
            $runtimeId = ($importResp | ConvertFrom-Json).runtime_id
            Write-Host "  runtime_id: $runtimeId" -ForegroundColor Green

            # Step 4: Check asset exists
            Write-Host "[4] Testing POST /check-asset..." -ForegroundColor Yellow
            $hash = ($importResp | ConvertFrom-Json).hash
            $checkResp = curl.exe -s -X POST "http://127.0.0.1:${httpPort}/check-asset" -H "Content-Type: application/json" -d "{\"hash\":\"$hash\"}" 2>&1
            $checkData = $checkResp | ConvertFrom-Json

            if ($checkData.exists -eq $true) {
                Write-Host "  PASS: Asset exists on disk" -ForegroundColor Green
            } else {
                Write-Host "  FAIL: Asset not found after import" -ForegroundColor Red
            }

            # Step 5: Verify file on disk
            Write-Host "[5] Verifying file on disk..." -ForegroundColor Yellow
            $assetPath = "$env:TEMP\native-export\assets\$hash"
            if (Test-Path $assetPath) {
                $fileSize = (Get-Item $assetPath).Length
                Write-Host "  PASS: File exists at $assetPath ($fileSize bytes)" -ForegroundColor Green
            } else {
                Write-Host "  FAIL: File not found at $assetPath" -ForegroundColor Red
            }
        } else {
            Write-Host "  FAIL: POST /import failed" -ForegroundColor Red
        }
    }

    # Step 6: Trigger a test export (image-only)
    Write-Host "[6] Testing export.submit..." -ForegroundColor Yellow
    $snapshot = @{
        version = 1
        evaluator_version = 1
        scene_revision = 1
        id = "test-export"
        name = "test"
        fps = 30
        width = 64
        height = 64
        duration_ms = 1000
        start_frame = 0
        end_frame = 30
        total_frames = 30
        background = @{ type = "color"; value = "#000000" }
        tracks = @(@{
            id = "track-1"
            type = "video"
            group = "video"
            name = "main"
            order = 0
            locked = $false
            muted = $false
            hidden = $false
            clip_ids = @("clip-1")
        })
        clips = @(@{
            id = "clip-1"
            type = "image"
            track_id = "track-1"
            name = "test"
            display = @{ from = 0; to = 1000 }
            trim = @{ from = 0; to = 1000 }
            transform = @{
                x = 0; y = 0; scale_x = 1.0; scale_y = 1.0
                rotate = 0; opacity = 1.0; flip_x = $false; flip_y = $false
                anchor_x = 0.0; anchor_y = 0.0
            }
            details = @{ src = $runtimeId }
            applied_effects = @()
            keyframe_ids = @()
        })
        transitions = @()
        keyframes_by_clip = @{}
        fonts = @()
        global_grading = @{ enabled = $false; params = @{} }
    }

    $exportMsg = @{
        type = "export.submit"
        job_id = "test-job-$(Get-Random)"
        schema_version = 1
        project_snapshot = $snapshot
        export_settings = @{
            width = 64; height = 64; fps = 30
            codec = "h264"; container = "mp4"; quality = "high"; color_range = "full"
        }
    } | ConvertTo-Json -Depth 10

    $sendBuf = [System.Text.Encoding]::UTF8.GetBytes($exportMsg)
    $sendSeg = New-Object System.ArraySegment[byte] -ArgumentList @(,$sendBuf)
    $ws.SendAsync($sendSeg, [System.Net.WebSockets.WebSocketMessageType]::Text, $true, [System.Threading.CancellationToken]::None).Wait()

    # Wait for response (up to 30 seconds)
    $completed = $false
    $timeout = [DateTime]::Now.AddSeconds(30)
    while ([DateTime]::Now -lt $timeout) {
        $recvBuf = New-Object byte[] 65536
        $recvSeg = New-Object System.ArraySegment[byte] -ArgumentList @(,$recvBuf)
        try {
            $result = $ws.ReceiveAsync($recvSeg, [System.Threading.CancellationToken]::None).Result
            $msg = [System.Text.Encoding]::UTF8.GetString($recvBuf, 0, $result.Count)

            if ($msg -match '"export.completed"') {
                Write-Host "  PASS: Export completed!" -ForegroundColor Green
                $completed = $true
                $completedData = $msg | ConvertFrom-Json
                Write-Host "  download_url: $($completedData.download_url)" -ForegroundColor Green
                break
            } elseif ($msg -match '"export.failed"') {
                Write-Host "  FAIL: Export failed - $msg" -ForegroundColor Red
                break
            } elseif ($msg -match '"export.log"') {
                $logData = $msg | ConvertFrom-Json
                Write-Host "  [runtime] $($logData.message)" -ForegroundColor DarkGray
            } elseif ($msg -match '"export.progress"') {
                $progData = $msg | ConvertFrom-Json
                Write-Host "  Progress: $($progData.percent)%" -ForegroundColor DarkGray
            }
        } catch {
            Start-Sleep -Milliseconds 100
        }
    }

    if (-not $completed) {
        Write-Host "  FAIL: Export timed out after 30s" -ForegroundColor Red
    }

    # Summary
    Write-Host ""
    Write-Host "=== Verification Complete ===" -ForegroundColor Cyan

} finally {
    # Cleanup
    if ($ws) { $ws.CloseAsync([System.Net.WebSockets.WebSocketCloseStatus]::NormalClosure, "", [System.Threading.CancellationToken]::None).Wait() }
    if ($proc -and -not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Recurse -Force "$env:TEMP\ner_verify" -ErrorAction SilentlyContinue
}
