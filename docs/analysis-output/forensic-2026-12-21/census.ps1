# Forensic repository census - read-only. Writes only into this evidence directory.
$ErrorActionPreference = 'Stop'
$root = 'D:\Octavius_Studio_Native'
$outDir = Join-Path $root 'analysis-output\forensic-2026-12-21'
$excludeDirs = @('.git','node_modules','target','.next','.next.cold-build-audit','dist','build','.turbo','.git')
$textExt = @('.rs','.ts','.tsx','.js','.mjs','.cjs','.py','.css','.html','.json','.md','.toml','.yml','.yaml','.wgsl','.glsl','.sql','.sh','.ps1','.bat','.txt','.srt','.vtt','.xml','.svg','.h','.c','.cpp','.java','.kt','.lua','.r','.csv')

function Get-Category([string]$rel) {
  $r = $rel -replace '\\','/'
  if ($r -match '^rust/engine/crates/([^/]+)/') { return "engine:$($Matches[1])" }
  if ($r -match '^rust/export/crates/([^/]+)/') { return "export:$($Matches[1])" }
  if ($r -match '^rust/export/tests/') { return 'export:tests' }
  if ($r -match '^rust/vendor/([^/]+)/') { return "vendor:$($Matches[1])" }
  if ($r -match '^apps/desktop/src-tauri/') { return 'shell:tauri' }
  if ($r -match '^apps/editor-ui/') { return 'ui:editor-react' }
  if ($r -match '^apps/native-gpui/') { return 'ui:native-gpui' }
  if ($r -match '^apps/desktop/') { return 'shell:desktop-host' }
  if ($r -match '^filmcraft-main/') { return 'donor:filmcraft' }
  if ($r -match '^connector/') { return 'connector' }
  if ($r -match '^native/') { return 'native:cef-host' }
  if ($r -match '^docs/') { return 'docs' }
  if ($r -match '^(verify|tools|scripts)/') { return 'tooling' }
  if ($r -match '^specs/') { return 'specs' }
  if ($r -match '^packaging/') { return 'packaging' }
  if ($r -match '^power-word-detection/') { return 'tooling:power-word' }
  return 'root-other'
}

# tracked + dirty sets from git (read-only)
$tracked = @{}
git -C $root ls-files | ForEach-Object { $tracked[$_.Trim()] = $true }
$dirty = @{}
git -C $root status --porcelain=v1 | ForEach-Object {
  if ($_.Length -gt 3) { $dirty[$_.Substring(3).Trim().Trim('"')] = $_.Substring(0,2) }
}

$rows = New-Object System.Collections.Generic.List[object]
$files = Get-ChildItem -LiteralPath $root -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object {
  $rel = $_.FullName.Substring($root.Length + 1)
  $parts = $rel -split '\\'
  -not ($parts | Where-Object { $excludeDirs -contains $_ })
}
foreach ($f in $files) {
  $rel = $f.FullName.Substring($root.Length + 1)
  $ext = $f.Extension.ToLowerInvariant()
  $lines = $null
  if ($textExt -contains $ext -and $f.Length -lt 20MB) {
    try {
      $n = 0
      $sr = [System.IO.File]::OpenText($f.FullName)
      try { while ($null -ne $sr.ReadLine()) { $n++ } } finally { $sr.Dispose() }
      $lines = $n
    } catch { $lines = $null }
  }
  $rows.Add([pscustomobject]@{
    path = ($rel -replace '\\','/')
    category = (Get-Category $rel)
    ext = $ext
    bytes = $f.Length
    lines = $lines
    tracked = [bool]$tracked[$rel]
    dirty = if ($dirty.ContainsKey($rel)) { $dirty[$rel] } else { '' }
  })
}
$json = $rows | ConvertTo-Json -Depth 3 -Compress
[System.IO.File]::WriteAllText((Join-Path $outDir 'REPOSITORY_FILES.json'), $json)

$summary = $rows | Group-Object category | ForEach-Object {
  $g = $_.Group
  [pscustomobject]@{
    category = $_.Name
    files = $g.Count
    text_files = ($g | Where-Object { $null -ne $_.lines }).Count
    lines = ($g | Where-Object { $null -ne $_.lines } | Measure-Object -Property lines -Sum).Sum
    bytes = ($g | Measure-Object -Property bytes -Sum).Sum
  }
} | Sort-Object -Property lines -Descending
$summary | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath (Join-Path $outDir 'REPOSITORY_SUMMARY.json')
$summary | Format-Table -AutoSize | Out-String -Width 200 | Set-Content -LiteralPath (Join-Path $outDir 'REPOSITORY_SUMMARY.txt')
$summary | Format-Table -AutoSize | Out-String -Width 200
"TOTAL FILES: $($rows.Count)"
"TOTAL TEXT LINES: $(($rows | Where-Object { $null -ne $_.lines } | Measure-Object -Property lines -Sum).Sum)"
