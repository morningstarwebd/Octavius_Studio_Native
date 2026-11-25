param(
  [string]$Manifest = 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\00_FILE_MANIFEST.json',
  [string]$LogDir = 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\01_READ_LOGS',
  [string]$Out = 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\00_COVERAGE_REPORT.json'
)

$ErrorActionPreference = 'Stop'
$m = Get-Content -LiteralPath $Manifest -Raw | ConvertFrom-Json
$logs = Get-ChildItem -Path $LogDir -Filter 'reader_*.jsonl' -File

$seen = @{}
$levelCount = @{ full=0; sampled=0; header=0; none=0 }
$logLines = 0
foreach ($log in $logs) {
  foreach ($line in (Get-Content -LiteralPath $log.FullName)) {
    if ([string]::IsNullOrWhiteSpace($line)) { continue }
    try { $o = $line | ConvertFrom-Json } catch { continue }
    $logLines++
    $p = ([string]$o.path).Replace('/', '\')
    $rootPrefix = 'D:\Octavius_Studio_Native\'
    if ($p.StartsWith($rootPrefix)) { $p = $p.Substring($rootPrefix.Length) }
    if (-not $seen.ContainsKey($p)) {
      $seen[$p] = [pscustomobject]@{ path=$p; level=[string]$o.readLevel; logs=@() }
    }
    $seen[$p].logs += $log.Name
    $lvl = [string]$o.readLevel
    if ($levelCount.ContainsKey($lvl)) { $levelCount[$lvl]++ }
  }
}

$missing = @()
$present = 0
$full = 0
foreach ($e in $m.entries) {
  if ($seen.ContainsKey($e.path)) {
    $present++
    if ($seen[$e.path].level -eq 'full') { $full++ }
    $e.readStatus = 'logged'
    $e.readBy = @($seen[$e.path].logs)
  } else {
    $e.readStatus = 'MISSING'
    $e.readBy = @()
    $missing += $e.path
  }
}

$coveragePct = if ($m.entries.Count -gt 0) { [math]::Round(100.0 * $present / $m.entries.Count, 3) } else { 0 }
$report = [pscustomobject]@{
  schemaVersion = 1
  checkedAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
  manifestTotal = $m.entries.Count
  logFiles = @($logs | ForEach-Object Name)
  logLines = $logLines
  uniquePathsLogged = $seen.Count
  presentInLogs = $present
  fullRead = $full
  coveragePercent = $coveragePct
  levelCounts = $levelCount
  missingCount = $missing.Count
  missingPaths = $missing
  verdict = if ($missing.Count -eq 0 -and $coveragePct -eq 100) { 'PASS' } else { 'FAIL' }
}

$report | ConvertTo-Json -Depth 6 | Set-Content -Path $Out -Encoding UTF8
$m | ConvertTo-Json -Depth 6 | Set-Content -Path $Manifest -Encoding UTF8

"VERDICT=$($report.verdict)"
"MANIFEST=$($m.entries.Count) LOGGED=$present FULL=$full COVERAGE=$coveragePct% MISSING=$($missing.Count)"
"LEVELS: full=$($levelCount.full) sampled=$($levelCount.sampled) header=$($levelCount.header) none=$($levelCount.none)"
if ($missing.Count -gt 0) {
  "--- FIRST 40 MISSING ---"
  $missing | Select-Object -First 40 | ForEach-Object { "  $_" }
}
