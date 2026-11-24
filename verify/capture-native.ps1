param(
    [string]$Exe = "D:\octavius-tauri-target\debug\octavius-gpui.exe",
    [int]$Width = 1280,
    [int]$Height = 720,
    [string]$Out = "D:\Octavius_Studio_Native\verify\n2-icons-1280x720.png",
    [string]$StdErr = "D:\Octavius_Studio_Native\verify\n2-icons-stderr.txt",
    [string]$Scenario = "",
    [int]$SettleMs = 3500,
    [int]$TimeoutMs = 20000,
    [switch]$Maximize
)

$ErrorActionPreference = "Stop"

if ($Scenario -ne "") {
    $env:OCTAVIUS_GPUI_VERIFY = $Scenario
}

$source = @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;

[StructLayout(LayoutKind.Sequential)]
public struct NativeRect
{
    public int Left;
    public int Top;
    public int Right;
    public int Bottom;
}

[StructLayout(LayoutKind.Sequential)]
public struct NativePoint
{
    public int X;
    public int Y;
}

public static class NativeWindowCapture
{
    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out NativeRect rect);

    [DllImport("user32.dll")]
    public static extern bool GetClientRect(IntPtr hWnd, out NativeRect rect);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    public static extern bool ClientToScreen(IntPtr hWnd, ref NativePoint point);

    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr insertAfter, int x, int y, int cx, int cy, uint flags);

    [DllImport("user32.dll")]
    public static extern bool GetWindowThreadProcessId(IntPtr hWnd, out uint processId);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowTextW(IntPtr hWnd, StringBuilder text, int count);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc callback, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    static string wanted;
    static uint wantedPid;
    static IntPtr found;

    static bool MatchWindow(IntPtr hWnd, IntPtr lParam)
    {
        var text = new StringBuilder(1024);
        GetWindowTextW(hWnd, text, text.Capacity);
        uint pid;
        GetWindowThreadProcessId(hWnd, out pid);
        if (!IsWindowVisible(hWnd)) return true;
        if (pid == wantedPid && text.ToString().IndexOf(wanted, StringComparison.Ordinal) >= 0)
        {
            found = hWnd;
            return false;
        }
        return true;
    }

    public static IntPtr FindByTitleAndProcess(string title, uint processId)
    {
        wanted = title;
        wantedPid = processId;
        found = IntPtr.Zero;
        EnumWindows(MatchWindow, IntPtr.Zero);
        return found;
    }

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);

    // CopyFromScreen captures whatever is on top of the window rectangle.
    // Bring the target to the foreground first, otherwise an unrelated window
    // (e.g. a browser left open by a previous capture) is recorded instead.
    public static void BringToFront(IntPtr hWnd)
    {
        ShowWindow(hWnd, 9); // SW_RESTORE
        SetForegroundWindow(hWnd);
    }

    public static void MoveTopLeftWithoutResize(IntPtr hWnd)
    {
        NativeRect outer;
        if (!GetWindowRect(hWnd, out outer)) throw new Exception("GetWindowRect failed: " + Marshal.GetLastWin32Error());
        const uint SWP_NOZORDER = 0x4;
        const uint SWP_NOSIZE = 0x1;
        if (!SetWindowPos(hWnd, IntPtr.Zero, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER))
            throw new Exception("SetWindowPos failed: " + Marshal.GetLastWin32Error());
    }

    public static Rectangle CaptureBounds(IntPtr hWnd)
    {
        // Do not move the GPUI window here: its owned native video surface is
        // an independent popup placed at activation time and does not follow
        // a SetWindowPos move, which would break capture alignment.
        NativeRect client;
        if (!GetClientRect(hWnd, out client)) throw new Exception("GetClientRect failed: " + Marshal.GetLastWin32Error());
        NativePoint origin = new NativePoint { X = 0, Y = 0 };
        if (!ClientToScreen(hWnd, ref origin)) throw new Exception("ClientToScreen failed: " + Marshal.GetLastWin32Error());
        return new Rectangle(origin.X, origin.Y, client.Right - client.Left, client.Bottom - client.Top);
    }

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);

    public static void Capture(IntPtr hWnd, Rectangle bounds, string path)
    {
        if (bounds.Width <= 0 || bounds.Height <= 0) throw new Exception("Capture bounds are empty.");
        var bmp = new Bitmap(bounds.Width, bounds.Height, PixelFormat.Format32bppArgb);
        try
        {
            using (var gfx = Graphics.FromImage(bmp))
            {
                // PrintWindow(PW_RENDERFULLCONTENT) renders the target window
                // even when an unrelated window sits on top of its rectangle.
                // CopyFromScreen is only a fallback: it records whatever is
                // topmost at those screen coordinates, which can be a browser.
                bool printed = false;
                try
                {
                    IntPtr hdc = gfx.GetHdc();
                    try
                    {
                        printed = PrintWindow(hWnd, hdc, 2);
                    }
                    finally
                    {
                        gfx.ReleaseHdc(hdc);
                    }
                }
                catch { printed = false; }
                if (!printed)
                {
                    gfx.CopyFromScreen(bounds.Left, bounds.Top, 0, 0, bounds.Size, CopyPixelOperation.SourceCopy);
                }
            }
            bmp.Save(path, ImageFormat.Png);
        }
        finally
        {
            bmp.Dispose();
        }
    }

    public static void Capture(Rectangle bounds, string path)
    {
        Capture(found, bounds, path);
    }
}
'@

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition $source -ReferencedAssemblies System.Drawing

$env:OCTAVIUS_W = "$Width"
$env:OCTAVIUS_H = "$Height"

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = $Exe
$psi.RedirectStandardError = $true
$psi.UseShellExecute = $false
if ($Scenario -ne "") {
    $psi.EnvironmentVariables["OCTAVIUS_GPUI_VERIFY"] = $Scenario
}
$proc = [System.Diagnostics.Process]::Start($psi)
$deadline = (Get-Date).AddMilliseconds($TimeoutMs)
$hwnd = [IntPtr]::Zero
while ((Get-Date) -lt $deadline) {
    $hwnd = [NativeWindowCapture]::FindByTitleAndProcess("Octavius Studio Native", [uint32]$proc.Id)
    if ($hwnd -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 100
}
if ($hwnd -eq [IntPtr]::Zero) { throw "Octavius window not found." }

[NativeWindowCapture]::BringToFront($hwnd)
Start-Sleep -Milliseconds 400

if ($Maximize) {
    [NativeWindowCapture]::ShowWindow($hwnd, 3) # SW_MAXIMIZE
    Start-Sleep -Milliseconds 500
}

try {
    $bounds = [NativeWindowCapture]::CaptureBounds($hwnd)
    Start-Sleep -Milliseconds $SettleMs
    $bounds = [NativeWindowCapture]::CaptureBounds($hwnd)
    [NativeWindowCapture]::Capture($bounds, $Out)
    "Captured $Out client=$($bounds.Width)x$($bounds.Height) screen=$($bounds.X),$($bounds.Y)"
} finally {
    Stop-Process -Id $proc.Id -Force
}
