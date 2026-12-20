# Kullanım: powershell -File tests\ui\run.ps1 -Script tests\ui\buttons.txt [-Out sonuc.txt]
# Test klasörü yalnızca geçici dizinde oluşturulur; gerçek dosyalara dokunulmaz.
param([string]$Script, [string]$Out = "", [string]$Exe = "$PSScriptRoot\..\..\target\testkit\release\fastexplorer.exe", [int]$Timeout = 120, [int]$BigMB = 0, [string]$PreClip = "")
$root = Join-Path $env:TEMP "fe_uitest"
if (Test-Path $root) { Remove-Item $root -Recurse -Force }
$d = Join-Path $root "work"
New-Item -ItemType Directory -Force "$d\Alt", "$d\Hedef", "$d\Bos" | Out-Null
"alfa" | Set-Content "$d\a.txt"; "beta" | Set-Content "$d\b.txt"; "gama" | Set-Content "$d\c.log"
"ic" | Set-Content "$d\Alt\inner.txt"; "gizli" | Set-Content "$d\hidden.txt"; (Get-Item "$d\hidden.txt").Attributes = 'Hidden'
if ($BigMB -gt 0) { $fs = [IO.File]::Create("$d\big.bin"); $buf = New-Object byte[] (1MB); (New-Object Random 7).NextBytes($buf); for ($i = 0; $i -lt $BigMB; $i++) { $fs.Write($buf, 0, $buf.Length) }; $fs.Close() }
Add-Type -AssemblyName System.Drawing
$b = New-Object Drawing.Bitmap 200, 120; $g = [Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::SteelBlue); $b.Save("$d\img.png"); $b.Dispose()
$text = (Get-Content $Script -Raw -Encoding UTF8).Replace("{DIR}", $d).Replace("{ROOT}", $root)
$sf = Join-Path $root "script.txt"; [IO.File]::WriteAllText($sf, $text, (New-Object Text.UTF8Encoding($false)))
if (-not $Out) { $Out = Join-Path $root "result.txt" }
if (Test-Path $Out) { Remove-Item $Out }
# Isınma: yeni derlenmiş exe'nin ilk çalıştırması (antivirüs taraması) yavaş olabilir.
$warm = Join-Path $root "warm.txt"; Set-Content $warm "end"
$env:FE_CONFIG_DIR = Join-Path $root "cfg"
$env:FE_TEST_SCRIPT = $warm; $env:FE_TEST_OUT = Join-Path $root "warm_out.txt"
$wp = Start-Process $Exe -ArgumentList "`"$d`"" -PassThru; if (-not $wp.WaitForExit(30000)) { $wp.Kill() }
$env:FE_TEST_SCRIPT = $sf; $env:FE_TEST_OUT = $Out
if ($PreClip) {
  # Gerçek bir başka Windows istemcisi (PowerShell/WinForms) panoya dosya listesi koyar; kopya (1) veya taşı (2).
  Add-Type -AssemblyName System.Windows.Forms
  $files = New-Object System.Collections.Specialized.StringCollection
  if ($PreClip -eq "cut") { [void]$files.Add("$d\c.log") } else { [void]$files.Add("$d\a.txt"); [void]$files.Add("$d\Alt") }
  $do = New-Object System.Windows.Forms.DataObject
  $do.SetFileDropList($files)
  $eff = New-Object System.IO.MemoryStream (,[byte[]]@((@{copy=1;cut=2}[$PreClip]),0,0,0))
  $do.SetData("Preferred DropEffect", $eff)
  [System.Windows.Forms.Clipboard]::SetDataObject($do, $true)
}
$p = Start-Process $Exe -ArgumentList "`"$d`"" -PassThru
if (-not $p.WaitForExit($Timeout * 1000)) { $p.Kill(); "TIMEOUT" }
Remove-Item Env:FE_TEST_SCRIPT, Env:FE_TEST_OUT
if (Test-Path $Out) { Get-Content $Out -Encoding UTF8 | Where-Object { $_ -match '^(FAIL|SUMMARY)' } } else { "sonuc dosyasi yok (uygulama coktu?)" }
"sonuc: $Out"
