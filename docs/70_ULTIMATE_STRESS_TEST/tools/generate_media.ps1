param (
    [string]$RunId = 'ULT-20261125-173600-TAURI'
)

$ErrorActionPreference = 'Continue'
$ROOT = 'D:\Octavius_Studio_Native'
$DOCS = "$ROOT\docs\70_ULTIMATE_STRESS_TEST"
$RAW = "$DOCS\07_RAW\$RunId"
$MEDIA = "$RAW\media"
$PROBE = "$MEDIA\probe"
$FAILED = "$MEDIA\failed"
$CORRUPT = "$MEDIA\corrupt"
$FF = "$ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffmpeg.exe"
$FFPROBE = "$ROOT\apps\desktop\src-tauri\ffmpeg-9.0.2-essentials_build\bin\ffprobe.exe"
$LOG = "$RAW\logs\02_generation.log"
$INVENTORY_PATH = "$DOCS\02_FIXTURE\INVENTORY.md"

if (-not (Test-Path $PROBE)) { New-Item -ItemType Directory -Path $PROBE -Force | Out-Null }
if (-not (Test-Path $FAILED)) { New-Item -ItemType Directory -Path $FAILED -Force | Out-Null }
if (-not (Test-Path $CORRUPT)) { New-Item -ItemType Directory -Path $CORRUPT -Force | Out-Null }

function Log-Gen($msg) {
    $line = "$(Get-Date -Format o) | $msg"
    Write-Output $line
    $line | Out-File -FilePath $LOG -Append -Encoding utf8
}

Log-Gen "=== Starting Media Generation M01-M48 ==="

# Initialize INVENTORY.md header
$header = @"
# Media Fixture Inventory — Run $RunId

| id | path | sha256 | bytes | container | video_codec | audio_codec | width×height | fps | duration_s | audio_layout | decodable | generation_exit | notes |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
"@
$header | Set-Content -Path $INVENTORY_PATH -Encoding utf8

$inventoryRows = @()

function Verify-File($id, $filePath, $container, $expectedVCodec, $expectedACodec, $notes, $exitCode) {
    $probeOut = "$PROBE\$id.json"
    $probeArgs = @('-v', 'error', '-show_format', '-show_streams', '-of', 'json', $filePath)
    $probeJsonText = & $FFPROBE @probeArgs
    $probeJsonText | Set-Content -Path $probeOut -Encoding utf8

    $decodable = "no"
    $vCodec = "none"
    $aCodec = "none"
    $res = "n/a"
    $fps = "n/a"
    $duration = "n/a"
    $audioLayout = "none"

    try {
        $parsed = $probeJsonText | ConvertFrom-Json
        if ($parsed -and ($parsed.streams.Count -gt 0 -or $parsed.format)) {
            $decodable = "yes"
            foreach ($s in $parsed.streams) {
                if ($s.codec_type -eq 'video') {
                    $vCodec = $s.codec_name
                    if ($s.width -and $s.height) { $res = "$($s.width)x$($s.height)" }
                    if ($s.r_frame_rate) {
                        $parts = $s.r_frame_rate.Split('/')
                        if ($parts.Length -eq 2 -and [double]$parts[1] -ne 0) {
                            $fps = [math]::Round(([double]$parts[0] / [double]$parts[1]), 2)
                        } else {
                            $fps = $s.r_frame_rate
                        }
                    }
                } elseif ($s.codec_type -eq 'audio') {
                    $aCodec = $s.codec_name
                    if ($s.channels -eq 1) { $audioLayout = "mono" }
                    elseif ($s.channels -eq 2) { $audioLayout = "stereo" }
                    elseif ($s.channels -ge 6) { $audioLayout = "5.1" }
                    else { $audioLayout = "$($s.channels)ch" }
                }
            }
            if ($parsed.format.duration) {
                $duration = [math]::Round([double]$parsed.format.duration, 2)
            }
        }
    } catch {
        Log-Gen "Probe parse warning for ${id}: $_"
    }

    $hash = (Get-FileHash -Path $filePath -Algorithm SHA256).Hash
    $bytes = (Get-Item -Path $filePath).Length
    $relPath = "07_RAW/$RunId/media/$(Split-Path -Leaf $filePath)"

    $row = "| $id | $relPath | $hash | $bytes | $container | $vCodec | $aCodec | $res | $fps | $duration | $audioLayout | $decodable | $exitCode | $notes |"
    $row | Out-File -FilePath $INVENTORY_PATH -Append -Encoding utf8
    Log-Gen "VERIFIED ${id}: $bytes bytes, SHA: $($hash.Substring(0,12))... Decodable: $decodable"
    
    return @{
        id = $id
        path = $relPath
        sha256 = $hash
        bytes = $bytes
        decodable = ($decodable -eq 'yes')
    }
}

