# NoxPath -> standart OLE uygulaması (WinForms eşi) hedefine GERÇEK fare girdisiyle sürükle-bırak. Yalnızca geçici klasörler.
. "$PSScriptRoot\lib.ps1"
function Start-Peer([string]$files, [string]$tag, [int]$y = 40, [int]$h = 520) {
    $log = Join-Path $script:Root "peer_$tag.log"; $info = Join-Path $script:Root "peer_$tag.info"
    Remove-Item $log, $info -ErrorAction SilentlyContinue
    $p = Start-Process powershell -ArgumentList '-NoProfile', '-STA', '-File', "`"$PSScriptRoot\peer.ps1`"", '-X', '1020', '-Y', "$y", '-H', "$h", '-Files', "`"$files`"", '-Log', "`"$log`"", '-Info', "`"$info`"" -PassThru
    for ($i = 0; $i -lt 80 -and -not (Test-Path $info); $i++) { Start-Sleep -Milliseconds 150 }
    if (-not (Test-Path $info)) { throw 'eş uygulama açılmadı' }
    Start-Sleep -Milliseconds 500
    $r = @{}; Get-Content $info | ForEach-Object { $f = $_ -split ' '; $r[$f[0]] = @([int]$f[1], [int]$f[2], [int]$f[3], [int]$f[4]) }
    [pscustomobject]@{ Proc = $p; Src = $r.src; Dst = $r.dst; Log = $log }
}
# Eş pencereyi etkinleştirir (ilk tıklama yalnızca etkinleştirir); etiketin dışındaki boşluğa tıklar.
function Activate-Peer($peer) { [In]::Click(($peer.Src[0] + 100), ($peer.Src[1] - 5), $false); Start-Sleep -Milliseconds 300 }
function Stop-Peer($peer) { if ($peer.Proc -and -not $peer.Proc.HasExited) { Stop-Process -Id $peer.Proc.Id -Force } }
function Peer-Log($peer, [int]$ms = 4000) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.ElapsedMilliseconds -lt $ms) { if (Test-Path $peer.Log) { return (Get-Content $peer.Log -Encoding UTF8) -join ' ; ' }; Start-Sleep -Milliseconds 150 }
    ''
}

# ---- P1: NoxPath -> eş (iki dosya birlikte); Ctrl/Shift/yok ----
foreach ($mode in @(@('plain', $false, $false), @('ctrl', $true, $false), @('shift', $false, $true))) {
    $tag = "p1_$($mode[0])"
    $d = New-Fixture $tag; 'bir' | Set-Content "$d\f1.txt"; 'iki' | Set-Content "$d\f2.txt"; 'uc' | Set-Content "$d\f3.txt"
    $n = Start-Nox $d "$script:Root\cfg_$tag"
    $peer = Start-Peer '' $tag
    try {
        $r1 = Wait-Rect $n 'row:f1.txt'; $r2 = Wait-Rect $n 'row:f2.txt'
        $c1 = Center $r1; $c2 = Center $r2
        [In]::Click($c1[0], $c1[1], $false); [In]::Click($c2[0], $c2[1], $true)
        $dc = Center @($peer.Dst[0], $peer.Dst[1], $peer.Dst[2], $peer.Dst[3])
        Start-Sleep -Milliseconds 400
        [In]::Drag($c1[0], $c1[1], $dc[0], $dc[1], $mode[1], $mode[2], 500)
        $log = Peer-Log $peer
        Check "P1[$($mode[0])] eş hedefi iki dosyayı aldı" ($log -match 'DROP' -and $log -match 'f1\.txt' -and $log -match 'f2\.txt' -and $log -match 'exist=True,True') $log
        Check "P1[$($mode[0])] f3.txt (seçili olmayan) gönderilmedi" ($log -notmatch 'f3.txt') $log
        Check "P1[$($mode[0])] kaynak dosyalar yerinde (NoxPath asla silmez)" ((Test-Path "$d\f1.txt") -and (Test-Path "$d\f2.txt") -and (Test-Path "$d\f3.txt"))
        Start-Sleep -Milliseconds 400
        $m = Get-Rects $n
        Check "P1[$($mode[0])] NoxPath donmadı, yanıt veriyor" ($n.Proc.Responding)
    } finally { Stop-Peer $peer; Stop-Nox $n }
}

# Not: eş uygulamanın .NET (yönetilen) veri nesnesi kaynak olarak işlemler arası dosya aktaramıyor (gerçek Gezgin'e de aktaramadı);
# bu yüzden NoxPath'e BIRAKMA testleri gerçek Gezgin ve ikinci bir NoxPath örneği kaynak alınarak yapılır (dnd_explorer.ps1, dnd_nox.ps1).

"SONUÇ geçen=$script:pass kalan=$script:fail"
