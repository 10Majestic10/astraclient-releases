Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public class AstraWin {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern int GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  public struct RECT { public int L, T, R, B; } public struct POINT { public int X, Y; }
  public static IntPtr AppWindow(uint target) { IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => { uint pid; GetWindowThreadProcessId(h, out pid); var c = new StringBuilder(64); GetClassName(h, c, 64);
      if (pid == target && c.ToString() == "Window Class" && IsWindowVisible(h)) { found = h; return false; } return true; }, IntPtr.Zero); return found; }
}
'@

function Wait-AppWindow($proc, $timeoutMs = 10000) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    while (($h = [AstraWin]::AppWindow($proc.Id)) -eq [IntPtr]::Zero -and $sw.ElapsedMilliseconds -lt $timeoutMs) { Start-Sleep -Milliseconds 5 }
    $h
}

function Save-Shot($h, $path) {
    # PrintWindow renders only our window (client area, full content), even when covered by others.
    $c = New-Object AstraWin+RECT; [AstraWin]::GetClientRect($h, [ref]$c) | Out-Null
    $bmp = New-Object System.Drawing.Bitmap $c.R, $c.B
    $g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
    [AstraWin]::PrintWindow($h, $hdc, 3) | Out-Null  # PW_CLIENTONLY | PW_RENDERFULLCONTENT
    $g.ReleaseHdc($hdc); $g.Dispose(); $bmp.Save($path); $bmp.Dispose()
    "{0}x{1} dpi={2}" -f $c.R, $c.B, [AstraWin]::GetDpiForWindow($h)
}

# Click at client-area physical pixel (x, y) without moving the user's real mouse.
function Send-Click($h, $x, $y) {
    $lp = [IntPtr](($y -shl 16) -bor ($x -band 0xFFFF))
    [AstraWin]::PostMessage($h, 0x200, [IntPtr]::Zero, $lp) | Out-Null  # WM_MOUSEMOVE
    Start-Sleep -Milliseconds 50
    [AstraWin]::PostMessage($h, 0x201, [IntPtr]1, $lp) | Out-Null       # WM_LBUTTONDOWN
    Start-Sleep -Milliseconds 50
    [AstraWin]::PostMessage($h, 0x202, [IntPtr]::Zero, $lp) | Out-Null  # WM_LBUTTONUP
    Start-Sleep -Milliseconds 300
}
