# CLAUDE.md

Bu dosya her Claude oturumunda otomatik okunur ve tek başına yeterli olmalıdır. Kısa tutun; ayrıntılar bağlantılı dokümanlardadır.

## Roller ve dil
- Proje sahibi **CTO ve sistem analisti**dir, gereksinimleri o belirler. Claude **kıdemli geliştirici**dir, teknik tasarımın ve implementasyonun sahibidir.
- İletişim **Türkçe**. Kod, tanımlayıcılar, commit mesajları ve PR başlıkları **İngilizce**. Dokümanlar ile issue/PR açıklamaları Türkçe.
- Teknik veya yasal bir engelde durun, seçenekleri ve önerinizi sunun. Sahibin imkânsız sandığı ama mümkün olan bir şey varsa onu da önerin.

## Şu anki durum: F8, istemci Rust + Slint'e taşınıyor (ADR-0032)
- **Yeni istemci:** Rust + Slint; macOS, Windows, Android ve iOS. iOS dağıtılmaz, derlemeye hazır tutulur. Linux ve web kapsam dışıdır. WebView, Electron, Chromium ve Tauri kullanılmaz.
- **Eski istemci** (`apps/`, `packages/`: Expo, Tauri, TypeScript) dondurulmuştur: yeni özellik, iyileştirme ve sürüm yok. Canlıdaki web T8.9.6'ya kadar açık kalır; kritik hata veya güvenlik açığı çıkarsa sahibe sorulur. Kod davranış referansıdır, T8.9.7'den önce silinmez.
- **Kapı geçildi:** sahip T8.1.6'yı (#678) 2026-12-12'de onayladı; E8.2'den devam edilir. Windows paketi henüz denenmedi (#674, #676).
- Sunucu değişiklikleri geçiş boyunca iki istemciyle de uyumlu kalır. Sayfa belgelerinde bilinmeyen düğümler korunur.
- Düşük CPU ve RAM hedeftir; ayrı bir ölçüm çalışması ve sayısal geçme şartı yoktur.

