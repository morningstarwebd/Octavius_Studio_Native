param(
  [Parameter(Mandatory=$true)][string[]]$Logs,
  [Parameter(Mandatory=$true)][string]$MapId,
  [Parameter(Mandatory=$true)][string]$Out,
  [string]$SourceOfTruthAppearance = 'apps/editor-ui/out built export',
  [string]$SourceOfTruthBehaviour = 'apps/editor-ui/src/** TypeScript source',
  [string]$SourceOfTruthCorrectness = 'green reducer/tests'
)

$ErrorActionPreference = 'Stop'
$entries = @()
$total = 0; $full = 0; $sampled = 0; $header = 0; $none = 0
foreach ($log in $Logs) {
  foreach ($line in (Get-Content -LiteralPath $log)) {
    if ([string]::IsNullOrWhiteSpace($line)) { continue }
    try { $o = $line | ConvertFrom-Json } catch { continue }
    $total++
    $p = ([string]$o.path).Replace('/', '\')
    $lvl = [string]$o.readLevel
    switch ($lvl) { 'full' { $full++ } 'sampled' { $sampled++ } 'header' { $header++ } 'none' { $none++ } }
    $symbols = @($o.symbols | ForEach-Object { [string]$_ })
    $strings = @($o.strings | ForEach-Object { [string]$_ })
    $commands = @($o.commands | ForEach-Object { [string]$_ })
    $behaviour = [string]$o.behaviour
    $notes = [string]$o.notes

    $kind = 'component'
    $status = 'present'
    $lower = ($p + ' ' + $behaviour + ' ' + $notes).ToLowerInvariant()
    if ($lower -match 'stub|deferred|documented react stub|no handlers|inert|no editorcommand') { $status = 'stub' }
    if ($lower -match 'deferred|out-of-scope|out of scope|donor') { $status = 'deferred' }
    if ($lvl -eq 'none') { $status = 'deferred'; $kind = 'element' }
    if ($p -match 'model\.rs$|model\.ts$|_model\.tsx$|_model\.rs$') { $kind = 'stateOwner' }
    if ($p -match 'bridge|dispatch|native-content|native-invoke|tauri|commands\.rs$') { $kind = 'bridgeCommand' }
    if ($p -match 'context.menu|dialog|popover|drawer|overlay|menu-rails') { $kind = 'drawer' }

    $leaf = ($p -split '\\')[-1]
    $name = $leaf -replace '\.(rs|ts|tsx|js|mjs|json|toml|md|ps1|py|cjs|html|xml)$',''
    $entries += [pscustomobject]@{
      id = "m.$MapId.$($entries.Count)"
      kind = $kind
      name = $name
      subsystem = ($p -split '\\')[1]
      file = $p
      role = $behaviour
      symbols = $symbols
      strings = $strings
      backendCommands = $commands
      inferred = $false
      status = $status
      notes = $notes
      readLevel = $lvl
      evidence = @([pscustomobject]@{ kind='source'; path=$p; detail=$notes })
    }
  }
}

$map = [pscustomobject]@{
  schemaVersion = 1
  mapId = $MapId
  generatedAt = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ss.fffZ')
  sourceOfTruth = [pscustomobject]@{ appearance=$SourceOfTruthAppearance; behaviour=$SourceOfTruthBehaviour; correctness=$SourceOfTruthCorrectness }
  coverage = [pscustomobject]@{ filesTotal=$total; filesFullyRead=$full; filesSampled=$sampled; filesNotRead=$none; note="Generated deterministically from reader logs: $($Logs -join ', ')" }
  entries = $entries
}
$map | ConvertTo-Json -Depth 8 | Set-Content -Path $Out -Encoding UTF8
"MAP_WRITTEN=$Out"
"ENTRIES=$total FULL=$full SAMPLED=$sampled HEADER=$header NONE=$none"