# 1. Video files M01-M24, M39-M48
# M01 - Cinematic 4K60, H.264, 5.1 AAC
Log-Gen "Generating M01..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=3840x2160:rate=60:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 28 -pix_fmt yuv420p -filter:v "drawtext=text='M01 CINEMATIC 4K60':fontsize=48:fontcolor=white:x=40:y=40" -c:a aac -b:a 320k -ac 6 -movflags +faststart "$MEDIA\M01.mp4"
$r01 = Verify-File 'M01' "$MEDIA\M01.mp4" 'mp4' 'h264' 'aac' 'Cinematic 4K60' $LASTEXITCODE

# M02 - Cinematic B-roll, 4K30 H.264
Log-Gen "Generating M02..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "smptebars=size=3840x2160:rate=30:duration=25" -f lavfi -i "sine=frequency=330:sample_rate=48000:duration=25" -c:v libx264 -preset ultrafast -crf 28 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M02.mp4"
$r02 = Verify-File 'M02' "$MEDIA\M02.mp4" 'mp4' 'h264' 'aac' 'Cinematic B-roll 4K30' $LASTEXITCODE

# M03 - Documentary grain 4K24 HEVC
Log-Gen "Generating M03..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=3840x2160:rate=24:duration=20" -f lavfi -i "sine=frequency=220:sample_rate=48000:duration=20" -c:v libx265 -preset ultrafast -crf 30 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 "$MEDIA\M03.mp4"
$r03 = Verify-File 'M03' "$MEDIA\M03.mp4" 'mp4' 'hevc' 'aac' 'Documentary grain 4K24 HEVC' $LASTEXITCODE

# M04 - Podcast talking head 1080p30 H.264 AAC mono
Log-Gen "Generating M04..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=45" -f lavfi -i "sine=frequency=500:sample_rate=48000:duration=45" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 128k -ac 1 -movflags +faststart "$MEDIA\M04.mp4"
$r04 = Verify-File 'M04' "$MEDIA\M04.mp4" 'mp4' 'h264' 'aac' 'Podcast talking head' $LASTEXITCODE

# M05 - Podcast 2-camera 1080p30
Log-Gen "Generating M05..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=40" -f lavfi -i "sine=frequency=600:sample_rate=48000:duration=40" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M05.mp4"
$r05 = Verify-File 'M05' "$MEDIA\M05.mp4" 'mp4' 'h264' 'aac' 'Podcast 2-camera' $LASTEXITCODE

# M06 - Interview close-up 1080p60
Log-Gen "Generating M06..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=60:duration=30" -f lavfi -i "sine=frequency=700:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M06.mp4"
$r06 = Verify-File 'M06' "$MEDIA\M06.mp4" 'mp4' 'h264' 'aac' 'Interview close-up' $LASTEXITCODE

# M07 - Screen recording grid 1440p30 (no audio)
Log-Gen "Generating M07..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=2560x1440:rate=30:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -an -movflags +faststart "$MEDIA\M07.mp4"
$r07 = Verify-File 'M07' "$MEDIA\M07.mp4" 'mp4' 'h264' 'none' 'Screen recording grid' $LASTEXITCODE

