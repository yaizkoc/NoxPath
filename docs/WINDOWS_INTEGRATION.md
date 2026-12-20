# FastExplorer – Windows entegrasyonu

**Durum: uygulandı, isteğe bağlı ve varsayılan olarak KAPALI.** Uygulama kendiliğinden hiçbir kayıt defteri değeri yazmaz. Entegrasyon yalnızca kullanıcı Ayarlar > WINDOWS > "Varsayılan klasör yöneticisi" anahtarını açar ve açılan onay penceresinde "Etkinleştir"i seçerse yapılır.

## Ne yapar

Yalnızca `HKEY_CURRENT_USER\Software\Classes` altına yazılır (yönetici izni ve UAC gerekmez; Windows 10 ve Windows 11'de aynı anahtarlar geçerlidir). Yazılanlar:

| Anahtar | Değer |
|---|---|
| `…\Directory\shell\FastExplorer` | `(Default)` = `FastExplorer ile aç`, `Icon` = exe |
| `…\Directory\shell\FastExplorer\command` | `"<exe>" "%1"` |
| `…\Drive\shell\FastExplorer` ve `\command` | aynı |
| `…\Directory\shell` ve `…\Drive\shell` | `(Default)` = `FastExplorer` (varsayılan fiil) |
| `HKCU\Software\FastExplorer\Integration` | önceki varsayılan fiillerin yedeği |

Sonuç: klasörleri veya diskleri kabuk üzerinden açan uygulamalar (Çalıştır penceresi, "klasörü aç" düğmeleri, başka programların "dizini göster" komutları) FastExplorer'ı başlatır. Klasörlere sağ tıkta ayrıca "FastExplorer ile aç" girdisi görünür; Windows 11'de bu girdi "Daha fazla seçenek göster" menüsündedir.

## Dokunulmayanlar

- Dosya türü ilişkileri (uzantı anahtarları, `UserChoice`): hiç yazılmaz.
- `explorer.exe`, görev çubuğu, masaüstü, `Winlogon\Shell`, Windows Defender: dokunulmaz.
- `HKLM`, `HKCR` ve `HKU`: yazılmaz (kaynak denetim testi bunu zorunlu kılar).

## Geri alma

Ayarlardan anahtar kapatılınca onay istenmeden ve anında:

1. Önceki varsayılan fiil geri yazılır (yoksa değer silinir). Kullanıcı bu arada varsayılanı başka bir şeye çevirdiyse ona dokunulmaz.
2. FastExplorer'ın kendi fiil anahtarları ve yedek anahtarı silinir.

Yedek yoksa ve fiil anahtarı bize ait görünmüyorsa hiçbir şey silinmez; hata gösterilir. Etkinleştirme sırasında bir adım başarısız olursa veya yazılan değerler geri okunup doğrulanamazsa işlem otomatik geri alınır. Aynı adlı, bize ait olmayan bir fiil varsa üzerine yazılmaz.

Elle geri alma (uygulama açılamıyorsa): `HKCU\Software\Classes\Directory\shell` ve `Drive\shell` altındaki `FastExplorer` anahtarlarını silin, aynı `shell` anahtarlarının `(Default)` değerini yedekteki değere (`HKCU\Software\FastExplorer\Integration`; `none` ise silin) çevirin.

## Win+E uyumluluğu (araştırma sonucu, uygulanmadı)

`Win+E` kısayolunu Windows kabuğu (Explorer) işler; belgelenmiş bir yönlendirme API'si yoktur. Topluluk kaynaklarında, `HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}` altına bir komut yazarak Win+E'yi başka bir dosya yöneticisine yönlendirme yöntemi anlatılıyor (örnek: FileVoyager forumu). Bu davranış belgelenmemiş, derlemeye göre değişebilir ve doğrulanamadı. Ayrıca Explorer'ın kendi başlatma yolunu değiştirdiği için "Explorer'a dokunma" ilkesiyle çelişir. Bu nedenle uygulanmadı. Win+E Explorer'da kalır. Alternatif olarak kullanıcı AutoHotkey ile `#e::Run` gibi kendi kısayolunu tanımlayabilir.

## Komut satırı

`FastExplorer.exe <klasör|disk>...` desteklenir. Tırnak kalıntıları temizlenir; `"C:\"` komut satırında `C:"` olarak ayrıştığından `C:` kök dizine (`C:\`) çevrilir.

## Test

- Birim testleri (`src/integration.rs`): geçici `HKCU\Software\FastExplorerUnitTest\<pid>` köküne yazar; etkinleştirme/geri alma, önceki varsayılanın geri yüklenmesi, kullanıcı değişikliğinin korunması, yabancı fiile dokunmama, eski exe yolu tespiti.
- `testkit` derlemesi gerçek `Software\Classes` yoluna asla yazmaz (`Root::live()` geçici köke yönlenir); `tests/ui/integ.txt` onay penceresi akışını (vazgeç, etkinleştir, kapat) bu kökte sınar.
- `tests/safety.rs`: entegrasyon kodunda yalnızca `HKEY_CURRENT_USER`, yalnızca `Directory`/`Drive` sınıfları ve `enable` çağrısının tek yerde (onay penceresi) bulunması zorunlu.
- Gerçek kullanıcı kayıt defterinde etkinleştirme bu sürümde otomatik denenmedi; kullanıcı onayı gerektirir.
