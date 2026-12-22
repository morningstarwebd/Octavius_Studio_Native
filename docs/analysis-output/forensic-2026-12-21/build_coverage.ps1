# Generates REPOSITORY_COVERAGE.json from the census plus optional deep-review path list.
# Read-only over the repository; writes only into analysis-output/forensic-2026-12-21/.
$ErrorActionPreference = 'Stop'
$root = 'D:\Octavius_Studio_Native'
$dir = Join-Path $root 'analysis-output\forensic-2026-12-21'
$files = Get-Content (Join-Path $dir 'REPOSITORY_FILES.json') -Raw | ConvertFrom-Json

$deep = @{}
$deepFile = Join-Path $dir 'DEEP_REVIEWED_PATHS.json'
if (Test-Path $deepFile) {
  $d = Get-Content $deepFile -Raw | ConvertFrom-Json
  $d.paths.PSObject.Properties | ForEach-Object { $deep[$_.Name] = $_.Value }
}

$suiteCrates = @{
  'engine:octavius-format' = 'cargo test -p octavius-format --lib: 27/27 passed'
  'engine:octavius-core' = 'cargo test -p octavius-core --lib: 324/324 passed'
  'engine:octavius-media' = 'cargo test -p octavius-media --lib: 36/36 passed'
  'engine:octavius-app' = 'cargo test -p octavius-app --lib: 290 passed, 1 ignored'
  'engine:octavius-vcs' = 'cargo test -p octavius-vcs: 623 passed, 4 failed (three-representation invariant)'
  'export:renderer' = 'cargo test -p ner-renderer --lib: 473/473 passed'
  'export:evaluation' = 'cargo test -p ner-evaluation --lib: 435 passed, 1 failed'
  'export:gpu' = 'cargo test -p ner-gpu: executor 74 passed + 2 load flakes (pass isolated); lib 38/38'
  'ui:editor-react' = 'npm test: 4150 tests, 4145 passed, 5 failed; tsc --noEmit clean'
  'shell:tauri' = 'cargo test -p octavius-tauri-shell --lib: 1348 passed, 8 failed, 2 ignored'
}

# Whole-subsystem deep investigations delegated to subagents. The status means
# "covered by a subsystem-level forensic review", NOT that every file in the
# area was individually read.
$subsystemReviewed = @{
  'engine:octavius-playback' = 'audio/preview investigation'
  'export:audio' = 'audio investigation'
  'export:renderer' = 'render/effects/keyframes investigation'
  'export:render-graph' = 'render/effects/keyframes investigation'
  'export:gpu' = 'render/effects/keyframes investigation'
  'export:evaluation' = 'render/effects/keyframes investigation'
  'export:preflight' = 'render/effects/keyframes investigation'
  'export:protocol' = 'render/effects/keyframes investigation'
  'export:color' = 'render/effects/keyframes investigation'
  'export:curves' = 'render/effects/keyframes investigation'
  'export:mask-intel' = 'render/effects/keyframes investigation'
  'export:effects' = 'render/effects/keyframes investigation'
  'export:runtime' = 'export investigation'
  'export:muxer' = 'export investigation'
  'export:encoder' = 'export investigation'
  'export:snapshot' = 'export investigation'
  'export:decoder' = 'preview/media investigations'
  'engine:octavius-media' = 'media investigation'
  'engine:octavius-app' = 'timeline/media/persistence investigations'
  'engine:octavius-vcs' = 'persistence/VCS investigation'
  'engine:octavius-format' = 'persistence/VCS investigation'
  'engine:octavius-preview-cache' = 'preview investigation'
  'engine:octavius-core' = 'timeline/render investigations'
  'engine:octavius-captions' = 'UI/captions investigation'
  'engine:octavius-clipping' = 'UI/captions/shell investigations'
  'shell:tauri' = 'shell/preview/persistence/UI investigations'
  'ui:editor-react' = 'UI/captions investigation'
}

$sourceExt = @('.rs','.ts','.tsx','.js','.mjs','.cjs','.py','.css','.html','.wgsl','.glsl','.sql','.sh','.ps1','.bat','.h','.c','.cpp','.java','.kt','.lua')
$out = New-Object System.Collections.Generic.List[object]
foreach ($f in $files) {
  $status = 'inventoried'
  $basis = 'path/type/line-count recorded by census; no semantic review of this file'
  if ($deep.ContainsKey($f.path)) {
    $status = 'deep-reviewed'; $basis = $deep[$f.path]
  } elseif ($suiteCrates.ContainsKey($f.category)) {
    $status = 'suite-executed'; $basis = $suiteCrates[$f.category] + ' (crate-level coverage, not per-file proof)'
    if ($subsystemReviewed.ContainsKey($f.category)) { $basis += '; subsystem review: ' + $subsystemReviewed[$f.category] }
  } elseif ($subsystemReviewed.ContainsKey($f.category)) {
    $status = 'subsystem-reviewed'; $basis = 'covered by a subsystem-level forensic review (' + $subsystemReviewed[$f.category] + '); not proof every file was individually read'
  } elseif (-not ($sourceExt -contains $f.ext)) {
    $status = 'asset-or-documentation'
    $basis = 'non-source artifact or document; inventoried only'
  }
  $out.Add([pscustomobject]@{
    path = $f.path; category = $f.category; language = $(if ($f.ext) { $f.ext.TrimStart('.') } else { '' });
    lines = $f.lines; bytes = $f.bytes; tracked = $f.tracked; working_tree = $f.dirty;
    coverage = $status; basis = $basis
  })
}
$json = $out | ConvertTo-Json -Depth 3 -Compress
[System.IO.File]::WriteAllText((Join-Path $dir 'REPOSITORY_COVERAGE.json'), $json)
$out | Group-Object coverage | ForEach-Object { "$($_.Name): $($_.Count)" }
"total: $($out.Count)"