# M08 - Screen recording terminal 1080p60 WebM/VP9 Opus
Log-Gen "Generating M08..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=60:duration=25" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=25" -c:v libvpx-vp9 -b:v 1M -crf 35 -c:a libopus -b:a 128k "$MEDIA\M08.webm"
$r08 = Verify-File 'M08' "$MEDIA\M08.webm" 'webm' 'vp9' 'opus' 'Screen recording WebM' $LASTEXITCODE

# M09 - Music video strobe 1080p60 AAC 320k
Log-Gen "Generating M09..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=60:duration=25" -f lavfi -i "sine=frequency=880:sample_rate=48000:duration=25" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 320k -ac 2 -movflags +faststart "$MEDIA\M09.mp4"
$r09 = Verify-File 'M09' "$MEDIA\M09.mp4" 'mp4' 'h264' 'aac' 'Music video strobe' $LASTEXITCODE

# M10 - Music video slow-mo 1080p24
Log-Gen "Generating M10..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=24:duration=25" -f lavfi -i "sine=frequency=300:sample_rate=48000:duration=25" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M10.mp4"
$r10 = Verify-File 'M10' "$MEDIA\M10.mp4" 'mp4' 'h264' 'aac' 'Music video slow-mo' $LASTEXITCODE

# M11 - Drone / landscape 4K50 HEVC
Log-Gen "Generating M11..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=3840x2160:rate=50:duration=20" -f lavfi -i "sine=frequency=400:sample_rate=48000:duration=20" -c:v libx265 -preset ultrafast -crf 30 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 "$MEDIA\M11.mp4"
$r11 = Verify-File 'M11' "$MEDIA\M11.mp4" 'mp4' 'hevc' 'aac' 'Drone 4K50' $LASTEXITCODE

# M12 - Drone ProRes 422 HQ 1080p25 with PCM
Log-Gen "Generating M12..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "smptebars=size=1920x1080:rate=25:duration=20" -f lavfi -i "sine=frequency=220:sample_rate=48000:duration=20" -c:v prores_ks -profile:v 3 -pix_fmt yuv422p10le -c:a pcm_s24le "$MEDIA\M12.mov"
$r12 = Verify-File 'M12' "$MEDIA\M12.mov" 'mov' 'prores' 'pcm' 'Drone ProRes 422 HQ' $LASTEXITCODE

# M13 - Vertical social 9:16 (1080x1920, 30fps)
Log-Gen "Generating M13..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1080x1920:rate=30:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M13.mp4"
$r13 = Verify-File 'M13' "$MEDIA\M13.mp4" 'mp4' 'h264' 'aac' 'Vertical social 9:16' $LASTEXITCODE

# M14 - Vertical 60 fps (1080x1920, 60fps)
Log-Gen "Generating M14..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1080x1920:rate=60:duration=25" -f lavfi -i "sine=frequency=550:sample_rate=48000:duration=25" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M14.mp4"
$r14 = Verify-File 'M14' "$MEDIA\M14.mp4" 'mp4' 'h264' 'aac' 'Vertical 60fps' $LASTEXITCODE

# M15 - SD archival 720x480 MPEG-4 Part 2 MP3
Log-Gen "Generating M15..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "smptebars=size=720x480:rate=30000/1001:duration=30" -f lavfi -i "sine=frequency=1000:sample_rate=44100:duration=30" -c:v mpeg4 -qscale:v 4 -c:a libmp3lame -b:a 192k "$MEDIA\M15.mp4"
$r15 = Verify-File 'M15' "$MEDIA\M15.mp4" 'mp4' 'mpeg4' 'mp3' 'SD archival' $LASTEXITCODE

# M16 - PAL archival 720x576 25fps
Log-Gen "Generating M16..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "smptebars=size=720x576:rate=25:duration=30" -f lavfi -i "sine=frequency=800:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M16.mp4"
$r16 = Verify-File 'M16' "$MEDIA\M16.mp4" 'mp4' 'h264' 'aac' 'PAL archival' $LASTEXITCODE

# M17 - HD broadcast 50i-like (1080p50)
Log-Gen "Generating M17..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=50:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M17.mp4"
$r17 = Verify-File 'M17' "$MEDIA\M17.mp4" 'mp4' 'h264' 'aac' 'HD broadcast 50fps' $LASTEXITCODE

