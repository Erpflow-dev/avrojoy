# Shows a copy in a visible Word, presses the real ribbon buttons and takes pictures of what is on the screen.
#   powershell -File screen.ps1 <file.docx> <folder for pictures>
param([string]$file, [string]$out)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$file = (Resolve-Path $file).Path; $out = (Resolve-Path $out).Path
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Drawing; using System.Runtime.InteropServices;
public static class Shot {
  static Shot() { SetProcessDPIAware(); }
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr w, IntPtr dc, uint how);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr w, out Rectangle r);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string kind, string title);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr w, uint message, IntPtr a, IntPtr b);
  public static IntPtr Wait(string title) {
    for (int i = 0; i < 50; i++) { var w = FindWindowW("#32770", title); if (w != IntPtr.Zero) { System.Threading.Thread.Sleep(400); return w; } System.Threading.Thread.Sleep(150); }
    throw new Exception("no window " + title);
  }
  public static void Command(IntPtr w, int button) { PostMessageW(w, 0x111, (IntPtr)button, IntPtr.Zero); }
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr w);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
  [DllImport("user32.dll")] static extern void mouse_event(uint what, int x, int y, uint data, IntPtr extra);
  // Clicks the tab and pictures the ribbon. Does nothing when another window is in front.
  public static string Tab(IntPtr w, int x, int y, int height, string file) {
    SetForegroundWindow(w); System.Threading.Thread.Sleep(900); if (GetForegroundWindow() != w) return "not in front";
    Point old; GetCursorPos(out old); SetCursorPos(x, y); mouse_event(2, 0, 0, 0, IntPtr.Zero); mouse_event(4, 0, 0, 0, IntPtr.Zero);
    System.Threading.Thread.Sleep(200); SetCursorPos(old.X, old.Y); System.Threading.Thread.Sleep(1200); if (GetForegroundWindow() != w) return "not in front";
    Rectangle r; GetWindowRect(w, out r);
    using (var b = new Bitmap(r.Width - r.X, height)) { using (var g = Graphics.FromImage(b)) g.CopyFromScreen(r.X, r.Y, 0, 0, b.Size); b.Save(file); }
    return "ribbon pictured";
  }
  public static void Save(IntPtr w, string file) {
    Rectangle r; GetWindowRect(w, out r); int x = r.Width - r.X, y = r.Height - r.Y;
    using (var b = new Bitmap(x, y)) { using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow(w, dc, 2); g.ReleaseHdc(dc); } b.Save(file); }
  }
}
'@
$A = [Windows.Automation.AutomationElement]; $T = [Windows.Automation.TreeScope]
function Find($root, $name, $scope = 'Descendants', $seconds = 8) {
    $c = New-Object Windows.Automation.PropertyCondition($A::NameProperty, $name)
    $end = (Get-Date).AddSeconds($seconds)
    do { $f = $root.FindFirst($T::$scope, $c); if ($f) { return $f }; Start-Sleep -Milliseconds 200 } while ((Get-Date) -lt $end)
    throw "not on the screen: $name"
}
function Press($e) { $e.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke() }
$w = New-Object -ComObject Word.Application
if ($w.Visible -or $w.Documents.Count) { throw 'Word is in use' }
$d = $null
try {
    $d = $w.Documents.Open($file, $false, $true, $false)
    $w.Visible = $true; $w.WindowState = 0; $w.Width = 960; $w.Height = 620
    $window = [IntPtr]$w.ActiveWindow.Hwnd
    $root = $A::FromHandle($window)
    $w.Activate(); $r = (Find $root 'Avrojoy').Current.BoundingRectangle
    [Shot]::Tab($window, [int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2), 260, "$out\1-tab.png")
    $check = Find $root 'Check document'
    Press $check
    $box = [Shot]::Wait('Avrojoy: check document'); [Shot]::Save($box, "$out\2-check.png")
    [Shot]::Command($box, 1)                                   # Fix ticked
    Start-Sleep 2; [Shot]::Save($window, "$out\3-fixed.png")
    Press (Find $root 'Bijoy to Unicode')
    Start-Sleep 2; [Shot]::Save($window, "$out\4-unicode.png")
    $text = $d.Content.Text -replace "`r", ' / '; "text: $text"
    Press (Find $root 'Bijoy to Unicode')                      # nothing left to do: a message
    $box = [Shot]::Wait('Avrojoy'); [Shot]::Save($box, "$out\5-message.png")
    [Shot]::Command($box, 2)
    Start-Sleep 1
} finally {
    if ($d) { try { $d.Close(0) } catch {} }
    if (!$w.Documents.Count) { $w.NormalTemplate.Saved = $true; $w.Quit() } # a document that somebody else opened stays
}
