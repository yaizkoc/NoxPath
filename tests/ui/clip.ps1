# Windows panosu ile iki yönlü dosya aktarımı doğrulaması (yalnızca geçici klasörde).
$run = "$PSScriptRoot\run.ps1"; $root = Join-Path $env:TEMP "fe_uitest"; $w = "$root\work"; $fail = 0
Add-Type -AssemblyName System.Windows.Forms
function Check($ok, $msg) { if ($ok) { "PASS $msg" } else { "FAIL $msg"; $script:fail++ } }
# Windows -> FastExplorer
& $run -Script "$PSScriptRoot\clipin_copy.txt" -PreClip copy | Where-Object { $_ -match 'FAIL|SUMMARY' }
& $run -Script "$PSScriptRoot\clipin_cut.txt" -PreClip cut | Where-Object { $_ -match 'FAIL|SUMMARY' }
# FastExplorer -> Windows
foreach ($c in @(@{s="clipout_copy.txt"; eff=1; names=@("a.txt","b.txt")}, @{s="clipout_cut.txt"; eff=2; names=@("c.log")})) {
  & $run -Script "$PSScriptRoot\$($c.s)" | Where-Object { $_ -match 'FAIL|SUMMARY' }
  $list = [System.Windows.Forms.Clipboard]::GetFileDropList() | ForEach-Object { Split-Path $_ -Leaf } | Sort-Object
  Check (($list -join ",") -eq (($c.names | Sort-Object) -join ",")) "$($c.s): FileDropList = $($list -join ',')"
  $d = [System.Windows.Forms.Clipboard]::GetData("Preferred DropEffect")
  $b = New-Object byte[] 4; [void]$d.Read($b, 0, 4)
  Check ($b[0] -eq $c.eff) "$($c.s): Preferred DropEffect = $($b[0])"
  # Gezgin gibi bir tüketici: listedeki dosyaları başka klasöre kopyalar
  $dst = "$root\winpaste"; New-Item -ItemType Directory -Force $dst | Out-Null
  [System.Windows.Forms.Clipboard]::GetFileDropList() | ForEach-Object { Copy-Item $_ $dst }
  Check ((Get-ChildItem $dst).Count -eq $c.names.Count) "$($c.s): Windows tarafı dosyaları okuyup kopyalayabildi"
}
"clip toplam hata: $fail"
