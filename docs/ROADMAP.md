# Roadmap

> Sürüm: 1.1 · Tarih: 2026-12-12
> Kaynaklar: [PRD.md](PRD.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [DECISIONS.md](DECISIONS.md)
> Görev takibi GitHub Project üzerinde yapılır: https://github.com/users/omerdn/projects/4

---

## GitHub'a aktarım kuralları

Bu doküman GitHub'a şu şekilde aktarılır:

| Roadmap öğesi | GitHub karşılığı |
|---|---|
| **Faz** (ör. `F0`) | **Milestone** (ör. `F0 · Temeller`) |
| **Epic** (ör. `E0.1`) | Issue, `epic` etiketiyle. Altındaki görevler bu issue'nun **sub-issue**'ları olur. |
| **Görev** (ör. `T0.1.1`) | Issue, ilgili epic'in sub-issue'su |

- **Issue başlığı:** `[T0.1.1] pnpm workspace + Turborepo kurulumu`. Köşeli parantez içindeki ID, issue'nun roadmap'teki yerini gösterir.
- **Etiketler:**
  - `faz:0` … `faz:8`
  - `alan:backend`, `alan:client`, `alan:infra`, `alan:docs`, `alan:design`
  - `tür:feature`, `tür:chore`, `tür:spike`, `tür:test`
  - `boyut:S` (≤ yarım gün), `boyut:M` (1–2 gün), `boyut:L` (3–5 gün)
  - `epic`
- **Issue gövdesi** şu bölümlerden oluşur: Bağlam (hangi PRD ve ARCHITECTURE maddeleri), Kapsam, Kabul kriterleri (madde listesi), Bağımlılıklar (issue ID'leri), Notlar.
- **Project durum sütunları:** Görevler `Backlog`ta başlar. Sırası gelen görev `Ready`ye, üzerinde çalışılan `In progress`e, PR'ı açılan `In review`a, merge edilen `Done`a taşınır.
- **Sıra:** Fazlar sırayla ilerler. Bir faz içindeki epic'ler, belirtilen bağımlılıklar elverdiği sürece paralel yürüyebilir.

Görev satırı formatı: `ID · başlık · alan · boyut`. Altındaki girintili satırlar issue'nun kapsamı ve kabul kriterleridir.

---

## F0 · Temeller

**Amaç:** Geliştirme altyapısını kurmak, kimlik doğrulama ve uygulama kabuğunu staging'de çalışır hale getirmek ve riskli teknik konuları baştan denemek.

**Çıkış kriteri:**
- Kullanıcı staging ortamında kayıt olup giriş yapabiliyor.
- Boş uygulama kabuğu web'de çalışıyor.
- Bağlantı politikası (BP1–BP5) çalışıyor.
- CI yeşil.
- Teknik keşiflerin (spike) sonuçları ADR olarak yazıldı.

### E0.1 · Monorepo ve araçlar
- **T0.1.1** · pnpm workspace + Turborepo kurulumu · infra · S
  - `apps/`, `packages/`, `server/` iskeleti
  - `packages/config` (eslint, tsconfig, prettier)
  - `pnpm dev`, `pnpm lint`, `pnpm typecheck`, `pnpm test` komutları çalışıyor
- **T0.1.2** · Cargo workspace iskeleti · backend · S
  - ARCHITECTURE §3'teki crate'ler boş olarak oluşturuldu
  - rustfmt/clippy ayarlarıyla `cargo build` ve `cargo clippy -D warnings` temiz geçiyor
- **T0.1.3** · Yerel geliştirme ortamı · infra · S
  - Docker Compose ile Postgres 17 (`pg_trgm`, `unaccent` uzantılarıyla)
  - `.env.example`
  - README'de kurulum adımları
- **T0.1.4** · GitHub Actions CI · infra · M
  - Rust: fmt, clippy, test (testcontainers ile)
  - TS: lint, typecheck, test
  - Önbellekleme
  - PR'larda zorunlu kontroller
- **T0.1.5** · PR ve issue şablonları, commit konvansiyonu · docs · S
  - Conventional Commits
  - PR şablonu: bağlı issue, test notları ve kontrol listesi
- **T0.1.6** · CLAUDE.md'ye oturumdan bağımsız iş akışı ayrıntıları · docs · S (#58)

### E0.2 · Sunucu iskeleti · bağımlılık: T0.1.2, T0.1.3
- **T0.2.1** · `app` crate · backend · S
  - axum, yapılandırma
  - graceful shutdown
  - `GET /health`
- **T0.2.2** · `kernel` crate · backend · M
  - UUIDv7 tipli Id'ler
  - hata tipi ve HTTP eşlemesi
  - `Clock` trait
  - sayfalama
  - doğrulama yardımcıları
- **T0.2.3** · `db` crate · backend · M
  - sqlx bağlantı havuzu
  - migration akışı
  - testcontainers tabanlı test yardımcısı (her test için izole bir şema)
- **T0.2.4** · Gözlemlenebilirlik · backend · S
  - `tracing`, request id
  - yapılandırılmış JSON log
  - Sentry entegrasyonu
  - Loglarda kişisel veri olmaması
- **T0.2.5** · Outbox ve domain olay dağıtıcısı · backend · M
  - Olay, aynı transaction içinde `outbox` tablosuna yazılır
  - Dağıtıcı olayları abonelere iletir
  - En az bir kez teslim edilir
  - Testli
- **T0.2.6** · `jobs` crate · backend · M
  - `SKIP LOCKED` ile çalışan işçi
  - Yeniden deneme ve artan bekleme süresi (backoff)
  - Zamanlanmış (cron) iş tanımı
  - Testli
- **T0.2.7** · ts-rs tip üretimi · backend · S
  - `packages/api-types` paketine üretim
  - Üretilen tiplerde fark varsa CI başarısız olur
- **T0.2.8** · Sunucu tarafı idempotency key işleme · backend · S
  - `Idempotency-Key` başlığı; ilk yanıt saklanır, tekrarında aynı yanıt döner
  - Eski anahtarlar periyodik olarak temizlenir

### E0.3 · Kimlik doğrulama (`identity`) · bağımlılık: E0.2
- **T0.3.1** · `users`, `auth_identities`, `sessions` migration'ları · backend · S
- **T0.3.2** · E-posta + şifre ile kayıt, giriş, çıkış · backend · M
  - argon2id
  - Opak token, veritabanında hash'li saklanır
  - Web'de cookie, mobil ve masaüstünde Bearer
  - Oturum listesi ve oturum kapatma
- **T0.3.3** · E-posta doğrulama ve şifre sıfırlama · backend · M
  - `EmailSender` arayüzü
  - Yerel ortam için log'a yazan sürücü
- **T0.3.4** · Google OAuth · backend · M
- **T0.3.5** · Apple ile giriş · backend · M
- **T0.3.6** · Hız sınırlama ve CSRF koruması · backend · S
- **T0.3.7** · Profil API · backend · S
  - Görünen ad, avatar URL, saat dilimi, dil
- **T0.3.8** · Süresi dolmuş oturumların temizlenmesi · backend · S

### E0.4 · İstemci iskeleti · bağımlılık: T0.1.1
- **T0.4.1** · Expo + Expo Router + react-native-web · client · M
  - Web'de çalışıyor
  - iOS simülatöründe açılıyor
- **T0.4.2** · NativeWind ve `packages/ui` token'ları · design · M
  - Renk, tipografi ve boşluk token'ları
  - Açık ve koyu tema
  - Takım rengi değişkeni
- **T0.4.3** · Temel bileşenler · client · L
  - Button, Input, Text, Card, Sheet/Modal, Toast, Avatar, TagChip, EmptyState
  - Hepsi web ve mobilde çalışıyor
- **T0.4.4** · `packages/api-client` · client · M
  - Tipli fetch, hata eşleme
  - İstemci tarafında idempotency key üretimi
  - TanStack Query kurulumu
- **T0.4.5** · Kimlik doğrulama ekranları · client · M
  - Kayıt, giriş, şifre sıfırlama
  - Google ve Apple ile giriş butonları
- **T0.4.6** · Uygulama kabuğu · client · M
  - Kenar çubuğu (web ve masaüstü), alt sekme çubuğu (mobil)
  - Responsive kırılım noktaları
- **T0.4.7** · i18n altyapısı · client · S
  - TR varsayılan, EN ikinci dil
- **T0.4.8** · `features/*` arasındaki import kısıtı · client · S
  - ESLint kuralı (ARCHITECTURE §4.6)
- **T0.4.9** · Sunucuda CORS (web istemcisi için) · backend · S (#74)
- **T0.4.10** · E-posta doğrulama ekranı · client · S (#77)
- **T0.4.11** · Android'de Google ile giriş · client · M (#78)
  - `zamanlama:en-son` (ADR-0024)

### E0.5 · Gerçek zamanlı kanal ve bağlantı politikası · bağımlılık: E0.3, T0.4.4
- **T0.5.1** · `realtime` crate · backend · M
  - `/ws` uç noktası, bağlantıda kimlik doğrulama
  - Kanal abonelikleri
  - ping/pong
  - Bağlantı kurulurken sunucu saatinin gönderilmesi
- **T0.5.2** · Postgres `LISTEN/NOTIFY` köprüsü · backend · S
  - Birden fazla sunucu örneği arasında olay yayını
- **T0.5.3** · İstemci bağlantı durum makinesi · client · M
  - ARCHITECTURE §10.2'deki durumlar
  - Birim testleri
- **T0.5.4** · Bağlantı ekranları · client · S
  - Cold start "Bağlantı yok" ekranı
  - Kopma anında tam ekran kilit katmanı
  - Form içeriğinin korunması (BP1–BP5)
- **T0.5.5** · WS olaylarıyla sorgu geçersiz kılma altyapısı · client · S
- **T0.5.6** · Oturum bitince WebSocket bağlantılarının kapatılması · backend · S (#85)
- **T0.5.7** · İstemcinin 4003 (oturum bitti) kapanışına tepki vermesi · client · S (#90)
- **T0.5.8** · Boş `EXPO_PUBLIC_API_URL` değerinin varsayılana düşmemesi · client · S (#93)

### E0.6 · Teknik keşifler (spike)
Her spike'ın sonucu bir ADR olarak yazılır.
- **T0.6.1** · Spike: react-native-web üzerinde sürükle-bırak kanban · client · M
  - Web ve iOS'ta çalışan bir prototip
  - Kütüphane kararı verilir
- **T0.6.2** · Spike: TipTap + Yjs ↔ yrs y-sync uçtan uca · backend · L
  - İki tarayıcı aynı sayfayı düzenleyebiliyor
  - Mobilde 10tap-editor denemesi
- **T0.6.3** · Spike: Tauri 2 ile web build paketleme · infra · S
  - macOS'ta açılıyor
  - Cookie ve WebSocket çalışıyor
- **T0.6.4** · CORS ve `/ws` için Tauri masaüstü origin'lerine izin · backend · S (#97)

### E0.7 · Staging ortamı · bağımlılık: T0.2.1
- **T0.7.1** · Sunucu Dockerfile ve Compose · infra · M
  - `server`, `postgres`, `caddy` servisleri
- **T0.7.2** · VPS kurulumu ve otomatik deploy · infra · M
  - TLS
  - `main` dalına merge edilen kod staging'e deploy edilir
- **T0.7.3** · Yedekleme · infra · S
  - `pg_dump` ve WAL arşivi S3 uyumlu depoya
  - Geri yükleme bir kez denenip dokümante edilir
- **T0.7.4** · Kullanıcıya görünen uygulama adının Routune olması · client · S (#102)
- **T0.7.5** · Beta paketleri öncesi mevcut ekranların UX düzeltmeleri · client · S (#104)
- **T0.7.6** · Routune ikonu, açılış ekranı ve favicon · design · S (#106)
- **T0.7.7** · Resend e-posta sürücüsü · backend · S (#108)
- **T0.7.8** · pnpm altında Android release JS paketinin düzeltilmesi · client · S (#110)

---

## F1 · Çekirdek domain

**Amaç:** Tüm özelliklerin üzerine kurulacağı yetki, nesne, takip ve tekrar motorlarını testli şekilde hazırlamak.

**Çıkış kriteri:**
- `access`, `tracking` ve `recurrence` crate'lerinde dal kapsamı ≥ %90.
- İstemci nesne kartlarını, etiketleri ve filtreleri gösterebiliyor.

### E1.1 · Yetki motoru (`access`) · bağımlılık: F0
- **T1.1.1** · `access_relations` ve `item_access` şeması · backend · S
- **T1.1.2** · `compute_access` saf fonksiyonu · backend · L
  - ARCHITECTURE §6.3'teki kurallar
  - proptest ile özellik testleri
  - Mirasla gelen erişimin asla MANAGE/DELETE vermediği test edilir
- **T1.1.3** · Etkilenen küme hesabı ve senkron yeniden hesaplama · backend · M
- **T1.1.4** · Büyük kümeler için asenkron genişleme · backend · M
  - Erişim kaldırma senkron, genişleme iş kuyruğunda
- **T1.1.5** · `PermissionService` · backend · M
  - `check`, `list_accessible`, `explain`, `preview` (V7, V11)
- **T1.1.6** · `AccessRevoked` olayı · backend · S
  - Erişimi düşen kullanıcının realtime bağlantıları kesilir (V10)
- **T1.1.7** · V1–V12 entegrasyon test paketi iskeleti · test · M
  - Her kural için bir test dosyası
  - Henüz implemente edilmemiş testler `#[ignore]` ile işaretlenir

### E1.2 · Nesne tabanı (`items`) · bağımlılık: E1.1
- **T1.2.1** · `items` şeması ve CRUD servisi · backend · M
  - Arşiv
  - 30 günlük çöp kutusu (N4)
- **T1.2.2** · Kişisel etiketler · backend · M
  - Oluşturma, düzenleme, nesneye takma
  - Görünürlük kuralı: kişisel etiketi sadece sahibi görür (E1, E2, E4)
- **T1.2.3** · Bağlantılar · backend · M
  - link / unlink
  - Gizli bağlantı filtresi (B1–B3, V4, V9)
- **T1.2.4** · Davet sistemi · backend · M
  - `invitations` tablosu, kabul ve red
  - Bildirim kancası (G5)
- **T1.2.5** · Aktivite kaydı · backend · S
  - A1, A2
- **T1.2.6** · `last_touched_at` güncelleme kuralları · backend · S
  - H4 için gerekli
- **T1.2.7** · Filtre motoru ve kayıtlı görünümler API · backend · M
  - F1, F2
- **T1.2.8** · Sahibin erişimi düşen sayfa bağlantılarının kaldırılması · backend · S
  - V13
- **T1.2.9** · Davet uç noktasında hız sınırı · backend · S
  - ARCHITECTURE hız sınırları; E3.1'de V1 açılmadan önce bitmeli

### E1.3 · Takip motoru (`tracking`) · bağımlılık: E1.2
- **T1.3.1** · `trackers` ve `tracker_entries` şeması · backend · S
- **T1.3.2** · Toplama yöntemleri ve dönem hesapları · backend · M
  - Saf fonksiyonlar
  - Testli
- **T1.3.3** · `ProgressProvider` trait'i ve takip implementasyonu · backend · M
  - "Artmalı" ve "sınırın altında kalmalı" yönleri (ARCHITECTURE §7)
- **T1.3.4** · Kayıt API · backend · S
  - Ekle, sil, listele
  - Idempotent
- **T1.3.5** · Takip tanımı API · backend · S
  - Oluştur, oku, düzenle (T1, K1); T2.4.1 için gerekli

### E1.4 · Tekrar motoru (`recurrence`) · bağımlılık: T0.2.2
- **T1.4.1** · Tekrar üretimi · backend · L
  - RRULE + plan sürümleri + saat dilimi
  - Saf fonksiyon
  - proptest ile: "ayın 31'i", "ayın son günü", yaz saati geçişleri
- **T1.4.2** · Rotasyon hesabı ve takaslar · backend · S

### E1.5 · İstemci çekirdeği · bağımlılık: E1.2, E0.4
- **T1.5.1** · Ortak nesne kartı ve nesne detay iskeleti · client · M
- **T1.5.2** · Etiket seçici ve etiketler ekranı · client · M
- **T1.5.3** · Filtre çubuğu · client · M
  - Kayıtlı görünümler kenar çubuğunda sabitlenebiliyor
- **T1.5.4** · Paylaşım önizleme onay diyaloğu · client · S
  - V7
- **T1.5.5** · "Bunu neden görüyorum?" paneli · client · S
  - V11
- **T1.5.6** · Çöp kutusu ve arşiv ekranları · client · S
- **T1.5.7** · Filtre çubuğunda tarih, durum ve kişi · client · S (#207)
  - Veri kaynakları sonraki fazlarda geldi (görev durumları F2, arkadaşlar F3); F3 içinde yapılır. Takım filtresi T5.1.7'ye taşındı.
- **T1.5.8** · Sheet içeriğinin klavyenin üstünde kalması · client · S

---

## F2 · Kişisel MVP

**Amaç:** Tek bir kullanıcının tüm çekirdek özellikleri web'de kullanabilmesi. Bu fazın sonunda ekip uygulamayı kendisi kullanmaya başlar (dogfooding).

**Çıkış kriteri:**
- Görev, rutin, hedef, takip, defter, Work Session, Bugün ekranı, takvim, arama ve bildirim merkezi uçtan uca çalışıyor.
- Kritik akışların Playwright testleri var.
- Her epic sonunda web'de kısa doğrulama yapıldı (ADR-0024).

### E2.1 · Görevler · bağımlılık: F1
- **T2.1.1** · Görev, alt kırılım ve atanan kişiler: şema ve API · backend · M
  - G1–G4
  - Görev alt kırılımsız oluşturulursa başlığıyla otomatik alt kırılım oluşur (G2)
- **T2.1.2** · Görev `ProgressProvider` · backend · S
  - G3
- **T2.1.3** · Kişisel kanban API · backend · M
  - Sütun oluşturma ve düzenleme, görev yerleşimi
  - Gelen kutusu sütunu
  - Kesirli indeksle sıralama (G6)
- **T2.1.4** · İstemci: görev oluşturma ve düzenleme · client · M
  - Alt kırılım listesi
  - Tarihler
  - Etiketler
- **T2.1.5** · İstemci: kanban görünümü · client · L
  - Sürükle-bırak (T0.6.1'in sonucuna göre)
  - Sütun özelleştirme
- **T2.1.6** · İstemci: görev liste görünümü · client · S
- **T2.1.7** · İstemci: kanban otomatik kaydırma ve uzun sütun sanallaştırması · client · M
  - ADR-0018'den kalan işler

### E2.2 · Rutinler · bağımlılık: F1
- **T2.2.1** · Rutin ve plan sürümleri: şema ve API · backend · M
  - R1–R3, R11–R13
- **T2.2.2** · Tamamlama · backend · M
  - Kayıt olarak tutulur, günlük hedef sayısı
  - Kısmi tamamlama sayılır (R4)
  - Geriye dönük en fazla 3 gün (R7)
- **T2.2.3** · Streak hesabı · backend · M
  - R9
  - Testli
- **T2.2.4** · Rutin `ProgressProvider` · backend · M
  - Hedef ve rutin aralıklarının kesişimi (D5)
  - Günlük katkı hedefle sınırlanır
- **T2.2.5** · İstemci: rutin oluşturma · client · L
  - Tekrar seçici (günlük, haftalık, aylık, yıllık, N'de bir, ayın son günü)
  - Günlük hedef sayısı
  - Hatırlatma saatleri
- **T2.2.6** · İstemci: rutin işaretleme · client · M
  - +1 sayaç
  - Isı haritası (R8)
  - Streak gösterimi
- **T2.2.7** · Rutin hatırlatma işi · backend · S
  - Şimdilik uygulama içi bildirim. Push, F4'te eklenir.

### E2.3 · Hedefler · bağımlılık: E2.1, E2.2
- **T2.3.1** · Hedef ve hedef bağlantıları API · backend · S
  - Ağırlıklar (D1, D2)
- **T2.3.2** · Hedef hesabı · backend · M
  - Gerçekleşen (R), beklenen (E), tempo (D3–D6)
  - Her nesnenin katkı dökümü
  - proptest
- **T2.3.3** · İstemci: hedef oluşturma · client · M
  - Nesne bağlama
  - Ağırlık düzenleme
- **T2.3.4** · İstemci: hedef detayı · client · M
  - Gerçekleşen ve tempo göstergeleri
  - Katkı dökümü

### E2.4 · Takipler · bağımlılık: E1.3
- **T2.4.1** · İstemci: genel takip · client · M
  - Oluşturma: birim, hedef değer, dönem, yön
  - Kayıt girme (isteğe bağlı notla)
  - Geçmiş grafiği (K1–K3)
- **T2.4.2** · Takip dönem özeti API · backend · S
  - Dönem içi kullanım, kalan ve sınır aşımı (K2)
  - T2.4.1 buna bağlıdır

### E2.5 · Defterler ve sayfalar · bağımlılık: F1, T0.6.2
- **T2.5.1** · Defter ve sayfa şeması · backend · S
  - Kullanıcının varsayılan defterinin otomatik oluşturulması
- **T2.5.2** · Collab sunucusu · backend · L
  - `/collab/:page` uç noktası
  - y-sync protokolü
  - Bağlantıda yetki kontrolü (EDIT yoksa salt okunur)
  - Güncellemelerin kalıcı olarak saklanması
- **T2.5.3** · Snapshot ve sıkıştırma işi · backend · M
  - Arama için `plain_text` çıkarımı
- **T2.5.4** · Sürüm geçmişi API ve eski sürüme dönüş · backend · M
- **T2.5.5** · Süreç sayfası · backend · M
  - Otomatik oluşturma
  - Sunucunun sayfaya tarihli satır eklemesi
  - Kayıttaki `note_block_id` bağı (S1–S3, T3)
- **T2.5.6** · İstemci: defter listesi ve sayfa ağacı · client · M
- **T2.5.7** · İstemci: TipTap editörü (web) · client · L
  - Yjs sağlayıcısı
  - Araç çubuğu (Y3, Y4)
- **T2.5.8** · Embed'ler ve link önizlemesi · client · M
  - Sunucu tarafında oEmbed/meta proxy'si
  - SSRF koruması
- **T2.5.9** · İstemci: sayfa bağlama arayüzü · client · S
  - Bağlamadan önce önizleme diyaloğu
- **T2.5.10** · İstemci: son durum satırı · client · S
  - Nesne kartlarında ve detayında (S3)

### E2.6 · Work Session (kişisel) · bağımlılık: E1.2
- **T2.6.1** · Şema ve timer durum makinesi API · backend · M
  - W1–W3
- **T2.6.2** · Dilim log'u ve istatistik API · backend · M
  - W4, W5
- **T2.6.3** · İstemci: timer ekranı · client · L
  - Pomodoro, kronometre ve mola modları
  - Duraklatınca bağlı nesneyi değiştirme
  - Dilim log'u
- **T2.6.4** · İstemci: geçmiş ve istatistik ekranı · client · M

### E2.7 · Ana sayfa, takvim ve arama · bağımlılık: E2.1, E2.2, E2.3
- **T2.7.1** · "Bugün" API ve unutulanlar sorgusu · backend · M
  - H1–H6
- **T2.7.2** · İstemci: Bugün ekranı · client · M
- **T2.7.3** · Takvim API · backend · M
  - Görev tarihleri, rutin tekrarları, hedef aralıkları
- **T2.7.4** · İstemci: takvim görünümleri · client · L
  - Gün, hafta ve ay
- **T2.7.5** · Arama · backend · M
  - `tsvector`, Türkçe yapılandırma, trigram
  - `item_access` filtresi (AR1, AR2)
- **T2.7.6** · İstemci: global arama · client · M
  - Klavye kısayolu
  - Sonuç listesi
- **T2.7.7** · E2E: kalan kritik akışlar için Playwright testleri · client · M
  - Görev ve kanban, hedef ilerlemesi, takip kaydı, çalışma oturumu, arama, takvim
  - F2 çıkış kontrolünde eklendi

### E2.8 · Bildirim merkezi (uygulama içi) · bağımlılık: E1.2
- **T2.8.1** · Bildirim şeması, API ve tercihler · backend · M
  - BL1, BL3
- **T2.8.2** · İstemci: bildirim merkezi · client · S

### Faz içi düzenlemeler (sonradan açılan)
- **T2.0.1** · Tekrarlayan oturum kurallarının CLAUDE.md'ye taşınması · docs · S (#315)

---

## F3 · Sosyal ve ortak kullanım

**Amaç:** Arkadaşlarla ortak görev, rutin, defter ve çalışma oturumu kullanılabilmesi. Tüm görünürlük kurallarının testle güvence altına alınması.

**Çıkış kriteri:**
- Takımlara bağlı olmayan V1–V12 senaryoları aktif ve yeşil. Takım senaryoları (`T5.1.x`) F5'te açılır.
- İki arkadaş ortak tüm akışları kullanabiliyor.

### E3.1 · Arkadaşlık · bağımlılık: F2
- **T3.1.1** · Arkadaşlık API · backend · M
  - İstek gönderme, kabul, red, arkadaşlıktan çıkarma, engelleme
  - Hız sınırları ve tekrar istek bekleme süresi (AK1, AK2)
- **T3.1.2** · İstemci: arkadaşlar ekranı · client · M
  - İstek kutusu
  - Profil kartı

### E3.2 · Ortak nesneler · bağımlılık: E3.1
- **T3.2.1** · Nesneye üye davet etme ve çıkarma · backend · M
  - Sahip, sorumlu ve izleyici rolleri (N2, G5, V1, V5)
- **T3.2.2** · Miras görünürlüğün uçtan uca çalışması · backend · M
  - V2–V4, V8
  - Önizleme uyarıları (V7)
- **T3.2.3** · Alt kırılım atama · backend · S
  - G4
- **T3.2.4** · Arkadaş filtresi · backend · S
  - F3
- **T3.2.5** · İstemci: üye yönetimi · client · M
  - Davet bildirimleri
  - Kabul ve red
- **T3.2.6** · Takım dışı görünürlük testlerinin tamamlanması · test · M
  - `T3.x` etiketli `#[ignore]` testlerin tamamı aktif; takımlara bağlı `T5.1.x` senaryoları F5'e kalır

### E3.3 · Ortak rutinler · bağımlılık: E3.2
- **T3.3.1** · Tamamlama modları · backend · M
  - Ortak havuz ve herkes ayrı (R5)
  - Ortak streak (R10)
- **T3.3.2** · Nöbet/rotasyon ve takas · backend · M
  - R6
- **T3.3.3** · İstemci: ortak rutin görünümü · client · M
  - Kim, ne zaman yaptı
  - Rotasyon arayüzü
- **T3.3.4** · Ortak rutin hatırlatmalarının sorumlulara gitmesi · backend · S (#348)
  - Rotasyonda o tekrarın sorumlusu; sabit sorumlularda hedefine ulaşmamış kişiler (R13, R6, R5)

### E3.4 · Ortak defterler · bağımlılık: E3.2
- **T3.4.1** · Defter üyeliği API · backend · S
  - editor ve viewer rolleri (Y2)
- **T3.4.2** · Canlı imleçler ve farkındalık (awareness) · client · S
  - Y3
- **T3.4.3** · İstemci: defter paylaşım arayüzü · client · S
  - "Ortak" rozeti

### E3.5 · Sosyal etkileşimler · bağımlılık: E3.1
- **T3.5.1** · Dürtme · backend · S
  - Aynı kişiye günde en fazla 1 (AK3)
  - Engellenen kişi dürtemez
- **T3.5.2** · Emoji tepkileri · backend · S
  - AK4
- **T3.5.3** · İstemci: dürtme, tepkiler ve yan yana ilerleme görünümü · client · M
  - AK5
- **T3.5.4** · Takip kayıtlarına emoji tepkisi · backend + client · S
  - AK4 (sahip kararı 2026-11-28: "kayıtlar" takip kayıtlarını kapsar)

### E3.6 · Ortak Work Session · bağımlılık: E2.6, E3.1
- **T3.6.1** · Ortak oturum altyapısı · backend · M
  - Katılımcılar
  - Ortak timer olayları
  - Kişisel dilimler (W6)
- **T3.6.2** · İstemci: ortak oturum · client · M
  - Davet etme ve katılma
  - Canlı timer

### E3.7 · E-posta · bağımlılık: T0.3.3
- **T3.7.1** · E-posta sağlayıcısı entegrasyonu · backend · M
  - Davet, doğrulama ve şifre sıfırlama şablonları

### Faz içi düzenlemeler (sonradan açılan)
- **T3.0.1** · Takım görünürlük testlerinin F5 çıkış kriterlerine taşınması · docs · S (#289)
- **T3.0.2** · ROADMAP'in açılmış issue'larla eşitlenmesi ve T1.5.7'nin bölünmesi · docs · S (#349)
- **T3.0.3** · Görev durumunun öğeye yazılması (açık, tamamlandı) · backend · S (#351)
  - F1 durum filtresi için; T1.5.7'nin bağımlılığı

---

## F4 · Masaüstü, mobil ve kapalı beta

**Amaç:** Uygulamanın tüm platformlarda çalışması ve eş-dost kapalı betasının başlaması.

**Çıkış kriteri:**
- `.dmg`, `.exe`, `.apk` ve `.ipa` dosyaları üretiliyor.
- Push bildirimleri çalışıyor.
- Hesap silme ve veri dışa aktarma hazır.
- Beta kullanıcıları uygulamayı kullanıyor.

> **Not (ADR-0023, 2026-11-22):** E4.1'in dağıtım ve güncelleme görevleri ile E4.2'deki T4.2.5–T4.2.7, sahibin kararıyla F1'den önce yapılır.

> **Not (ADR-0024, 2026-11-22):** Kalan platform işleri (T4.1.2, T4.2.1–T4.2.3) ve beta paketlerinin çıkarılması tüm fazlar bittikten sonra yapılır. Ücretli Apple Developer hesabı gerektiren iş yapılmaz; iOS push kapsam dışıdır. T4.2.3 sadece Android'de, FCM ile yapılır. T4.3.3 yasal onay altyapısına dönüştü; metinler T4.3.6'ya taşındı ve en sona kaldı. T4.3.4 (uygulama içi geri bildirim) en sona kaldı; beta geri bildirimleri GitHub issue'larıyla toplanır. T4.4.2 ADR-0021 gereği yapılmaz.

> **Not (ADR-0026, 2026-12-04):** T4.1.2 en sondan çıkarıldı ve F7 işleriyle birlikte şimdi yapılır. iOS'a özgü işler kalktı.

> **Not (ADR-0032, 2026-12-12):** Bu fazın görevleri eski istemci (Expo, Tauri) içindi. Paketler, güncelleme ve platform işleri yeni istemcide E8.8'de yapılır; Linux kapsam dışıdır.

### E4.1 · Masaüstü · bağımlılık: T0.6.3
- **T4.1.1** · Tauri 2 uygulaması · infra · M
  - Web build'inin paketlenmesi
  - Pencere yönetimi
  - Bearer oturum (güvenli depo) ve Rust WebSocket (ADR-0020)
- **T4.1.2** · Masaüstü bildirimleri · client · S
- **T4.1.3** · Build matrisi · infra · M
  - GitHub Actions ile `.dmg`, `.exe` ve AppImage, GitHub Releases
- **T4.1.4** · Masaüstü otomatik güncelleme · client · M
  - `tauri-plugin-updater`, imzalı güncellemeler (ADR-0023)
- **T4.1.5** · Masaüstü deep link · client · S
  - T4.1.1'den ayrıldı

### E4.2 · Mobil
- **T4.2.1** · Android uyumluluk turu · client · L
  - iOS kısmı ADR-0026 ile kalktı
  - Navigasyon, klavye davranışı, güvenli alanlar, jestler
- **T4.2.2** · Mobil editör · client · M
  - 10tap-editor entegrasyonu
- **T4.2.3** · Android push bildirimleri (FCM) · backend · M
  - Cihaz token yönetimi
- **T4.2.4** · Web Push · backend · S
- **T4.2.5** · Mobil paketler (CI) · infra · M
  - APK, iOS simülatör paketi ve imzasız `.ipa`; EAS Build yerine kendi CI'ımız (ADR-0023)
- **T4.2.6** · Mobil OTA güncellemeleri · client · M
  - `expo-updates`, kendi sunucumuzdan (ADR-0023)
- **T4.2.7** · Minimum desteklenen istemci sürümü · backend · S

### E4.3 · Beta öncesi zorunlular
- **T4.3.1** · Hesap silme akışı · backend · M
  - Sahiplik devri rehberi
  - 30 gün sonra otomatik devir ve silme işi (HS2)
- **T4.3.2** · Veri dışa aktarma · backend · M
  - JSON ve Markdown (HS3)
- **T4.3.3** · Yasal onay altyapısı · backend · M
  - Yer tutucu metinli sayfalar, kayıtta zorunlu onay, onay sürümünün kaydı (HS5)
- **T4.3.4** · Uygulama içi geri bildirim ve hata bildirimi · client · S
- **T4.3.5** · Haftalık özet · backend · M
  - Hesaplama işi
  - E-posta ve uygulama içi gösterim (OZ1)
- **T4.3.6** · Yasal metinler · docs · S
  - Gizlilik politikası, KVKK aydınlatma metni, kullanım koşulları (HS5); en sona
- **T4.3.7** · Atama bildirimleri · backend · S (#407)
  - BL2; F3 sonunda eksik bulundu
- **T4.3.8** · Paylaşım değişikliği bildirimleri · backend · S (#408)
  - BL2, V9
- **T4.3.9** · Unutulanlar hatırlatması · backend · S (#409)
  - BL2, H4

### E4.4 · Beta
- **T4.4.1** · Beta kurulum dokümanı · docs · S
  - Her platform için kurulum talimatları
  - İmzasız uygulama uyarılarının nasıl geçileceği
- **T4.4.2** · Production ortamının staging'den ayrılması · infra · M
- **T4.4.3** · Beta başlangıcı · docs · S
  - Geri bildirimleri sınıflandırma ve önceliklendirme süreci

### Faz içi düzenlemeler (sonradan açılan)
- **T4.0.1** · Canlı ortam ve sürüm düzeninin CLAUDE.md'de özetlenmesi · docs · S (#128)
- **T4.0.2** · Web öncelikli iş akışının yazılması ve platform sürümlerinin ertelenmesi · docs · S (#176)

---

## F5 · Takımlar

**Amaç:** Takımların rol ve yetkilerle birlikte görev, rutin, hedef ve defter kullanabilmesi.

**Çıkış kriteri:** Bir takım rol matrisiyle birlikte tüm çekirdek özellikleri kullanabiliyor. Büyük takım performans testi geçiyor. Kalan `T5.1.x` görünürlük senaryoları açıldı; V1–V12 paketinin tamamı aktif ve yeşil.

### E5.1 · Takım temeli · bağımlılık: F3
- **T5.1.1** · Takım ve üyelik · backend · M
  - `teams`, `team_members`
  - Katılım daveti, kabul ve red (TK1, TK2)
- **T5.1.2** · Roller ve yetki matrisi · backend · L
  - `PermissionService` entegrasyonu (TK3)
- **T5.1.3** · Takım nesneleri · backend · M
  - Sahip takım
  - Görünürlük modu: tüm takım veya sadece atananlar (V12)
  - Sorumlu ve izleyici rolleri (TK4)
- **T5.1.4** · Takım etiketleri · backend · M
  - E3
  - İstemcide takım rengi ve ayırt edici stil
- **T5.1.5** · Takım defterleri · backend · M
  - Y2
- **T5.1.6** · Takımdan ayrılma · backend · S
  - TK7
- **T5.1.7** · Filtre çubuğunda takım · client · S
  - T1.5.7'den ayrıldı; takım listesi ve kayıtlı görünümde saklama (F1, F3)
- **T5.1.8** · Görev, rutin, hedef ve takipte takım sahipliği · backend · M
  - T5.1.3'ten çıktı; takım adına oluşturma ve takım içi doğrudan atama (V12, TK2, TK4)

### E5.2 · Takım arayüzü · bağımlılık: E5.1
- **T5.2.1** · Takım ayarları sayfası · client · L
  - TK5
- **T5.2.2** · Takım panosu · client · L
  - TK6
- **T5.2.3** · Aktivite log görünümü ve filtreleri · client · M
- **T5.2.4** · Büyük takımlarda erişim hesabı performans testi · test · M
  - 1000 üye ve 50 bin nesne
- **T5.2.5** · Takım nesnesi oluşturma ve görünürlük modu · client · M
  - T5.1.3'ten çıktı; sahip seçimi, mod, sorumlular ve izleyiciler; genişletmeden önce uyarı (V12, V7)
- **T5.2.6** · Takıma e-postayla davet · backend · S
  - T5.2.1 için; hesap varlığı sızmaz (TK2, AK2)
- **T5.2.7** · Takım panosu ve aktivite filtresi uçları · backend · M
  - T5.2.2 ve T5.2.3 için (TK6, A2)
- **T5.2.8** · "Aktivite log'unu görme" hakkının uygulanması · backend · S
  - TK3, A2
- **T5.2.9** · Takım rolü değişikliğinde yalnız değişen kullanıcının erişimini hesaplama · backend · M
  - T5.2.4 ölçümünden çıktı (V8, V10, §6.4)

---

## F6 · Modül sistemi ve modül paketleri

**Amaç:** Modül altyapısını kurmak ve ilk modül paketlerini yayınlamak.

**Çıkış kriteri:** Abonelik ve bütçe paketi kullanılabiliyor. Modüller kullanıcı veya takım bazında açılıp kapatılabiliyor.

### E6.1 · Modül altyapısı · bağımlılık: F2
- **T6.1.1** · `ModuleManifest`, modül kaydı, açma ve kapama · backend · M
  - M1
- **T6.1.2** · İstemci modül kaydı (registry) · client · M
  - Modülün rotası, ana sayfa widget'ı ve nesne kartı

### E6.2 · Abonelik ve bütçe paketi · bağımlılık: E6.1
- **T6.2.1** · Bütçe takibi · backend+client · M
  - Kategoriler
  - Aylık sınır
- **T6.2.2** · Abonelik takibi · backend+client · M
  - Yenileme tarihleri ve hatırlatma
  - Bütçeye otomatik kayıt

### E6.3 · Sonraki modüller · bağımlılık: E6.1
- **T6.3.1** · Dizi/film takibi · backend+client · L
  - Arkadaşla ortak ilerleme
- **T6.3.2** · Kitap ve kurs takibi · backend+client · M
- **T6.3.3** · Kalori takibi · backend+client · M
- **T6.3.4** · Eşya takibi · backend+client · M

---

## F7 · Monetizasyon, entegrasyonlar ve yayın

**Amaç:** Gelir modelini devreye almak, dış entegrasyonları eklemek ve uygulamayı mağazalarda yayınlamak.

> **Not (ADR-0026, 2026-12-04):** iOS'a çıkış iptal; App Store yayını askıda, Play Store yayını yok; kod imzalama yapılmaz. Şu işler öne alındı ve bu sırayla yapılır: T7.3.3, T7.2.3, T4.1.2, T7.3.1 (haftalık/aylık/yıllık Wrapped), T7.3.2 (iOS hariç), T7.4.3. Bunlar için yeni native kod ve paket serbesttir; bitince yeni masaüstü ve mobil paketler çıkar.

> **Not (sahip kararı, 2026-11-27):** F7'nin monetizasyon, takvim, Wrapped, widget ve yayın işleri betada gerekmez. Bunlar v1 sürümünde, herkese açılırken yapılır; board'da "Going to be done in the release" sütununda ve `zamanlama:sürüm` etiketlidir. Ücretli paketlerin içeriği henüz belirlenmedi. F7'de şimdilik yalnız T7.3.3 (şablon galerisi ve mağazası altyapısı) yapılır.

### E7.1 · Monetizasyon
- **T7.1.1** · Paket tanımı ve yetkilendirme (entitlement) altyapısı · backend · M
- **T7.1.2** · Web ve masaüstü ödeme (Stripe) · backend · L
- **T7.1.3** · Mobil mağaza içi satın alma · backend+client · L
  - RevenueCat değerlendirmesi ve entegrasyonu (GM2)

### E7.2 · Takvim entegrasyonları
- **T7.2.1** · iCal feed · backend · S
- **T7.2.2** · Google Takvim ve Apple Takvim · backend · L
- **T7.2.3** · Uygulama içi takvimin C1'e göre gözden geçirilmesi · backend+client · M (#454)
  - Gün, hafta ve ay görünümlerindeki eksik ve hatalar; dış entegrasyon yok (ADR-0026)

### E7.3 · Etkileşim
- **T7.3.1** · Wrapped: haftalık, aylık, yıllık · backend+client · L
  - OZ2–OZ6; hesaplar haftalık özetle (`app::weekly`) ortak; ana sayfa kartları (ADR-0026)
- **T7.3.2** · Widget'lar · client · L
  - Android ana ekran widget'ı (Expo config plugin ile native kod)
  - macOS menü çubuğu (Tauri tray)
  - iOS widget'ı yok (ADR-0026)
- **T7.3.3** · Şablon galerisi ve mağazası altyapısı · backend+client · L
  - Şablon modeli, galeri, şablondan oluşturma; ödeme ve herkese açık yayımlama yok

### E7.4 · Yayın
- ~~**T7.4.1** · Kod imzalama · infra · M~~ · yapılmayacak (ADR-0026)
- ~~**T7.4.2** · App Store ve Play Store yayını · infra · M~~ · App Store askıda, Play Store yok (ADR-0026)
- **T7.4.3** · Masaüstü otomatik güncelleme · infra · M
  - Tauri updater; imzasız paketlerle uçtan uca deneme

### E7.5 · Etiket şeridi ve etiketlerle düzenleme · sahip kararı (2026-12-04)
- **T7.5.1** · PRD, ADR ve ROADMAP güncellemesi · docs · S (#464)
  - E4 güncellendi, E5–E8 eklendi; ADR-0027
- **T7.5.2** · Oluşturma formlarında ve tüm detaylarda etiket seçimi · client · M (#465)
  - G1, E8; T2.1.4'te atlanan görev formu etiketleri dahil
- **T7.5.3** · Etiket yönetimi ekranı · client · M (#466)
  - E4, TK3
- **T7.5.4** · Seçili etiketlere ait görünür nesne kimlikleri uç noktası · backend · S (#467)
  - E2, E6, ADR-0027
- **T7.5.5** · Üst etiket şeridi ve uygulama geneli etiket filtresi · client · L (#468)
  - E5, E6, E7

### E7.6 · Arayüz sadeleştirme ve yeni yerleşim · sahip kararı (2026-12-04) (#474)
- **T7.6.1** · PRD, ADR-0028 ve ROADMAP güncellemesi; tasarım skill'lerinin kurulumu · docs · S (#475)
  - `UX1`–`UX7`, `E5a` eklendi; `E5`, `E6`, `G7` güncellendi; `Y6`, `W7`; ADR-0028
- **T7.6.2** · İkon dili: ikon düğme bileşeni ve metin düğmelerinin ikonlaşması · client · L (#476)
  - `UX1`
- **T7.6.3** · Bağlamsal uyarılar: kritik olmayan kural uyarıları yalnız ihlal anında · client · M (#477)
  - `UX2`, `G2`
- **T7.6.4** · Görevlerde liste görünümünün ve kart "Taşı" düğmesinin kaldırılması · client · S (#478)
  - `G7`
- **T7.6.5** · Nesne detaylarının açılır pencerede (modal) açılması · client · L (#479)
  - `UX3`
- **T7.6.6** · Detay modallarında kişi ve çark ikonları · client · M (#480)
  - `UX5`
- **T7.6.7** · Modalların kompakt ve ekranı kullanan yerleşimi · client · L (#481)
  - `UX4`
- **T7.6.8** · Üst çubuk: bildirimler, arkadaşlar, arama, takvim, kullanıcı menüsü · client · L (#482)
  - `UX6`
- **T7.6.9** · Etiket şeridinin üst çubuk altına taşınması, solma ve kaydırma okları · client · M (#483)
  - `E5`
- **T7.6.10** · Arama kutusundan etiket filtresi · client · M (#484)
  - `E6`
- **T7.6.11** · Etiket sırası tercihi ve son kullanım (sunucu) · backend · S (#485)
  - `E5a`
- **T7.6.12** · Etiket sırası tercihi (istemci) · client · M (#486)
  - `E5a`
- **T7.6.13** · Defterler: iç sol menüde sayfalar, defter değiştirici · client · L (#487)
  - `Y6`
- **T7.6.14** · Work Session: oturum solda, geçmiş ve istatistik sağda widget · client · M (#488)
  - `W7`
- **T7.6.15** · Animasyon cilası ve Impeccable tasarım denetimi · client · M (#489)
  - `UX7`
- **T7.6.16** · Ayarlar'da tema seçimi: sistem, açık, koyu (cihaza özel) · client · S (#505)
  - `UX8`
- **T7.6.17** · Etiket şeridinde yalnız kendi sıra; "son kullanılanlar önde" kaldırıldı · client, backend · S (#507)
  - `E5a`
- **T7.6.18** · Kullanılmayan "son kullanılanlar" izlerinin kaldırılması (daraltma) · backend · S (#508)
  - `E5a`

### E7.7 · Beta geri bildirimleri · sahip kararı (2026-12-06) (#510)
> Sahibin beta denemesinden gelen geri bildirim turu (ADR-0029, ADR-0030). Bu epic ertelenmiş F7 işlerine bağımlı değildir; "F7'yi yap" dendiğinde bu epic ve ertelenmemiş işler alınır.
- **T7.7.1** · 2026-12-06 geri bildirim kararlarının PRD, ADR ve ROADMAP'e işlenmesi · docs · M (#511)
  - PRD §2.1, §5–§13 · ADR-0029, ADR-0030
- **T7.7.2** · Yanıtlanan davetlerin temizlenmesi ve redde davet edene bildirim · backend, client · S (#512)
  - `BL2`, `BL4`, `G5`
- **T7.7.3** · Okunan bildirimlerin "Okundu" sekmesine taşınması · client · S (#513)
  - `BL4`
- **T7.7.4** · Üye ekleme uyarısında bağlı nesnelerin adları · backend, client · S (#514)
  - `V7`
- **T7.7.5** · Notta eklenen kişinin sahibi görmesi ve silme mesajı · backend, client · S (#515)
  - `V6`, `Y5`
- **T7.7.6** · Oturum davetinin bildirimlere düşmesi ve "herkes için kapat" ekranı · backend, client · S (#516)
  - `W6`, `BL2`
- **T7.7.7** · Rutin tamamlanma modunun sürümlenmesi ve "herkes ayrı" sayım hatası · backend, client · L (#517)
  - `R5`, `R5a`, `R9`–`R11`, ARCHITECTURE §7.2, §7.4
- **T7.7.8** · Ortak rutinler için iki hesaplı test matrisi · backend · M (#518)
  - `R5`, `R5a`, `R6`, `R7`, `R9`, `R10`
- **T7.7.9** · İnce, temaya uygun kaydırma çubukları · client · S (#519)
  - `UX10`
- **T7.7.10** · Hesap tercihi tarih biçimi; maskeli ve takvimli tarih alanı · backend, client · L (#520)
  - `UX9`
- **T7.7.11** · Rutin saat seçicisinde ayrı saat ve dakika · client · S (#521)
  - `R13`, `UX9`
- **T7.7.12** · Benzersiz kullanıcı adı: kayıt, kurallar ve migration (genişlet) · backend, client · M (#522)
  - `AK6`, §13
- **T7.7.13** · Arkadaşı yalnız kullanıcı adıyla bulma ve ekleme · backend, client · M (#523)
  - `AK1`, `AK6`, `V1`
- **T7.7.14** · Modal Ayarlar; kullanıcı adı ve şifre değiştirme · backend, client · M (#524)
  - `UX6`, §13
- **T7.7.15** · Alt kırılımsız görev oluşturmanın engellenmesi · backend, client · S (#525)
  - `G2`, `UX2`
- **T7.7.16** · Kanban sütun başlığı: renk, taşıma okları, yerinde ad değiştirme, silme · backend, client · M (#526)
  - `G6`, `G6a`
- **T7.7.17** · Detaylarda etiketlerin altında bağlı nesneler kutusu · client · M (#527)
  - `UX12`, `UX5`
- **T7.7.18** · Aramalı ve çoklu seçimli kişi seçici · client · S (#528)
  - `UX13`
- **T7.7.19** · Görev ve rutinin adım adım oluşturulması, düzenlenebilir özet · client · L (#529)
  - `UX11`, `G1`, `R1`
- **T7.7.20** · Hedef ilerlemesinde eşit ağırlık · backend, client · S (#530)
  - `D3`, `D6`, ARCHITECTURE §7.3
- **T7.7.21** · Hedef tarihlerinin sonradan düzenlenmesi · backend, client · S (#531)
  - `D1`, `D5`, `D7`
- **T7.7.22** · Görev, rutin, hedef, takip ve defterde sahiplik devri · backend, client · L (#532)
  - `N1`, `N5`, `V5`, `V6`, ADR-0029
- **T7.7.23** · Hedefe bağlama kuralları ve hedef yoluyla üyelik · backend, client · L (#533)
  - `D2`, `D8`, `D9`, `V5`, `V7`, `V8`, ADR-0029
- **T7.7.24** · Bekleyen erişim istekleri ve hedefteki sarı uyarı · backend, client · M (#534)
  - `D10`, ADR-0029
- **T7.7.25** · Hedefin adım adım oluşturulması ve isteğe bağlı bağlama adımları · client · M (#535)
  - `UX11`, `D8`
- **T7.7.26** · Takip kaydını ve takibi silme · backend, client · M (#536)
  - `K4`, `N4`, `V6`
- **T7.7.27** · Kayıt notunun yalnız kayıtlar listesinde kalması · backend, client · S (#537)
  - `T2`, `T3`, `S1`
- **T7.7.28** · Takip oluşturmanın hazır kalıplar ve sade dille yenilenmesi · backend, client · L (#538)
  - `T1`, `K1`, `K5`
- **T7.7.29** · Rutin–takip bağı ve üye eşitleme · backend, client · L (#539)
  - `R14`, `T4`, ADR-0007
- **T7.7.30** · Ortak rutin modları için cümle etiketleri · client · S (#540)
  - `R5`
- **T7.7.31** · Bağlama seçicisinde nesne türü; uyarı yalnız yeni erişimde · client · S (#541)
  - `V7`, `UX2`
- **T7.7.32** · Editör üst çubuğu: bağlı nesneler, üyeler, varlık · client · M (#542)
  - `Y3`, `Y9`
- **T7.7.33** · Editör araç çubuğunda seçili durum ve tutarlı kutucuk · client · S (#543)
  - `Y4`, `UX1`
- **T7.7.34** · Editör tabloları: satır/sütun ekle-çıkar, iç içe yok, satır kaydırma · client · M (#544)
  - `Y4`
- **T7.7.35** · Sayfa düzeyinde paylaşım, silinemeyen varsayılan defter, sayfa taşıma (sunucu) · backend · L (#545)
  - `Y2`, `Y5`, `Y7`, `Y8`, `V2`, `V7`, ADR-0029
- **T7.7.36** · Sayfa paylaşımı ve taşıma (istemci) · client · M (#546)
  - `Y2`, `Y7`, `Y8`
- **T7.7.37** · Miras sayfa yetkisinin bağlı nesnedeki rolü izlemesi · backend · M (#547)
  - `V3`, ADR-0029
- **T7.7.38** · Sayfa bağlamanın etkisini anlatma; bağlama yalnız sahipte · client · S (#548)
  - `V4`, `V7`, `B2`
- **T7.7.39** · Work Session giriş ekranında açık oturumlar listesi · client · M (#549)
  - `W10`, `W1`, `W6`
- **T7.7.40** · Düzenlenebilir pomodoro süreleri ve oturuma ait bitiş davranışı · backend, client · M (#550)
  - `W2`, `W8`
- **T7.7.41** · Dilimlerde duraklat/devam/durdur saatlerinin loglanması · backend, client · M (#551)
  - `W4`
- **T7.7.42** · Pomodoro bitince bildirim ve isteğe bağlı zil · client · S (#552)
  - `W9`, `BL1`
- **T7.7.43** · Nesne bazında oturum istatistiği: toplam, sayı, ortalama · backend, client · M (#553)
  - `W5`, `W7`
- **T7.7.44** · Bağlı nesneleri taşıyan hedef şablonları · backend, client · L (#554)
  - `ŞB1`, `ŞB2`
- **T7.7.45** · Şablonu seçili veya tüm arkadaşlarla paylaşma · backend, client · M (#555)
  - `ŞB3`, `V1`
- **T7.7.46** · Kullanılmayan kolonların kaldırılması: görünen ad, hedef ağırlıkları (daraltma) · backend · S (#556)
  - `AK6`, `D3`
- **T7.7.47** · Kişi adının her yerde kullanıcı adı olarak gösterilmesi (taşıma; T7.7.46'dan önce) · backend, client · M (#569)
- **T7.7.48** · Takıma kullanıcı adıyla davet (e-postayla davet kalkar, AK6) · backend, client · S (#572)
  - `AK6`
- **T7.7.49** · Geniş ekranda yalnız bağlantıyla görülen sayfanın, kişinin göremediği deftere yönlendirilmeden açılması (V3) · client · S (#601)
  - `V3`
- **T7.7.50** · Paylaşılan bir nesne değişince onu gören herkese `item.changed` gönderilmesi; ekranlar yeniden yüklemeden yenilenir (ARCHITECTURE §10.1) · backend · L (#611)
  - Olay yalnız id ve kind taşır; nesneyi göremeyen kişiye gitmez. Etiket, bağlantı ve davet gibi diğer üyelerin fark etmemesi gereken değişiklikler olay üretmez (V9, E2, G5).

### E7.8 · Tasarım dili 1.0 · sahip kararı (2026-12-11) (#617)
Kaynak: `design/` (Routune tasarım dili 1.0). Çelişkide PRD esastır (`UX14`). Veri modeli isteyen tasarım parçaları sahip onayına kadar açılmaz (ADR-0031).
- **T7.8.1** · PRD, ADR-0031 ve ROADMAP güncellemesi; tasarım paketinin repoya alınması · docs · S (#618)
- **T7.8.2** · Tasarım değişkenleri ve yazı tipleri (Gündüz / Akşam) · client · M (#619)
- **T7.8.3** · Temel bileşenler ve etkileşim durumları · client · L (#620)
- **T7.8.4** · Tasarım simge seti (react-native-svg) · client · M (#621)
- **T7.8.5** · Kenar menü (Odak / Takip / Düzen), üst çubuk ve dar ekran çekmecesi · client · L (#622)
- **T7.8.6** · Bugün ekranı · client · L (#623)
- **T7.8.7** · Otomatik tema: 19:00–07:00 Akşam · client · S (#624)
- **T7.8.8** · Görevler panosu · client · L (#625)
- **T7.8.9** · Rutinler ekranı · client · M (#626)
- **T7.8.10** · Hedefler ekranı · client · M (#627)
- **T7.8.11** · Takipler ekranı · client · M (#628)
- **T7.8.12** · Çalışma oturumu ve odak modu · client · L (#629)
- **T7.8.13** · Defter yerleşimi ve "/" blok menüsü · client · L (#630)
- **T7.8.14** · Yeni görev ve yeni rutin pencereleri · client · M (#631)
- **T7.8.15** · Nesne detayı: geniş ekranda sağdan panel · client · M (#632)
- **T7.8.16** · ⌘K komut paleti ve klavye kısayolları · client · L (#633)
- **T7.8.17** · Tamamlama sonrası "Geri al" bildirimi · client · M (#634)
- **T7.8.18** · Tasarımı olmayan ekranlara tasarım dilinin uygulanması · client · L (#635)
- **T7.8.19** · Eski renk ve yazı belirteçlerinin kaldırılması (daraltma) · client · S (#636)
- **T7.8.20** · 2026-12-12 sahip kararlarının kaydı (`R15`, `D11`, `D12`) · docs · S (#656)
- **T7.8.21** · Rutin kartında son 7 gün şeridi · client · S (#657)
- **T7.8.22** · Hedefe "tamamlandı" durumu · backend, client · M (#658)
- **T7.8.23** · Görev ve rutin oluştururken hedef seçimi · client · M (#659)

### Faz içi düzenlemeler (sonradan açılan)
- **T7.0.1** · F7'nin sürüm işlerinin "release" sütununa alınması · docs · S (#405)
- **T7.0.2** · 2026-12-04 sahip kararlarının kaydı (ADR-0026) · docs · S (#453)
- **T7.0.3** · Paylaşım kartı mor gradyan yerine düz marka renginde (unslop-anything taraması) · client · S (#615)
---

## F8 · Slint istemcisi

**Amaç:** İstemciyi tamamen Rust + Slint'e taşımak ve WebView'a dayanan eski istemciyi kaldırmak (sahip kararı, 2026-12-12, ADR-0032). Platformlar: macOS, Windows, Android ve iOS (dağıtılmaz, derlemeye hazır tutulur).

**Çıkış kriteri:**
- Yeni uygulama macOS, Windows ve Android'de kurulup kullanılıyor; iOS derlemesi yeşil.
- Eski istemcinin karşıladığı her PRD kuralı yeni uygulamada karşılanıyor (T8.9.2).
- Mevcut sayfalar veri kaybı olmadan açılıyor ve birlikte düzenleniyor.
- Kurulu kullanıcılar yeni uygulamaya geçti; web uygulaması ve TypeScript kodu kaldırıldı.

> **Kapı:** Sahip T8.1.6'yı (#678) 2026-12-12'de onayladı; görev ve boyutlar spike sonuçlarına göre güncellendi ([rapor](F8-SPIKE-RAPORU.md)).

> **Not:** Kaynak kullanımı için ayrı bir ölçüm çalışması ve sayısal geçme şartı yoktur. Linux ve web kapsam dışıdır. Eski istemciye bağlı açık işlerin (F0, F4, F7) durumu sahip kararıyla güncellenir.

### E8.1 · Slint kararı ve teknik keşifler (#664)
Slint'e geçişin riskli parçalarını baştan denemek ve kararı ADR ile kesinleştirmek. **Bu epic bir kapıdır:** T8.1.6 sahibin onayıyla kapanmadan E8.2–E8.9 başlamaz.
- **T8.1.1** · Slint geçişi ve web'in dondurulması: ADR, PRD, ROADMAP ve CLAUDE.md · docs · M (#673)
- **T8.1.2** · Spike: dört platformda açılan Slint uygulaması · client, infra · L (#674)
  - Bağımlılık: T8.1.1
- **T8.1.3** · Spike: Slint'te yrs tabanlı zengin metin editörü · client · L (#675)
  - Bağımlılık: T8.1.2
- **T8.1.4** · Spike: Android ve iOS'ta metin girişi, seçim ve ekran okuyucu · client · M (#676)
  - Bağımlılık: T8.1.2, T8.1.3
- **T8.1.5** · Spike: kanban sürükle-bırak, uzun listeler ve hareket · client · M (#677)
  - Bağımlılık: T8.1.2
- **T8.1.6** · Geçiş kapısı: spike sonuçları ve sahip onayı · docs · S (#678)
  - Bağımlılık: T8.1.2, T8.1.3, T8.1.4, T8.1.5

### E8.2 · Rust istemci çekirdeği (#665)
Arayüzden bağımsız istemci katmanı: API, gerçek zamanlı kanal, durum, oturum, dil, test ve CI.
- **T8.2.1** · İstemci Cargo workspace'i ve modül sınırları · infra · M (#679)
  - Bağımlılık: T8.1.6
- **T8.2.2** · Sunucu ve istemcinin ortak sözleşme crate'i · backend, client · L (#680)
  - Bağımlılık: T8.2.1
- **T8.2.3** · HTTP istemcisi: bearer oturum, idempotency ve hata modeli · client · M (#681)
  - Bağımlılık: T8.2.2
- **T8.2.4** · Gerçek zamanlı kanal ve bağlantı politikası · client · L (#682)
  - Bağımlılık: T8.2.3
- **T8.2.5** · Durum katmanı: sorgular, geçersiz kılma ve Slint modelleri · client · L (#683)
  - Bağımlılık: T8.2.3, T8.2.4, T8.2.13, T8.2.14
- **T8.2.6** · Oturum token'ının dört platformda güvenli saklanması · client · M (#684)
  - Bağımlılık: T8.2.1
- **T8.2.7** · Dil, tarih, saat ve sayı biçimleri · client · M (#685)
  - Bağımlılık: T8.2.1
- **T8.2.8** · İstemci test altyapısı · client, infra · M (#686)
  - Bağımlılık: T8.2.1, T8.2.3
- **T8.2.9** · CI: dört platform derlemesi ve istemci kontrolleri · infra · M (#687)
  - Bağımlılık: T8.2.1
- **T8.2.10** · Cihaz tercihleri ve istemci loglaması · client · S (#688)
  - Bağımlılık: T8.2.1
- **T8.2.11** · Android'de TalkBack desteği · client · M (#761)
  - Bağımlılık: T8.2.1
- **T8.2.12** · Gerçek Android telefonda kare hızı ve metin girişi · client · M (#762)
  - Bağımlılık: T8.2.1
- **T8.2.13** · Ortak sözleşme: nesne, erişim, görev, rutin, hedef ve takip tipleri · backend · M (#764)
  - Bağımlılık: T8.2.2
- **T8.2.14** · Ortak sözleşme: defter, oturum, bildirim, sosyal, takım ve ek modül tipleri · backend · M (#765)
  - Bağımlılık: T8.2.2
- **T8.2.15** · İşletim sistemi olayları: ağ değişimi, uyku ve ön plana dönüş · client · M (#768)
  - Bağımlılık: T8.2.4
- **T8.2.16** · Oturum token'ının Windows'ta güvenilir silinmesi · client · S (#777)
  - Bağımlılık: T8.2.6

### E8.3 · Slint tasarım sistemi (#666)
Routune tasarım dili 1.0'ın (`design/`, `UX14`) Slint bileşenleri olarak kurulması.
- **T8.3.1** · Tasarım belirteçleri ve temalar · client, design · M (#689)
  - Bağımlılık: T8.2.10
- **T8.3.2** · Gömülü yazı tipleri ve simge seti · client, design · M (#690)
  - Bağımlılık: T8.3.1
- **T8.3.3** · Temel bileşenler · client, design · L (#691)
  - Bağımlılık: T8.3.2, T8.2.8
- **T8.3.4** · Katmanlar: pencere, panel, menü ve bildirim · client, design · L (#692)
  - Bağımlılık: T8.3.3
- **T8.3.5** · Seçiciler: tarih, saat, seçim listesi, kişi ve renk · client, design · L (#693)
  - Bağımlılık: T8.3.4, T8.2.7
- **T8.3.6** · Grafikler: ısı haritası, ilerleme ve takip grafiği · client, design · M (#694)
  - Bağımlılık: T8.3.1
- **T8.3.7** · Klavye, odak, ekran okuyucu ve hareket kuralları · client, design · L (#695)
  - Bağımlılık: T8.3.4
- **T8.3.8** · Bileşen galerisi · design · S (#696)
  - Bağımlılık: T8.3.3, T8.3.4, T8.3.5, T8.3.6
- **T8.3.9** · Başlık ve durum çubuğu seçilen temaya uyar · client · S (#782)
  - Bağımlılık: T8.3.1

### E8.4 · Kabuk, hesap ve ortak akışlar (#667)
Gezinme, giriş, ayarlar, arama ve tüm modüllerin kullandığı ortak pencereler.
- **T8.4.1** · Gezinme ve uygulama kabuğu · client · L (#697)
  - Bağımlılık: T8.3.4, T8.2.5
- **T8.4.2** · Kayıt, giriş, şifre sıfırlama ve yasal onay · client · L (#698)
  - Bağımlılık: T8.4.1, T8.2.6
- **T8.4.3** · Google ve Apple ile giriş · backend, client · L (#699)
  - Bağımlılık: T8.4.2
- **T8.4.4** · Bağlantı yok, güncelleme gerekli ve hata ekranları · client · M (#700)
  - Bağımlılık: T8.4.1, T8.2.4, T8.2.15
- **T8.4.5** · Ayarlar ve hesap yönetimi · client · L (#701)
  - Bağımlılık: T8.4.2, T8.3.5
- **T8.4.6** · Üyeler, bağlantılar ve görünürlük uyarıları · client · L (#702)
  - Bağımlılık: T8.4.1, T8.3.5
- **T8.4.7** · Nesne detay paneli ve adım adım oluşturma çatısı · client · L (#703)
  - Bağımlılık: T8.4.6
- **T8.4.8** · Etiketler ve uygulama geneli etiket filtresi · client · M (#704)
  - Bağımlılık: T8.4.1, T8.2.10
- **T8.4.9** · Arama, komut paleti ve klavye kısayolları · client · L (#705)
  - Bağımlılık: T8.4.7

### E8.5 · Çekirdek ekranlar (#668)
Görev, rutin, hedef, takip, Bugün, takvim ve Work Session ekranları.
- **T8.5.1** · Görev panosu · client · L (#706)
  - Bağımlılık: T8.4.7, T8.4.8
- **T8.5.2** · Görev oluşturma ve detayı · client · L (#707)
  - Bağımlılık: T8.5.1
- **T8.5.3** · Rutinler ekranı ve detayı · client · L (#708)
  - Bağımlılık: T8.4.7, T8.4.8, T8.3.6
- **T8.5.4** · Rutin oluşturma ve düzenleme · client · L (#709)
  - Bağımlılık: T8.5.3
- **T8.5.5** · Hedefler ekranı ve detayı · client · L (#710)
  - Bağımlılık: T8.4.7, T8.4.8, T8.3.6
- **T8.5.6** · Hedef oluşturma, nesne bağlama ve bekleyen erişim · client · L (#711)
  - Bağımlılık: T8.5.5
- **T8.5.7** · Takipler · client · L (#712)
  - Bağımlılık: T8.4.7, T8.4.8, T8.3.6
- **T8.5.8** · Takvim · client · L (#713)
  - Bağımlılık: T8.5.2, T8.5.4, T8.5.6
- **T8.5.9** · Work Session · client · L (#714)
  - Bağımlılık: T8.4.7
- **T8.5.10** · Ortak Work Session · client · M (#715)
  - Bağımlılık: T8.5.9
- **T8.5.11** · Bugün ekranı · client · L (#716)
  - Bağımlılık: T8.5.2, T8.5.4, T8.5.6, T8.5.9

### E8.6 · Defterler ve zengin metin editörü (#669)
Kendi editörümüz: yrs belgesi üzerinde, WebView'sız ve eski istemcinin belgeleriyle uyumlu.
- **T8.6.1** · Belge modeli: yrs ve mevcut sayfa şeması · client · L (#717)
  - Bağımlılık: T8.1.6
- **T8.6.2** · Metin yerleşimi, imleç ve seçim · client · L (#718)
  - Bağımlılık: T8.6.1, T8.3.3
- **T8.6.3** · Düzenleme komutları ve geri alma · client · L (#719)
  - Bağımlılık: T8.6.2
- **T8.6.4** · Ortak düzenleme, canlı imleçler ve kopma davranışı · client · L (#720)
  - Bağımlılık: T8.6.3, T8.2.4
- **T8.6.5** · Tablolar · client · L (#721)
  - Bağımlılık: T8.6.3
- **T8.6.6** · Araç çubuğu, "/" menüsü ve pano · client · L (#722)
  - Bağımlılık: T8.6.3
- **T8.6.7** · Gömülü içerik ve bağlantı kartları · client · M (#723)
  - Bağımlılık: T8.6.3
- **T8.6.8** · Mobilde editör · client · L (#724)
  - Bağımlılık: T8.6.6
- **T8.6.9** · Defter yerleşimi, paylaşım, taşıma ve sürüm geçmişi · client · L (#725)
  - Bağımlılık: T8.6.4, T8.4.6
- **T8.6.10** · Süreç sayfası · client · M (#726)
  - Bağımlılık: T8.6.9, T8.5.7
- **T8.6.11** · Editör dayanıklılık ve uyumluluk testleri · client · M (#727)
  - Bağımlılık: T8.6.4, T8.6.5, T8.6.7

### E8.7 · Sosyal, takımlar ve ek modüller (#670)
Kalan ekranların taşınması.
- **T8.7.1** · Arkadaşlar, dürtme ve tepkiler · client · M (#728)
  - Bağımlılık: T8.4.6
- **T8.7.2** · Bildirim merkezi ve tercihleri · client · M (#729)
  - Bağımlılık: T8.4.7
- **T8.7.3** · Takımlar, roller ve yetki matrisi · client · L (#730)
  - Bağımlılık: T8.4.6, T8.4.8
- **T8.7.4** · Takım panosu ve aktivite · client · M (#731)
  - Bağımlılık: T8.7.3, T8.5.5
- **T8.7.5** · Bütçe ve abonelik modülleri · client · M (#732)
  - Bağımlılık: T8.5.7
- **T8.7.6** · Kalori, dizi, kitap/kurs ve eşya modülleri · client · L (#733)
  - Bağımlılık: T8.7.5
- **T8.7.7** · Hedef şablonları · client · M (#734)
  - Bağımlılık: T8.5.6
- **T8.7.8** · Arşiv, çöp kutusu ve kayıtlı görünümler · client · M (#735)
  - Bağımlılık: T8.4.8
- **T8.7.9** · Haftalık özet ve Wrapped · client · M (#736)
  - Bağımlılık: T8.5.11

### E8.8 · Platform entegrasyonu ve dağıtım (#671)
macOS, Windows ve Android paketleri; iOS'un dağıtılmadan derlemeye ve dağıtıma hazır tutulması.
- **T8.8.1** · Masaüstü entegrasyonu: pencere, tepsi, tek örnek ve derin bağlantı · client · L (#737)
  - Bağımlılık: T8.4.1
- **T8.8.2** · Masaüstü bildirimleri ve zil sesi · client · M (#738)
  - Bağımlılık: T8.8.1, T8.7.2
- **T8.8.3** · macOS ve Windows paketleri · infra · M (#739)
  - Bağımlılık: T8.8.1, T8.2.9
- **T8.8.4** · Masaüstü otomatik güncelleme ve Tauri'den geçiş · client, infra · L (#740)
  - Bağımlılık: T8.8.3
- **T8.8.5** · Android paketi, imza ve izinler · client, infra · M (#741)
  - Bağımlılık: T8.4.2, T8.2.9
- **T8.8.6** · Mobil yaşam döngüsü: güvenli alan, geri, arka plan ve paylaşım · client · M (#742)
  - Bağımlılık: T8.4.1, T8.8.5
- **T8.8.7** · Android uygulama içi güncelleme · backend, client · M (#743)
  - Bağımlılık: T8.8.5, T8.4.4
- **T8.8.8** · Android bildirim kanalları, oturum bildirimi ve ana ekran widget'ı · client · L (#744)
  - Bağımlılık: T8.8.6, T8.5.9
- **T8.8.9** · iOS: dağıtım yapmadan derlemeye ve dağıtıma hazır tutma · client, infra · M (#745)
  - Bağımlılık: T8.8.6, T8.6.8
- **T8.8.10** · Kaynak kullanımı kontrolü · client, infra · M (#746)
  - Bağımlılık: T8.5.11, T8.6.9, T8.8.3, T8.8.5

### E8.9 · Geçiş ve eski istemcinin kaldırılması (#672)
Özellik eşitliği, kullanıcıların yeni uygulamaya alınması, web'in ve TypeScript kodunun kaldırılması.
- **T8.9.1** · E-posta bağlantıları ve yasal metinler için web'den bağımsız sayfalar · backend · M (#747)
  - Bağımlılık: T8.1.6
- **T8.9.2** · Özellik eşitliği turu · client · L (#748)
  - Bağımlılık: T8.5.8, T8.5.10, T8.5.11, T8.6.10, T8.6.11, T8.7.1, T8.7.4, T8.7.6, T8.7.7, T8.7.8, T8.7.9, T8.8.2, T8.8.8, T8.8.9, T8.4.3, T8.4.5, T8.4.9, T8.3.7, T8.3.8
- **T8.9.3** · İlk Slint beta paketleri · infra · S (#749)
  - Bağımlılık: T8.9.2, T8.8.4, T8.8.7, T8.8.10, T8.9.1
- **T8.9.4** · Kurulu eski istemcilerin yeni uygulamaya alınması · backend, infra · M (#750)
  - Bağımlılık: T8.9.3
- **T8.9.5** · Deploy hattının web ve OTA'dan ayrılması · infra · M (#751)
  - Bağımlılık: T8.9.1
- **T8.9.6** · Web uygulamasının kapatılması · infra · S (#752)
  - Bağımlılık: T8.9.4, T8.9.5
- **T8.9.7** · Expo, Tauri ve TypeScript kodunun kaldırılması · client, infra · L (#753)
  - Bağımlılık: T8.9.6
- **T8.9.8** · Mimari ve geliştirici dokümanlarının yenilenmesi · docs · M (#754)
  - Bağımlılık: T8.9.7

---

## Backlog (faza atanmamış)
- Notion'dan tek yönlü içe aktarma (Notion → uygulama)
- Doğal dille nesne oluşturma
- Kotalı dosya yükleme (ücretli)
- Todoist ve Habitica'dan içe aktarma
- SpiceDB'ye geçiş (sadece ölçek gerektirirse; ADR-0004)
- Yapay zekâ özellikleri ("Nerede kalmıştım?" özeti vb.; maliyet uygun olduğunda)
