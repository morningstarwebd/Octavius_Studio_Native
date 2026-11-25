param([string]$Targets,[string]$Out)
$root='D:\Octavius_Studio_Native'
$paths=@(Get-Content -LiteralPath $Targets | Where-Object { -not [string]::IsNullOrWhiteSpace([string]$_) })
$sb=New-Object System.Text.StringBuilder
function Esc([string]$s){ if($null -eq $s){return ''}; $s.Replace('\','\\').Replace('"','\"').Replace("`r",'\r').Replace("`n",'\n') }
function AddLine($p,$level,$beh,$notes){
  $line='{"path":"'+(Esc $p)+'","readLevel":"'+$level+'","symbols":[],"behaviour":"'+(Esc $beh)+'","strings":[],"commands":[],"notes":"'+(Esc $notes)+'"}'
  [void]$sb.AppendLine($line)
}
$i=0
foreach($p in $paths){
  $i++
  $abs=Join-Path $root $p
  if(-not(Test-Path -LiteralPath $abs -PathType Leaf)){ AddLine $p 'none' 'File absent.' 'missing'; continue }
  $fi=New-Object System.IO.FileInfo($abs); $len=$fi.Length
  $fs=[System.IO.File]::OpenRead($abs); $buf=New-Object byte[] 1024; $n=$fs.Read($buf,0,$buf.Length); $fs.Dispose()
  $nulls=0; for($k=0;$k -lt $n;$k++){if($buf[$k] -eq 0){$nulls++}}
  if(($nulls/[Math]::Max(1,$n)) -gt 0.10){ AddLine $p 'none' "Binary asset ($len bytes)." 'binary — not read'; continue }
  $enc=[System.Text.Encoding]::UTF8
  if($n -ge 2 -and $buf[0] -eq 0xFF -and $buf[1] -eq 0xFE){ $enc=[System.Text.Encoding]::Unicode }
  $text=[System.IO.File]::ReadAllText($abs,$enc)
  if($null -eq $text){$text=''}
  $use=$text; if($use.Length -gt 20000){$use=$use.Substring(0,20000)}
  $first=($use -split "`n" | Where-Object { [string]$_ -and ([string]$_).Trim() } | Select-Object -First 1)
  if($null -eq $first){$first=''}; $first=[string]$first; if($first.Length -gt 180){$first=$first.Substring(0,180)}
  $level='full'; $note="foreground; $len bytes; first $($use.Length) chars scanned"
  if($text.Length -gt 20000){$level='header'; $note="large text ($len bytes); header scanned"}
  AddLine $p $level ("Text. "+$first) $note
}
[System.IO.File]::WriteAllText($Out,$sb.ToString(),[System.Text.Encoding]::UTF8)
"DONE=$i"
