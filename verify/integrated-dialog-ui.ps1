# Integrated qualification: drive the native rfd (IFileDialog) OS dialog.
# Keyboard-first (focus filename field, type path) + real mouse click on the
# Save/Open button; handles the overwrite-confirmation dialog.
#
# Usage: powershell -File verify\integrated-dialog-ui.ps1 -Action save -FileName "C:\path\file.octavius"
#        powershell -File verify\integrated-dialog-ui.ps1 -Action cancel
param(
  [Parameter(Mandatory = $true)][ValidateSet('save', 'open', 'cancel')][string]$Action,
  [string]$FileName = ''
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class MouseNative {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
}
"@
$AE = [System.Windows.Automation.AutomationElement]
$root = $AE::RootElement

function Click-At([int]$x, [int]$y) {
  [MouseNative]::SetCursorPos($x, $y) | Out-Null
  Start-Sleep -Milliseconds 120
  [MouseNative]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 80
  [MouseNative]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
}

function Find-Dialog {
  $cond = New-Object System.Windows.Automation.PropertyCondition($AE::ClassNameProperty, '#32770')
  return $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
}

function Find-Button($dlg, [string]$name) {
  $cond = New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $name)
  return $dlg.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $cond)
}

function Click-Button($dlg, [string]$name) {
  $btn = Find-Button $dlg $name
  if (-not $btn) { return $false }
  $r = $btn.Current.BoundingRectangle
  Click-At ([int]($r.X + $r.Width / 2)) ([int]($r.Y + $r.Height / 2))
  return $true
}

$dialog = $null
for ($i = 0; $i -lt 60 -and -not $dialog; $i++) {
  Start-Sleep -Milliseconds 1000
  $dialog = Find-Dialog
}
if (-not $dialog) { Write-Output 'FAIL: dialog not found'; exit 1 }
Write-Output "dialog: $($dialog.Current.Name)"
try { $dialog.SetFocus() } catch { Write-Output 'root setfocus unsupported; activating window' }
try { (New-Object -ComObject WScript.Shell).AppActivate($dialog.Current.Name) | Out-Null } catch {}
Start-Sleep -Milliseconds 400

if ($Action -eq 'cancel') {
  if (Click-Button $dialog 'Cancel') { Write-Output 'cancel clicked' }
  else { [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Write-Output 'esc sent' }
  Start-Sleep -Seconds 1
  Write-Output 'DONE'
  exit 0
}

# Type the path into the filename field (focused by default in Save/Open dialogs).
[System.Windows.Forms.SendKeys]::SendWait('^a')
Start-Sleep -Milliseconds 200
[System.Windows.Forms.SendKeys]::SendWait($FileName)
Start-Sleep -Milliseconds 400
Write-Output "typed: $FileName"

$btnName = if ($Action -eq 'save') { 'Save' } else { 'Open' }
if (-not (Click-Button $dialog $btnName)) { Write-Output "FAIL: $btnName button not found"; exit 1 }
Write-Output "clicked: $btnName"
Start-Sleep -Seconds 2

if ($Action -eq 'open') {
  # The Open button alone does not confirm when the full path was typed into
  # the filename box (dialog navigates but stays open). Double-click the
  # listed file item as the completion gesture.
  $still = Find-Dialog
  if ($still) {
    $base = [System.IO.Path]::GetFileName($FileName)
    $itemCond = New-Object System.Windows.Automation.PropertyCondition($AE::NameProperty, $base)
    $item = $still.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $itemCond)
    if ($item) {
      $r = $item.Current.BoundingRectangle
      $ix = [int]($r.X + $r.Width / 2); $iy = [int]($r.Y + $r.Height / 2)
      [MouseNative]::SetCursorPos($ix, $iy) | Out-Null
      Start-Sleep -Milliseconds 150
      [MouseNative]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 70
      [MouseNative]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 250
      [MouseNative]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 70
      [MouseNative]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
      Write-Output "double-clicked list item: $base"
      Start-Sleep -Seconds 2
    }
  }
}

# Overwrite confirmation (another #32770 with a Yes button)?
for ($i = 0; $i -lt 6; $i++) {
  $confirm = Find-Dialog
  if ($confirm -and (Find-Button $confirm 'Yes')) {
    Click-Button $confirm 'Yes' | Out-Null
    Write-Output 'overwrite confirmed'
    break
  }
  Start-Sleep -Milliseconds 700
}
Write-Output 'DONE'