## Doğruluk kaynakları
- [docs/PRD.md](docs/PRD.md): ne yapılacak. Kurallar numaralıdır (`G3`, `V7`…); kod, test ve PR'larda bu numaralara atıf yapın.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): nasıl yapılacak; "yeni istemci" ve "eski istemci" bölümleri ayrıdır. [docs/DECISIONS.md](docs/DECISIONS.md): kararlar (ADR). [docs/ROADMAP.md](docs/ROADMAP.md): fazlar ve görev ID'leri (`T0.3.1`).
- [client/README.md](client/README.md): yeni istemcinin crate'leri, sınırları ve dört platformun derleme komutları. [server/README.md](server/README.md): sunucu konvansiyonları (migration, outbox, jobs, test DB, loglama). [CONTRIBUTING.md](CONTRIBUTING.md): dal, commit ve PR kuralları.
- Dokümanların sadece işle ilgili bölümlerini okuyun (kural numarasını veya başlığı grep'leyin). Kodda da önce grep'le yeri bulun, benzer bir modülü örnek alın.

## Görev takibi
- Repo: `omerdn/secondbrainv4` (public). Board: https://github.com/users/omerdn/projects/4
  (GitHub MCP parametreleri: `owner: omerdn`, `owner_type: user`, `project_number: 4`).
- Status sütunları: **Backlog → Ready → In progress → In review → Done**. "Todo" sütunu yoktur.
- `[E0.3] …` başlıklı, `epic` etiketli issue'lar epic'tir; üzerlerinde çalışılmaz. Görevler `[T0.3.1] …` başlıklıdır.
- **Going to be done in the end** sütunundaki ve `zamanlama:en-son` etiketli işler sırası gelse de alınmaz; sahip en sonda açar (ADR-0024).
- **Going to be done in the release** sütunundaki ve `zamanlama:sürüm` etiketli işler de alınmaz: v1 sürümünde, herkese açılırken yapılır ve kararları sahibindir (ödeme, paketler, mağazalar).

## İş akışı (her görev için)
1. **Seçim:** "In progress" veya "In review"da kalmış bir görev varsa önce onu bitirin (#674 ve #676 hariç: sahibin Windows ve Narrator denemesini bekliyorlar). Yoksa Ready, sonra Backlog içinden en düşük faz ve en düşük T-ID'li görevi alın. Issue gövdesindeki "Bağımlılıklar"ın hepsi kapalı olmalıdır; issue numarası olmayan bir bağımlılık açık sayılır. Status'ü "In progress" yapın. Aynı anda tek görev.
2. **Dal:** `main`'den `feat|fix|chore|spike/<issue-no>-<kısa-ad>`.
3. **İmplementasyon:** Testleriyle birlikte, sadece kabul kriterleri kapsamında. Yeni bir iş çıkarsa roadmap'e uygun ID ile yeni bir issue açın (ilgili epic'in sub-issue'su). Mevcut PR'ı büyütmeyin.
4. **Yerel kontroller** (hepsi geçmeli):
   - `server/` içinde: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
   - kökte, `pnpm` workspace'indeki bir dosya değiştiyse: `pnpm format:check && pnpm lint && pnpm typecheck && pnpm test`
   - Rust DTO değiştiyse `pnpm api-types:generate` çalıştırıp çıktıyı commit'leyin (eski istemci kaldırılana kadar).
   - `client/` içinde (yeni istemci): `cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace`
   - `apps/desktop/src-tauri` değiştiyse orada da `cargo fmt --check && cargo clippy --all-targets -- -D warnings` çalıştırın (CI bu crate'i derlemez).
   - Davranış değiştiyse çalıştırarak doğrulayın: sunucuda `pnpm db:up` + `cargo run -p app`. Arayüz macOS'ta yerel sunucuya bağlanarak, dar ekran ve mobil davranış iOS simülatöründe ve Android emülatöründe denenir. Windows'ta elle deneme gerekiyorsa sahibe paketi ve adımları verin. Yerel test hesabı yoksa localhost'ta oluşturun.
   - Uzun derleme ve testleri arka planda çalıştırın.
5. **PR:** Başlık Conventional Commits ve sonunda görev ID'si: `feat(identity): add password login (T0.3.2)`. Gövde şablona uyar: `Closes #<no>`, ilgili PRD/ADR maddeleri, test notları. Status'ü "In review" yapın.
6. **CI:** `main` korumalıdır; 5 check zorunludur (`Client` istemci işlerinin tümünü temsil eder) ve dal `main` ile güncel olmalıdır. CI'ı sık yoklamayın: arka planda tek bir gecikmeli kontrol çalıştırın (`sleep 270; gh pr checks <no>`). Kırmızıysa düzeltip tekrar bekleyin.
7. **Merge:** Sahibin kalıcı onayı vardır: CI yeşil ve tüm kabul kriterleri karşılandıysa beklemeden squash merge edin. Testi silerek, `#[ignore]` ekleyerek veya kontrolü atlayarak CI geçirilmez; karşılanamayan kriter varsa merge edilmez. Ardından Status'ü "Done" yapın, dalı silin, `main`'i çekin. Merge sonrası `deploy.yml` sonucunu kontrol edin; kırmızıysa yeni göreve geçmeden düzeltin. Bir epic'in tüm görevleri bitince epic'i kapatın; epic UI içeriyorsa önce macOS'ta, dokunma ve dar ekran içeriyorsa mobilde de kısa bir kontrol yapın.
8. **Faz sonu:** Fazın son görevi bitince ROADMAP'teki çıkış kriterlerini doğrulayın, eksikleri issue açıp tamamlayın, sahibe kısa rapor verin (canlıda denemesi gereken akışlar, açık riskler, kararlar). Sonraki faza sahibin onayıyla geçilir.

## İletişim
- Sahiple sadece karar, onay veya tartışma gereken yerde konuşun. İlerleme board'da ve PR'larda görünür: başlarken bildirim ya da görev sonu özeti yazmayın.
- Engelleyici olmayan soruları biriktirip faz sonu raporunda sorun; engelleyiciyse durun ve seçenekleri önerinizle birlikte getirin.
- Token limiti veya bağlam dolmak üzereyse güvenli bir noktada durun; yarım kalan dal, PR, adım ve devam yolunu 5–10 satırla yazın. Sahip bu notu sonraki oturuma verir. Kalıcı bir tuzak öğrendiyseniz CLAUDE.md'yi şişirmeden ilgili README'ye veya hafızaya ekleyin.

## Canlı ortam ve dağıtım (ADR-0021, ADR-0022, ADR-0023, ADR-0032)
- **Sürüm yok:** yeni istemcinin ilk paketleri T8.9.3'te çıkar; o zamana kadar hiçbir platform sürümü yayınlanmaz. `zamanlama:en-son` etiketli işler en sona kalır. Ücretli Apple Developer hesabı gerektiren iş yapılmaz; mağaza yayını ve kod imzalama yoktur (ADR-0026).
- **Tek ortam:** staging yok. `main`'e her merge `deploy.yml` ile https://api.routune.dev adresine (ve T8.9.5'e kadar dondurulmuş web'i https://app.routune.dev adresine) çıkar. Bu yüzden migration'lar geriye uyumlu yazılır (genişlet → taşı → daralt). Sunucu Türkiye'de bir VDS (`81.17.192.93`, Debian 13). Ortak edge Caddy `/opt/edge`'de, uygulama `/opt/routune`'da. Ayrıntılar: [infra/production/README.md](infra/production/README.md).
- **Sunucuya erişim:** deploy kullanıcısıyla `ssh -i ~/.ssh/routune_deploy deploy@81.17.192.93`. Root erişimi sahibin parolalı anahtarıyla, ancak sahip `ssh-add` çalıştırdıktan sonra. Sırlar sunucudaki `/opt/routune/.env`'de; repoya girmez.
- **E-posta:** Resend canlıda (`EMAIL_DRIVER=resend`). Gerçek e-posta gider. Canlıda test hesabı açmadan önce sorun; arayüz denemeleri yerel sunucuda, yerel test hesabıyla yapılır.
- **Kurulu eski uygulamalar:** masaüstü güncelleyicisi GitHub'da `releases/latest`'i okur; bu yüzden yeni bir release'in ön sürüm olup olmaması önemlidir. Ayrıntılar: [apps/desktop/README.md](apps/desktop/README.md), [apps/client/BETA.md](apps/client/BETA.md).
- **Güncelleme (yeni istemci):** OTA yoktur, her değişiklik yeni paket ister (ARCHITECTURE §17).
- **Uyumsuzluk:** eski istemciler bozulacaksa sunucu `.env`'inde `MIN_VERSION_*` yükseltilir.
- **İmza anahtarlarının yedekleri** sahibin Mac'inde: `~/.tauri/` (masaüstü güncelleme imzası) ve `~/.routune-android/` (APK). Kopyaları GitHub secrets'ta. Silinmez, yeniden üretilmez.

## Dur ve sor
- Bir mimari kararın değişmesi gerekiyorsa: önce sahibin onayı, sonra DECISIONS.md'ye yeni ADR (eski kayıt "Geçersiz" olarak işaretlenir).
- Kapsam veya PRD kuralı değişikliği; hesap açma, ödeme, sır/anahtar veya üçüncü taraf servis gerektiren işler.
- Yeni bir mobil izin, uygulama izni/entitlement veya üçüncü taraf SDK gerekiyorsa; yıkıcı migration, canlı veriye müdahale veya root erişimi gerekiyorsa.
- Spike görevlerinin (T0.6.x, T8.1.x) sonucu ADR olarak yazılır. Sonuç mevcut bir kararı değiştiriyorsa önce sorun.

## Mimari kurallar (spagetti kod yasağı)
- Modüler monolit (ADR-0007): bir crate başka bir crate'in tablolarına SQL ile erişemez. Modüller servis arayüzleri ve outbox olaylarıyla haberleşir.
- Erişim, tekrar, ilerleme, streak ve tempo hesapları saf fonksiyonlardır. `Clock` dışarıdan enjekte edilir, `proptest` ile test edilir.
- Tüm yetki kontrolleri `PermissionService` üzerinden yapılır; uç noktada elle yetki kontrolü yazılmaz.
- Yeni istemcide bağımlılık tek yönlüdür (ARCHITECTURE §4): özellik crate'leri birbirine bağlanmaz, `core` Slint'e bağlanmaz, platforma özgü kod tek yerde durur. İş kuralı `.slint` dosyasına yazılmaz.
- Arayüz iş parçacığı ağ veya hesap beklemez. Boştayken çalışan zamanlayıcı ve animasyon bırakılmaz.
- Hover'a bağlı etkileşim kullanılmaz (PRD `UX14`); ikon düğmelerinin erişilebilirlik etiketi vardır (`UX1`).
- Eski istemcide `packages/api-types` elle düzenlenmez; ts-rs ile üretilir.
- Uygulama sadece çevrimiçi çalışır (ADR-0003): çevrimdışı kuyruk veya önbellek yok. Tüm mutasyonlar idempotency key taşır.
- Loglara kişisel veri yazılmaz (bkz. server/README.md, "Loglama").

## Test beklentisi
- Her PRD kuralı en az bir testle güvence altına alınır. Görünürlük kuralları (V1–V12) sunucuda entegrasyon testi olarak yazılır.
- Yeni uç noktalarda görünmeyen verinin başlık, sayı, arama sonucu, aktivite, bildirim veya hata mesajı yoluyla sızmadığı test edilir.
- `access`, `tracking`, `recurrence` ve `goals` crate'lerinde dal kapsamı ≥ %90.
- UI'a dokunan değişiklik uygulama çalıştırılarak doğrulanır. Platforma özgü davranış o platformda denenir; denenemeyen platform PR'da yazılır.

## Yerel ortam
- Rust komutlarından önce: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH`
- Docker OrbStack'tir (`orb start`). Veritabanı testleri için: `export DOCKER_HOST=unix://$HOME/.orbstack/run/docker.sock`

## Yapılmayacaklar
- Sırları (`.env`, anahtarlar) commit'lemeyin.
- `main`'e doğrudan push yapmayın; korunan dal buna zaten izin vermez.
- Eski istemciye yeni geliştirme yapmayın; `desktop-v*` ve `mobile-v*` etiketi push etmeyin.
- Kapsam dışı özellik eklemeyin: çevrimdışı mod, yapay zekâ, dosya yükleme (PRD §17).
