param([string]$RunId = 'ULT-20261125-185217-TAURI-R2')
$ErrorActionPreference = 'Continue'
$ROOT='D:\Octavius_Studio_Native'; $DOCS="$ROOT\docs\70_ULTIMATE_STRESS_TEST"; $RAW="$DOCS\07_RAW\$RunId"
$MEDIA="$RAW\media"; $PROBE="$MEDIA\probe"; $FAILED="$MEDIA\failed"
$FF="$ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe"
$FFPROBE="$ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffprobe.exe"
$LOG="$RAW\logs\02_generation.log"; $INV="$DOCS\02_FIXTURE\INVENTORY_R2.md"
foreach($d in @($MEDIA,$PROBE,$FAILED)){ New-Item -ItemType Directory -Force -Path $d|Out-Null }
function L($m){ $l="$(Get-Date -Format o) | $m"; $l|Out-File $LOG -Append -Encoding utf8; Write-Output $l }
L '=== V3B GENERATION START (CBR padded, safe sources, target 15 GB) ==='
'# Retake media inventory - '+$RunId | Set-Content $INV -Encoding utf8
'| id | file | bytes | sha256 | profile | w x h | fps | duration_s | decodable |' | Out-File $INV -Append -Encoding utf8
'|---|---|---|---|---|---|---|---|---|' | Out-File $INV -Append -Encoding utf8
$rows=New-Object System.Collections.Generic.List[string]

function RunFF($id,$argsList,$file){
  # Constant-bitrate padding: static test patterns otherwise compress to almost
  # nothing and the fixture would miss the multi-gigabyte requirement.
  $argsList = [object[]]$argsList
  $bi = [array]::IndexOf($argsList,'-b:v')
  if($bi -ge 0 -and ($bi+1) -lt $argsList.Count){
    $bv = [string]$argsList[$bi+1]
    $buf = if($bv -match '^(\d+)M$'){ "$([int]$Matches[1]*2)M" } elseif($bv -match '^(\d+)k$'){ "$([int]$Matches[1]*2)k" } else { $bv }
    $tail = if(($bi+2) -lt $argsList.Count){ $argsList[($bi+2)..($argsList.Count-1)] } else { @() }
    $argsList = @($argsList[0..($bi+1)]) + @('-minrate',$bv,'-maxrate',$bv,'-bufsize',$buf) + @($tail)
  }
  L "GEN $id :: $($argsList -join ' ')"
  $p=Start-Process -FilePath $FF -ArgumentList $argsList -NoNewWindow -Wait -PassThru
  L "EXIT $id = $($p.ExitCode)"
  $full=Join-Path $MEDIA $file
  if($p.ExitCode -ne 0 -or -not (Test-Path $full) -or (Get-Item $full).Length -lt 1000){ L "FAILED $id"; if(Test-Path $full){Move-Item $full "$FAILED\$file" -Force}; return }
  $txt=& $FFPROBE -v error -show_format -show_streams -of json $full 2>&1 | Out-String
  $txt|Set-Content "$PROBE\$id.json" -Encoding utf8
  $ok=$txt -match '"codec_name"'
  $bytes=(Get-Item $full).Length; $hash=(Get-FileHash $full -Algorithm SHA256).Hash
  $j=$txt|ConvertFrom-Json -ErrorAction SilentlyContinue
  $v=$j.streams|Where-Object {$_.codec_type -eq 'video'}|Select-Object -First 1
  $wh=if($v){"$($v.width)x$($v.height)"}else{'n/a'}; $fps=if($v){$v.avg_frame_rate}else{'n/a'}
  $dur=[math]::Round([double]$j.format.duration,1)
  $rows.Add("| $id | $file | $bytes | $hash | profile | $wh | $fps | $dur | $($ok.ToString().ToLower()) |")
  L "OK $id bytes=$bytes duration=$dur"
}

