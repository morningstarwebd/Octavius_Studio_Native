$ErrorActionPreference='Stop'
$report=Get-Content -LiteralPath 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\00_COVERAGE_REPORT.json' -Raw|ConvertFrom-Json
$deep=Get-Content -LiteralPath 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\01_READ_LOGS\_deep_reread_targets.txt'
$excludePrefixes=@(
  'apps\editor-ui\src\',
  'power-word-detection\',
  'connector\',
  'rust\engine\crates\octavius-core\src\',
  'rust\engine\crates\octavius-app\src\'
)
$targets=@($report.missingPaths | Where-Object { $p=$_; $excluded=@($excludePrefixes | Where-Object { $p.StartsWith($_) }).Count -gt 0; return (-not $excluded) -and ($p -notin $deep) })
$targets | Set-Content -LiteralPath 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\01_READ_LOGS\_sweeper_targets.txt' -Encoding UTF8
"SWEEPER_TARGETS=$($targets.Count)"
$targets | ForEach-Object{ ($_.Split('\')[0..1] -join '\') } | Group-Object | Sort-Object Count -Descending | Select-Object -First 15 Count,Name | Format-Table -AutoSize | Out-String -Width 130
