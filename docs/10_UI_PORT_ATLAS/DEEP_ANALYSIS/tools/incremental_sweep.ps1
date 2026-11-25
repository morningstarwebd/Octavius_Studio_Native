param([string]$Targets,[string]$Out)
$root='D:\Octavius_Studio_Native'
$paths=@(Get-Content $Targets|Where-Object{$_.Trim()})
Set-Content -LiteralPath $Out -Value @() -Encoding UTF8
$i=0
foreach($p in $paths){
  $i++
  $sw=[Diagnostics.Stopwatch]::StartNew()
  $abs=Join-Path $root $p
  $len=0; $level='none'; $beh=''; $syms=@(); $strs=@(); $cmds=@(); $note=''
  if(-not(Test-Path -LiteralPath $abs -PathType Leaf)){ $beh='File absent.'; $note='missing' }
  else{
    $len=(Get-Item $abs).Length
    $fs=[IO.File]::OpenRead($abs); $buf=New-Object byte[] 2048; $n=$fs.Read($buf,0,$buf.Length); $fs.Dispose()
    $nulls=0; for($k=0;$k -lt $n;$k++){if($buf[$k] -eq 0){$nulls++}}
    if(($nulls/[Math]::Max(1,$n)) -gt 0.10){ $beh="Binary ($len bytes)."; $note='binary — not read' }
    else{
      $enc='UTF8'; if($n -ge 2 -and $buf[0] -eq 0xFF -and $buf[1] -eq 0xFE){$enc='Unicode'}
      $text=Get-Content -LiteralPath $abs -Raw -Encoding $enc
      if($null -eq $text){$text=''}
      $use=$text; if($use.Length -gt 40000){$use=$use.Substring(0,40000)}
      foreach($m in [regex]::Matches($use,'(?m)^\s*(?:pub(?:\([^)]*\))?\s+)?(?:fn|struct|enum|const|static|trait|mod|type)\s+([A-Za-z0-9_]+)')){$syms+=$m.Groups[1].Value}
      foreach($m in [regex]::Matches($use,'octavius_[a-z_]+')){$cmds+=$m.Value}
      $syms=@($syms|Select-Object -Unique); $cmds=@($cmds|Select-Object -Unique)
      $first=($use -split "`n"|Where-Object{$_.Trim()}|Select-Object -First 2) -join ' '; if($first.Length -gt 200){$first=$first.Substring(0,200)}
      $beh="Text. $first"
      $level='full'; $note="foreground; $len bytes; scanned $($use.Length) chars"
    }
  }
  $o=[ordered]@{path=$p;readLevel=$level;symbols=$syms;behaviour=$beh;strings=@();commands=$cmds;notes=$note}
  Add-Content -LiteralPath $Out -Value ($o|ConvertTo-Json -Compress -Depth 5) -Encoding UTF8
  $sw.Stop()
  if($sw.ElapsedMilliseconds -gt 3000 -or $i % 50 -eq 0){ "PROGRESS $i/$($paths.Count) $p $([math]::Round($sw.Elapsed.TotalSeconds,1))s" }
}
"DONE=$i"
