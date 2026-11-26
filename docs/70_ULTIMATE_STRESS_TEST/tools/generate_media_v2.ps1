param([string]$RunId = 'ULT-20261125-185217-TAURI-R2')
$ErrorActionPreference = 'Continue'
$ROOT = 'D:\Octavius_Studio_Native'
$DOCS = "$ROOT\docs\70_ULTIMATE_STRESS_TEST"
$RAW = "$DOCS\07_RAW\$RunId"
$MEDIA = "$RAW\media"; $PROBE = "$MEDIA\probe"; $FAILED = "$MEDIA\failed"
$FF = "$ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe"
$FFPROBE = "$ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffprobe.exe"
$LOG = "$RAW\logs\02_generation.log"
$INV = "$DOCS\02_FIXTURE\INVENTORY_R2.md"
foreach($d in @($MEDIA,$PROBE,$FAILED)){ New-Item -ItemType Directory -Force -Path $d | Out-Null }
function L($m){ $line="$(Get-Date -Format o) | $m"; $line | Out-File $LOG -Append -Encoding utf8; Write-Output $line }
L "=== RETAKE MEDIA GENERATION START ==="
"# Retake media inventory - $RunId" | Set-Content $INV -Encoding utf8
"| id | file | bytes | sha256 | codec | w x h | fps | duration_s | decodable |" | Out-File $INV -Append -Encoding utf8
"|---|---|---|---|---|---|---|---|---|" | Out-File $INV -Append -Encoding utf8
$rows = New-Object System.Collections.Generic.List[string]

function Gen($id,$argsLine,$file,$note){
  L "GEN $id :: $argsLine"
  $full = Join-Path $MEDIA $file
  $a = $argsLine -replace '\$OUT', $full
  $p = Start-Process -FilePath $FF -ArgumentList $a -NoNewWindow -Wait -PassThru
  L "EXIT $id = $($p.ExitCode)"
  if($p.ExitCode -ne 0 -or -not (Test-Path $full) -or (Get-Item $full).Length -lt 1000){
    L "FAILED $id - moved to failed"; if(Test-Path $full){ Move-Item $full "$FAILED\$file" -Force }; return
  }
  $probe = & $FFPROBE -v error -show_format -show_streams -of json $full 2>&1 | Out-String
  $probe | Set-Content "$PROBE\$id.json" -Encoding utf8
  $ok = $probe -match '"codec_name"'
  $h = (Get-FileHash $full -Algorithm SHA256).Hash
  $b = (Get-Item $full).Length
  $vs = ($probe | ConvertFrom-Json -ErrorAction SilentlyContinue).streams | Where-Object { $_.codec_type -eq 'video' } | Select-Object -First 1
  $wh = if($vs){ "$($vs.width)x$($vs.height)" }else{ 'n/a' }
  $fps = if($vs){ $vs.avg_frame_rate }else{ 'n/a' }
  $dur = [math]::Round([double](($probe | ConvertFrom-Json -ErrorAction SilentlyContinue).format.duration),1)
  $rows.Add("| $id | $file | $b | $h | $note | $wh | $fps | $dur | $($ok.ToString().ToLower()) |")
  L "OK $id bytes=$b decodable=$ok"
}

