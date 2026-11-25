param([string]$Root='D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS',[string]$Out='D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\00_MAP_VALIDATION.json')
$ErrorActionPreference='Stop'
$maps=Get-ChildItem -Path $Root -Recurse -Filter *.json | Where-Object { $_.FullName -notmatch '00_FILE_MANIFEST|00_COVERAGE_REPORT|00_MAP_VALIDATION|01_READ_LOGS|01_SCHEMA|behavioral-log.schema|detection-rules' }
$results=@()
foreach($m in $maps){
  try{
    $j=Get-Content -LiteralPath $m.FullName -Raw|ConvertFrom-Json
    $issues=@()
    if($j.schemaVersion -ne 1){$issues+='schemaVersion != 1'}
    if(-not $j.mapId){$issues+='missing mapId'}
    if(-not $j.generatedAt){$issues+='missing generatedAt'}
    if(-not $j.entries){$issues+='missing entries'}
    if($j.entries){
      $ids=@{}
      $idx=0
      foreach($e in $j.entries){
        $idx++
        if(-not $e.id){$issues+="entry $idx missing id"}
        elseif($ids.ContainsKey($e.id)){$issues+="duplicate id $($e.id)"}
        else{$ids[$e.id]=1}
        if(-not $e.kind){$issues+="entry $($e.id) missing kind"}
        if(-not $e.name){$issues+="entry $($e.id) missing name"}
        if(-not $e.evidence -or @($e.evidence).Count -eq 0){$issues+="entry $($e.id) missing evidence"}
        if($e.inferred -eq $true -and @($e.evidence).Count -eq 0){$issues+="entry $($e.id) inferred without evidence"}
      }
    }
    $results+=[pscustomobject]@{file=$m.FullName.Substring($Root.Length+1);entries=@($j.entries).Count;issues=$issues;verdict=if($issues.Count -eq 0){'PASS'}else{'FAIL'}}
  }catch{
    $results+=[pscustomobject]@{file=$m.FullName.Substring($Root.Length+1);entries=0;issues=@("invalid JSON: $($_.Exception.Message)");verdict='FAIL'}
  }
}
$r=[pscustomobject]@{checkedAt=(Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ');maps=$results;verdict=if(@($results|Where-Object verdict -eq 'FAIL').Count -eq 0){'PASS'}else{'FAIL'}}
$r|ConvertTo-Json -Depth 8|Set-Content -Path $Out -Encoding UTF8
"VERDICT=$($r.verdict) MAPS=$($results.Count)"
$results|Format-Table -AutoSize file,entries,verdict|Out-String -Width 160
$results|Where-Object verdict -eq 'FAIL'|ForEach-Object{"FAIL $($_.file): $($_.issues -join '; ')"}
