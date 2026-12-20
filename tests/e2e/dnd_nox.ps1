# NoxPath içi sürükle-bırak: GERÇEK fare girdisiyle (winit/OS yolundan geçer). Klasör, çoklu seçim, Ctrl/Shift, Esc iptali,
# erişim engeli, sekmeler arası, çift panel, farklı sürücü harfi (subst) ve iki NoxPath örneği arası. Yalnızca geçici klasörler.
. "$PSScriptRoot\lib.ps1"
$env:FE_DND_LOG = "$script:Root\dnd_nox.log"; Remove-Item $env:FE_DND_LOG -ErrorAction SilentlyContinue
function New-Files($d, [string[]]$names) { foreach ($n in $names) { "ICERIK-$n" | Set-Content "$d\$n" } }
function Select-Rows($nox, [string[]]$names) {
    $first = $true
    foreach ($n in $names) { $c = Center (Wait-Rect $nox "row:$n"); [In]::Click($c[0], $c[1], (-not $first)); $first = $false }
}

# ===== 1) klasöre bırak: tek dosya, çoklu, Ctrl kopya, Shift taşı =====
foreach ($m in @(@('plain', $false, $false, 'move'), @('ctrl', $true, $false, 'copy'), @('shift', $false, $true, 'move'))) {
    $tag = "i1_$($m[0])"; $d = New-Fixture $tag; New-Item -ItemType Directory "$d\Hedef" | Out-Null; New-Files $d @('a.txt', 'b.txt', 'c.txt')
    $nox = Start-Nox $d "$script:Root\cfg_$tag"
    try {
        Select-Rows $nox @('a.txt', 'b.txt')
        $from = Center (Wait-Rect $nox 'row:a.txt'); $to = Center (Wait-Rect $nox 'row:Hedef')
        [In]::Drag($from[0], $from[1], $to[0], $to[1], $m[1], $m[2], 500)
        Check "$tag iki dosya birlikte Hedef'e gitti" ((Wait-Path "$d\Hedef\a.txt" $true 6000) -and (Test-Path "$d\Hedef\b.txt"))
        Check "$tag içerik doğru" ((Get-Content "$d\Hedef\a.txt" -ErrorAction SilentlyContinue) -eq 'ICERIK-a.txt')
        Check "$tag seçili olmayan c.txt yerinde" (Test-Path "$d\c.txt")
        Start-Sleep -Milliseconds 500
        if ($m[3] -eq 'move') { Check "$tag taşıma: kaynak kalmadı" (-not (Test-Path "$d\a.txt") -and -not (Test-Path "$d\b.txt")) } else { Check "$tag kopya: kaynak yerinde" ((Test-Path "$d\a.txt") -and (Test-Path "$d\b.txt")) }
    } finally { Stop-Nox $nox }
}

# ===== 2) Esc iptali, kendi üzerine/altına bırakma reddi, erişim engeli =====
$d = New-Fixture 'i2'; New-Item -ItemType Directory "$d\Hedef", "$d\Ust", "$d\Ust\Alt", "$d\Kilitli" | Out-Null; New-Files $d @('a.txt', 'b.txt')
$nox = Start-Nox $d "$script:Root\cfg_i2"
try {
    $from = Center (Wait-Rect $nox 'row:a.txt'); $to = Center (Wait-Rect $nox 'row:Hedef')
    [In]::Click($from[0], $from[1], $false)
    [In]::DragEsc($from[0], $from[1], $to[0], $to[1])
    Check 'i2 Esc ile iptal: dosya yerinde, hedefe gitmedi' ((Test-Path "$d\a.txt") -and -not (Test-Path "$d\Hedef\a.txt"))
    # klasörü kendi içine / kendi üzerine bırak
    $up = Center (Wait-Rect $nox 'row:Ust'); $he = Center (Wait-Rect $nox 'row:Hedef')
    [In]::Click($up[0], $up[1], $false)
    [In]::Drag($up[0], $up[1], $up[0], $up[1] + 1, $false, $false, 300)
    Check 'i2 klasör kendi üzerine bırakılınca bir şey olmadı' ((Test-Path "$d\Ust\Alt") -and -not (Test-Path "$d\Ust\Ust"))
    # erişim engeli: Kilitli klasörüne yazmayı reddet
    $u = "$env:USERDOMAIN\$env:USERNAME"
    & icacls "$d\Kilitli" /deny "${u}:(WD,AD)" | Out-Null
    $ki = Center (Wait-Rect $nox 'row:Kilitli'); $b = Center (Wait-Rect $nox 'row:b.txt')
    [In]::Click($b[0], $b[1], $false)
    [In]::Drag($b[0], $b[1], $ki[0], $ki[1], $false, $false, 500)
    Start-Sleep -Milliseconds 1500
    Check 'i2 erişim engeli: kaynak b.txt korundu' ((Get-Content "$d\b.txt" -ErrorAction SilentlyContinue) -eq 'ICERIK-b.txt')
    Check 'i2 erişim engeli: kilitli klasöre dosya yazılmadı' ((Get-ChildItem "$d\Kilitli" -Force).Count -eq 0)
    Check 'i2 erişim engeli sonrası NoxPath yanıt veriyor' ($nox.Proc.Responding)
} finally { & icacls "$d\Kilitli" /remove:d "$env:USERDOMAIN\$env:USERNAME" | Out-Null; Stop-Nox $nox }

