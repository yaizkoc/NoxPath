# Security Policy / Güvenlik Politikası

## Supported versions / Desteklenen sürümler

| Version | Supported |
|---|---|
| 1.0.0-beta.x | best effort / elden geldiğince |

## Reporting a vulnerability / Açık bildirme

**English.** Please do not open a public issue for security problems. Use GitHub's *private vulnerability reporting* (Security tab → "Report a vulnerability") on the project repository. Include the version, Windows build, steps to reproduce and the impact. Reports are acknowledged on a best-effort basis; this is a volunteer project and no response time is guaranteed.

**Türkçe.** Güvenlik sorunları için herkese açık issue açmayın. Proje deposunun Security sekmesindeki *private vulnerability reporting* ("Report a vulnerability") özelliğini kullanın. Sürümü, Windows sürüm numarasını, yeniden üretme adımlarını ve etkiyi belirtin. Bildirimler elden geldiğince yanıtlanır; gönüllü bir projedir ve yanıt süresi garanti edilmez.

## Security design / Güvenlik tasarımı

- No permanent deletion: deletes go through the Windows Recycle Bin (`IFileOperation`, recycle-only) and are refused when recycling cannot be guaranteed. A source-audit test (`tests/safety.rs`) fails the build if permanent-delete APIs appear in production code.
- Files are never overwritten without confirmation; copies are verified and rolled back precisely on failure or cancel.
- The normal release has no test/event-injection code (`testkit` feature is off) and no `FE_*` test environment variables; a source-audit test enforces it.
- The optional default-folder-manager integration writes only under `HKEY_CURRENT_USER` (`Directory`, `Drive` and *This PC* verbs), needs explicit confirmation, backs up the previous value and can be fully undone. It never changes file associations, `explorer.exe`, Windows Defender or `HKLM`. The uninstaller restores it only if it points to the installed executable.
- No network access, no telemetry. Settings and favorites are stored in `%APPDATA%\NoxPath`.
- Dependencies are checked with `cargo audit` and `cargo deny` (advisories, bans, licenses, sources).

## Known security-relevant limitations / Bilinen sınırlamalar

- Release binaries are not code-signed. Verify the SHA-256 values published with each release. / Sürüm dosyaları kod imzalı değildir; her sürümle yayımlanan SHA-256 değerlerini doğrulayın.
- The installer and the application run with the current user's rights only.
