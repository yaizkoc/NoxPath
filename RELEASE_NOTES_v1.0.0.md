# FastExplorer v1.0.0 — Release notes / Sürüm notları

## Downloads and SHA-256 / İndirmeler ve SHA-256

| File | Size (bytes) | SHA-256 |
|---|---|---|
| FastExplorer-Setup.exe | 8053760 | `b5f70cfc02402554305da6f33ed6dad074b018f014e55b4570f773055e9529a7` |
| FastExplorer-Portable.exe | 7689728 | `ce8f39e41d92725e454982a95193702ab4eea17513c17655a9957fe540502a09` |

Verify / Doğrulama: `Get-FileHash .\FastExplorer-Setup.exe -Algorithm SHA256`

## Important notices / Önemli uyarılar

- **Not digitally signed.** The executables carry no Authenticode signature; Windows SmartScreen may show an "unknown publisher" warning. Check the SHA-256 values above before running.
  **Dijital imza yoktur.** Dosyalarda Authenticode imzası bulunmaz; SmartScreen "bilinmeyen yayıncı" uyarısı gösterebilir. Çalıştırmadan önce yukarıdaki SHA-256 değerlerini doğrulayın.
- **Windows 10 compatibility is NOT verified.** The app was built and tested only on Windows 11 x64. Windows 10 22H2 is a design target (translucency is disabled there by code), but it has not been run on that system.
  **Windows 10 uyumluluğu doğrulanmamıştır.** Uygulama yalnızca Windows 11 x64'te derlendi ve denendi. Windows 10 22H2 hedeflenmiştir (yarı saydamlık orada kodla kapatılır) ancak o sistemde çalıştırılmamıştır.
- AMD / Intel / NVIDIA graphics behavior is unverified; an OpenGL 2.0+ driver is required.
  AMD / Intel / NVIDIA davranışı doğrulanmamıştır; OpenGL 2.0+ sürücüsü gerekir.

## Highlights / Öne çıkanlar

See [CHANGELOG.md](CHANGELOG.md). Default folder manager integration is optional, off by default and reversible. / Ayrıntılar için [CHANGELOG.md](CHANGELOG.md). Varsayılan klasör yöneticisi entegrasyonu isteğe bağlıdır, varsayılan olarak kapalıdır ve geri alınabilir.