# ===== 3) sekmeler arası: sekme başlığına bırak ve üzerinde bekleyerek sekmeyi aç =====
foreach ($mode in @('drop_on_tab', 'hover_switch')) {
    $tag = "i3_$mode"; $d = New-Fixture $tag; New-Item -ItemType Directory "$d\Hedef" | Out-Null; New-Files $d @('a.txt', 'b.txt')
    $nox = Start-Nox $d "$script:Root\cfg_$tag"
    try {
        $plus = Center (Wait-Rect $nox 'Yeni sekme (Ctrl+T)'); [In]::Click($plus[0], $plus[1], $false); Start-Sleep -Milliseconds 600
        $he = Center (Wait-Rect $nox 'row:Hedef'); [In]::Click($he[0], $he[1], $false)
        $dc = New-Object In+POINT   # çift tık ile Hedef'e gir (ikinci sekme)
        [Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep -Milliseconds 900
        $t = Get-Rects $nox
        $tabs = @($t.Keys | Where-Object { $_ -like 'tab:*' } | Sort-Object { $t[$_][0] })
        Check "$tag iki sekme açıldı" ($tabs.Count -eq 2) ($tabs -join ',')
        $tab1 = Center $t[$tabs[0]]; $tab2 = Center $t[$tabs[1]]
        [In]::Click($tab1[0], $tab1[1], $false); Start-Sleep -Milliseconds 700   # ilk sekmeye dön (a.txt, b.txt görünür)
        Select-Rows $nox @('a.txt', 'b.txt')
        $from = Center (Wait-Rect $nox 'row:a.txt')
        if ($mode -eq 'drop_on_tab') {
            [In]::Drag($from[0], $from[1], $tab2[0], $tab2[1], $false, $false, 250)
        } else {
            $lst = Center (Wait-Rect $nox 'listarea')
            [In]::DragVia($from[0], $from[1], $tab2[0], $tab2[1], 900, $lst[0], $lst[1] + 150)
        }
        Check "$tag dosyalar ikinci sekmenin klasörüne (Hedef) taşındı" ((Wait-Path "$d\Hedef\a.txt" $true 6000) -and (Test-Path "$d\Hedef\b.txt"))
        Check "$tag içerik doğru, kaynak kalmadı" (((Get-Content "$d\Hedef\a.txt") -eq 'ICERIK-a.txt') -and -not (Test-Path "$d\a.txt"))
    } finally { Stop-Nox $nox }
}

# ===== 4) çift panel: sol -> sağ pencere; farklı sürücü harfi (subst) varsayılan kopyala =====
$letter = (90..68 | ForEach-Object { [char]$_ } | Where-Object { -not (Test-Path "${_}:\") } | Select-Object -First 1)
foreach ($m in @(@('same', $false, $false, 'move', $false), @('ctrl', $true, $false, 'copy', $false), @('shift', $false, $true, 'move', $false), @('otherdrive', $false, $false, 'copy', $true), @('otherdrive_shift', $false, $true, 'move', $true))) {
    $tag = "i4_$($m[0])"; $d = New-Fixture $tag; New-Item -ItemType Directory "$d\sag" | Out-Null; New-Files $d @('a.txt', 'b.txt')
    $dstPath = if ($m[4]) { & subst "${letter}:" "$d\sag" | Out-Null; "${letter}:\" } else { "$d\sag" }
    $nox = Start-Nox $d "$script:Root\cfg_$tag" 0 0 1400 760
    try {
        $dual = Center (Wait-Rect $nox 'Çift panel'); [In]::Click($dual[0], $dual[1], $false); Start-Sleep -Milliseconds 900
        $lst = Wait-Rect $nox 'listarea'
        # sağ panelin boş alanına tıkla, adres çubuğuna hedef yolu yaz
        $scr = (Get-Rects $nox)['_screen']
        $rx = [int]($lst[2] + 250); $ry = [int]($lst[1] + 300)
        [In]::Click($rx, $ry, $false); Start-Sleep -Milliseconds 300
        [Windows.Forms.SendKeys]::SendWait('^l'); Start-Sleep -Milliseconds 300
        [Windows.Forms.SendKeys]::SendWait(($dstPath -replace '([+^%~(){}\[\]])', '{$1}') + '{ENTER}'); Start-Sleep -Milliseconds 1200
        Select-Rows $nox @('a.txt', 'b.txt')
        $from = Center (Wait-Rect $nox 'row:a.txt')
        [In]::Drag($from[0], $from[1], $rx, $ry, $m[1], $m[2], 600)
        Check "$tag iki dosya sağ panelin klasörüne geldi" ((Wait-Path "$d\sag\a.txt" $true 8000) -and (Test-Path "$d\sag\b.txt"))
        Check "$tag içerik doğru" ((Get-Content "$d\sag\a.txt" -ErrorAction SilentlyContinue) -eq 'ICERIK-a.txt')
        Start-Sleep -Milliseconds 1000
        if ($m[3] -eq 'move') { Check "$tag taşıma: kaynak kalmadı" (-not (Test-Path "$d\a.txt") -and -not (Test-Path "$d\b.txt")) } else { Check "$tag kopya: kaynak yerinde" ((Test-Path "$d\a.txt") -and (Test-Path "$d\b.txt")) }
    } finally { Stop-Nox $nox; if ($m[4]) { & subst "${letter}:" /d | Out-Null } }
}

# ===== 5) iki NoxPath örneği arası (OLE yolu): B -> A =====
foreach ($m in @(@('plain', $false, $false, 'move'), @('ctrl', $true, $false, 'copy'), @('shift', $false, $true, 'move'))) {
    $tag = "i5_$($m[0])"; $dA = New-Fixture "${tag}_a"; 'mevcut' | Set-Content "$dA\zz.txt"; $dB = New-Fixture "${tag}_b"; New-Files $dB @('b1.txt', 'b2.txt')
    $a = Start-Nox $dA "$script:Root\cfg_${tag}_a" 0 0 900 760; $b = Start-Nox $dB "$script:Root\cfg_${tag}_b" 920 0 900 760
    try {
        Select-Rows $b @('b1.txt', 'b2.txt'); $c1 = Center (Wait-Rect $b 'row:b1.txt')
        $ra = Wait-Rect $a 'listarea'; $lc = Center @($ra[0], ($ra[1] + 200), $ra[2], $ra[3])
        [In]::Drag($c1[0], $c1[1], $lc[0], $lc[1], $m[1], $m[2], 600)
        Check "$tag iki dosya diğer örneğe geldi" ((Wait-Path "$dA\b1.txt" $true 8000) -and (Test-Path "$dA\b2.txt"))
        Start-Sleep -Milliseconds 800
        if ($m[3] -eq 'move') { Check "$tag taşıma: kaynak örnekte kalmadı" (-not (Test-Path "$dB\b1.txt")) } else { Check "$tag kopya: kaynak yerinde" ((Test-Path "$dB\b1.txt") -and (Test-Path "$dB\b2.txt")) }
        Check "$tag mevcut dosya dokunulmadı" ((Get-Content "$dA\zz.txt") -eq 'mevcut')
    } finally { Stop-Nox $a; Stop-Nox $b }
}
"SONUÇ geçen=$script:pass kalan=$script:fail"
