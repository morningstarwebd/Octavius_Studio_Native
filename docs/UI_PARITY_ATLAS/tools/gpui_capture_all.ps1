param(
  [string]$Exe = "D:\octavius-tauri-target\debug\octavius-gpui.exe",
  [string]$OutRoot = "D:\Octavius_Studio_Native\docs\UI_PARITY_ATLAS\captures\gpui"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $OutRoot | Out-Null
$capture = "D:\Octavius_Studio_Native\verify\capture-native.ps1"

# state, slug
$states = @(
  @("", "G000_base"),
  @("menu", "G001_file_menu"),
  @("menu-rails", "G002_menu_rails"),
  @("export", "G003_export_popover"),
  @("shortcuts", "G004_shortcuts_dialog"),
  @("no-source", "G005_no_source"),
  @("no-right", "G006_no_right"),
  @("expand-source", "G007_expand_source"),
  @("expand-timeline", "G008_expand_timeline"),
  @("clip_context", "G009_clip_context"),
  @("label_submenu", "G010_label_submenu"),
  @("track_context", "G011_track_context"),
  @("scopes", "G012_video_scopes"),
  @("keyframes", "G013_keyframe_strip"),
  @("both", "G014_scopes_and_keyframes")
)

$viewports = @(
  @{ W = 1600; H = 900; Tag = "1600x900" },
  @{ W = 1536; H = 864; Tag = "1536x864" }
)

foreach ($vp in $viewports) {
  foreach ($s in $states) {
    $state = $s[0]; $slug = $s[1]
    $out = Join-Path $OutRoot ("{0}_{1}.png" -f $slug, $vp.Tag)
    $args = @{ Exe = $Exe; Width = $vp.W; Height = $vp.H; Out = $out; Scenario = $state; SettleMs = 1800 }
    try {
      & $capture @args | Out-Null
      Write-Output ("OK   {0}_{1}" -f $slug, $vp.Tag)
    } catch {
      Write-Output ("FAIL {0}_{1} : {2}" -f $slug, $vp.Tag, $_.Exception.Message)
    }
  }
}
Write-Output "DONE"
