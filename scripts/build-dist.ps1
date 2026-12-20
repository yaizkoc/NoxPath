# FastExplorer dağıtım derlemesi: statik CRT, kişisel yol bilgisi içermeyen (path-remap) exe'ler, SHA-256 özeti.
# Çıktı: dist\FastExplorer-Portable.exe, dist\FastExplorer-Setup.exe, dist\SHA256SUMS.txt
# Gerekenler: Rust (MSVC araç zinciri) ve Windows SDK (rc.exe). Çalıştırma: powershell -File scripts\build-dist.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
# Derleyici yollarının exe'ye sızmaması için kullanıcı profili ve depo yolu sabit öneklere çevrilir.
$env:RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$root=. --remap-path-prefix=$env:USERPROFILE=~"
New-Item -ItemType Directory -Force dist | Out-Null
cargo build --release --locked
Copy-Item target\release\fastexplorer.exe dist\FastExplorer-Portable.exe -Force
Push-Location installer
cargo build --release --locked
Pop-Location
Copy-Item installer\target\release\fastexplorer-setup.exe dist\FastExplorer-Setup.exe -Force
Remove-Item Env:RUSTFLAGS
Push-Location dist
$lines = foreach ($f in 'FastExplorer-Setup.exe', 'FastExplorer-Portable.exe') { "{0}  {1}" -f (Get-FileHash $f -Algorithm SHA256).Hash.ToLower(), $f }
[IO.File]::WriteAllLines("$PWD\SHA256SUMS.txt", $lines)
Pop-Location
Get-Content dist\SHA256SUMS.txt
