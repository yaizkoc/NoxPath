# Gerçek Windows girdisiyle (SendInput/mouse_event) uçtan uca sürükle-bırak testleri için ortak yardımcılar.
# UYARI: Çalışırken GERÇEK fare imlecini birkaç saniye kullanır; çalışırken fareye dokunmayın. Yalnızca geçici klasörlerde çalışır.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8; $OutputEncoding = [Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices; using System.Text; using System.Threading;
public static class In {
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int dx, int dy, uint d, UIntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr e);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hgt, uint flags);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vk);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  // Güvenlik: tıklanacak/sürüklenecek noktadaki pencere test penceresi değilse HİÇBİR girdi gönderilmez.
  public static string WhoIsAt(int x, int y) {
    var p = new POINT { X = x, Y = y }; IntPtr h = GetAncestor(WindowFromPoint(p), 2); uint pid; GetWindowThreadProcessId(h, out pid);
    var sb = new StringBuilder(256); GetWindowText(h, sb, 256);
    string name = ""; try { name = System.Diagnostics.Process.GetProcessById((int)pid).ProcessName.ToLowerInvariant(); } catch {}
    return name + "|" + sb.ToString();
  }
  public static void Guard(int x, int y) {
    string w = WhoIsAt(x, y); string[] a = w.Split('|'); string n = a[0], t = a.Length > 1 ? a[1] : "";
    bool ok = n == "noxpath" || n == "msedge" || (n == "explorer" && t.Length > 0) || (n == "powershell" && t == "NoxPathE2EPeer");
    if (n == "explorer" && (t.Contains("Program Manager") || t == "")) ok = false;
    if (!ok) throw new InvalidOperationException("Yanlış pencere (" + w + ") x=" + x + " y=" + y + ": girdi gönderilmedi");
  }
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  const uint MOVE = 1, LDOWN = 2, LUP = 4, RDOWN = 8, RUP = 0x10, ABS = 0x8000;
  static void Abs(int x, int y) { mouse_event(MOVE | ABS, x * 65535 / 1919, y * 65535 / 1079, 0, UIntPtr.Zero); }
  public static void MoveTo(int x, int y) { Abs(x, y); Thread.Sleep(30); }
  public static void Key(byte vk, bool down) { keybd_event(vk, 0, down ? 0u : 2u, UIntPtr.Zero); }
  static int cx, cy;
  public static void Smooth(int x0, int y0, int x1, int y1, int steps, int ms) {
    for (int i = 1; i <= steps; i++) { cx = x0 + (x1 - x0) * i / steps; cy = y0 + (y1 - y0) * i / steps; Abs(cx, cy); Thread.Sleep(ms); }
  }
  // Sol tuşla (isteğe bağlı Ctrl/Shift basılı) sürükle-bırak. Ara noktalar, hedefte bekleme ve bırakma gerçek girdidir.
  public static void Drag(int x0, int y0, int x1, int y1, bool ctrl, bool shift, int dwellMs) {
    Guard(x0, y0);
    Abs(x0, y0); Thread.Sleep(250);
    if (ctrl) Key(0x11, true); if (shift) Key(0x10, true);
    Thread.Sleep(80);
    mouse_event(LDOWN, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(120);
    Smooth(x0, y0, x0 + Math.Sign(x1 - x0) * 12, y0 + Math.Sign(y1 - y0) * 12, 4, 25);
    Smooth(x0, y0, x1, y1, 30, 20);
    Thread.Sleep(dwellMs);
    Abs(x1, y1); Thread.Sleep(150);
    mouse_event(LUP, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(200);
    if (shift) Key(0x10, false); if (ctrl) Key(0x11, false);
    Thread.Sleep(300);
  }
  // Sürüklerken Esc'ye basıp bırakır (iptal testi).
  public static void DragEsc(int x0, int y0, int x1, int y1) {
    Guard(x0, y0);
    Abs(x0, y0); Thread.Sleep(250);
    mouse_event(LDOWN, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(120);
    Smooth(x0, y0, x0 + Math.Sign(x1 - x0) * 12, y0 + Math.Sign(y1 - y0) * 12, 4, 25);
    Smooth(x0, y0, (x0 + x1) / 2, (y0 + y1) / 2, 15, 20);
    Key(0x1B, true); Thread.Sleep(60); Key(0x1B, false); Thread.Sleep(200);
    Smooth((x0 + x1) / 2, (y0 + y1) / 2, x1, y1, 15, 20);
    Thread.Sleep(500);
    mouse_event(LUP, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(500);
  }
  // Sürükleme sürerken bir noktada bekler, sonra ikinci noktaya taşıyıp bırakır (sekme üzerinde bekleme testi).
  public static void DragVia(int x0, int y0, int xm, int ym, int dwellMs, int x1, int y1) {
    Guard(x0, y0);
    Abs(x0, y0); Thread.Sleep(250);
    mouse_event(LDOWN, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(120);
    Smooth(x0, y0, x0 + Math.Sign(xm - x0) * 12, y0 + Math.Sign(ym - y0) * 12, 4, 25);
    Smooth(x0, y0, xm, ym, 25, 20);
    Thread.Sleep(dwellMs);
    Smooth(xm, ym, x1, y1, 25, 20);
    Thread.Sleep(500);
    mouse_event(LUP, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(500);
  }
  public static void Click(int x, int y, bool ctrl) {
    Guard(x, y);
    Abs(x, y); Thread.Sleep(150); if (ctrl) Key(0x11, true);
    mouse_event(LDOWN, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(60); mouse_event(LUP, 0, 0, 0, UIntPtr.Zero); Thread.Sleep(120);
    if (ctrl) Key(0x11, false); Thread.Sleep(150);
  }
}
'@
$script:pass = 0; $script:fail = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') {
    if ($ok) { $script:pass++; "PASS $name" } else { $script:fail++; "FAIL $name $detail" }
}
function Skipped([string]$name, [string]$why) { "SKIP $name -- $why" }

$script:Exe = Join-Path (Split-Path $PSScriptRoot -Parent | Split-Path -Parent) 'target\testkit\release\noxpath.exe'
$script:Root = Join-Path $env:TEMP 'nox_e2e'

function New-Fixture([string]$name) {
    $d = Join-Path $script:Root $name
    if (Test-Path $d) { Remove-Item $d -Recurse -Force }
    New-Item -ItemType Directory -Force $d | Out-Null
    $d
}

function Start-Nox([string]$path, [string]$cfg, [int]$x = 0, [int]$y = 0, [int]$w = 1000, [int]$h = 760) {
    $hot = Join-Path $cfg 'hot.txt'
    New-Item -ItemType Directory -Force $cfg | Out-Null
    if (Test-Path $hot) { Remove-Item $hot -Force }
    $env:FE_HOT_OUT = $hot; $env:FE_CONFIG_DIR = $cfg
    $p = Start-Process $script:Exe -ArgumentList "`"$path`"" -PassThru
    Remove-Item Env:FE_HOT_OUT, Env:FE_CONFIG_DIR
    for ($i = 0; $i -lt 100 -and ($p.MainWindowHandle -eq 0 -or -not (Test-Path $hot)); $i++) { Start-Sleep -Milliseconds 100; $p.Refresh() }
    if ([In]::IsIconic($p.MainWindowHandle)) { Write-Host 'UYARI: pencere simge durumundaydı, geri yükleniyor'; [In]::ShowWindow($p.MainWindowHandle, 9) | Out-Null }
    if ($env:E2E_NOTOP) { [In]::SetWindowPos($p.MainWindowHandle, [IntPtr]::Zero, $x, $y, $w, $h, 0x44) | Out-Null }   # yalnızca kök neden deneyi için
    else { [In]::SetWindowPos($p.MainWindowHandle, [IntPtr](-1), $x, $y, $w, $h, 0x40) | Out-Null; [In]::SetForegroundWindow($p.MainWindowHandle) | Out-Null }   # HWND_TOPMOST: başka pencerelerin altında kalmasın
    Start-Sleep -Milliseconds 900
    [pscustomobject]@{ Proc = $p; Hwnd = $p.MainWindowHandle; Hot = $hot }
}
# Öğe adı -> ekran dikdörtgeni (piksel). Adlar testkit "hot" adlarıdır (row:dosya, side:..., tab:..., crumb:...).
function Get-Rects($nox) {
    $m = @{}
    $lines = Get-Content $nox.Hot -Encoding UTF8 -ErrorAction SilentlyContinue
    $scr = $lines | Where-Object { $_ -like "_screen*" } | Select-Object -First 1
    if (-not $scr) { return $m }
    $s = $scr -split "`t"; $ppp = 1.0
    $r = New-Object In+RECT; [In]::GetClientRect($nox.Hwnd, [ref]$r) | Out-Null
    $o = New-Object In+POINT; [In]::ClientToScreen($nox.Hwnd, [ref]$o) | Out-Null
    if ([In]::IsIconic($nox.Hwnd) -or $o.X -lt -10000) { throw 'NoxPath penceresi simge durumunda: koordinat alınamaz' }
    $ppp = $r.R / [double]$s[3]
    foreach ($l in $lines) { $f = $l -split "`t"; if ($f.Count -eq 5) { $m[$f[0]] = @(($o.X + [double]$f[1] * $ppp), ($o.Y + [double]$f[2] * $ppp), ($o.X + [double]$f[3] * $ppp), ($o.Y + [double]$f[4] * $ppp)) } }
    $m
}
function Center($r) { @([int](($r[0] + $r[2]) / 2), [int](($r[1] + $r[3]) / 2)) }
function Wait-Rect($nox, [string]$name, [int]$ms = 6000) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.ElapsedMilliseconds -lt $ms) { $m = Get-Rects $nox; if ($m.ContainsKey($name)) { return $m[$name] }; Start-Sleep -Milliseconds 150 }
    throw "öğe bulunamadı: $name"
}
function Stop-Nox($nox) { if ($nox.Proc -and -not $nox.Proc.HasExited) { $nox.Proc.CloseMainWindow() | Out-Null; if (-not $nox.Proc.WaitForExit(4000)) { Stop-Process -Id $nox.Proc.Id -Force } } }
function Wait-Path([string]$p, [bool]$present = $true, [int]$ms = 5000) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.ElapsedMilliseconds -lt $ms) { if ((Test-Path $p) -eq $present) { return $true }; Start-Sleep -Milliseconds 150 }
    (Test-Path $p) -eq $present
}

# Gerçek Windows Gezgini penceresi (yalnızca verilen geçici klasörde açılır; Gezgin ayarlarına dokunulmaz).
function Open-Explorer([string]$path, [int]$x = 1020, [int]$y = 40, [int]$w = 880, [int]$h = 700) {
    $sh = New-Object -ComObject Shell.Application
    $url = ([Uri]$path).AbsoluteUri
    $sh.Explore($path)
    $win = $null
    for ($i = 0; $i -lt 60 -and -not $win; $i++) {
        Start-Sleep -Milliseconds 200
        $win = @($sh.Windows()) | Where-Object { $_.LocationURL -eq $url } | Select-Object -Last 1
    }
    if (-not $win) { throw "Gezgin penceresi açılmadı: $path" }
    $hw = [IntPtr]$win.HWND
    [In]::SetWindowPos($hw, [IntPtr](-1), $x, $y, $w, $h, 0x40) | Out-Null
    Start-Sleep -Milliseconds 900
    [pscustomobject]@{ Win = $win; Hwnd = $hw }
}
function Get-ExplorerItem($ex, [string]$prefix) {
    $root = [Windows.Automation.AutomationElement]::FromHandle($ex.Hwnd)
    $cond = New-Object Windows.Automation.PropertyCondition([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::ListItem)
    for ($i = 0; $i -lt 30; $i++) {
        $it = $root.FindAll([Windows.Automation.TreeScope]::Descendants, $cond) | Where-Object { $_.Current.Name -like "$prefix*" } | Select-Object -First 1
        if ($it) { $r = $it.Current.BoundingRectangle; return @([int]($r.X + 60), [int]($r.Y + $r.Height / 2)) }
        Start-Sleep -Milliseconds 200
    }
    throw "Gezgin öğesi yok: $prefix"
}
# Gezgin dosya listesinin boş alanı (klasörün kendisi bırakma hedefi)
function Get-ExplorerBlank($ex) {
    $r = New-Object In+RECT; [In]::GetWindowRect($ex.Hwnd, [ref]$r) | Out-Null
    @([int](($r.L + $r.R) / 2 + 100), [int]($r.B - 90))
}
function Close-Explorer($ex) { try { $ex.Win.Quit() } catch {} }
# Önceki çalışmadan kalmış, yalnızca nox_e2e geçici klasöründeki Gezgin pencerelerini kapatır.
function Close-StaleExplorer { $sh = New-Object -ComObject Shell.Application; @($sh.Windows()) | Where-Object { $_.LocationURL -like '*nox_e2e*' } | ForEach-Object { try { $_.Quit() } catch {} }; Start-Sleep -Milliseconds 500 }
Close-StaleExplorer
# Önceki çalışmadan kalmış test süreçlerini (yalnızca bu deponun test exe'si ve eş uygulaması) kapatır.
function Stop-StaleE2E {
    Get-Process noxpath -ErrorAction SilentlyContinue | Where-Object { $_.Path -like '*\target\testkit\*' } | Stop-Process -Force
    Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object { $_.CommandLine -like '*e2e\peer.ps1*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
}
Stop-StaleE2E
