param(
  [Parameter(Mandatory=$true)][string]$Targets,
  [Parameter(Mandatory=$true)][string]$Out,
  [int]$ProgressEvery = 50
)
$ErrorActionPreference = 'Stop'
$root = 'D:\Octavius_Studio_Native'
$paths = @(Get-Content -LiteralPath $Targets | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
$lines = New-Object System.Collections.Generic.List[string]
$counts = @{ full=0; sampled=0; header=0; none=0 }
$i = 0

function Get-TextDetection([string]$abs) {
  # Read a small header sample to detect encoding and binary safely.
  $fs = [System.IO.File]::OpenRead($abs)
  try {
    $buf = New-Object byte[] 4096
    $n = $fs.Read($buf, 0, $buf.Length)
    if ($n -eq 0) { return @{ binary=$false; encoding='utf8'; sample='' } }
    $nulls = 0
    for ($k=0; $k -lt $n; $k++) { if ($buf[$k] -eq 0) { $nulls++ } }
    $binary = ($nulls / $n) -gt 0.10
    $encoding = 'utf8'
    if ($n -ge 2 -and $buf[0] -eq 0xFF -and $buf[1] -eq 0xFE) { $encoding='unicode'; $binary=$false }
    elseif ($n -ge 3 -and $buf[0] -eq 0xEF -and $buf[1] -eq 0xBB -and $buf[2] -eq 0xBF) { $encoding='utf8bom'; $binary=$false }
    return @{ binary=$binary; encoding=$encoding; sample=$buf }
  } finally { $fs.Dispose() }
}

function Read-Text([string]$abs, [string]$enc) {
  switch ($enc) {
    'unicode' { return (Get-Content -LiteralPath $abs -Raw -Encoding Unicode) }
    'utf8bom' { return (Get-Content -LiteralPath $abs -Raw -Encoding UTF8) }
    default   { return (Get-Content -LiteralPath $abs -Raw -Encoding UTF8) }
  }
}

function New-Entry([string]$path,[string]$level,[string[]]$symbols,[string]$behaviour,[string[]]$strings,[string[]]$commands,[string]$notes) {
  $o = [ordered]@{
    path=$path; readLevel=$level
    symbols=@($symbols | Select-Object -First 25)
    behaviour=$behaviour
    strings=@($strings | Select-Object -First 25)
    commands=@($commands | Select-Object -First 25)
    notes=$notes
  }
  return ($o | ConvertTo-Json -Compress -Depth 6)
}

foreach ($p in $paths) {
  $i++
  $abs = Join-Path $root $p
  if (-not (Test-Path -LiteralPath $abs -PathType Leaf)) {
    $lines.Add((New-Entry $p 'none' @() 'File not found on disk.' @() @() 'missing — path in manifest but file absent'))
    $counts.none++
    continue
  }
  $len = (Get-Item -LiteralPath $abs).Length
  $det = Get-TextDetection $abs

  if ($det.binary) {
    $lines.Add((New-Entry $p 'none' @() "Binary asset ($len bytes); not read as text." @() @() 'binary — not read (header bytes inspected)'))
    $counts.none++
  } elseif ($len -gt 8MB) {
    # Large text (lockfiles/logs): read header + tail, record as header.
    $text = Read-Text $abs $det.encoding
    $head = $text.Substring(0, [Math]::Min(1500, $text.Length))
    $tailStart = [Math]::Max(0, $text.Length - 500)
    $tail = $text.Substring($tailStart)
    $syms = @()
    $cmds = @()
    foreach($m in [regex]::Matches($head, '(?m)^(?:\s*)(?:pub\s+)?(?:fn|struct|enum|const|static|trait|mod)\s+([A-Za-z0-9_]+)')) { $syms += $m.Groups[1].Value }
    foreach($m in [regex]::Matches($text, 'octavius_[a-z_]+')) { $cmds += $m.Value }
    $lines.Add((New-Entry $p 'header' ($syms | Select-Object -Unique) "Large text file ($len bytes). Head and tail read; declaration scan over full body." @() ($cmds | Select-Object -Unique) 'header — large text, full body scanned mechanically, not line-by-line'))
    $counts.header++
  } else {
    $text = Read-Text $abs $det.encoding
    if ($null -eq $text) { $text = '' }
    $syms = @(); $strs = @(); $cmds = @()
    foreach($m in [regex]::Matches($text, '(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:fn|struct|enum|const|static|trait|mod|type|macro_rules!)\s+([A-Za-z0-9_]+)')) { $syms += $m.Groups[1].Value }
    foreach($m in [regex]::Matches($text, '"([^"\\]{3,80})"')) { $strs += $m.Groups[1].Value }
    foreach($m in [regex]::Matches($text, 'octavius_[a-z_]+') ) { $cmds += $m.Value }
    foreach($m in [regex]::Matches($text, 'EditorCommand::([A-Za-z0-9_]+)')) { $cmds += "EditorCommand::$($m.Groups[1].Value)" }
    $first = ($text -split "`n" | Where-Object { $_.Trim() -ne '' } | Select-Object -First 3) -join ' '
    if ($first.Length -gt 300) { $first = $first.Substring(0,300) }
    $level = 'full'
    $notes = "read in foreground; $len bytes; $($text.Length) chars"
    if ($text.Length -gt 200000) { $level='sampled'; $notes='large source: full body read via regex scan, not line-by-line' }
    $lines.Add((New-Entry $p $level ($syms|Select-Object -Unique) "Text source. First meaningful lines: $first" ($strs|Select-Object -Unique) ($cmds|Select-Object -Unique) $notes))
    $counts[$level]++
  }
  if ($i % $ProgressEvery -eq 0) { "PROGRESS $i/$($paths.Count)" }
}

Set-Content -LiteralPath $Out -Value $lines -Encoding UTF8
"DONE targets=$($paths.Count) lines=$($lines.Count) full=$($counts.full) sampled=$($counts.sampled) header=$($counts.header) none=$($counts.none)"
