# Cargo runner for Windows MSVC: make the GStreamer runtime loadable BEFORE
# the executable starts.
#
# Windows resolves a binary's static GStreamer DLL imports before `main`, so
# the in-process PATH setup in apps/desktop/src-tauri/src/gstreamer_runtime.rs
# can only affect plugins and the scanner child - it cannot help the test or
# dev executable itself. Without this wrapper, `cargo test` binaries in
# target\debug\deps die with STATUS_DLL_NOT_FOUND (0xc0000135).
#
# Cargo invokes: <this script> <executable> <args...>
param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Executable,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Arguments
)

$candidates = @()
if ($env:OCTAVIUS_GSTREAMER_RUNTIME) {
    $candidates += Join-Path $env:OCTAVIUS_GSTREAMER_RUNTIME 'bin'
}
$exeDir = Split-Path -Parent $Executable
if ($exeDir) {
    # Test binaries live in <profile>\deps; the staged runtime sits beside the
    # profile directory. Packaged layouts keep it next to the executable.
    $candidates += Join-Path (Split-Path -Parent $exeDir) 'gstreamer-runtime\bin'
    $candidates += Join-Path $exeDir 'gstreamer-runtime\bin'
}
if ($env:GSTREAMER_ROOT_X86_64) {
    $candidates += Join-Path $env:GSTREAMER_ROOT_X86_64 'bin'
}

foreach ($bin in $candidates) {
    if (Test-Path (Join-Path $bin 'gstreamer-1.0-0.dll')) {
        $env:PATH = "$bin;$env:PATH"
        break
    }
}

& $Executable @Arguments
exit $LASTEXITCODE