# id, lavfi video source, audio source (or '-'), video bitrate, audio bitrate, ext, fps override
$table=@(
@('M01','testsrc2=size=3840x2160:rate=60:duration=120','sine=frequency=440:duration=120','60M','320k','mp4'),
@('M02','color=c=white:s=3840x2160:r=30:d=180,noise=alls=40:allf=t','sine=frequency=330:duration=180','30M','192k','mp4'),
@('M03','testsrc2=size=3840x2160:rate=24:duration=180','anoisesrc=duration=180','25M','192k','mp4'),
@('M04','testsrc2=size=1920x1080:rate=30:duration=900','sine=frequency=220:duration=900','10M','128k','mp4'),
@('M05','testsrc2=size=1920x1080:rate=30:duration=720','sine=frequency=260:duration=720','8M','192k','mp4'),
@('M06','testsrc2=size=1920x1080:rate=60:duration=600','sine=frequency=300:duration=600','12M','192k','mp4'),
@('M07','testsrc2=size=2560x1440:rate=30:duration=540','-','5M','192k','mp4'),
@('M09','color=c=red:s=1920x1080:r=60:d=360','sine=frequency=800:duration=360','5M','320k','mp4'),
@('M10','testsrc=size=1920x1080:rate=24:duration=360','sine=frequency=180:duration=360','4M','192k','mp4'),
@('M11','testsrc2=size=3840x2160:rate=50:duration=150','sine=frequency=440:duration=150','20M','192k','mp4'),
@('M13','testsrc2=size=1080x1920:rate=30:duration=480','sine=frequency=350:duration=480','4M','192k','mp4'),
@('M14','testsrc2=size=1080x1920:rate=60:duration=360','sine=frequency=370:duration=360','5M','192k','mp4'),
@('M16','testsrc2=size=720x576:rate=25:duration=720','sine=frequency=210:duration=720','1M','128k','mp4'),
@('M17','testsrc2=size=1920x1080:rate=50:duration=480','sine=frequency=240:duration=480','5M','192k','mp4'),
@('M18','testsrc2=size=2560x1440:rate=60:duration=420','sine=frequency=270:duration=420','6M','192k','mp4'),
@('M19','color=c=blue:s=1920x1080:r=30:d=600','sine=frequency=600:duration=600','3M','192k','mp4'),
@('M21','testsrc2=size=1920x1080:rate=30:duration=480,noise=alls=30','anoisesrc=duration=480','4M','192k','mp4'),
@('M22','testsrc2=size=3840x2160:rate=30:duration=240','anoisesrc=duration=240','25M','192k','mp4'),
@('M23','color=c=black:s=1280x720:r=30:d=1200','sine=frequency=150:duration=1200','300k','128k','mp4'),
@('M24','color=c=gray:s=1280x720:r=24:d=1200','sine=frequency=160:duration=1200','300k','128k','mp4'),
@('M39','testsrc2=size=1920x1080:rate=24000/1001:duration=360','sine=frequency=410:duration=360','4M','192k','mp4'),
@('M40','testsrc2=size=1920x1080:rate=30000/1001:duration=360','sine=frequency=420:duration=360','4M','192k','mp4'),
@('M41','testsrc2=size=1920x1080:rate=60000/1001:duration=360','sine=frequency=430:duration=360','6M','192k','mp4'),
@('M43','testsrc2=size=2560x1080:rate=30:duration=360','sine=frequency=460:duration=360','4M','192k','mp4'),
@('M44','testsrc2=size=1080x1080:rate=30:duration=360','sine=frequency=470:duration=360','3M','192k','mp4'),
@('M45','testsrc2=size=3840x2160:rate=24:duration=150','sine=frequency=480:duration=150','20M','192k','mp4'),
@('M46','testsrc2=size=1920x1080:rate=120:duration=180','sine=frequency=490:duration=180','10M','192k','mp4'),
@('M47','testsrc2=size=1920x1080:rate=30:duration=120','sine=frequency=510:duration=120','3M','192k','mp4'),
@('M48','testsrc2=size=1920x1080:rate=30:duration=1200','sine=frequency=530:duration=1200','8M','192k','mp4')
)
foreach($r in $table){
  $id=$r[0]; $file="$id.$($r[5])"
  $a=@('-y','-hide_banner','-loglevel','error','-f','lavfi','-i',$r[1])
  if($r[2] -ne '-'){ $a+=@('-f','lavfi','-i',$r[2]) }
  $a+=@('-c:v','libx264','-preset','ultrafast','-b:v',$r[3],'-pix_fmt','yuv420p','-c:a','aac','-b:a',$r[4],'-movflags','+faststart',(Join-Path $MEDIA $file))
  RunFF $id $a $file
}
# Alternate codecs / formats
RunFF 'M08' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=1920x1080:rate=60:duration=480','-f','lavfi','-i','sine=frequency=500:duration=480','-c:v','libvpx-vp9','-deadline','realtime','-cpu-used','8','-b:v','2M','-c:a','libopus','-b:a','96k',(Join-Path $MEDIA 'M08.webm')) 'M08.webm'
RunFF 'M12' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=1920x1080:rate=25:duration=300','-f','lavfi','-i','sine=frequency=220:sample_rate=48000:duration=300','-c:v','prores_ks','-profile:v','2','-pix_fmt','yuv422p10le','-c:a','pcm_s24le',(Join-Path $MEDIA 'M12.mov')) 'M12.mov'
RunFF 'M15' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=720x480:rate=30000/1001:duration=720','-f','lavfi','-i','sine=frequency=200:duration=720','-c:v','mpeg4','-b:v','1M','-c:a','libmp3lame','-b:a','128k','-movflags','+faststart',(Join-Path $MEDIA 'M15.mp4')) 'M15.mp4'
RunFF 'M20' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=1920x1080:rate=60:duration=480','-f','lavfi','-i','sine=frequency=700:duration=480','-c:v','libvpx-vp9','-deadline','realtime','-cpu-used','8','-b:v','2M','-c:a','libopus','-b:a','96k',(Join-Path $MEDIA 'M20.webm')) 'M20.webm'
RunFF 'M42' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=1280x720:rate=120:duration=180','-c:v','libx265','-preset','ultrafast','-b:v','5M','-pix_fmt','yuv420p',(Join-Path $MEDIA 'M42.mp4')) 'M42.mp4'
RunFF 'M25' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','sine=frequency=1000:sample_rate=48000:duration=1200','-c:a','pcm_s24le','-ac','2',(Join-Path $MEDIA 'M25.wav')) 'M25.wav'
RunFF 'M26' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','sine=frequency=120:sample_rate=48000:duration=720','-c:a','pcm_s24le','-ac','6',(Join-Path $MEDIA 'M26.wav')) 'M26.wav'
RunFF 'M27' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','sine=frequency=440:duration=900','-c:a','aac','-b:a','256k',(Join-Path $MEDIA 'M27.m4a')) 'M27.m4a'
RunFF 'M28' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','sine=frequency=330:duration=900','-c:a','libmp3lame','-b:a','320k',(Join-Path $MEDIA 'M28.mp3')) 'M28.mp3'
RunFF 'M29' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','sine=frequency=520:sample_rate=48000:duration=600','-c:a','flac',(Join-Path $MEDIA 'M29.flac')) 'M29.flac'
RunFF 'M30' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','anoisesrc=duration=180','-c:a','pcm_s16le','-ac','2',(Join-Path $MEDIA 'M30.wav')) 'M30.wav'
RunFF 'M31' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','color=c=blue@0.5:s=3840x2160:d=1','-frames:v','1',(Join-Path $MEDIA 'M31.png')) 'M31.png'
RunFF 'M32' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=6000x4000:d=1','-frames:v','1','-q:v','2',(Join-Path $MEDIA 'M32.jpg')) 'M32.jpg'
RunFF 'M33' @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i','testsrc2=size=4096x3072:d=1','-frames:v','1',(Join-Path $MEDIA 'M33.tiff')) 'M33.tiff'
foreach($s in @(@('M34','seq34',1920,1080,120,'png'),@('M35','seq35',1280,720,120,'jpg'),@('M36','seq36',1920,1080,60,'png'))){
  $dir=Join-Path $MEDIA $s[1]; New-Item -ItemType Directory -Force -Path $dir|Out-Null
  $pat=Join-Path $dir ("frame_%04d."+$s[5]); $id=$s[0]
  L "GEN $id sequence"
  $p=Start-Process -FilePath $FF -ArgumentList @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i',"testsrc2=size=$($s[2])x$($s[3]):rate=30:duration=$([math]::Round($s[4]/30,2))",'-vsync','0','-frames:v',$s[4],$pat) -NoNewWindow -Wait -PassThru
  L "EXIT $id = $($p.ExitCode)"
  $f=Get-ChildItem $dir -File; $sum=($f|Measure-Object Length -Sum).Sum
  $rows.Add("| $id | $($s[1])/ | $sum | n/a | sequence | $($s[2])x$($s[3]) | 30 | $($f.Count) frames | $($f.Count -eq $s[4]) |")
}
$srt=Join-Path $MEDIA 'M37.srt'; $vtt=Join-Path $MEDIA 'M38.vtt'
$sb=New-Object System.Text.StringBuilder
for($i=1;$i -le 600;$i++){ $st=[TimeSpan]::FromSeconds($i-1); $en=[TimeSpan]::FromSeconds($i); [void]$sb.AppendLine("$i`n$('{0:00}:{1:00}:{2:00},000' -f $st.Hours,$st.Minutes,$st.Seconds) --> $('{0:00}:{1:00}:{2:00},000' -f $en.Hours,$en.Minutes,$en.Seconds)`nCue $i at $i s`n") }
$sb.ToString()|Set-Content $srt -Encoding utf8
'WEBVTT' | Set-Content $vtt -Encoding utf8
for($i=1;$i -le 600;$i++){ $st=[TimeSpan]::FromSeconds($i-1);$en=[TimeSpan]::FromSeconds($i); Add-Content $vtt ("`n$('{0:00}:{1:00}:{2:00}.000' -f $st.Hours,$st.Minutes,$st.Seconds) --> $('{0:00}:{1:00}:{2:00}.000' -f $en.Hours,$en.Minutes,$en.Seconds)`nVTT cue $i") }
foreach($x in @(@('M37','M37.srt','srt'),@('M38','M38.vtt','vtt'))){ $f=Join-Path $MEDIA $x[1]; $rows.Add("| $($x[0]) | $($x[1]) | $((Get-Item $f).Length) | $((Get-FileHash $f -Algorithm SHA256).Hash) | $($x[2]) | n/a | n/a | 600 cues | yes |") }
$rows|Sort-Object {($_ -split '\|')[1]}|ForEach-Object { $_|Out-File $INV -Append -Encoding utf8 }
$sum=(Get-ChildItem $MEDIA -Recurse -File|Where-Object {$_.FullName -notmatch '\\probe\\|\\failed\\'}|Measure-Object Length -Sum).Sum
L "=== V3B COMPLETE bytes=$sum GB=$([math]::Round($sum/1GB,2)) rows=$($rows.Count) ==="


