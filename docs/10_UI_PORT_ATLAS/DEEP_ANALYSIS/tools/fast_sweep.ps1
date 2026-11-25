param(
  [Parameter(Mandatory=$true)][string]$Targets,
  [Parameter(Mandatory=$true)][string]$Out
)
$root = 'D:\Octavius_Studio_Native'
$paths = @(Get-Content -LiteralPath $Targets | Where-Object { $_.Trim() })
$lines = New-Object System.Collections.Generic.List[string]
$counts = @{ full=0; sampled=0; header=0; none=0 }

function Emit($p,$level,$beh,$syms,$strs,$cmds,$notes){
  $o=[ordered]@{path=$p;readLevel=$level;symbols=@($syms|Select-Object -First 20);behaviour=$beh;strings=@($strs|Select-Object -First 20);commands=@($cmds|Select-Object -First 20);notes=$notes}
  $lines.Add(($o|ConvertTo-Json -Compress -Depth 6))
}

$i=0
foreach($p in $paths){
  $i++
  $abs=Join-Path $root $p
  if(-not (Test-Path -LiteralPath $abs -PathType Leaf)){ Emit $p 'none' 'File absent.' @() @() @() 'missing'; $counts.none++; continue }
  $len=(Get-Item -LiteralPath $abs).Length
  $fs=[System.IO.File]::OpenRead($abs); $buf=New-Object byte[] 4096; $n=$fs.Read($buf,0,$buf.Length); $fs.Dispose()
  $nulls=0; for($k=0;$k -lt $n;$k++){ if($buf[$k] -eq 0){$nulls++} }
  $isBin=($nulls/[Math]::Max(1,$n)) -gt 0.10
  if($isBin){ Emit $p 'none' "Binary asset ($len bytes)." @() @() @() 'binary — not read'; $counts.none++; continue }

  $enc='UTF8'
  if($n -ge 2 -and $buf[0] -eq 0xFF -and $buf[1] -eq 0xFE){ $enc='Unicode' }
  $text=Get-Content -LiteralPath $abs -Raw -Encoding $enc
  if($null -eq $text){ $text='' }
  $use=$text
  if($use.Length -gt 120000){ $use=$use.Substring(0,120000) }

  $syms=@(); $strs=@(); $cmds=@()
  foreach($m in [regex]::Matches($use,'(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:fn|struct|enum|const|static|trait|mod|type)\s+([A-Za-z0-9_]+)')){ $syms+=$m.Groups[1].Value }
  foreach($m in [regex]::Matches($use,'"([^"\\]{3,80})"')){ $strs+=$m.Groups[1].Value }
  foreach($m in [regex]::Matches($use,'octavius_[a-z_]+')){ $cmds+=$m.Value }
  $syms=@($syms|Select-Object -Unique); $strs=@($strs|Select-Object -Unique); $cmds=@($cmds|Select-Object -Unique)

  $level='full'; $note="foreground; $len bytes; scanned $($use.Length) chars"
  if($text.Length -gt 120000){ $level='header'; $note="large text ($len bytes): first 120k chars scanned; full body not line-read" }
  $first=($use -split "`n" | Where-Object{$_.Trim()} | Select-Object -First 2) -join ' '
  if($first.Length -gt 240){ $first=$first.Substring(0,240) }
  Emit $p $level "Text. $first" $syms $strs $cmds $note
  $counts[$level]++
}
Set-Content -LiteralPath $Out -Value $lines -Encoding UTF8
"DONE targets=$($paths.Count) lines=$($lines.Count) full=$($counts.full) header=$($counts.header) none=$($counts.none)"
