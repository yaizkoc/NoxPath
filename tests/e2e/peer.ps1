# Test eşi: standart WinForms/OLE uygulaması. Üstte SOURCE (dosya sürüklemeyi başlatır), altta TARGET (dosya kabul eder).
# Sonuçları -Log dosyasına, ekran dikdörtgenlerini -Info dosyasına yazar. Yalnızca verilen geçici dosyalarla çalışır.
param([int]$X = 1020, [int]$Y = 40, [int]$H = 520, [string]$Files = '', [string]$Log, [string]$Info)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form
$f.Text = 'NoxPathE2EPeer'; $f.StartPosition = 'Manual'; $f.Location = New-Object Drawing.Point($X, $Y); $f.Size = New-Object Drawing.Size(520, $H); $f.TopMost = $true
$src = New-Object Windows.Forms.Label; $src.Text = 'SOURCE (sürükle)'; $src.BackColor = 'LightSteelBlue'; $src.Location = '10,10'; $src.Size = "480,$([int]($H / 2.6))"; $f.Controls.Add($src)
$dst = New-Object Windows.Forms.Label; $dst.Text = 'TARGET (bırak)'; $dst.BackColor = 'Khaki'; $dst.Location = "10,$([int]($H / 2))"; $dst.Size = "480,$([int]($H / 2.6))"; $dst.AllowDrop = $true; $f.Controls.Add($dst)
function L($m) { Add-Content -Path $Log -Value $m -Encoding UTF8 }
$list = @(); if ($Files) { $list = $Files -split '\|' | Where-Object { $_ } }
$script:fbn = 0
$src.Add_GiveFeedback({ param($s, $e) $script:fbn++; if ($script:fbn % 6 -eq 1) { L ('FB ' + $e.Effect + ' at=' + [Windows.Forms.Cursor]::Position.X + ',' + [Windows.Forms.Cursor]::Position.Y) } })
$src.Add_MouseDown({
    if ($list.Count -eq 0) { return }
    $d = New-Object Windows.Forms.DataObject; $c = New-Object Collections.Specialized.StringCollection; $list | ForEach-Object { [void]$c.Add($_) }; $d.SetFileDropList($c)
    $e = $src.DoDragDrop($d, [Windows.Forms.DragDropEffects]'Copy,Move')
    $cp = [Windows.Forms.Cursor]::Position; L "SRC_DONE effect=$e at=$($cp.X),$($cp.Y)"
})
$dst.Add_DragEnter({ param($s, $e)
    if ($e.Data.GetDataPresent([Windows.Forms.DataFormats]::FileDrop)) { if (($e.KeyState -band 4) -ne 0) { $e.Effect = 'Move' } else { $e.Effect = 'Copy' } } else { $e.Effect = 'None' } })
$dst.Add_DragOver({ param($s, $e) if (($e.KeyState -band 4) -ne 0) { $e.Effect = 'Move' } else { $e.Effect = 'Copy' } })
$dst.Add_DragDrop({ param($s, $e) $p = $e.Data.GetData([Windows.Forms.DataFormats]::FileDrop); L ("DROP effect=" + $e.Effect + " keys=" + $e.KeyState + " files=" + (($p | ForEach-Object { Split-Path $_ -Leaf }) -join ',') + " exist=" + (($p | ForEach-Object { Test-Path $_ }) -join ',')) })
$f.Add_Shown({
    $a = $src.RectangleToScreen($src.ClientRectangle); $b = $dst.RectangleToScreen($dst.ClientRectangle)
    Set-Content -Path $Info -Value @("src $($a.Left) $($a.Top) $($a.Right) $($a.Bottom)", "dst $($b.Left) $($b.Top) $($b.Right) $($b.Bottom)") -Encoding ASCII
})
[void]$f.ShowDialog()
