param(
  [string]$Root = 'D:\Octavius_Studio_Native',
  [string]$Out = 'D:\Octavius_Studio_Native\docs\DEEP_ANALYSIS\00_FILE_MANIFEST.json'
)

$ErrorActionPreference = 'Stop'
$excludedDirs = @('.git','node_modules','.next','target','dist','build','__pycache__','.venv','venv','out','.opencode')
$sourceExts = @('.rs','.ts','.tsx','.js','.mjs','.cjs','.jsx','.py','.md','.json','.toml','.ps1','.sh','.html','.css','.scss','.yml','.yaml','.c','.h','.cc','.cpp','.hpp','.sql','.txt','.svg','.xml','.lock','.proto','.golden','.snap','.config','.attribution','.gitignore','.gitattributes','.gradle','.props','.targets')

$all = Get-ChildItem -Path $Root -Recurse -File -Force | Where-Object {
  $p = $_.FullName
  -not ($excludedDirs | Where-Object { $p -like "*\$_\*" })
}

$entries = foreach ($f in $all) {
  $rel = $f.FullName.Substring($Root.Length + 1)
  $top = ($rel -split '\\')[0]
  if ($top -notmatch '^[A-Za-z0-9_.]+$') { $top = 'root' }
  $ext = $f.Extension.ToLowerInvariant()
  if ([string]::IsNullOrEmpty($ext)) { $ext = '(none)' }
  $hash = ''
  if ($sourceExts -contains $ext -and $f.Length -le 4MB) {
    try { $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $f.FullName).Hash.ToLowerInvariant() } catch { $hash = 'hash-error' }
  }
  [pscustomobject]@{
    path = $rel
    top = $top
    ext = $ext
    size = $f.Length
    sha256 = $hash
    category = switch -Regex ($top) {
      '^apps$' { 'app-source' }
      '^rust$' { 'rust-engine' }
      '^filmcraft-main$' { 'filmcraft-donor' }
      '^docs$' { 'documentation' }
      '^verify$' { 'verification' }
      '^connector$' { 'connector' }
      '^power-word-detection$' { 'out-of-scope' }
      '^specs$' { 'specification' }
      default { 'support' }
    }
    isSource = ($sourceExts -contains $ext)
    readStatus = 'pending'
    readBy = @()
  }
}

$manifest = [pscustomobject]@{
  schemaVersion = 1
  generatedAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
  root = $Root
  excludedDirs = $excludedDirs
  sourceExts = $sourceExts
  totalFiles = $entries.Count
  sourceFiles = @($entries | Where-Object isSource).Count
  totalBytes = ($entries | Measure-Object -Property size -Sum).Sum
  entries = $entries
}

$manifest | ConvertTo-Json -Depth 6 | Set-Content -Path $Out -Encoding UTF8
"MANIFEST_WRITTEN=$Out"
"TOTAL=$($entries.Count) SOURCE=$($manifest.sourceFiles) BYTES=$($manifest.totalBytes)"
$entries | Group-Object top | Sort-Object Count -Descending | Select-Object -First 25 Count,Name | Format-Table -AutoSize | Out-String -Width 120