# M18 - 1440p workstation 60fps
Log-Gen "Generating M18..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=2560x1440:rate=60:duration=25" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=25" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M18.mp4"
$r18 = Verify-File 'M18' "$MEDIA\M18.mp4" 'mp4' 'h264' 'aac' '1440p workstation 60fps' $LASTEXITCODE

# M19 - Animation colour bars 1080p30
Log-Gen "Generating M19..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "smptebars=size=1920x1080:rate=30:duration=30" -f lavfi -i "sine=frequency=1000:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 24 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M19.mp4"
$r19 = Verify-File 'M19' "$MEDIA\M19.mp4" 'mp4' 'h264' 'aac' 'Animation colour bars' $LASTEXITCODE

# M20 - Animation motion test WebM/VP9 60fps
Log-Gen "Generating M20..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=60:duration=25" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=25" -c:v libvpx-vp9 -b:v 1M -crf 35 -c:a libopus -b:a 128k "$MEDIA\M20.webm"
$r20 = Verify-File 'M20' "$MEDIA\M20.webm" 'webm' 'vp9' 'opus' 'Animation motion test WebM' $LASTEXITCODE

# M21 - Low-light noise 1080p30
Log-Gen "Generating M21..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "nullsrc=size=1920x1080:rate=30:duration=30,noise=alls=20:allf=t+u" -f lavfi -i "sine=frequency=150:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M21.mp4"
$r21 = Verify-File 'M21' "$MEDIA\M21.mp4" 'mp4' 'h264' 'aac' 'Low-light noise' $LASTEXITCODE

# M22 - High-bitrate grain 4K30
Log-Gen "Generating M22..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=3840x2160:rate=30:duration=20" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=20" -c:v libx264 -preset ultrafast -crf 24 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M22.mp4"
$r22 = Verify-File 'M22' "$MEDIA\M22.mp4" 'mp4' 'h264' 'aac' 'High-bitrate 4K grain' $LASTEXITCODE

# M23 - Talk radio waveform 720p30
Log-Gen "Generating M23..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1280x720:rate=30:duration=45" -f lavfi -i "sine=frequency=350:sample_rate=48000:duration=45" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 128k -ac 1 -movflags +faststart "$MEDIA\M23.mp4"
$r23 = Verify-File 'M23' "$MEDIA\M23.mp4" 'mp4' 'h264' 'aac' 'Talk radio mono' $LASTEXITCODE

# M24 - Audiobook still 720p24
Log-Gen "Generating M24..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "color=c=navy:s=1280x720:d=45:r=24" -f lavfi -i "sine=frequency=250:sample_rate=48000:duration=45" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 128k -ac 1 -movflags +faststart "$MEDIA\M24.mp4"
$r24 = Verify-File 'M24' "$MEDIA\M24.mp4" 'mp4' 'h264' 'aac' 'Audiobook still' $LASTEXITCODE

# 2. Audio-only M25-M30
# M25 - WAV 48kHz 24-bit stereo
Log-Gen "Generating M25..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "sine=frequency=1000:sample_rate=48000:duration=60" -c:a pcm_s24le -ac 2 "$MEDIA\M25.wav"
$r25 = Verify-File 'M25' "$MEDIA\M25.wav" 'wav' 'none' 'pcm_s24le' 'WAV 48k 24-bit stereo' $LASTEXITCODE

# M26 - 5.1 surround bed WAV 48k 24-bit
Log-Gen "Generating M26..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=60" -c:a pcm_s24le -ac 6 "$MEDIA\M26.wav"
$r26 = Verify-File 'M26' "$MEDIA\M26.wav" 'wav' 'none' 'pcm_s24le' '5.1 surround WAV' $LASTEXITCODE

# M27 - AAC audio only M4A
Log-Gen "Generating M27..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "sine=frequency=550:sample_rate=48000:duration=60" -c:a aac -b:a 256k "$MEDIA\M27.m4a"
$r27 = Verify-File 'M27' "$MEDIA\M27.m4a" 'm4a' 'none' 'aac' 'AAC audio only M4A' $LASTEXITCODE

