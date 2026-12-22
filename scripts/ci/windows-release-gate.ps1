# Volume F — Windows-native Release & Verification Gate
# Fails closed on any non-zero exit code.

$ErrorActionPreference = "Stop"

function Run-Step($Name, $ScriptBlock) {
    Write-Host "=== $Name ==="
    & $ScriptBlock
    if ($LASTEXITCODE -ne 0) {
        throw "GATE FAILED: $Name (exit $LASTEXITCODE)"
    }
}

Run-Step "Vendored Deps Gate (self-test + real)" {
    node scripts/ci/vendored-deps-gate.mjs --self-test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    node scripts/ci/vendored-deps-gate.mjs
}

Run-Step "Capability Generator Drift Gate" {
    node scripts/generate-capabilities.mjs --check
}

Run-Step "Bridge Wiring Gate" {
    node verify/bridge-wiring-gate.mjs
}

Run-Step "Volume A: TS <-> Rust Executing Parity Harness" {
    $env:NODE_PATH = Join-Path (Get-Location) "apps\editor-ui\node_modules"
    node --import tsx verify/timeline-parity.mjs
}

Run-Step "Engine: octavius-core" {
    cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-core --lib
}

Run-Step "Engine: octavius-media" {
    cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-media --lib
}

Run-Step "Engine: octavius-format" {
    cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-format --lib
}

Run-Step "Engine: octavius-vcs three-representation invariant" {
    cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-vcs --test three_representation_test
}

Run-Step "Engine: octavius-app (dispatch, media_ops, interchange)" {
    cargo test -q --manifest-path rust/engine/Cargo.toml -p octavius-app --lib
}

Run-Step "Export: preflight, render-graph oracle, runtime, audio" {
    cargo test -q --manifest-path rust/export/Cargo.toml -p ner-preflight --lib
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo test -q --manifest-path rust/export/Cargo.toml -p ner-render-graph --test semantic_oracle_test
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo test -q --manifest-path rust/export/Cargo.toml -p ner-runtime --lib
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo test -q --manifest-path rust/export/Cargo.toml -p ner-audio --lib
}

Run-Step "Shell: Volume D & E security/lifecycle gates" {
    Push-Location apps/desktop/src-tauri
    try {
        cargo test -q --lib error_envelope
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo test -q --lib process_lifecycle
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo test -q --lib media_fetch
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo test -q --lib path_guard
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        cargo test -q --lib source_monitor
    } finally {
        Pop-Location
    }
}

Write-Host "ALL WINDOWS RELEASE GATES PASSED."
