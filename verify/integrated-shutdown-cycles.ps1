# Shutdown Phase 2 regression: 5 cycles launch -> save -> play -> close.
# Acceptance per cycle: exit <= 15s, both detach-done logs, no force-kill.
# On hang: capture thread states + shutdown_diag tail BEFORE terminating.
$ErrorActionPreference = 'Continue'
$exe = 'D:\octavius-tauri-target\release\octavius-tauri-shell.exe'
$proj = 'D:\Octavius_Studio_Native\verify\integrated-dialog\qual-save3.octavius'
$repo = 'D:\Octavius_Studio_Native'
$logDir = Join-Path $env:TEMP 'opencode\shutdown-cycles'
New-Item -ItemType Directory -Force -Path $logDir | Out-Null
$summary = Join-Path $logDir 'cycles-summary.txt'
Remove-Item Env:OCTAVIUS_GSTREAMER_RUNTIME -ErrorAction SilentlyContinue
$env:PATH = 'C:\Windows\system32;C:\Windows;C:\Program Files\nodejs;' + $env:PATH
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222'

function Run-NodeJob([string]$script, [int]$timeoutSec) {
  $j = Start-Job -ScriptBlock { param($s, $r) Set-Location $r; node $s 2>&1 } -ArgumentList $script, $repo
  $d = Wait-Job $j -Timeout $timeoutSec
  $out = Receive-Job $j -ErrorAction SilentlyContinue
  if (-not $d) { Stop-Job $j -ErrorAction SilentlyContinue }
  Remove-Job $j -Force -ErrorAction SilentlyContinue
  return @($out)
}

$results = @()
for ($cycle = 1; $cycle -le 5; $cycle++) {
  $cs = Get-Date -Format 'HH:mm:ss'
  "CYCLE $cycle START $cs" | Tee-Object -FilePath $summary -Append
  $so = Join-Path $logDir "cycle$cycle-stdout.txt"
  $se = Join-Path $logDir "cycle$cycle-stderr.txt"
  Remove-Item $so, $se -ErrorAction SilentlyContinue
  $p = Start-Process -FilePath $exe -RedirectStandardOutput $so -RedirectStandardError $se -PassThru
  $pidC = $p.Id
  $cdp = $false
  for ($i = 0; $i -lt 40; $i++) {
    Start-Sleep -Seconds 2
    $p.Refresh(); if ($p.HasExited) { break }
    try { $r = Invoke-RestMethod -Uri 'http://127.0.0.1:9222/json' -TimeoutSec 3; if ($r) { $cdp = $true; break } } catch {}
  }
  Start-Sleep -Seconds 12
  $p.Refresh()
  "CYCLE $cycle pid=$pidC cdp=$cdp exitedEarly=$($p.HasExited)" | Tee-Object -FilePath $summary -Append

  # Save via existing begin/save commands + OS dialog driver.
  $dj = Start-Job -ScriptBlock { param($pp) & powershell -File 'D:\Octavius_Studio_Native\verify\integrated-dialog-ui.ps1' -Action save -FileName $pp 2>&1 } -ArgumentList $proj
  Start-Sleep -Seconds 2
  $saveOut = Run-NodeJob 'verify\integrated-save-invoke.mjs' 240
  $saveLine = ($saveOut | Select-String -Pattern 'SAVE_RESULT' | Select-Object -First 1).Line
  "CYCLE $cycle SAVE $saveLine" | Tee-Object -FilePath $summary -Append
  $dd = Wait-Job $dj -Timeout 60
  $dout = Receive-Job $dj -ErrorAction SilentlyContinue
  if (-not $dd) { Stop-Job $dj -ErrorAction SilentlyContinue }
  Remove-Job $dj -Force -ErrorAction SilentlyContinue
  "CYCLE $cycle DRIVER $(($dout | Select-Object -Last 2) -join ' | ')" | Tee-Object -FilePath $summary -Append

  # Play (leaves playback running, no pause).
  $playOut = Run-NodeJob 'verify\integrated-shutdown-play.mjs' 150
  $playLine = ($playOut | Select-String -Pattern 'PLAYING_NOW' | Select-Object -First 1).Line
  "CYCLE $cycle PLAY $playLine" | Tee-Object -FilePath $summary -Append

  # Close and sample.
  $p = Get-Process -Id $pidC -ErrorAction SilentlyContinue
  $closeT0 = Get-Date
  $sent = $false
  if ($p) { $sent = $p.CloseMainWindow() }
  $exitSec = -1
  for ($i = 0; $i -lt 15; $i++) {
    Start-Sleep -Seconds 1
    $p = Get-Process -Id $pidC -ErrorAction SilentlyContinue
    if (-not $p) { $exitSec = [Math]::Round(((Get-Date) - $closeT0).TotalSeconds, 1); break }
  }
  $phases = ''
  $detachBoth = $false
  if (Test-Path $so) {
    $raw = Get-Content $so -Raw
    if (Test-Path $se) { $raw += Get-Content $se -Raw }
    $clean = $raw -replace '\x1b\[[0-9;]*m', ''
    $phases = ([regex]::Matches($clean, 'phase=([a-z_]+)') | ForEach-Object { $_.Groups[1].Value }) -join ','
    $detachBoth = ($clean -match 'phase=surface_detach_done') -and ($clean -match 'phase=frame_stream_detach_done')
  }
  if ($exitSec -ge 0) {
    $verdict = if ($detachBoth) { 'PASS' } else { 'FAIL(no-detach-logs)' }
    "CYCLE $cycle CLOSE exitSec=$exitSec detachBoth=$detachBoth verdict=$verdict" | Tee-Object -FilePath $summary -Append
    "CYCLE $cycle PHASES $phases" | Tee-Object -FilePath $summary -Append
    $results += "cycle$cycle PASS exit=${exitSec}s"
  } else {
    # Hang: capture diagnostics BEFORE terminating.
    "CYCLE $cycle HANG (>15s). Capturing diagnostics." | Tee-Object -FilePath $summary -Append
    $p = Get-Process -Id $pidC -ErrorAction SilentlyContinue
    if ($p) {
      $p.Refresh()
      $waits = ($p.Threads | Where-Object { $_.ThreadState -eq 'Wait' } | Group-Object WaitReason | ForEach-Object { "$($_.Name)=$($_.Count)" }) -join ','
      "CYCLE $cycle HANGINFO hwnd=$($p.MainWindowHandle) threads=$($p.Threads.Count) cpu=$([Math]::Round($p.CPU,1)) waits=$waits" | Tee-Object -FilePath $summary -Append
      $kids = Get-CimInstance Win32_Process -Filter "ParentProcessId=$pidC" | ForEach-Object { "$($_.Name):$($_.ProcessId)" }
      "CYCLE $cycle HANGINFO children=$($kids -join ',')" | Tee-Object -FilePath $summary -Append
    }
    "CYCLE $cycle PHASES_BEFORE_KILL $phases" | Tee-Object -FilePath $summary -Append
    $os = Get-CimInstance Win32_OperatingSystem
    "CYCLE $cycle HANGINFO freeGB=$([Math]::Round($os.FreePhysicalMemory/1MB,2))" | Tee-Object -FilePath $summary -Append
    Stop-Process -Id $pidC -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 3
    "CYCLE $cycle KILLED_AFTER_CAPTURE verdict=FAIL(hang)" | Tee-Object -FilePath $summary -Append
    $results += "cycle$cycle FAIL(hang)"
  }
  Start-Sleep -Seconds 4
}
"ALL_CYCLES_DONE" | Tee-Object -FilePath $summary -Append
$results | Tee-Object -FilePath $summary -Append
