# Uses the running app like a person would: opens the settings with the
# keyboard, then closes the window with its button.
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Native {
    public struct Rect { public int Left, Top, Right, Bottom; }
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
}
"@

function Save-Screen($name) {
    $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    $canvas = [System.Drawing.Graphics]::FromImage($image)
    $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $image.Save("$PWD\preview\$name.png")
}

function Click($x, $y) {
    [void][Native]::SetCursorPos($x, $y)
    Start-Sleep -Milliseconds 500
    [Native]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 100
    [Native]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
}

$app = Get-Process vanitty
$window = $app.MainWindowHandle
[void][Native]::SetForegroundWindow($window)
$rect = New-Object Native+Rect
[void][Native]::GetWindowRect($window, [ref]$rect)
Click ([int](($rect.Left + $rect.Right) / 2)) ([int](($rect.Top + $rect.Bottom) / 2))
Save-Screen "screen"
[System.Windows.Forms.SendKeys]::SendWait("^,")
Start-Sleep -Seconds 3
Save-Screen "settings"
$app.Refresh()
if ($app.HasExited) { throw "Vanitty stopped by itself" }
if ($app.MainWindowTitle -ne "Settings") { throw "The settings didn't open: $($app.MainWindowTitle)" }
Click ($rect.Right - 34) ($rect.Top + 20)
if (-not $app.WaitForExit(10000)) {
    Save-Screen "still-open"
    throw "The close button didn't close the window"
}
