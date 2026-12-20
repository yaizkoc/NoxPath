# NoxPath -> GERÇEK tarayıcı (Microsoft Edge) sürükle-bırak: sayfa, bırakılan dosyaların adını/boyutunu/içeriğini yerel bir günlük sunucusuna bildirir.
# Yalnızca 127.0.0.1 üzerinde geçici bir sunucu ve geçici bir Edge profili kullanılır; Edge ayarlarına dokunulmaz.
. "$PSScriptRoot\lib.ps1"
$edge = @('C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe', 'C:\Program Files\Microsoft\Edge\Application\msedge.exe') | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $edge) { Skipped 'tarayıcı' 'Edge bulunamadı'; return }
$work = New-Fixture 'browser'; $srcDir = New-Fixture 'browser_src'
'Merhaba-tarayici' | Set-Content "$srcDir\rapor.txt"; 'ikinci' | Set-Content "$srcDir\notlar.txt"
$logf = "$work\server.log"; $port = 18000 + (Get-Random -Maximum 1000)
@"
import http.server, sys
class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        n = int(self.headers.get('Content-Length', 0)); b = self.rfile.read(n).decode('utf-8', 'replace')
        open(sys.argv[2], 'a', encoding='utf-8').write(b + '\n')
        self.send_response(200); self.send_header('Access-Control-Allow-Origin', '*'); self.end_headers()
    def do_OPTIONS(self):
        self.send_response(204); self.send_header('Access-Control-Allow-Origin', '*'); self.send_header('Access-Control-Allow-Headers', '*'); self.end_headers()
    def log_message(self, *a): pass
http.server.HTTPServer(('127.0.0.1', int(sys.argv[1])), H).serve_forever()
"@ | Set-Content "$work\srv.py" -Encoding UTF8
@"
<!doctype html><meta charset=utf-8><title>NoxPathDropTest</title>
<body style="margin:0;font:20px sans-serif;background:#223"><div id=z style="position:fixed;inset:0;color:#fff;padding:20px">Dosyaları buraya bırakın</div>
<script>
const z=document.getElementById('z');
addEventListener('dragover',e=>{e.preventDefault();});
addEventListener('drop',async e=>{e.preventDefault();const out=[];
 for(const f of e.dataTransfer.files){out.push({name:f.name,size:f.size,text:(await f.text()).trim()});}
 z.textContent='BIRAKILDI '+out.length;
 fetch('http://127.0.0.1:$port/',{method:'POST',mode:'no-cors',headers:{'Content-Type':'text/plain'},body:JSON.stringify({dropped:out})});});
</script>
"@ | Set-Content "$work\drop.html" -Encoding UTF8
$srv = Start-Process python -ArgumentList '-I', "`"$work\srv.py`"", "$port", "`"$logf`"" -PassThru -WindowStyle Hidden
$prof = "$work\profile"
$ep = $null; $nox = $null
try {
    Start-Sleep -Milliseconds 800
    $ep = Start-Process $edge -ArgumentList "--user-data-dir=`"$prof`"", '--no-first-run', '--no-default-browser-check', '--disable-extensions', "--app=file:///$($work -replace '\\','/')/drop.html", '--window-position=1020,40', '--window-size=880,700' -PassThru
    $hw = [IntPtr]::Zero
    for ($i = 0; $i -lt 100 -and $hw -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 200; $w = Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle -like '*NoxPathDropTest*' } | Select-Object -First 1; if ($w) { $hw = $w.MainWindowHandle } }
    if ($hw -eq [IntPtr]::Zero) { throw 'Edge penceresi bulunamadı' }
    [In]::SetWindowPos($hw, [IntPtr](-1), 1020, 40, 880, 700, 0x40) | Out-Null; Start-Sleep -Milliseconds 1200
    $r = New-Object In+RECT; [In]::GetWindowRect($hw, [ref]$r) | Out-Null
    $target = @([int](($r.L + $r.R) / 2), [int](($r.T + $r.B) / 2))
    $who = [In]::WhoIsAt($target[0], $target[1])
    if ($who -notlike 'msedge|*') { Skipped 'tarayıcı' "Edge penceresi hedef noktada önde değil ($who); başka bir uygulamaya girdi gönderilmedi"; return }
    $nox = Start-Nox $srcDir "$script:Root\cfg_browser" 0 0 1000 760
    $c1 = Center (Wait-Rect $nox 'row:notlar.txt'); $c2 = Center (Wait-Rect $nox 'row:rapor.txt')
    [In]::Click($c1[0], $c1[1], $false); [In]::Click($c2[0], $c2[1], $true)
    [In]::Click($target[0], $target[1], $false); Start-Sleep -Milliseconds 300   # tarayıcıyı etkinleştir
    [In]::Click($c1[0], $c1[1], $false); [In]::Click($c2[0], $c2[1], $true)
    [In]::Drag($c1[0], $c1[1], $target[0], $target[1], $false, $false, 700)
    $t = [Diagnostics.Stopwatch]::StartNew(); $got = ''
    while ($t.ElapsedMilliseconds -lt 8000 -and -not $got) { if (Test-Path $logf) { $got = (Get-Content $logf -Encoding UTF8 -Raw) }; Start-Sleep -Milliseconds 200 }
    Check 'tarayıcı bırakılan dosyaları aldı' ([bool]$got) 'sunucu günlüğü boş'
    Check 'tarayıcı: rapor.txt adı ve içeriği doğru' ($got -match 'rapor.txt' -and $got -match 'Merhaba-tarayici')
    Check 'tarayıcı: notlar.txt (ikinci dosya) da geldi' ($got -match 'notlar.txt' -and $got -match 'ikinci')
    Check 'tarayıcıya sürüklemede kaynak dosyalar yerinde (NoxPath silmez)' ((Test-Path "$srcDir\rapor.txt") -and (Test-Path "$srcDir\notlar.txt"))
    Check 'NoxPath yanıt veriyor' ($nox.Proc.Responding)
} finally {
    if ($nox) { Stop-Nox $nox }
    if ($ep) { Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like "*$work*" } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } }
    if ($srv) { Stop-Process -Id $srv.Id -Force -ErrorAction SilentlyContinue }
}
"SONUÇ geçen=$script:pass kalan=$script:fail"
