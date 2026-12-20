# NoxPath

Türkçe · [English](README.md)

Windows için Rust ile yazılmış, GPU hızlandırmalı, özgün ve hızlı bir dosya yöneticisi. Electron veya WebView kullanmaz: arayüz [egui](https://github.com/emilk/egui) ile OpenGL (glow) üzerinde çizilir; sanallaştırılmış listeler ve arka plan sıralaması sayesinde büyük klasörler akıcı kalır.

> **Durum: v1.0.0-beta.1 (ön sürüm).** İkili dosyalar **dijital olarak imzalı değildir** ve **Windows 10 uyumluluğu doğrulanmamıştır** ([Bilinen sınırlamalar](#bilinen-sınırlamalar)).

## Özellikler

- Sekmeler, isteğe bağlı çift panel; Ayrıntılar / Liste / Simgeler görünümleri ve küçük resimler.
- Birleşik gezinme çubuğu: geri / ileri / yukarı, tıklanabilir yol, adres düzenleme ve klasör süzgeci.
- Hızlı erişim klasörleri, favoriler, sürücüler (boş alanla) ve genişleyen ağaçlı kenar çubuğu.
- Seçili öğe için önizleme ve ayrıntı paneli.
- Windows panosuyla uyum: dosyaları Gezgin ve diğer uygulamalarla kopyala, kes, yapıştır.
- Sürükle-bırak (Windows OLE): klasörler, sekmeler ve paneller arasında; Windows Gezgini ve tarayıcı gibi diğer uygulamalarla iki yönlü. Varsayılan: aynı sürücüde taşı, başka sürücüye kopyala; **Ctrl** kopyalar, **Shift** taşır. Hedefler vurgulanır, imleç kopyala / taşı / bırakılamaz durumunu gösterir. Ad çakışmasında her zaman sorulur; sessiz üzerine yazma yoktur, başarısız taşımada kaynak olduğu gibi kalır. NoxPath başka uygulamaya sürükledikten sonra özgün dosyaları asla silmez.
- Boş alana sağ tık: **Yeni > Klasör / Metin belgesi** (var olan dosyanın üzerine yazmaz; numaralı yeni ad seçilir).
- Doğrulamalı kopyalama / taşıma motoru: ilerleme, hız ve kalan süre, duraklat / iptal, çakışma çözümü, boş alan ön kontrolü ve kesin geri alma.
- **Silme yalnızca Geri Dönüşüm Kutusu üzerinden.** Kalıcı silme özelliği yoktur; kutuya gönderme garanti edilemiyorsa silme reddedilir.
- Koyu, açık ve sistem temaları; isteğe bağlı yarı saydam pencere zemini (yalnızca Windows 11).
- İsteğe bağlı, geri alınabilir "varsayılan klasör yöneticisi" entegrasyonu (aşağıda).

## Kurulum

Sürüm sayfasından indirin ve `SHA256SUMS.txt` içindeki SHA-256 değerlerini doğrulayın:

```powershell
Get-FileHash .\NoxPath-Setup.exe -Algorithm SHA256
```

- **NoxPath-Setup.exe**: kullanıcı kapsamlı kurulum programı (yönetici izni gerekmez). `%LOCALAPPDATA%\Programs\NoxPath` klasörüne kurar, Başlat menüsü kısayolu ve *Ayarlar → Uygulamalar* kaydı ekler. Kurulum arayüzü Türkçedir.
- **NoxPath-Portable.exe**: aynı uygulama tek dosya olarak; her yerden çalışır. Ayarlar yine `%APPDATA%\NoxPath` altında saklanır.

Visual C++ Redistributable gerekmez (C çalışma zamanı statik bağlıdır). OpenGL destekli bir ekran kartı sürücüsü gerekir.

## Varsayılan klasör yöneticisi entegrasyonu (isteğe bağlı)

Varsayılan olarak kapalıdır. *Ayarlar → WINDOWS → Varsayılan klasör yöneticisi* onay ister, ardından yalnızca geçerli kullanıcı için (`HKEY_CURRENT_USER`) klasörler, sürücüler ve *Bu Bilgisayar* için "NoxPath ile aç" fiilini ekler ve `Directory` ile `Drive` için varsayılan fiil yapar. Dosya türü ilişkilerine, `explorer.exe`'ye, Windows Defender'a ve `HKLM`'ye dokunulmaz. Anahtarı kapatmak (veya kaldırmak) önceki durumu geri yükler. `Win+E` ve Gezgin'in kendi pencereleri Gezgin'de kalır. Ayrıntı: [docs/WINDOWS_INTEGRATION.md](docs/WINDOWS_INTEGRATION.md).

## FastExplorer'dan geçiş

NoxPath, FastExplorer'ın yeni adıdır. İlk açılışta `%APPDATA%\FastExplorer` içindeki `settings.txt` ve `favorites.txt` dosyalarını `%APPDATA%\NoxPath` klasörüne kopyalar (eski klasöre dokunulmaz, hiçbir dosyanın üzerine yazılmaz). Eski "varsayılan klasör yöneticisi" entegrasyonu bulunursa NoxPath size sorar: **Taşı** (eski kayıt geri alınır, ardından NoxPath etkinleştirilir), **Eski kaydı geri al** (yalnızca eski kayıt kaldırılır) veya **Sonra**. Kurulum programı mevcut bir FastExplorer kurulumuna asla dokunmaz; istediğiniz zaman *Ayarlar → Uygulamalar*'dan kaldırabilirsiniz.

## Kaynaktan derleme

Gereksinimler: Windows x64, Rust (MSVC araç zinciri), Windows SDK (`rc.exe` için).

```powershell
cargo build --release          # uygulama: target\release\noxpath.exe
powershell -File scripts\build-dist.ps1   # dist\ Setup + Portable + SHA256SUMS.txt
```

## Testler

```powershell
cargo test --release           # birim testleri + kaynak denetimi (güvenlik) testleri
cargo build --release --features testkit --target-dir target/testkit
powershell -File tests\ui\run.ps1 -Script tests\ui\buttons.txt   # arayüz betikleri: buttons, ops, misc, integ, big
```

`testkit` özelliği (arayüz olay enjeksiyonu) yalnızca özel test derlemelerinde bulunur; normal sürümde enjeksiyon kodu yoktur ve bunu bir kaynak denetim testi zorunlu kılar.

## Bilinen sınırlamalar

- İkili dosyalar imzasızdır: Windows SmartScreen "bilinmeyen yayıncı" uyarısı verebilir.
- Sürükle-bırak; gerçek fare girdisiyle Windows Gezgini, ikinci bir NoxPath örneği ve Microsoft Edge ile, tek fiziksel diskte (C:) denendi; sürücü harfi farkı `subst` ile taklit edildi. Diğer tarayıcılar, ikinci fiziksel disk ve .NET WinForms ile yazılmış sürükleme kaynakları test edilmedi.
- Yalnızca Windows 11 x64'te geliştirildi ve test edildi. **Windows 10 22H2 hedeflenmiştir ancak test edilmemiştir.**
- OpenGL 2.0+ sürücüsü gerekir; pencere oluşturulamazsa hata kutusu gösterilir.
- Tek bir ekran kartı üreticisiyle denenmiştir; AMD / Intel / NVIDIA davranışı doğrulanmamıştır.

## Lisans

[MIT](LICENSE). Üçüncü taraf bileşenler: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md). Güvenlik politikası: [SECURITY.md](SECURITY.md). Değişiklikler: [CHANGELOG.md](CHANGELOG.md).
