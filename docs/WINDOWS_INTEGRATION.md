# FastExplorer – Windows entegrasyonu tasarımı

**Durum: yalnızca tasarım. Bugün hiçbir kayıt defteri anahtarı, dosya ilişkisi veya sistem ayarı değiştirilmiyor.**

## İlkeler

1. **İsteğe bağlı:** Uygulama kendiliğinden hiçbir şey kurmaz. Entegrasyon yalnızca kullanıcı açıkça isterse yapılır.
2. **Yalnızca kullanıcı kapsamı:** Sadece `HKEY_CURRENT_USER\Software\Classes` altına yazılır. `HKLM` yok, yönetici yetkisi yok, UAC yok.
3. **Eklemeli ve geri alınabilir:** Mevcut hiçbir değerin üzerine yazılmaz. Üzerine yazılması gereken bir değer varsa önce yedeklenir.
4. **Dokunulmayanlar:** `explorer.exe`, görev çubuğu, masaüstü, `Winlogon\Shell`, Windows Defender, dosya ilişkilendirmelerinin `UserChoice` anahtarları.
5. **Önce önizleme:** Varsayılan davranış "kuru çalıştırma"dır; neyin yazılacağı listelenir, yazılmaz.

## Komut satırı arayüzü (planlanan)

```
fastexplorer --integration status      # mevcut durum, yazma yok
fastexplorer --integration plan        # yazılacak anahtarları listeler, yazma yok
fastexplorer --integration install     # onay ister, sonra uygular
fastexplorer --integration uninstall   # yalnızca kendi eklediklerini siler, yedeği geri yükler
```

`install` ve `uninstall` etkileşimli onay ister (`--yes` yoksa). Her ikisi de tekrar çalıştırılabilir (idempotent).

## Katman 1 – "FastExplorer'da aç" (önerilen, risksiz)

Klasörlere sağ tık menüsüne bir komut ekler. Explorer'ın varsayılanını değiştirmez.

| Anahtar | Değer |
|---|---|
| `HKCU\Software\Classes\Directory\shell\FastExplorer` | `(Default)` = `FastExplorer'da aç` |
| `…\FastExplorer\command` | `"<exe yolu>" "%1"` |
| `HKCU\Software\Classes\Directory\Background\shell\FastExplorer\command` | `"<exe yolu>" "%V"` |
| `HKCU\Software\Classes\Drive\shell\FastExplorer\command` | `"<exe yolu>" "%1"` |

Windows 11'de bu girdiler yeni (kısa) menüde değil, "Daha fazla seçenek göster" (klasik) menüsünde görünür.
Uygulama bu çağrıları zaten işler: `main.rs` komut satırından klasör veya dosya yolu alır ve tırnak kalıntılarını temizler.

## Katman 2 – Klasörler için varsayılan eylem (isteğe bağlı, ayrıca onaylanır)

`HKCU\Software\Classes\Directory\shell` anahtarının `(Default)` değeri `FastExplorer` yapılır.
Bu, klasörleri **kabuk üzerinden açan üçüncü taraf uygulamaların** (ör. "klasörü aç" düğmeleri) FastExplorer'ı kullanmasını sağlar.

Bilinen sınırlar (kullanıcıya kurulumdan önce gösterilir):
- `Win+E` ve Explorer'ın kendi gezinmesi değişmez. Windows 11 bunu ayarla değiştirmeye izin vermez ve bunu zorlayan yöntemler (kabuk değiştirme, `explorer.exe` yamalama) bu proje için kapsam dışıdır.
- Önceki `(Default)` değeri (genellikle yok) `%APPDATA%\FastExplorer\integration-backup.json` dosyasına yazılır; `uninstall` bunu geri yükler.

## Geri alma güvencesi

- Kurulum, yazdığı her anahtarı ve önceki değerleri yedek dosyasına **yazmadan önce** kaydeder.
- `uninstall` yalnızca yedek dosyasında kayıtlı anahtarları siler. Yedek yoksa hiçbir şey silmez ve bunu söyler.
- Kurulumdan sonra değerler geri okunup doğrulanır; uyuşmazlıkta işlem geri alınır.
- Silinen tek şey, FastExplorer'ın kendi eklediği anahtarlardır.

## Uygulanırken test planı

- Kayıt defteri erişimi bir arayüz (trait) arkasında; testler gerçek kayıt defterine değil bellek içi sahte uygulamaya yazar.
- Elle test: sanal makinede veya yedek alınmış kullanıcı profilinde `plan` → `install` → `status` → `uninstall` → `status`.
- Güvenlik denetimi: `reg query` ile yalnızca `HKCU\Software\Classes\...\FastExplorer` altındaki anahtarların oluştuğu ve kaldırıldığı doğrulanır.

## Bu aşamada bilerek yapılmayanlar

Kayıt defteri yazan kod henüz yok. Kayıt defteri için ek bağımlılık eklenmedi. Entegrasyon istenirse ayrı bir sürümde, yukarıdaki arayüzle ve testleriyle eklenir.