# Real videos at spec durations with bitrate targets sized to reach 12-18 GB total.
Gen 'M01' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=3840x2160:rate=60:duration=600 -f lavfi -i sine=frequency=440:sample_rate=48000:duration=600 -c:v libx264 -preset ultrafast -b:v 25M -pix_fmt yuv420p -c:a aac -b:a 320k -ac 6 -movflags +faststart $OUT' 'M01.mp4' 'h264/aac 5.1'
Gen 'M02' '-y -hide_banner -loglevel error -f lavfi -i smptebars=size=3840x2160:rate=30:duration=480 -f lavfi -i sine=frequency=330:duration=480 -c:v libx264 -preset ultrafast -b:v 12M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M02.mp4' 'h264/aac'
Gen 'M03' '-y -hide_banner -loglevel error -f lavfi -i mandelbrot=size=3840x2160:rate=24:duration=360 -f lavfi -i anoisesrc=duration=360 -c:v libx265 -preset ultrafast -b:v 10M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M03.mp4' 'hevc/aac'
Gen 'M04' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=900 -f lavfi -i sine=frequency=220:duration=900 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 128k -ac 1 -movflags +faststart $OUT' 'M04.mp4' 'h264/aac mono'
Gen 'M05' '-y -hide_banner -loglevel error -f lavfi -i cellauto=size=1920x1080:rate=30:duration=720 -f lavfi -i sine=frequency=260:duration=720 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M05.mp4' 'h264/aac'
Gen 'M06' '-y -hide_banner -loglevel error -f lavfi -i life=size=1920x1080:rate=60:duration=600 -f lavfi -i sine=frequency=300:duration=600 -c:v libx264 -preset ultrafast -b:v 6M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M06.mp4' 'h264/aac 60fps'
Gen 'M07' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=2560x1440:rate=30:duration=540 -c:v libx264 -preset ultrafast -b:v 6M -pix_fmt yuv420p -movflags +faststart $OUT' 'M07.mp4' 'h264 no-audio'
Gen 'M08' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=60:duration=480 -f lavfi -i sine=frequency=500:duration=480 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -b:v 3M -c:a libopus -b:a 96k $OUT' 'M08.webm' 'vp9/opus'
Gen 'M09' '-y -hide_banner -loglevel error -f lavfi -i color=c=red:s=1920x1080:r=60:d=360 -f lavfi -i sine=frequency=800:duration=360 -c:v libx264 -preset ultrafast -b:v 6M -pix_fmt yuv420p -c:a aac -b:a 320k -movflags +faststart $OUT' 'M09.mp4' 'h264 strobe'
Gen 'M10' '-y -hide_banner -loglevel error -f lavfi -i testsrc=size=1920x1080:rate=24:duration=360 -f lavfi -i sine=frequency=180:duration=360 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M10.mp4' 'h264 slowmo'
Gen 'M11' '-y -hide_banner -loglevel error -f lavfi -i mandelbrot=size=3840x2160:rate=50:duration=300 -f lavfi -i sine=frequency=440:duration=300 -c:v libx265 -preset ultrafast -b:v 12M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M11.mp4' 'hevc 50fps'
Gen 'M12' '-y -hide_banner -loglevel error -f lavfi -i smptebars=size=1920x1080:rate=25:duration=300 -f lavfi -i sine=frequency=220:sample_rate=48000:duration=300 -c:v prores_ks -profile:v 2 -pix_fmt yuv422p10le -c:a pcm_s24le $OUT' 'M12.mov' 'prores422/pcm'
Gen 'M13' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1080x1920:rate=30:duration=480 -f lavfi -i sine=frequency=350:duration=480 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M13.mp4' 'h264 vertical'
Gen 'M14' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1080x1920:rate=60:duration=360 -f lavfi -i sine=frequency=370:duration=360 -c:v libx264 -preset ultrafast -b:v 5M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M14.mp4' 'h264 vertical60'
Gen 'M15' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=720x480:rate=30000/1001:duration=720 -f lavfi -i sine=frequency=200:duration=720 -c:v mpeg4 -b:v 1500k -c:a libmp3lame -b:a 128k -movflags +faststart $OUT' 'M15.mp4' 'mpeg4/mp3 SD'
Gen 'M16' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=720x576:rate=25:duration=720 -f lavfi -i sine=frequency=210:duration=720 -c:v libx264 -preset ultrafast -b:v 1500k -c:a aac -b:a 128k -movflags +faststart $OUT' 'M16.mp4' 'h264 PAL SD'
Gen 'M17' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=50:duration=480 -f lavfi -i sine=frequency=240:duration=480 -c:v libx264 -preset ultrafast -b:v 5M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M17.mp4' 'h264 50fps'
Gen 'M18' '-y -hide_banner -loglevel error -f lavfi -i mandelbrot=size=2560x1440:rate=60:duration=420 -f lavfi -i sine=frequency=270:duration=420 -c:v libx264 -preset ultrafast -b:v 6M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M18.mp4' 'h264 1440p60'
Gen 'M19' '-y -hide_banner -loglevel error -f lavfi -i color=c=blue:s=1920x1080:r=30:d=600 -f lavfi -i sine=frequency=600:duration=600 -c:v libx264 -preset ultrafast -b:v 3M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M19.mp4' 'h264 animation'
Gen 'M20' '-y -hide_banner -loglevel error -f lavfi -i cellauto=size=1920x1080:rate=60:duration=480 -f lavfi -i sine=frequency=700:duration=480 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -b:v 3M -c:a libopus -b:a 96k $OUT' 'M20.webm' 'vp9 animation'
Gen 'M21' '-y -hide_banner -loglevel error -f lavfi -i noise=size=1920x1080:rate=30:duration=480 -f lavfi -i anoisesrc=duration=480 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M21.mp4' 'h264 noise'
Gen 'M22' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=3840x2160:rate=30:duration=240 -f lavfi -i anoisesrc=duration=240 -c:v libx264 -preset ultrafast -b:v 15M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M22.mp4' 'h264 4K grain'
Gen 'M23' '-y -hide_banner -loglevel error -f lavfi -i color=c=black:s=1280x720:r=30:d=1200 -f lavfi -i sine=frequency=150:duration=1200 -c:v libx264 -preset ultrafast -b:v 300k -c:a aac -b:a 128k -ac 1 -movflags +faststart $OUT' 'M23.mp4' 'h264/mono talk radio'
Gen 'M24' '-y -hide_banner -loglevel error -f lavfi -i color=c=gray:s=1280x720:r=24:d=1200 -f lavfi -i sine=frequency=160:duration=1200 -c:v libx264 -preset ultrafast -b:v 300k -c:a aac -b:a 128k -ac 1 -movflags +faststart $OUT' 'M24.mp4' 'h264/mono audiobook'
Gen 'M25' '-y -hide_banner -loglevel error -f lavfi -i sine=frequency=1000:sample_rate=48000:duration=1200 -c:a pcm_s24le -ac 2 $OUT' 'M25.wav' 'pcm24 stereo'
Gen 'M26' '-y -hide_banner -loglevel error -f lavfi -i sine=frequency=120:sample_rate=48000:duration=720 -c:a pcm_s24le -ac 6 $OUT' 'M26.wav' 'pcm24 5.1'
Gen 'M27' '-y -hide_banner -loglevel error -f lavfi -i sine=frequency=440:duration=900 -c:a aac -b:a 256k $OUT' 'M27.m4a' 'aac'
Gen 'M28' '-y -hide_banner -loglevel error -f lavfi -i sine=frequency=330:duration=900 -c:a libmp3lame -b:a 320k $OUT' 'M28.mp3' 'mp3'
Gen 'M29' '-y -hide_banner -loglevel error -f lavfi -i sine=frequency=520:sample_rate=48000:duration=600 -c:a flac $OUT' 'M29.flac' 'flac'
Gen 'M30' '-y -hide_banner -loglevel error -f lavfi -i anoisesrc=duration=180 -c:a pcm_s16le -ac 2 $OUT' 'M30.wav' 'sfx pcm'
Gen 'M31' '-y -hide_banner -loglevel error -f lavfi -i color=c=blue@0.5:s=3840x2160:d=1 -frames:v 1 $OUT' 'M31.png' 'png alpha'
Gen 'M32' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=6000x4000:d=1 -frames:v 1 -q:v 2 $OUT' 'M32.jpg' 'jpeg'
Gen 'M33' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=4096x3072:d=1 -frames:v 1 $OUT' 'M33.tiff' 'tiff'
# Image sequences
foreach($seq in @(@('M34','seq34',1920,1080,120,'png'),@('M35','seq35',1280,720,120,'jpg'),@('M36','seq36',1920,1080,60,'png'))){
  $id=$seq[0]; $dir=Join-Path $MEDIA $seq[1]; New-Item -ItemType Directory -Force -Path $dir|Out-Null
  $pat=Join-Path $dir ("frame_%04d."+$seq[5])
  L "GEN $id sequence $pat"
  $p=Start-Process -FilePath $FF -ArgumentList @('-y','-hide_banner','-loglevel','error','-f','lavfi','-i',"testsrc2=size=$($seq[2])x$($seq[3]):rate=30:duration=$([math]::Round($seq[4]/30,2))",'-vsync','0',"-frames:v",$seq[4],$pat) -NoNewWindow -Wait -PassThru
  L "EXIT $id = $($p.ExitCode)"
  $files=Get-ChildItem $dir -File; $sum=($files|Measure-Object Length -Sum).Sum
  $rows.Add("| $id | $($seq[1])/ | $sum | n/a | sequence $($seq[5]) | $($seq[2])x$($seq[3]) | 30 | $($files.Count) frames | $($files.Count -eq $seq[4]) |")
}
Gen 'M39' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=24000/1001:duration=360 -f lavfi -i sine=frequency=410:duration=360 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M39.mp4' 'h264 23.976'
Gen 'M40' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=30000/1001:duration=360 -f lavfi -i sine=frequency=420:duration=360 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M40.mp4' 'h264 29.97'
Gen 'M41' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=60000/1001:duration=360 -f lavfi -i sine=frequency=430:duration=360 -c:v libx264 -preset ultrafast -b:v 6M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M41.mp4' 'h264 59.94'
Gen 'M42' '-y -hide_banner -loglevel error -f lavfi -i cellauto=size=1280x720:rate=120:duration=180 -c:v libx265 -preset ultrafast -b:v 5M -pix_fmt yuv420p $OUT' 'M42.mp4' 'hevc 120fps'
Gen 'M43' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=2560x1080:rate=30:duration=360 -f lavfi -i sine=frequency=460:duration=360 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M43.mp4' 'h264 ultrawide'
Gen 'M44' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1080x1080:rate=30:duration=360 -f lavfi -i sine=frequency=470:duration=360 -c:v libx264 -preset ultrafast -b:v 3M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M44.mp4' 'h264 square'
Gen 'M45' '-y -hide_banner -loglevel error -f lavfi -i mandelbrot=size=3840x2160:rate=24:duration=240 -f lavfi -i sine=frequency=480:duration=240 -c:v libx264 -preset ultrafast -b:v 12M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M45.mp4' 'h264 4K24'
Gen 'M46' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=120:duration=180 -f lavfi -i sine=frequency=490:duration=180 -c:v libx264 -preset ultrafast -b:v 10M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M46.mp4' 'h264 120fps'
Gen 'M47' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=120 -f lavfi -i sine=frequency=510:duration=120 -c:v libx264 -preset ultrafast -b:v 3M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M47.mp4' 'h264 negative source'
Gen 'M48' '-y -hide_banner -loglevel error -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=1200 -f lavfi -i sine=frequency=530:duration=1200 -c:v libx264 -preset ultrafast -b:v 4M -pix_fmt yuv420p -c:a aac -b:a 192k -movflags +faststart $OUT' 'M48.mp4' 'h264 master'
# Subtitle sources generated locally
$srt=Join-Path $MEDIA 'M37.srt'
$sb=New-Object System.Text.StringBuilder
for($i=1;$i -le 600;$i++){ $s=[TimeSpan]::FromSeconds($i-1); $e=[TimeSpan]::FromSeconds($i); [void]$sb.AppendLine("$i"); [void]$sb.AppendLine("$('{0:00}:{1:00}:{2:00},000' -f $s.Hours,$s.Minutes,$s.Seconds) --> $('{0:00}:{1:00}:{2:00},000' -f $e.Hours,$e.Minutes,$e.Seconds)"); [void]$sb.AppendLine("Cue $i at $i s"); [void]$sb.AppendLine() }
$sb.ToString() | Set-Content $srt -Encoding utf8
$vtt=Join-Path $MEDIA 'M38.vtt'
"WEBVTT`n" | Set-Content $vtt -Encoding utf8
for($i=1;$i -le 600;$i++){ $s=[TimeSpan]::FromSeconds($i-1); $e=[TimeSpan]::FromSeconds($i); Add-Content $vtt ("{0:00}:{1:00}:{2:00}.000 --> {3:00}:{4:00}:{5:00}.000`nVTT cue $i`n" -f $s.Hours,$s.Minutes,$s.Seconds,$e.Hours,$e.Minutes,$e.Seconds) }
foreach($x in @(@('M37','M37.srt','srt'),@('M38','M38.vtt','vtt'))){ $f=Join-Path $MEDIA $x[1]; $rows.Add("| $($x[0]) | $($x[1]) | $((Get-Item $f).Length) | $((Get-FileHash $f -Algorithm SHA256).Hash) | $($x[2]) | n/a | n/a | 600 cues | yes |") }
$rows | Sort-Object { ($_ -split '\|')[1] } | ForEach-Object { $_ | Out-File $INV -Append -Encoding utf8 }
$sum=(Get-ChildItem $MEDIA -Recurse -File | Where-Object { $_.FullName -notmatch '\\probe\\|\\failed\\' } | Measure-Object Length -Sum).Sum
L "=== GENERATION COMPLETE bytes=$sum GB=$([math]::Round($sum/1GB,2)) rows=$($rows.Count) ==="
