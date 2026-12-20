# Eski FastExplorer kaydını yalnızca test kökünde (HKCU\Software\NoxPathTest) oluşturur, taşıma akışını çalıştırır, sonucu doğrular ve temizler.
$ErrorActionPreference = 'Continue'
$t = 'HKCU\Software\NoxPathTest'
$exe = 'C:\eski\FastExplorer.exe'
if (Test-Path "Registry::$t") { Remove-Item "Registry::$t" -Recurse -Force }
reg add "$t\LegacyIntegration" /v Directory /d open /f | Out-Null
foreach ($c in 'Directory', 'Drive') {
    reg add "$t\LegacyClasses\$c\shell" /ve /d FastExplorer /f | Out-Null
    reg add "$t\LegacyClasses\$c\shell\FastExplorer\command" /ve /d "`"$exe`" `"%1`"" /f | Out-Null
}
reg add "$t\LegacyClasses\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\FastExplorer\command" /ve /d "`"$exe`" --computer" /f | Out-Null
$out = & "$PSScriptRoot\run.ps1" -Script "$PSScriptRoot\integ_migrate.txt" | Select-String -Pattern 'SUMMARY|FAIL' | ForEach-Object { $_.Line }
$out
$fail = 0
function Check($name, $ok) { if ($ok) { "PASS $name" } else { "FAIL $name"; $script:fail++ } }
Check 'eski yedek silindi' (-not (Test-Path 'HKCU:\Software\NoxPathTest\LegacyIntegration'))
Check 'eski Directory fiili silindi' (-not (Test-Path 'HKCU:\Software\NoxPathTest\LegacyClasses\Directory\shell\FastExplorer'))
Check 'eski Directory varsayılanı geri yüklendi (open)' ((Get-ItemProperty 'HKCU:\Software\NoxPathTest\LegacyClasses\Directory\shell').'(default)' -eq 'open')
Check 'eski Drive varsayılanı silindi' ($null -eq (Get-ItemProperty 'HKCU:\Software\NoxPathTest\LegacyClasses\Drive\shell' -ErrorAction SilentlyContinue).'(default)')
Check 'yeni NoxPath fiili yazıldı' (Test-Path 'HKCU:\Software\NoxPathTest\Classes\Directory\shell\NoxPath\command')
Check 'yeni yedek yazıldı' (Test-Path 'HKCU:\Software\NoxPathTest\Integration')
if (Test-Path "Registry::$t") { Remove-Item "Registry::$t" -Recurse -Force }
"integ_migrate toplam hata: $fail"
