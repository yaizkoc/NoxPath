# NoxPath <-> GERÇEK Windows Gezgini arasında sürükle-bırak (gerçek fare girdisi, UI Automation ile öğe konumu). Yalnızca geçici klasörler.
. "$PSScriptRoot\lib.ps1"
$env:FE_DND_LOG = "$script:Root\dnd_explorer.log"; Remove-Item $env:FE_DND_LOG -ErrorAction SilentlyContinue

function Explorer-To-Nox([string]$tag, [bool]$ctrl, [bool]$shift, [string]$expect, [string[]]$names) {
    $d = New-Fixture $tag; 'mevcut' | Set-Content "$d\zz.txt"
    $ext = New-Fixture "${tag}_ext"; foreach ($n in $names) { "ICERIK-$n" | Set-Content "$ext\$n" }
    $nox = Start-Nox $d "$script:Root\cfg_$tag" 0 0 1000 760
    $ex = Open-Explorer $ext 1020 40 880 500
    try {
        $first = Get-ExplorerItem $ex ($names[0] -replace '\..*$', '')
        [In]::Click($first[0], $first[1], $false)
        if ($names.Count -gt 1) { $second = Get-ExplorerItem $ex ($names[1] -replace '\..*$', ''); [In]::Click($second[0], $second[1], $true) }
        $rl = Wait-Rect $nox 'listarea'; $lc = Center @($rl[0], ($rl[1] + 200), $rl[2], $rl[3])
        [In]::Drag($first[0], $first[1], $lc[0], $lc[1], $ctrl, $shift, 700)
        Check "$tag ilk dosya NoxPath klasörüne geldi" (Wait-Path "$d\$($names[0])" $true 6000)
        foreach ($n in $names) { Check "$tag $n geldi ve içeriği doğru" ((Get-Content "$d\$n" -ErrorAction SilentlyContinue) -eq "ICERIK-$n") }
        foreach ($n in $names) {
            if ($expect -eq 'move') { Check "$tag taşıma: $n kaynakta kalmadı" (-not (Test-Path "$ext\$n")) } else { Check "$tag kopya: $n kaynakta duruyor" (Test-Path "$ext\$n") }
        }
        Check "$tag mevcut dosya dokunulmadı" ((Get-Content "$d\zz.txt") -eq 'mevcut')
    } finally { Close-Explorer $ex; Stop-Nox $nox }
}
Explorer-To-Nox 'x1_plain' $false $false 'move' @('exA.txt')
Explorer-To-Nox 'x1_ctrl' $true $false 'copy' @('exA.txt')
Explorer-To-Nox 'x1_shift' $false $true 'move' @('exA.txt')
Explorer-To-Nox 'x1_multi' $false $false 'move' @('exA.txt', 'exB.txt')

# --- Gezgin -> NoxPath, ad çakışması: sessiz üzerine yazma olmamalı ---
foreach ($choice in @('Her ikisini de tut', 'İptal')) {
    $tag = if ($choice -eq 'İptal') { 'x2_cancel' } else { 'x2_keep' }
    $d = New-Fixture $tag; 'ESKI' | Set-Content "$d\c.txt"
    $ext = New-Fixture "${tag}_ext"; 'YENI' | Set-Content "$ext\c.txt"
    $nox = Start-Nox $d "$script:Root\cfg_$tag" 0 0 1000 760; $ex = Open-Explorer $ext 1020 40 880 500
    try {
        $it = Get-ExplorerItem $ex 'c'; [In]::Click($it[0], $it[1], $false)
        $rl = Wait-Rect $nox 'listarea'; $lc = Center @($rl[0], ($rl[1] + 200), $rl[2], $rl[3])
        [In]::Drag($it[0], $it[1], $lc[0], $lc[1], $false, $false, 600)
        $btn = Wait-Rect $nox "dlg:$choice" 6000
        Check "$tag çakışma penceresi açıldı (sessiz üzerine yazma yok)" $true
        Check "$tag pencere açıkken hedef dosya aynı" ((Get-Content "$d\c.txt") -eq 'ESKI')
        $b = Center $btn; [In]::Click($b[0], $b[1], $false); Start-Sleep -Milliseconds 900
        Check "$tag özgün c.txt değişmedi" ((Get-Content "$d\c.txt") -eq 'ESKI')
        if ($choice -eq 'İptal') { Check "$tag iptal: kaynak yerinde, fazladan dosya yok" ((Test-Path "$ext\c.txt") -and (Get-ChildItem $d).Count -eq 1) }
        else { Check "$tag iki kopya: c (2).txt yeni içerikle" ((Wait-Path "$d\c (2).txt" $true 6000) -and ((Get-Content "$d\c (2).txt") -eq 'YENI')) }
    } finally { Close-Explorer $ex; Stop-Nox $nox }
}

