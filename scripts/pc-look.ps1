# Opens the test copy on this Windows computer, does what scripts/pc-look.txt says and saves pictures to looks/.
# Lines: wait SECONDS | shot NAME | key K [SECONDS] | move X Y | click X Y | drag X1 Y1 X2 Y2 | look DX DY (pixels)   (X, Y: 0 to 1 across the window)
param([string]$dir)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref P p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out P p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint c, uint t);
  public struct R { public int l, t, r, b; } public struct P { public int x, y; }
}
"@
[U]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force looks | Out-Null
$out = (Resolve-Path looks).Path
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion | Format-Table | Out-String | Write-Host
# a stand-in ad (the real ones aren't in the repo)
if (-not (Test-Path "$dir/cinema/reel-1.mp4")) { Copy-Item scripts/pc-look.mp4 "$dir/cinema/reel-1.mp4" }
$exe = Join-Path (Resolve-Path $dir) "midnite couch test.exe"
# (the first line says where to start: "from door" or "from seat")
$env:COUCH_CINEMA_CRAWL = ((Get-Content scripts/pc-look.txt)[0] -split " ")[1]
$p = Start-Process $exe -WorkingDirectory (Resolve-Path $dir) -PassThru
for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq [IntPtr]::Zero; $i++) { Start-Sleep 1; $p.Refresh() }
$h = $p.MainWindowHandle
"window after $i s: $h"
if ($h) { [U]::ShowWindow($h, 3) | Out-Null; [U]::SetForegroundWindow($h) | Out-Null }
function Spot([double]$x, [double]$y) {
  $r = New-Object U+R; [U]::GetClientRect($h, [ref]$r) | Out-Null
  $q = New-Object U+P; $q.x = [int]($x * $r.r); $q.y = [int]($y * $r.b); [U]::ClientToScreen($h, [ref]$q) | Out-Null; $q
}
function Go($x, $y) { $q = Spot $x $y; [U]::SetCursorPos($q.x, $q.y) | Out-Null; [U]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero) }
function Shot($n) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $m = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($m); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $m.Save((Join-Path $out "$n.png")); $g.Dispose(); $m.Dispose()
}
$t0 = Get-Date; $n = 0
foreach ($l in Get-Content scripts/pc-look.txt) {
  $a = $l.Trim() -split "\s+"
  if (-not $a[0] -or $a[0].StartsWith("#")) { continue }
  $p.Refresh(); if ($p.HasExited) { "it closed by itself: exit code $($p.ExitCode)"; break }
  switch ($a[0]) {
    "from"  { }
    "wait"  { Start-Sleep -Milliseconds ([int](1000 * [double]$a[1])) }
    "shot"  { $n++; Shot ("{0:00} {1}" -f $n, $a[1]) }
    "key"   { $k = [byte][int][System.Windows.Forms.Keys]($a[1]); $s = [byte][U]::MapVirtualKey($k, 0)
              [U]::keybd_event($k, $s, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds ([int](1000 * [double]($a[2] ?? 0.15))); [U]::keybd_event($k, $s, 2, [UIntPtr]::Zero) }
    "move"  { Go $a[1] $a[2] }
    "look"  { $k = [Math]::Max([Math]::Abs([int]$a[1]), [Math]::Abs([int]$a[2])) / 120; $k = [Math]::Ceiling($k)
              1..$k | ForEach-Object { $c = New-Object U+P; [U]::GetCursorPos([ref]$c) | Out-Null; [U]::SetCursorPos($c.x + [int]([int]$a[1] / $k), $c.y + [int]([int]$a[2] / $k)) | Out-Null; Start-Sleep -Milliseconds 700 } }
    "click" { Go $a[1] $a[2]; Start-Sleep -Milliseconds 700; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
    "drag"  { Go $a[1] $a[2]; Start-Sleep -Milliseconds 700; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); 1..12 | ForEach-Object { Start-Sleep -Milliseconds 250; Go ([double]$a[1] + ([double]$a[3] - [double]$a[1]) * $_ / 12) ([double]$a[2] + ([double]$a[4] - [double]$a[2]) * $_ / 12) }; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
  }
}
"$([int]((Get-Date) - $t0).TotalSeconds) s"
$p.Refresh(); if (-not $p.HasExited) { "still open: $([int]($p.WorkingSet64 / 1MB)) MB"; $p.CloseMainWindow() | Out-Null; Start-Sleep 6; $p.Refresh(); "closed when asked: $($p.HasExited)"; if (-not $p.HasExited) { $p.Kill() } }
foreach ($f in "test log.txt", "crash.log") { $q = Join-Path $dir $f; if (Test-Path $q) { "---- $f"; Get-Content $q -Tail 120; Copy-Item $q $out } }
Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 3 -ErrorAction SilentlyContinue | ForEach-Object Message