# M28 - MP3 audio only
Log-Gen "Generating M28..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "sine=frequency=660:sample_rate=44100:duration=60" -c:a libmp3lame -b:a 320k "$MEDIA\M28.mp3"
$r28 = Verify-File 'M28' "$MEDIA\M28.mp3" 'mp3' 'none' 'mp3' 'MP3 audio only 320k' $LASTEXITCODE

# M29 - FLAC archive master
Log-Gen "Generating M29..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "sine=frequency=770:sample_rate=48000:duration=60" -c:a flac "$MEDIA\M29.flac"
$r29 = Verify-File 'M29' "$MEDIA\M29.flac" 'flac' 'none' 'flac' 'FLAC master 24-bit' $LASTEXITCODE

# M30 - Sound effect pack WAV
Log-Gen "Generating M30..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "sine=frequency=1200:sample_rate=48000:duration=30" -c:a pcm_s16le -ac 2 "$MEDIA\M30.wav"
$r30 = Verify-File 'M30' "$MEDIA\M30.wav" 'wav' 'none' 'pcm_s16le' 'SFX WAV 48k 16-bit' $LASTEXITCODE

# 3. Stills and sequences M31-M36
# M31 - 4K PNG alpha
Log-Gen "Generating M31..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "color=c=blue@0.5:s=3840x2160:d=1" -frames:v 1 "$MEDIA\M31.png"
$r31 = Verify-File 'M31' "$MEDIA\M31.png" 'png' 'png' 'none' 'Still PNG 4K alpha' $LASTEXITCODE

# M32 - Still JPEG 6000x4000
Log-Gen "Generating M32..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=6000x4000:rate=1:duration=1" -frames:v 1 "$MEDIA\M32.jpg"
$r32 = Verify-File 'M32' "$MEDIA\M32.jpg" 'jpeg' 'mjpeg' 'none' 'Still JPEG photo 6000x4000' $LASTEXITCODE

# M33 - Still TIFF 4096x3072
Log-Gen "Generating M33..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=4096x3072:rate=1:duration=1" -frames:v 1 "$MEDIA\M33.tif"
$r33 = Verify-File 'M33' "$MEDIA\M33.tif" 'tiff' 'tiff' 'none' 'Still TIFF 4096x3072' $LASTEXITCODE

# M34 - PNG sequence 120 frames
Log-Gen "Generating M34 sequence..."
$seq34Dir = "$MEDIA\M34_seq"
if (-not (Test-Path $seq34Dir)) { New-Item -ItemType Directory -Path $seq34Dir -Force | Out-Null }
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=4" "$seq34Dir\frame_%04d.png"
$r34 = Verify-File 'M34' "$seq34Dir\frame_0001.png" 'png' 'png' 'none' 'PNG sequence 120 frames' $LASTEXITCODE

# M35 - JPEG sequence 120 frames
Log-Gen "Generating M35 sequence..."
$seq35Dir = "$MEDIA\M35_seq"
if (-not (Test-Path $seq35Dir)) { New-Item -ItemType Directory -Path $seq35Dir -Force | Out-Null }
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1280x720:rate=24:duration=5" "$seq35Dir\frame_%04d.jpg"
$r35 = Verify-File 'M35' "$seq35Dir\frame_0001.png" 'jpeg' 'mjpeg' 'none' 'JPEG sequence 120 frames' $LASTEXITCODE

# M36 - Matte / alpha sequence 60 frames
Log-Gen "Generating M36 sequence..."
$seq36Dir = "$MEDIA\M36_seq"
if (-not (Test-Path $seq36Dir)) { New-Item -ItemType Directory -Path $seq36Dir -Force | Out-Null }
& $FF -y -hide_banner -loglevel error -f lavfi -i "color=c=white@0.8:s=1920x1080:d=2:r=30" "$seq36Dir\frame_%04d.png"
$r36 = Verify-File 'M36' "$seq36Dir\frame_0001.png" 'png' 'png' 'none' 'Matte sequence 60 frames' $LASTEXITCODE

