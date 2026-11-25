param([string]$Log='D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\01_READ_LOGS\reader_engine_core_app.jsonl',[string]$Out='D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\01_READ_LOGS\_deep_reread_targets.txt')
$rows=@(Get-Content -LiteralPath $Log | ForEach-Object { $_ | ConvertFrom-Json })
$rows | Where-Object { $_.readLevel -ne 'full' } | ForEach-Object {
  $p = ([string]$_.path).Replace('D:/Octavius_Studio_Native/','').Replace('/','\')
  $p
} | Set-Content -Path $Out -Encoding UTF8
"TARGETS=$((Get-Content $Out).Count)"
