# build-release.Tests.ps1 — F-04 packaging integrity tests (Pester 3.4).
#
# Run: powershell -NoProfile -Command "Invoke-Pester .\packaging\scripts\build-release.Tests.ps1"
#
# Dot-sourcing build-release.ps1 defines the F-04 helpers without running a
# release (entry-point guard). No production build is performed: tools are
# stubs in a temp dir, and the one end-to-end case proves the missing-FFmpeg
# failure exits non-zero in preflight, before Cargo would run.

$script:ScriptPath = Join-Path $PSScriptRoot "build-release.ps1"
. $script:ScriptPath

$script:StubBin = Join-Path ([System.IO.Path]::GetTempPath()) "octavius-f04-stubs"
New-Item -ItemType Directory -Force -Path $script:StubBin | Out-Null
foreach ($name in @("ffmpeg.exe", "ffprobe.exe")) {
    $p = Join-Path $script:StubBin $name
    if (-not (Test-Path $p)) { Set-Content -Path $p -Value "stub" -Encoding ASCII }
}

function Get-ThrowMessage {
    param([scriptblock]$Body)
    try { & $Body; return $null } catch { return $_.Exception.Message }
}

Describe "F-04 Resolve-RequiredCommand" {
    It "finds a tool present on PATH" {
        $old = $env:PATH
        try {
            $env:PATH = "$script:StubBin;$old"
            $found = Resolve-RequiredCommand "ffmpeg" "test"
            $found | Should Match "ffmpeg\.exe"
        } finally {
            $env:PATH = $old
        }
    }

    It "ffmpeg missing fails clearly" {
        $msg = Get-ThrowMessage { Resolve-RequiredCommand "octavius-f04-absent-ffmpeg" "FFmpeg is bundled" }
        $msg | Should Match "octavius-f04-absent-ffmpeg"
    }

    It "ffprobe missing fails clearly" {
        $msg = Get-ThrowMessage { Resolve-RequiredCommand "octavius-f04-absent-ffprobe" "FFprobe is bundled" }
        $msg | Should Match "octavius-f04-absent-ffprobe"
    }
}

Describe "F-04 Assert-RequiredFile (final artifact validation)" {
    It "missing artifact fails" {
        $msg = Get-ThrowMessage { Assert-RequiredFile (Join-Path $script:StubBin "does-not-exist.bin") "test artifact" }
        $msg | Should Match "missing"
    }

    It "empty artifact fails" {
        $empty = Join-Path $script:StubBin "empty.bin"
        New-Item -ItemType File -Force -Path $empty | Out-Null
        $msg = Get-ThrowMessage { Assert-RequiredFile $empty "test artifact" }
        $msg | Should Match "empty"
    }

    It "present non-empty artifact passes" {
        { Assert-RequiredFile (Join-Path $script:StubBin "ffmpeg.exe") "test artifact" } |
            Should Not Throw
    }
}

Describe "F-04 Assert-ZipContains (ZIP includes both media tools)" {
    BeforeEach {
        $script:ZipDir = Join-Path ([System.IO.Path]::GetTempPath()) ("octavius-f04-zip-" + [guid]::NewGuid().ToString("N"))
        New-Item -ItemType Directory -Force -Path $script:ZipDir | Out-Null
    }

    It "ZIP containing ffmpeg + ffprobe passes" {
        $stage = Join-Path $script:ZipDir "stage"
        New-Item -ItemType Directory -Force -Path $stage | Out-Null
        foreach ($name in @("ffmpeg.exe", "ffprobe.exe", "OctaviusStudio.exe")) {
            Set-Content -Path (Join-Path $stage $name) -Value "stub" -Encoding ASCII
        }
        $zip = Join-Path $script:ZipDir "ok.zip"
        Compress-Archive -Path "$stage\*" -DestinationPath $zip -Force
        { Assert-ZipContains $zip @("ffmpeg.exe", "ffprobe.exe", "OctaviusStudio.exe") } |
            Should Not Throw
    }

    It "ZIP missing ffprobe fails naming the entry" {
        $stage = Join-Path $script:ZipDir "stage"
        New-Item -ItemType Directory -Force -Path $stage | Out-Null
        Set-Content -Path (Join-Path $stage "ffmpeg.exe") -Value "stub" -Encoding ASCII
        $zip = Join-Path $script:ZipDir "bad.zip"
        Compress-Archive -Path "$stage\*" -DestinationPath $zip -Force
        $msg = Get-ThrowMessage { Assert-ZipContains $zip @("ffmpeg.exe", "ffprobe.exe") }
        $msg | Should Match "ffprobe\.exe"
    }

    It "missing ZIP file fails" {
        $msg = Get-ThrowMessage { Assert-ZipContains (Join-Path $script:ZipDir "nope.zip") @("ffmpeg.exe") }
        $msg | Should Match "missing"
    }
}

Describe "F-04 WiX / MSI requirement" {
    It "MSI requested but WiX unavailable fails explicitly" {
        $msg = Get-ThrowMessage { Assert-WixTools $null $null }
        $msg | Should Match "WiX"
    }

    It "WiX available passes" {
        { Assert-WixTools ([PSCustomObject]@{ Source = "candle.exe" }) ([PSCustomObject]@{ Source = "light.exe" }) } |
            Should Not Throw
    }

    It "missing light alone fails" {
        $msg = Get-ThrowMessage { Assert-WixTools ([PSCustomObject]@{ Source = "candle.exe" }) $null }
        $msg | Should Match "WiX"
    }
}

Describe "F-04 explicit ZIP-only mode" {
    It "default mode is full ZIP + MSI" {
        Get-ReleaseMode | Should Be "full (ZIP + MSI)"
    }

    It "-SkipMsi mode is explicitly ZIP-only" {
        Get-ReleaseMode -SkipMsi | Should Be "ZIP-only (MSI skipped by explicit -SkipMsi)"
    }
}

Describe "F-04 end-to-end preflight failure (no production build)" {
    It "script exits non-zero naming ffmpeg when ffmpeg is absent from PATH" {
        $emptyBin = Join-Path ([System.IO.Path]::GetTempPath()) "octavius-f04-emptybin"
        New-Item -ItemType Directory -Force -Path $emptyBin | Out-Null
        $ps = Join-Path $env:SystemRoot "System32\WindowsPowerShell\v1.0\powershell.exe"
        $outFile = Join-Path ([System.IO.Path]::GetTempPath()) "octavius-f04-e2e-out.txt"
        $errFile = Join-Path ([System.IO.Path]::GetTempPath()) "octavius-f04-e2e-err.txt"
        $old = $env:PATH
        try {
            $env:PATH = $emptyBin
            $proc = Start-Process -FilePath $ps -ArgumentList @(
                "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "`"$script:ScriptPath`""
            ) -Wait -PassThru -NoNewWindow `
                -RedirectStandardOutput $outFile -RedirectStandardError $errFile
            $code = $proc.ExitCode
            $output = ((Get-Content $outFile -Raw -ErrorAction SilentlyContinue) +
                       (Get-Content $errFile -Raw -ErrorAction SilentlyContinue))
        } finally {
            $env:PATH = $old
        }
        $code | Should Not Be 0
        $output | Should Match "ffmpeg"
    }
}