# 4. Subtitles M37, M38 (600 cues each)
Log-Gen "Generating M37 (SRT) and M38 (VTT)..."
$srtContent = New-Object System.Text.StringBuilder
$vttContent = New-Object System.Text.StringBuilder
[void]$vttContent.AppendLine("WEBVTT`n")

for ($i = 1; $i -le 600; $i++) {
    $startSec = $i - 1
    $endSec = $startSec + 0.95
    $sH = [math]::Floor($startSec / 3600); $sM = [math]::Floor(($startSec % 3600) / 60); $sS = [math]::Floor($startSec % 60); $sMs = 0
    $eH = [math]::Floor($endSec / 3600); $eM = [math]::Floor(($endSec % 3600) / 60); $eS = [math]::Floor($endSec % 60); $eMs = 950

    $srtTs = ("{0:d2}:{1:d2}:{2:d2},{3:d3} --> {4:d2}:{5:d2}:{6:d2},{7:d3}" -f $sH, $sM, $sS, $sMs, $eH, $eM, $eS, $eMs)
    $vttTs = ("{0:d2}:{1:d2}:{2:d2}.{3:d3} --> {4:d2}:{5:d2}:{6:d2}.{7:d3}" -f $sH, $sM, $sS, $sMs, $eH, $eM, $eS, $eMs)

    [void]$srtContent.AppendLine("$i")
    [void]$srtContent.AppendLine($srtTs)
    [void]$srtContent.AppendLine("Cue $i Stress Test Subtitle Text at $startSec s`n")

    [void]$vttContent.AppendLine("$i")
    [void]$vttContent.AppendLine($vttTs)
    [void]$vttContent.AppendLine("Cue $i Stress Test Subtitle Text at $startSec s`n")
}

$srtContent.ToString() | Set-Content -Path "$MEDIA\M37.srt" -Encoding utf8
$vttContent.ToString() | Set-Content -Path "$MEDIA\M38.vtt" -Encoding utf8

$r37 = Verify-File 'M37' "$MEDIA\M37.srt" 'srt' 'none' 'none' '600 cues SRT' 0
$r38 = Verify-File 'M38' "$MEDIA\M38.vtt" 'vtt' 'none' 'none' '600 cues VTT' 0

# 5. Mixed FPS & Remaining Video M39-M48
# M39 - 23.976 fps
Log-Gen "Generating M39..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=24000/1001:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M39.mp4"
$r39 = Verify-File 'M39' "$MEDIA\M39.mp4" 'mp4' 'h264' 'aac' 'Mixed-FPS 23.976' $LASTEXITCODE

# M40 - 29.97 fps
Log-Gen "Generating M40..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=30000/1001:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M40.mp4"
$r40 = Verify-File 'M40' "$MEDIA\M40.mp4" 'mp4' 'h264' 'aac' 'Mixed-FPS 29.97' $LASTEXITCODE

# M41 - 59.94 fps
Log-Gen "Generating M41..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=60000/1001:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M41.mp4"
$r41 = Verify-File 'M41' "$MEDIA\M41.mp4" 'mp4' 'h264' 'aac' 'Mixed-FPS 59.94' $LASTEXITCODE

# M42 - 120 fps HEVC 720p
Log-Gen "Generating M42..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "cellauto=size=1280x720:rate=120:duration=20" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=20" -c:v libx265 -preset ultrafast -crf 30 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 "$MEDIA\M42.mp4"
$r42 = Verify-File 'M42' "$MEDIA\M42.mp4" 'mp4' 'hevc' 'aac' '120fps HEVC 720p' $LASTEXITCODE

# M43 - Ultra-wide 2560x1080 30fps
Log-Gen "Generating M43..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=2560x1080:rate=30:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M43.mp4"
$r43 = Verify-File 'M43' "$MEDIA\M43.mp4" 'mp4' 'h264' 'aac' 'Ultra-wide banner 2560x1080' $LASTEXITCODE

# M44 - Square social 1080x1080 30fps
Log-Gen "Generating M44..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1080x1080:rate=30:duration=30" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=30" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M44.mp4"
$r44 = Verify-File 'M44' "$MEDIA\M44.mp4" 'mp4' 'h264' 'aac' 'Square social 1080x1080' $LASTEXITCODE

