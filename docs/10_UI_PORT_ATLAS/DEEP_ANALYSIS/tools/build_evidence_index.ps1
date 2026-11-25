param([string]$LogDir='D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\01_READ_LOGS',[string]$Out='D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\06_EVIDENCE_INDEX\manifest-evidence.csv')
$ErrorActionPreference='Stop'
$rows=@('path,readLevel,claimRole,evidenceKind,evidencePath')
$logs=Get-ChildItem -Path $LogDir -Filter 'reader_*.jsonl' -File
foreach($log in $logs){
  foreach($line in (Get-Content -LiteralPath $log.FullName)){
    if([string]::IsNullOrWhiteSpace($line)){continue}
    try{$o=$line|ConvertFrom-Json}catch{continue}
    $p=([string]$o.path).Replace('/','\')
    if($p.StartsWith('D:\Octavius_Studio_Native\')){$p=$p.Substring('D:\Octavius_Studio_Native\'.Length)}
    $role=''
    if($o.behaviour){ $clean=([string]$o.behaviour).Replace(',',' ').Replace('"',''); $role=$clean.Substring(0,[Math]::Min(120,$clean.Length)) }
    $ev=if(@($o.commands).Count -gt 0){'source+commands'}elseif(@($o.symbols).Count -gt 0){'source+symbols'}else{'source'}
    $rows+="`"$p`",$($o.readLevel),`"$role`",$ev,`"$($log.Name)`""
  }
}
$rows|Set-Content -Path $Out -Encoding UTF8
"EVIDENCE_ROWS=$($rows.Count-1)"
