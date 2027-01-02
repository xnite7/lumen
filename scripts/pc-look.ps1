# Opens the test copy on this Windows computer, does what scripts/pc-look.txt says and saves pictures to looks/.
# "lights" on the first line: pretend SteelSeries, Razer and Hue (scripts/lights-friend.mjs); what they were told is in looks/lights.txt.
# Lines: wait SECONDS | shot NAME | key K [SECONDS] | move X Y | click X Y | drag X1 Y1 X2 Y2 | hold X1 Y1 X2 Y2, then let (a drag, stopped before it lets go) | look DX DY (pixels) | wheel X Y NOTCHES (- is down) | type TEXT   (X, Y: 0 to 1 across the window)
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
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { "the screen stays the size it is: $_" }
New-Item -ItemType Directory -Force looks | Out-Null
$out = (Resolve-Path looks).Path
Get-CimInstance Win32_VideoController | Select-Object Name, DriverVersion | Format-Table | Out-String | Write-Host
$exe = Join-Path (Resolve-Path $dir) "midnite couch test.exe"
function Spot([double]$x, [double]$y) {
  $r = New-Object U+R; [U]::GetClientRect($h, [ref]$r) | Out-Null
  $q = New-Object U+P; $q.x = [int]($x * $r.r); $q.y = [int]($y * $r.b); [U]::ClientToScreen($h, [ref]$q) | Out-Null; $q
}
function Go($x, $y) { $q = Spot $x $y; [U]::SetCursorPos($q.x, $q.y) | Out-Null; [U]::mouse_event(1, 1, 0, 0, [UIntPtr]::Zero) }
function Shot($n) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  # (no see-through in it: GDI+ marks what it hasn't drawn with one near-black colour, 0D0B0C, and makes holes of ours)
  $m = New-Object System.Drawing.Bitmap $b.Width, $b.Height, ([System.Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $g = [System.Drawing.Graphics]::FromImage($m); $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $m.Save((Join-Path $out "$n.png")); $g.Dispose(); $m.Dispose()
}
# The Theatre with a friend in it: couch's server on this computer, and Alia (scripts/theatre-friend.mjs)
$friend = $null
if (Test-Path worker/.test/index.js) {
  $friend = Start-Process node -ArgumentList "scripts/theatre-friend.mjs", "theatre-url.txt" -PassThru -NoNewWindow -RedirectStandardOutput (Join-Path $out "friend.txt") -RedirectStandardError (Join-Path $out "friend errors.txt")
  for ($i = 0; $i -lt 60 -and -not (Test-Path theatre-url.txt); $i++) { Start-Sleep 1 }
  if (Test-Path theatre-url.txt) { $env:COUCH_THEATRE_URL = (Get-Content theatre-url.txt -Raw).Trim(); "a friend's waiting in The Theatre" } else { "no friend today" }
}
$lamps = $null
if ((Get-Content scripts/pc-look.txt -TotalCount 1).Trim() -eq "lights") {
  $lamps = Start-Process node -ArgumentList "scripts/lights-friend.mjs", "`"$(Join-Path $out 'lights.txt')`"" -PassThru -NoNewWindow
  $env:COUCH_TEST_LIGHTS = "1"; $env:COUCH_GAMESENSE = "127.0.0.1:18998"; $env:COUCH_CHROMA = "http://127.0.0.1:18997/razer/chromasdk"
}
$n = 0; $part = 0
# each "from" opens it afresh: from door (the way in), from seat (the screening room, ticket in hand), from home (couch itself), from intro (with the way it opens), from couch:me and the like (one page), from player (a pretend one), from couch:play:movie:tt1254207 (the demo's film, really playing)
$parts = [System.Collections.ArrayList]@()
foreach ($l in Get-Content scripts/pc-look.txt) {
  $a = $l.Trim() -split "\s+"
  if (-not $a[0] -or $a[0].StartsWith("#") -or $a[0] -eq "lights") { continue }
  if ($a[0] -eq "from") { [void]$parts.Add(@{ from = $a[1]; steps = [System.Collections.ArrayList]@() }) } else { [void]$parts[-1].steps.Add($a) }
}
foreach ($x in $parts) {
  $part++; $t0 = Get-Date
  "==== from $($x.from)"
  $env:COUCH_CINEMA_CRAWL = $x.from
  $env:COUCH_TEST_SUBS = "http://127.0.0.1:18999"   # (theatre-friend.mjs has them: some with only an addon's name in, one with a line that stays)
  $page = $x.from -eq "home" -or $x.from -eq "intro" -or $x.from -eq "player" -or $x.from.StartsWith("couch:")
  # couch itself: made-up friends and lists, so the pages have something on them
  $env:COUCH_TEST_DATA = $(if ($page) { (Resolve-Path scripts/pc-look.json).Path } else { "" })
  if ($page) { $env:COUCH_TEST_CLIP = (Resolve-Path scripts/pc-look.mp4).Path } else { Remove-Item Env:COUCH_TEST_CLIP -ErrorAction SilentlyContinue }
  $p = Start-Process $exe -WorkingDirectory (Resolve-Path $dir) -PassThru
  for ($i = 0; $i -lt 60 -and $p.MainWindowHandle -eq [IntPtr]::Zero; $i++) { Start-Sleep 1; $p.Refresh() }
  $script:h = $p.MainWindowHandle
  if ($h -ne [IntPtr]::Zero) { [U]::ShowWindow($h, 3) | Out-Null; [U]::SetForegroundWindow($h) | Out-Null }
  foreach ($a in $x.steps) {
    $p.Refresh(); if ($p.HasExited) { "it closed by itself: exit code $($p.ExitCode)"; break }
    switch ($a[0]) {
      "wait"  { Start-Sleep -Milliseconds ([int](1000 * [double]$a[1])) }
      "shot"  { $n++; Shot ("{0:00} {1}" -f $n, $a[1]) }
      "key"   { $k = [byte][int][System.Windows.Forms.Keys]($a[1]); $s = [byte][U]::MapVirtualKey($k, 0)
                [U]::keybd_event($k, $s, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds ([int](1000 * [double]($a[2] ?? 0.15))); [U]::keybd_event($k, $s, 2, [UIntPtr]::Zero) }
      "type"  { [System.Windows.Forms.SendKeys]::SendWait($a[1]) }
      "move"  { Go $a[1] $a[2] }
      "wheel" { Go $a[1] $a[2]; Start-Sleep -Milliseconds 500
                1..[Math]::Abs([int]$a[3]) | ForEach-Object { [U]::mouse_event(0x0800, 0, 0, $(if ([int]$a[3] -lt 0) { [uint32]4294967176 } else { [uint32]120 }), [UIntPtr]::Zero); Start-Sleep -Milliseconds 250 } }
      "look"  { $k = [Math]::Max([Math]::Abs([int]$a[1]), [Math]::Abs([int]$a[2])) / 120; $k = [Math]::Ceiling($k)
                1..$k | ForEach-Object { $c = New-Object U+P; [U]::GetCursorPos([ref]$c) | Out-Null; [U]::SetCursorPos($c.x + [int]([int]$a[1] / $k), $c.y + [int]([int]$a[2] / $k)) | Out-Null; Start-Sleep -Milliseconds 700 } }
      # (the mouse itself, pushed: what turns his head)
      "turn"  { 1..20 | ForEach-Object { [U]::mouse_event(1, [int]([int]$a[1] / 20), [int]([int]$a[2] / 20), 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60 } }
      "photos" { $f = Get-ChildItem (Join-Path ([Environment]::GetFolderPath("MyPictures")) "The Theatre") -ErrorAction SilentlyContinue; "photos kept: $($f.Count), $([int](($f | Measure-Object Length -Sum).Sum / 1KB)) KB; copied: $([System.Windows.Forms.Clipboard]::ContainsImage() -or [System.Windows.Forms.Clipboard]::ContainsData('PNG'))"; if ($f) { $n++; Copy-Item $f[-1].FullName (Join-Path $out ("{0:00} photo.png" -f $n)) } }
      "click" { Go $a[1] $a[2]; Start-Sleep -Milliseconds 700; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 120; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
      "hold"  { Go $a[1] $a[2]; Start-Sleep -Milliseconds 700; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); 1..12 | ForEach-Object { Start-Sleep -Milliseconds 60; Go ([double]$a[1] + ([double]$a[3] - [double]$a[1]) * $_ / 12) ([double]$a[2] + ([double]$a[4] - [double]$a[2]) * $_ / 12) } }
      "let"   { [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
      "drag"  { Go $a[1] $a[2]; Start-Sleep -Milliseconds 700; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); 1..12 | ForEach-Object { Start-Sleep -Milliseconds 250; Go ([double]$a[1] + ([double]$a[3] - [double]$a[1]) * $_ / 12) ([double]$a[2] + ([double]$a[4] - [double]$a[2]) * $_ / 12) }; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
    }
  }
  $p.Refresh()
  if (-not $p.HasExited) {
    "$([int]((Get-Date) - $t0).TotalSeconds) s, still open: $([int]($p.WorkingSet64 / 1MB)) MB"
    $p.CloseMainWindow() | Out-Null; Start-Sleep 6; $p.Refresh(); "closed when asked: $($p.HasExited)"
    if (-not $p.HasExited) { $p.Kill(); Start-Sleep 1 }
  }
  foreach ($f in "test log.txt", "crash.log") {
    $q = Join-Path $dir $f
    if (Test-Path $q) { "---- $f"; Get-Content $q -Tail 80; Move-Item $q (Join-Path $out "$part $f") -Force }
  }
}
if ($lamps) { Stop-Process -Id $lamps.Id -ErrorAction SilentlyContinue; "---- lights.txt"; Get-Content (Join-Path $out "lights.txt") -Tail 250 }
if ($friend) { Stop-Process -Id $friend.Id -ErrorAction SilentlyContinue }
Get-WinEvent -FilterHashtable @{ LogName = "Application"; Id = 1000 } -MaxEvents 3 -ErrorAction SilentlyContinue | ForEach-Object Message