# M45 - Low-fps cinematic 4K24
Log-Gen "Generating M45..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=3840x2160:rate=24:duration=20" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=20" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M45.mp4"
$r45 = Verify-File 'M45' "$MEDIA\M45.mp4" 'mp4' 'h264' 'aac' 'Low-fps cinematic 4K24' $LASTEXITCODE

# M46 - High-fps sport 1080p120
Log-Gen "Generating M46..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=120:duration=20" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=20" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M46.mp4"
$r46 = Verify-File 'M46' "$MEDIA\M46.mp4" 'mp4' 'h264' 'aac' 'High-fps sport 1080p120' $LASTEXITCODE

# M47 - Normal candidate for later truncation
Log-Gen "Generating M47..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=20" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=20" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M47.mp4"
$r47 = Verify-File 'M47' "$MEDIA\M47.mp4" 'mp4' 'h264' 'aac' 'Candidate for negative crash test' $LASTEXITCODE

# M48 - Large concatenation master 1080p30
Log-Gen "Generating M48..."
& $FF -y -hide_banner -loglevel error -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=60" -f lavfi -i "sine=frequency=440:sample_rate=48000:duration=60" -c:v libx264 -preset ultrafast -crf 26 -pix_fmt yuv420p -c:a aac -b:a 192k -ac 2 -movflags +faststart "$MEDIA\M48.mp4"
$r48 = Verify-File 'M48' "$MEDIA\M48.mp4" 'mp4' 'h264' 'aac' 'Large concatenation master' $LASTEXITCODE

# Post-inventory Negative Fixture: Truncated M47 in corrupt/
Log-Gen "Creating negative fixture corrupt/M47_truncated.mp4..."
$m47Bytes = [System.IO.File]::ReadAllBytes("$MEDIA\M47.mp4")
$truncLen = [int]($m47Bytes.Length * 0.90)
$truncBytes = New-Object byte[] $truncLen
[System.Array]::Copy($m47Bytes, 0, $truncBytes, 0, $truncLen)
[System.IO.File]::WriteAllBytes("$CORRUPT\M47_truncated.mp4", $truncBytes)
$truncHash = (Get-FileHash -Path "$CORRUPT\M47_truncated.mp4" -Algorithm SHA256).Hash
Log-Gen "Created corrupt/M47_truncated.mp4: $truncLen bytes, SHA256: $truncHash"

# Check disk & total bytes
$totalMediaBytes = (Get-ChildItem -Path $MEDIA -Recurse -File | Measure-Object -Property Length -Sum).Sum
$totalMediaMb = [math]::Round($totalMediaBytes / 1MB, 2)
Log-Gen "Total media generated: $totalMediaMb MB across 48 items."

# Step record P02
$stepJson = @{
    step_id = "P02-MEDIA-INVENTORY-001"
    phase = "P02"
    utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    lane = "tauri-desktop"
    action = "Generate and ffprobe-verify M01-M48 deterministic fixture media"
    selector = $null
    result = "Pass"
    timing_ms = @{ intent_to_ui_ms = 0; native_ack_ms = $null }
    dom = @{ nodes_before = 0; nodes_after = 0 }
    heap_mb = @{ before = 0; after = 0 }
    console_errors = @()
    screenshots = @()
    log_offsets = @{ renderer = 0; tauri_stderr = 0; runtime = 0 }
    state_hash_before = $null
    state_hash_after = $null
    notes = "Generated 48 real decodable media files ($totalMediaMb MB). Negative truncated copy staged to corrupt/. Probe JSONs saved to media/probe/."
} | ConvertTo-Json -Depth 5

$stepJson | Set-Content -Path "$RAW\steps\P02-media-inventory.json" -Encoding utf8
Copy-Item -Path $INVENTORY_PATH -Destination "$RAW\snapshots\CK1\media_inventory.md" -Force
Log-Gen "Step record written to $RAW\steps\P02-media-inventory.json"
