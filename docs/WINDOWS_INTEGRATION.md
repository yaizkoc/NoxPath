# NoxPath – Windows entegrasyonu

**Durum: uygulandı, isteğe bağlı ve varsayılan olarak KAPALI.** Uygulama kendiliğinden hiçbir kayıt defteri değeri yazmaz. Entegrasyon yalnızca kullanıcı Ayarlar > WINDOWS > "Varsayılan klasör yöneticisi" anahtarını açar ve açılan onay penceresinde "Etkinleştir"i seçerse yapılır.

## Ne yapar

Yalnızca `HKEY_CURRENT_USER\Software\Classes` altına yazılır (yönetici izni ve UAC gerekmez; Windows 10 ve Windows 11'de aynı anahtarlar geçerlidir). Yazılanlar:

| Anahtar | Değer |
|---|---|
| `…\Directory\shell\NoxPath` | `(Default)` = `NoxPath ile aç`, `Icon` = exe |
| `…\Directory\shell\NoxPath\command` | `"<exe>" "%1"` |
| `…\Drive\shell\NoxPath` ve `\command` | aynı |
| `…\Directory\shell` ve `…\Drive\shell` | `(Default)` = `NoxPath` (varsayılan fiil) |
| `…\CLSID\{20D04FE0-3AEA-1069-A2D8-08002B30309D}\shell\NoxPath` ve `\command` | "Bu Bilgisayar" için statik fiil; komut: `"<exe>" --computer` |
| `HKCU\Software\NoxPath\Integration` | önceki varsayılan fiillerin yedeği |

Sonuç: klasörleri veya diskleri kabuk üzerinden açan uygulamalar (Çalıştır penceresi, "klasörü aç" düğmeleri, başka programların "dizini göster" komutları) NoxPath'ı başlatır. Klasörlere sağ tıkta ayrıca "NoxPath ile aç" girdisi görünür; Windows 11'de bu girdi "Daha fazla seçenek göster" menüsündedir.

## "Bu Bilgisayar" kısayolu (araştırma sonucu)

Masaüstündeki veya Başlat'taki "Bu Bilgisayar" bir kabuk ad alanı öğesidir (CLSID `{20D04FE0-…}`); çift tıklama Explorer'ın kendi kabuk gezintisini açar. Bu eylemi yeniden yönlendiren belgelenmiş bir kayıt defteri yöntemi bulunamadı. Doğrulanabilen tek belgelenmiş yol, bu CLSID'e kullanıcı kapsamında statik bir fiil (`shell\<fiil>\command`) eklemektir (kabuk fiilleri için Microsoft'un statik fiil kayıt mekanizması). Bu yüzden yalnızca sağ tık menüsüne "NoxPath ile aç" eklenir. Çift tıklamayı Explorer'dan alan yöntemler (Explorer pencerelerini yakalayıp kapatan betikler, `CLSID` varsayılanını ezmek) desteklenmediği ve güvenilirliği doğrulanamadığı için uygulanmadı. `NoxPath.exe --computer` doğrudan "Bu Bilgisayar" sayfasını açar; kullanıcı isterse kendi kısayolunu bu komutla oluşturabilir.

## FastExplorer'dan taşıma

Uygulama eskiden FastExplorer adını taşıyordu. İlk açılışta eski kayıt (`Software\FastExplorer\Integration` yedeği ve `FastExplorer` fiilleri) bulunursa kullanıcıya üç seçenek sunulur: **Taşı** (eski kayıt `disable` ile tamamen geri alınır, sonra yeni adla `enable` yapılır; eski geri alma başarısızsa yeni kayıt yazılmaz), **Eski kaydı geri al** (yalnızca geri alma) ve **Sonra** (hiçbir şey değişmez). Seçim yapılmadan eski kayda dokunulmaz. Ayar dosyaları (`settings.txt`, `favorites.txt`) `%APPDATA%\FastExplorer`'dan `%APPDATA%\NoxPath`'e kopyalanır, mevcut dosyaların üzerine yazılmaz.

## Dokunulmayanlar

