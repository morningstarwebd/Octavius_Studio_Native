# Send WM_CLOSE to this session's shell window (genuine clean shutdown),
# after verifying the process is the exe this session launched.
$proc = Get-Process octavius-tauri-shell -ErrorAction SilentlyContinue | Select-Object -First 1
if (-not $proc) { "no shell proc"; exit 0 }
$cim = Get-CimInstance Win32_Process -Filter "ProcessId=$($proc.Id)"
if ($cim.ExecutablePath -ne 'D:\octavius-tauri-target\debug\octavius-tauri-shell.exe') {
  "NOT OURS (PID $($proc.Id) path=$($cim.ExecutablePath)) - leaving it"; exit 0
}
if ($proc.MainWindowHandle -eq 0) { "no main window yet"; exit 1 }
Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public static class Win32Close2 { [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l); }' -ErrorAction SilentlyContinue
$sent = [Win32Close2]::PostMessage($proc.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
"WM_CLOSE to PID $($proc.Id) sent=$sent"
for ($i = 0; $i -lt 25; $i++) {
  if ((Get-Process octavius-tauri-shell -ErrorAction SilentlyContinue | Measure-Object).Count -eq 0) { break }
  Start-Sleep -Milliseconds 1000
}
Start-Sleep -Milliseconds 500
"shell_remaining=" + ((Get-Process octavius-tauri-shell -ErrorAction SilentlyContinue | Measure-Object).Count)