# --- NoxPath -> Gezgin (boş alan = o klasör); Ctrl = kopyala, Shift = taşı, yok = aynı sürücüde taşı ---
foreach ($m in @(@('plain', $false, $false, 'move'), @('ctrl', $true, $false, 'copy'), @('shift', $false, $true, 'move'))) {
    $tag = "x3_$($m[0])"
    $d = New-Fixture $tag; 'bir' | Set-Content "$d\f1.txt"; 'iki' | Set-Content "$d\f2.txt"; 'uc' | Set-Content "$d\f3.txt"
    $dst = New-Fixture "${tag}_dst"; 'mevcut' | Set-Content "$dst\zz.txt"
    $nox = Start-Nox $d "$script:Root\cfg_$tag" 0 0 1000 760; $ex = Open-Explorer $dst 1020 40 880 500
    try {
        $r1 = Wait-Rect $nox 'row:f1.txt'; $r2 = Wait-Rect $nox 'row:f2.txt'; $c1 = Center $r1; $c2 = Center $r2
        [In]::Click($c1[0], $c1[1], $false); [In]::Click($c2[0], $c2[1], $true)
        $bl = Get-ExplorerBlank $ex
        [In]::Click($bl[0], $bl[1] - 200, $false)   # Gezgini etkinleştir (boş tık)
        [In]::Click($c1[0], $c1[1], $false); [In]::Click($c2[0], $c2[1], $true)
        [In]::Drag($c1[0], $c1[1], $bl[0], $bl[1], $m[1], $m[2], 800)
        Check "$tag Gezgin iki dosyayı da aldı" ((Wait-Path "$dst\f1.txt" $true 8000) -and (Wait-Path "$dst\f2.txt" $true 8000))
        Check "$tag içerik doğru" ((Get-Content "$dst\f1.txt" -ErrorAction SilentlyContinue) -eq 'bir')
        Check "$tag seçili olmayan f3.txt gitmedi" (-not (Test-Path "$dst\f3.txt") -and (Test-Path "$d\f3.txt"))
        Start-Sleep -Milliseconds 800
        if ($m[3] -eq 'move') { Check "$tag taşıma: kaynaktan kalktı" (-not (Test-Path "$d\f1.txt") -and -not (Test-Path "$d\f2.txt")) }
        else { Check "$tag kopya: kaynakta duruyor" ((Test-Path "$d\f1.txt") -and (Test-Path "$d\f2.txt")) }
        Check "$tag mevcut dosya dokunulmadı" ((Get-Content "$dst\zz.txt") -eq 'mevcut')
        Check "$tag NoxPath yanıt veriyor" ($nox.Proc.Responding)
    } finally { Close-Explorer $ex; Stop-Nox $nox }
}
"SONUÇ geçen=$script:pass kalan=$script:fail"
"OLE günlüğü: " + ((Get-Content $env:FE_DND_LOG -ErrorAction SilentlyContinue | Where-Object { $_ -notlike 'over*' -and $_ -notlike 'install*' -and $_ -notlike 'qi*' }) -join ' | ')