- Dosya türü ilişkileri (uzantı anahtarları, `UserChoice`): hiç yazılmaz.
- `explorer.exe`, görev çubuğu, masaüstü, `Winlogon\Shell`, Windows Defender: dokunulmaz.
- `HKLM`, `HKCR` ve `HKU`: yazılmaz (kaynak denetim testi bunu zorunlu kılar).

## Geri alma

Ayarlardan anahtar kapatılınca onay istenmeden ve anında:

1. Önceki varsayılan fiil geri yazılır (yoksa değer silinir). Kullanıcı bu arada varsayılanı başka bir şeye çevirdiyse ona dokunulmaz.
2. NoxPath'ın kendi fiil anahtarları ve yedek anahtarı silinir.

Yedek yoksa ve fiil anahtarı bize ait görünmüyorsa hiçbir şey silinmez; hata gösterilir. Etkinleştirme sırasında bir adım başarısız olursa veya yazılan değerler geri okunup doğrulanamazsa işlem otomatik geri alınır. Aynı adlı, bize ait olmayan bir fiil varsa üzerine yazılmaz.

Elle geri alma (uygulama açılamıyorsa): `HKCU\Software\Classes\Directory\shell` ve `Drive\shell` altındaki `NoxPath` anahtarlarını silin, aynı `shell` anahtarlarının `(Default)` değerini yedekteki değere (`HKCU\Software\NoxPath\Integration`; `none` ise silin) çevirin.

## Win+E uyumluluğu (araştırma sonucu, uygulanmadı)

`Win+E` kısayolunu Windows kabuğu (Explorer) işler; belgelenmiş bir yönlendirme API'si yoktur. Topluluk kaynaklarında, `HKCU\Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}` altına bir komut yazarak Win+E'yi başka bir dosya yöneticisine yönlendirme yöntemi anlatılıyor (örnek: FileVoyager forumu). Bu davranış belgelenmemiş, derlemeye göre değişebilir ve doğrulanamadı. Ayrıca Explorer'ın kendi başlatma yolunu değiştirdiği için "Explorer'a dokunma" ilkesiyle çelişir. Bu nedenle uygulanmadı. Win+E Explorer'da kalır. Alternatif olarak kullanıcı AutoHotkey ile `#e::Run` gibi kendi kısayolunu tanımlayabilir.

## Komut satırı

`NoxPath.exe <klasör|disk>...` ve `--computer` (Bu Bilgisayar sayfası) desteklenir. Tırnak kalıntıları temizlenir; `"C:\"` komut satırında `C:"` olarak ayrıştığından `C:` kök dizine (`C:\`) çevrilir.

## Test

- Birim testleri (`src/integration.rs`): geçici `HKCU\Software\NoxPathUnitTest\<pid>` köküne yazar; etkinleştirme/geri alma, önceki varsayılanın geri yüklenmesi, kullanıcı değişikliğinin korunması, yabancı fiile dokunmama, eski exe yolu tespiti.
- `testkit` derlemesi gerçek `Software\Classes` yoluna asla yazmaz (`Root::live()` geçici köke yönlenir); `tests/ui/integ.txt` onay penceresi akışını (vazgeç, etkinleştir, kapat) bu kökte sınar.
- `tests/safety.rs`: entegrasyon kodunda yalnızca `HKEY_CURRENT_USER`, yalnızca `Directory`/`Drive` sınıfları ve `enable` çağrısının tek yerde (onay penceresi) bulunması zorunlu.
- Gerçek kullanıcı kayıt defterinde etkinleştirme bu sürümde otomatik denenmedi; kullanıcı onayı gerektirir.

## Uygulama ikonu

`tools/make_icon.py` mat siyah zeminde gümüş klasör ve F monogramı çizer; `assets/noxpath.ico` (16, 32, 48, 64, 128, 256 px) `build.rs` ile EXE kaynağına (ID 1) gömülür. Pencere simgesi (görev çubuğu, Alt+Tab) ayrıca `assets/icon256.png` ile çalışma zamanında ayarlanır.
