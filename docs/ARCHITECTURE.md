# Mimari Doküman

> Sürüm: 2.0 · Tarih: 2026-12-12 (istemci Rust + Slint'e taşınıyor, ADR-0032)
> Gereksinimler: [PRD.md](PRD.md) · Kararların gerekçeleri: [DECISIONS.md](DECISIONS.md)
> Bu doküman yaşayan bir dokümandır. Mimari bir karar değiştiğinde önce DECISIONS.md'ye yeni bir ADR eklenir, sonra bu doküman güncellenir.
>
> **Okuma notu:** İstemci bölümlerinde iki durum ayrılır. **Yeni istemci** hedeflenen Slint mimarisidir; T8.1.6'da kesinleşti (ADR-0032–0036). **Eski istemci (geçiş bitene kadar)** bugün repoda ve canlıda olan Expo/Tauri kodudur; yeni geliştirme almaz ve T8.9.7'de kaldırılır. Sunucu bölümleri ikisi için de geçerlidir.

---

## 1. Genel bakış

```
┌────────────────────── Yeni istemci: tek Rust kod tabanı (Slint) ─────────────────────┐
│  macOS · Windows · Android · iOS (dağıtılmaz, derlemeye hazır tutulur)               │
│  arayüz (Slint) → özellikler → çekirdek (oturum, durum, HTTP, WS)  ·  editör (yrs)   │
│  WebView ve tarayıcı motoru yok                                                      │
└───────────────┬───────────────────────────────┬──────────────────────────────────────┘
                │ HTTPS (JSON REST)             │ WebSocket
                ▼                               ▼
┌────────────────────────── Sunucu: Rust modüler monolit ──────────────────────────────┐
│  axum HTTP API  │  /ws gerçek zamanlı kanal  │  /collab/:page Yjs (yrs) senkronu      │
│  Modüller: identity · access · items · tracking · recurrence · tasks · routines ·    │
│            goals · notebooks · sessions · social · teams · notifications · search    │
│  Arka plan işleri (Postgres tabanlı kuyruk)                                          │
└───────────────┬──────────────────────────────────────────────────────────────────────┘
                ▼
         PostgreSQL 17 (tek veritabanı; LISTEN/NOTIFY, tam metin arama, iş kuyruğu)
```

**Geçiş bitene kadar** aynı sunucuya eski istemci de bağlanır: Expo (React Native) + react-native-web; web'de tarayıcıda, masaüstünde Tauri 2 kabuğunda, mobilde native build olarak. Web uygulamasının canlıdaki son sürümü T8.9.6'ya kadar açık kalır ve yeni sürüm almaz. Bu yüzden sunucu sözleşmesi ve sayfa belgeleri iki istemciyle de uyumlu kalmalıdır.

## 2. Teknoloji yığını

### 2.1 Sunucu ve ortak altyapı

| Katman | Seçim | Not |
|---|---|---|
| Sunucu | Rust (stable), tokio, axum, tower | |
| Veritabanı erişimi | sqlx | Derleme zamanında kontrol edilen SQL. Migration'lar sqlx-cli ile. |
| Veritabanı | PostgreSQL 17 | `pg_trgm`, `unaccent`, Türkçe tam metin arama. |
| Ortak düzenleme | yrs, y-sync protokolü | Belge biçimi Yjs uyumludur; eski istemci Yjs ile bağlanır. |
| Tekrar kuralları | RFC 5545 RRULE (`rrule` crate) | |
| Kimlik doğrulama | Kendi implementasyonumuz | argon2id; opak oturum token'ı (veritabanında hash'li saklanır); OAuth (Google, Apple) için `oauth2` crate. |
| Arka plan işleri | Postgres tablosu + `FOR UPDATE SKIP LOCKED` | Redis yok (ADR-0009). |
| Gözlemlenebilirlik | `tracing` + OpenTelemetry | Hata takibi için Sentry. |
| Test | `cargo test`, `proptest`, testcontainers | |
| CI | GitHub Actions | |
| Canlı ortam | Docker Compose: tek VDS + Caddy (TLS) + Postgres | ADR-0021 |

### 2.2 Yeni istemci (ADR-0032)

| Katman | Seçim | Durum |
|---|---|---|
| Dil | Rust (stable) | Karar |
| Arayüz | Slint (ücretsiz lisans, "Hakkında" ekranında `AboutSlint`) | Karar |
| Çizici | Skia; masaüstünde yedek olarak yazılım çizicisi | Karar (ADR-0033) |
| Editör | Kendi editörümüz, `yrs` belgesi üzerinde | Karar; yapılabildiği gösterildi (ADR-0034) |
| Metin yerleşimi (editör) | `parley`; satır parçaları Slint `Text` ile çizilir | Karar (ADR-0034) |
| Sürükle-bırak | Kendi katmanımız; kararlar saf fonksiyonlarda | Karar (ADR-0036) |
| HTTP ve WebSocket | Asenkron Rust istemcileri, TLS `rustls` | Kütüphaneler T8.2.3 ve T8.2.4'te seçilir |
| Oturum token'ı | Keychain, Credential Manager, Android Keystore | `security-framework`; Windows ve Android'de `keyring-core` depoları (T8.2.6) |
| Çeviri ve biçimler | Kendi kataloğumuz (`locales/*.json`), derlemede programa gömülür | `client_core::i18n`; tarih ve saat `chrono` (T8.2.7) |
| Sözleşme tipleri | Sunucuyla ortak Rust crate'i | Karar; T8.2.2 |
| Mobil köprüler | Slint'in karşılamadığı yerde Kotlin ve Swift/Objective-C | Eksikler ve köprüler ADR-0035'te |
| Paketleme | macOS `.dmg`, Windows kurulum paketi, imzalı APK, Xcode projesi | Araçlar T8.8.3–T8.8.9'da seçilir |

Kullanılmayanlar: WebView, Electron, Chromium, Tauri, JavaScript çalışma zamanı.

### 2.3 Eski istemci (geçiş bitene kadar)

| Katman | Kullanılan |
|---|---|
| Dil ve arayüz | TypeScript (strict), Expo + Expo Router + react-native-web |
| Stil | NativeWind + `packages/ui` |
| Durum | TanStack Query (sunucu verisi), Zustand (yerel UI durumu), FlashList |
| Editör | TipTap + Yjs; mobilde WebView içinde (10tap-editor) |
| Masaüstü | Tauri 2 |
| Tip paylaşımı | `ts-rs` ile Rust DTO'larından `packages/api-types` |
| Test | Vitest (saf TS), jest-expo + React Native Testing Library |
| Monorepo | pnpm workspaces + Turborepo |

## 3. Repo yapısı

### 3.1 Bugünkü yapı

`apps/` ve `packages/` eski istemcidir; T8.9.7'de kaldırılır.

```
/
├─ apps/
│  ├─ client/            # Expo uygulaması (iOS, Android, web)
│  │  ├─ app/            # Expo Router rotaları
│  │  └─ src/
│  │     ├─ features/    # özellik klasörleri: tasks/, routines/, goals/, notebooks/, sessions/...
│  │     ├─ connectivity/# bağlantı katmanı (BP1–BP5)
│  │     └─ lib/
│  └─ desktop/           # Tauri 2 kabuğu (src-tauri/)
├─ packages/
│  ├─ ui/                # tasarım sistemi (RN bileşenleri, token'lar, Tailwind preset)
│  ├─ api-types/         # ts-rs ile üretilen tipler (elle düzenlenmez)
│  ├─ api-client/        # tipli HTTP + WS istemcisi, TanStack Query hook'ları
│  └─ config/            # paylaşılan eslint, prettier, tsconfig
├─ server/               # Cargo workspace
│  ├─ crates/
│  │  ├─ app/            # binary: config, router birleştirme, sunucu başlatma
│  │  ├─ contracts/      # sunucu ve istemcinin ortak istek, yanıt, hata ve /ws tipleri (§3.3)
│  │  ├─ kernel/         # ortak tipler: Id'ler, hata, saat (Clock), domain olay veriyolu, sayfalama
│  │  ├─ db/             # bağlantı havuzu, migration'lar, test yardımcıları
│  │  ├─ identity/       # kullanıcılar, kimlik doğrulama, oturumlar
│  │  ├─ access/         # ilişki tuple'ları, erişim hesaplama, PermissionService
│  │  ├─ items/          # nesne tabanı, etiketler, bağlantılar, kayıtlı görünümler, aktivite, ek modül kaydı
│  │  ├─ tracking/       # takip motoru: takipler, kayıtlar, ProgressProvider
│  │  ├─ recurrence/     # RRULE, tekrar üretimi, plan sürümleri (saf kütüphane)
│  │  ├─ tasks/          # görevler, alt kırılımlar, kişisel kanban
│  │  ├─ routines/       # rutinler, tamamlama modları, rotasyon, streak
│  │  ├─ goals/          # hedefler, ilerleme hesabı
│  │  ├─ finance/        # ek modül paketi: bütçe ve abonelik takibi (M2, ADR-0025)
│  │  ├─ lifestyle/      # ek modül paketi: dizi/film, kitap/kurs, kalori, eşya (M3, ADR-0025)
│  │  ├─ notebooks/      # defterler, sayfalar, collab sunucusu (yrs)
│  │  ├─ sessions/       # Work Session
│  │  ├─ today/          # "Bugün" ekranı ve takvim: modüllerin servislerinden derlenir (H1–H6, C1)
│  │  ├─ social/         # arkadaşlık, engelleme, paylaşım ön koşulu (V1), dürtme, emoji tepkileri
│  │  ├─ teams/          # takımlar, roller, yetki matrisi
│  │  ├─ templates/      # şablon galerisi: nesne yapısının yeniden kullanımı (T7.3.3, ADR-0026)
│  │  ├─ notifications/  # bildirim merkezi, push, e-posta, tercihler
│  │  ├─ search/         # global arama
│  │  ├─ realtime/       # WS hub, kanal abonelikleri, LISTEN/NOTIFY köprüsü
│  │  ├─ updates/        # mobil OTA güncellemeleri (Expo Updates protokolü, ADR-0023)
│  │  └─ jobs/           # iş kuyruğu çalıştırıcısı, zamanlanmış işler
│  └─ migrations/
├─ docs/                 # PRD, ARCHITECTURE, DECISIONS, ROADMAP
├─ .github/workflows/
├─ CLAUDE.md
└─ README.md
```

### 3.2 Yeni istemcinin yapısı

Crate listesi, paket adları ve derleme komutları: [client/README.md](../client/README.md).

```
/
├─ client/               # istemcinin kendi Cargo workspace'i
│  ├─ crates/
│  │  ├─ core/           # oturum, HTTP, /ws, bağlantı durum makinesi, durum katmanı, dil, tercihler
│  │  ├─ editor/         # yrs belgesi, düzenleme komutları, metin yerleşimi, seçim
│  │  ├─ ui/             # tasarım sistemi ve bütün .slint dosyaları (özellik ekranları dahil)
│  │  ├─ features/*      # özellik başına bir crate: tasks, routines, goals, notebooks…
│  │  ├─ platform/       # güvenli depo, bildirim, tepsi, derin bağlantı, paylaşım, güncelleme
│  │  ├─ testing/        # test araçları; pakete girmez
│  │  └─ app/            # giriş noktaları: masaüstü, Android, iOS; kabuk ve gezinme
│  ├─ android/           # manifest; gerekirse Kotlin köprüleri
│  └─ ios/               # Info.plist; Xcode projesi T8.8.9'da
└─ server/
```

- İstemci sunucudan ayrı bir workspace'tir: bağımlılıkları, derleme hedefleri ve kilit dosyası ayrı kalır; sunucu imajı arayüz bağımlılıklarını derlemez.
- **`.slint` dosyaları tek crate'tedir (`ui`).** Slint 1.19.1'de dosyaları crate'lere bölmek deneyseldir ve ortak `Theme` her crate'te ayrı kopya olur (T8.2.1'de denendi). Özellik sınırı klasör (`ui/slint/features/<ad>`) ve aynı adlı Rust modülüyle kurulur; §4'teki kurallar `workspace_layout` testiyle korunur.

### 3.3 Ortak sözleşme crate'i

- Yeri `server/crates/contracts`'tır: sunucu workspace'inin üyesidir, istemci ona yol bağımlılığıyla bağlanır. Sunucunun başka crate'i istemciye giremez (`workspace_layout` testleri).
- İstek ve yanıt DTO'larını, hata kodlarını ve `/ws` mesajlarını içerir. Yalnız `serde` ve değer tiplerine (UUID, tarih, ondalık sayı) dayanır; `ts-rs` eski istemci kalkana kadar durur; `sqlx`, `axum` ve Slint'e bağlanamaz.
- Sunucu modülleri kendi DTO'larını buradan kullanır; iş kuralı, sorgu ve yetki kontrolü buraya girmez.
- Her tip hem yazılır hem okunur. Telde giden JSON, `contracts/tests/wire_format.rs` içindeki örneklerle sabittir.
- İstemci bilmediği alanı, mesajı ve hata kodunu yok sayar (`Unknown` varyantı). Kurulu uygulamalar sunucudan eski kalabileceği için alanlar **genişlet → taşı → daralt** sırasıyla değişir; uyum kalmıyorsa en düşük sürüm yükseltilir (§17).
- Eski istemci durdukça aynı tiplerden `packages/api-types` üretilmeye devam eder.

## 4. Modül sınırları (spagetti kodu önleyen kurallar)

1. **Her domain modülü bir crate'tir.** Dışarıya sadece `pub` servis arayüzlerini, DTO'larını ve olay tiplerini açar.
2. **Bir modül başka bir modülün tablolarına doğrudan SQL ile erişemez.** Başka bir modülden veri gerekiyorsa, o modülün servis arayüzü çağrılır ya da onun yayınladığı bir domain olayına abone olunur.
3. **Bağımlılık yönü tek yönlüdür:**
   ```
   kernel ← db ← access ← items ← tracking ← {tasks, routines, goals, notebooks, sessions}
                      ↑                           ↑
                   identity                     teams
   ```
   Döngüsel bağımlılık Cargo tarafından zaten engellenir. Daha üst katmanlar arasındaki iletişim domain olaylarıyla yapılır.
4. **Saf mantık ile yan etkiler ayrılır.** Erişim hesaplama, tekrar üretimi, ilerleme, streak ve tempo hesapları **saf fonksiyonlardır**. Veritabanı veya saate dokunmazlar; `Clock` dışarıdan enjekte edilir. Bu sayede `proptest` ile yoğun şekilde test edilirler.
5. **Domain olayları:** `ItemCreated`, `LinkAdded`, `MemberAdded`, `EntryRecorded`, `SubtaskToggled`… gibi olaylar, aynı veritabanı işlemi (transaction) içinde `outbox` tablosuna yazılır. Bir dağıtıcı bu olayları abonelere ve WebSocket hub'ına iletir. Böylece olaylar kaybolmaz.
6. **Yeni istemcide de aynı kural:**
   ```
   contracts ← core ← {editor, features/*} ← app
                 ui ← {editor, features/*} ← app
   ```
   - Bir özellik crate'i başka bir özellik crate'ine bağlanamaz. Ortak ihtiyaç `core` veya `ui`'ye iner; özellikler arası geçişi `app` kurar.
   - `core` Slint'e bağlanmaz ve pencere açmadan test edilir. `ui` ağa ve oturuma erişmez; veriyi hazır alır.
   - Platforma özgü kod `platform` crate'indeki arayüzlerin arkasındadır; özelliklerde `cfg(target_os)` kullanılmaz.
   - İş kuralı `.slint` dosyasına yazılmaz; `.slint` yalnız gösterim ve etkileşim durumudur.
   - *Eski istemci:* `features/x`, `features/y`'nin iç dosyalarını import edemez (ESLint kuralı `secondbrain/feature-boundaries`).
7. Ek modüller (§13) çekirdeğe sadece `ModuleManifest` ve `ProgressProvider` arayüzleri üzerinden bağlanır.

## 5. Veri modeli (çekirdek)

> Tüm id'ler UUIDv7, tüm zaman damgaları `timestamptz` (UTC). "Yerel gün" gerektiren alanlar `date` tipindedir ve ilgili saat dilimiyle birlikte saklanır.

### 5.1 Kimlik ve sosyal
- `users(id, email, display_name, avatar_url, timezone, locale, created_at, deletion_requested_at)`
- `auth_identities(user_id, provider[password|google|apple], provider_uid, password_hash)`
- `sessions(id, user_id, token_hash, device, created_at, last_seen_at, expires_at)`
- `friend_requests(id, from_user, to_email, to_user, silenced, status[pending|accepted|declined|cancelled], created_at, responded_at)`: istek e-postayla gönderilir; bilinmeyen adres ve gönderenin engellendiği istek gönderene bekleyen bir istek gibi görünür, karşıya ulaşmaz (AK2).
- `friendships(user_a, user_b, created_at)`: `user_a < user_b` sırasıyla tek satır.
- `blocks(blocker, blocked, created_at)`

### 5.2 Takımlar
- `teams(id, name, color, logo_url, created_by, created_at)`
- `team_members(team_id, user_id, role[admin|manager|member|guest], status[invited|active], joined_at)`
- `team_role_permissions(team_id, role, permission, allowed)`: Admin tarafından düzenlenen yetki matrisi. Varsayılan değerler sabit kodda tutulur.

### 5.3 Nesneler
- `items(id, kind, owner_user_id NULL, owner_team_id NULL, title, description, status, team_visibility[all|assignees] NULL, created_by, created_at, updated_at, last_touched_at, archived_at, deleted_at)`
  - `kind` değerleri: `task | routine | goal | tracker | notebook | page | module:<ad>`
  - `CHECK`: `owner_user_id` ve `owner_team_id` alanlarından tam olarak biri dolu olmalı.
  - `last_touched_at`: "Unutulanlar" (H4) bu alana göre hesaplanır. Düzenleme, tamamlama, daveti kabul ederek katılma, arşivden çıkarma ve çöpten geri alma dokunma sayılır. Okuma sayılmaz. Kişisel etiket, bağlantı ve yanıtlanmamış davet de sayılmaz, çünkü bu alan ortak satırdadır ve diğer üyelere gizli bir işlemi ele vermemelidir (E2, V9, G5).
- `item_tags(item_id, tag_id, tagged_by)` · `tags(id, owner_user_id NULL, owner_team_id NULL, name, color)`
  - Uygulama geneli etiket filtresi (E5–E7, ADR-0027): `GET /tags/item-ids` çağıranın görebildiği ve seçili etiketlerden birini taşıyan nesnelerin kimliklerini döner. İstemci bu kümeyi her ekranın listesine uygular; modül uçları etiket bilmez.
- `item_links(id, source_item_id, target_item_id, created_by, created_at)`
  - Örnek yönler: sayfa → nesne, nesne → hedef.
- `saved_views(id, user_id, name, filter jsonb, pinned, position)`
- `activity_events(id, actor_id, item_id NULL, team_id NULL, type, payload jsonb, created_at)`
- `invitations(id, kind[item_member|team_member], object_id, from_user, to_user, role, status, created_at)`
- `outbox(id, event_type, payload jsonb, created_at, dispatched_at)`

Her türün kendi detay tablosu vardır: `tasks`, `routines`, `goals`, `trackers`, `notebooks`, `pages`… Bu tablolar `item_id` üzerinden `items` tablosuna bağlanır.

### 5.4 Görevler
- `tasks(item_id, start_date, due_date)`
- `subtasks(id, task_id, title, position, done_at, done_by)`
- `subtask_assignees(subtask_id, user_id)`
- `user_board_columns(id, user_id, name, position, is_inbox)`: Her kullanıcının bir gelen kutusu sütunu (`is_inbox`) vardır (G6).
- `user_task_placements(user_id, task_id, column_id, position)`: `position`, kesirli indeks (fractional indexing) ile tutulur. Anahtar, bayt sırasıyla karşılaştırılan (`COLLATE "C"`) base-62 metindir ve `0` ile bitmez; float gibi hassasiyeti tükenmez. 64 karakteri aşarsa sütun yeniden numaralanır. Yerleşim kişiseldir: taşımak görevin `last_touched_at` değerini değiştirmez.

### 5.5 Takip motoru
- `trackers(item_id, unit, target_value, period[day|week|month|total|range], range_start NULL, range_end NULL, aggregation[sum|count|last|max], direction[increase|limit], owner_kind[standalone|routine|module])`
  - `range_start` ve `range_end` yalnız `period = range` iken doludur.
  - `item_id`, `items` tablosuna `ON DELETE CASCADE` ile bağlıdır: kalıcı silinen nesnenin takibi ve kayıtları da silinir, `tracking` crate'i `items` tablosuna SQL ile erişmez.
  - Değerler `numeric` olarak saklanır ve Rust'ta `rust_decimal` ile taşınır; para ve kaloride yuvarlama hatası olmaz.
- `tracker_entries(id, tracker_item_id, user_id, value numeric, occurred_at, local_date, note_block_id NULL, created_at, deleted_at)`
  - `note_block_id`: kaydın notunu süreç sayfasındaki satıra bağlar (T3).

### 5.6 Rutinler
- `routines(item_id, timezone, completion_mode[pool|individual], rotation[every_occurrence|weekly, NULL = sabit sorumlular], start_date, end_date, reminder_times time[])`
  - `completion_mode` ve `rotation`, ortak rutin görevleriyle (R5, R6) eklenir. Rotasyon "her kişi" moduyla birlikte kullanılamaz: her tekrar tek kişiye düşer.
- `routine_schedules(id, routine_id, rrule text, daily_target int default 1, valid_from date, valid_to date NULL)`: Plan sürümleri (R11). Günlük hedef sürümle saklanır; hedef değişince geçmiş günlerin oranı ve ısı haritası değişmez.
- `routine_rotation(routine_id, user_id, position)` · `routine_rotation_overrides(routine_id, occurrence_date, user_id, turn_order)`: Takaslar. Sıradakiler rutinin güncel üyeleridir (sorumlular, yoksa sahip); sıralamada olmayan üye sona eklenir. Takas, yapıldığı sıralamayı saklar ve yalnız o sıralama geçerliyken sayılır: biri katılınca veya ayrılınca tüm sıralar kaydığı için eski takaslar düşer.
- Tamamlamalar `tracker_entries` tablosunda tutulur. Rutinin bir takibi vardır (`owner_kind = routine`). Bir tekrar, `local_date` ile eşleştirilir.

### 5.7 Hedefler
- `goals(item_id, start_date, end_date, completed_at NULL)`: `completed_at` elle verilen "tamamlandı" durumudur (D11); ilerleme hesabına girmez.
- `goal_links(goal_id, item_id, weight numeric default 1)`: Emekli. Eskiden bağlantının elle verilen ağırlığını tutuyordu; D3 eşit ağırlığa geçtiğinden (T7.7.20) okunmaz ve yazılmaz, T7.7.46'da kaldırılır. Bağlantının kendisi `item_links`'tedir (B1); `goals` onu `ItemsService` üzerinden okur, böylece görünmeyen bağlantılar (V9) hedefte de görünmez.

### 5.8 Defterler
- `notebooks(item_id, is_default)`: Sahibi, `items` tablosundan gelir (kişi veya takım).
- `pages(item_id, notebook_id, title, process_of_item_id NULL)`: `process_of_item_id` doluysa bu sayfa o nesnenin süreç sayfasıdır.
- `page_updates(id, page_id, update bytea, created_at)`: Yjs güncellemeleri, sadece ekleme şeklinde (append-only).
- `page_snapshots(page_id, version, state bytea, plain_text, created_at)`: Sıkıştırma ve sürüm geçmişi. `plain_text` arama için kullanılır.

### 5.9 Work Session
- `work_sessions(id, created_by, status[open|closed], is_shared, timer_state[running|paused|stopped], timer_mode, timer_started_at, timer_accumulated_ms, timer_planned_ms, pomodoro_config jsonb, created_at, closed_at)`
- `work_session_participants(session_id, user_id, joined_at, left_at)`
- `work_session_segments(id, session_id, user_id, mode[pomodoro|stopwatch|break], item_id NULL, started_at, ended_at, active_ms)`

### 5.10 Sosyal ve bildirim
- `nudges(from_user, to_user, local_date)`: `UNIQUE(from_user, to_user, local_date)` kısıtı AK3 kuralını sağlar.
- `reactions(id, user_id, target_kind, target_id, emoji, created_at)`
- `notifications(id, user_id, type, payload jsonb, read_at, created_at)` · `notification_prefs(user_id, type, channels)`
- `push_tokens(user_id, platform, token, created_at)`

### 5.11 Yetki
- `access_relations(...)`: §6'da anlatılıyor.
- `item_access(...)`: §6'da anlatılıyor.

## 6. Yetki modeli

### 6.1 İlişkiler (tek doğruluk kaynağı)
Erişimi etkileyen tüm ilişkiler, Zanzibar tarzında tek bir tabloda tutulur:

```
access_relations(object_type, object_id, relation, subject_type, subject_id, via_goal, created_at)

item:T1      owner      user:ali
item:T1      assignee   user:ayse
item:T1      watcher    user:can
item:T1      owned_by   team:X
team:X       manager    user:mehmet
item:P3      in_notebook item:N1        (sayfa → defter)
item:N1      editor     user:ayse       (defter üyeliği)
item:P3      linked_to  item:T1         (sayfa → nesne bağlantısı)
item:T1      goal_shared item:G1        (K1/K3 ile hedefe bağlı; işaret, yetki vermez)
item:T1      watcher    user:ayse  via_goal=G1   (hedef yoluyla üyelik, D9)
```

- **Üyeliğin kaynağı (ADR-0029, D9):** `via_goal` boşsa üyelik doğrudandır; doluysa o hedef yoluyla gelmiştir. Benzersizlik `via_goal` dahil (NULLS NOT DISTINCT) tutulur, yani aynı kişi aynı rolü iki kaynaktan da taşıyabilir. `grant`/`revoke` yalnız doğrudan satırlara dokunur. `goal_shared` işareti olan nesnede hedef yoluyla izleyiciler, hedefin sahip, sorumlu ve izleyicilerine (nesnenin sahibi hariç) her üyelik değişikliğinde eşitlenir.
- **Bekleyen erişim (D10):** Hedefe sonradan katılan kişi K2 ile bağlı, sahibi başkası olan bir nesneyi göremiyorsa `goals` modülü `goal_access_requests` tablosuna bir istek yazar (davet kabulü olayından, outbox ile) ve nesnenin sahibine bildirim gider. Sahip kabul ederse kişi nesneye doğrudan izleyici olur; reddederse kişiyi hedefe ekleyene bildirim gider. Hedef yanıtındaki `pending_access` alanı yalnız çağıranın görebildiği nesneleri listeler (V9).
- **Hedefe bağlama koşulu (D8):** `goal_link_rule` saf fonksiyonu K1, K2, K3 ve ret sebeplerini verir; `PermissionService::goal_link` tarafları yükler. Takım hedefleri ve nesneleri eski kurallarla (V4) bağlanır.

- Domain modülleri bu tabloya **sadece `access` crate'inin API'si** üzerinden yazar: `grant`, `revoke`, `link`, `unlink`.
- Davetler (`invitations`), kabul edilene kadar ilişki oluşturmaz.

### 6.2 Türetilmiş erişim önbelleği
```
item_access(item_id, user_id, perms bitmask, reasons jsonb)
perms: VIEW | EDIT | SHARE(üye ekle) | LINK(sayfa bağla) | MANAGE(ayarlar, üye yönetimi) | DELETE
```
- Listeleme, filtreleme ve arama sorguları `JOIN item_access ON user_id = $me` ile yapılır. Bu sayede hızlıdır ve her yerde aynı kural uygulanır.
- `reasons` alanı, "Bunu neden görüyorum?" (V11) sorusunun cevabını tutar.

### 6.3 Kurallar (saf fonksiyon: `compute_access(graph, item) -> Map<User, Perms>`)
| Kaynak | Verilen yetki |
|---|---|
| Kişisel sahip | VIEW, EDIT, MANAGE, DELETE |
| Takım nesnesi: sahip takım | Rol matrisine göre. `team_visibility = assignees` ise VIEW yetkisi sadece oluşturana, atananlara, izleyicilere ve yönetici ile üstündekilere verilir (V12). |
| Sorumlu / izleyici | VIEW + EDIT / VIEW |
| Defter üyesi (editor / viewer) | Defterdeki sayfalara VIEW + EDIT / VIEW |
| Sayfa `linked_to` nesne | O nesneyi VIEW edebilen herkese sayfada **VIEW + EDIT** verilir. MANAGE ve DELETE asla verilmez (V3). |

- **Bağlama işleminin ön koşulu** (V4): Bağlayan kişinin sayfada MANAGE, hedef nesnede VIEW yetkisi olmalı.
- **Üye ekleme** (V5): MANAGE yetkisi gerekir.
- **Gizli bağlantı** (V9): Bir nesnenin bağlantıları listelenirken her bağlantının karşı ucu `item_access` ile filtrelenir. Kullanıcının göremediği uçlar sorgu sonucundan tamamen çıkarılır; sayıları dahi döndürülmez.

### 6.4 Yeniden hesaplama
1. Bir ilişki değiştiğinde, etkilenen nesne kümesi hesaplanır:
   - değişen nesnenin kendisi,
   - o nesneye `linked_to` ile bağlı sayfalar,
   - nesne bir defterse, defterdeki tüm sayfalar,
   - değişiklik bir takım rolündeyse, takımın tüm nesneleri.
2. Küçük kümeler (yaklaşık 500 nesneye kadar) **aynı transaction içinde** yeniden hesaplanır.
3. Büyük kümeler (ör. takım rol değişikliği) için önce kısıtlayıcı yönde anında güncelleme yapılır (erişim kaldırma her zaman senkron), sonra genişleme bir iş kuyruğu görevi olarak tamamlanır.
4. Erişimi düşen kullanıcılar için `AccessRevoked` olayı yayınlanır. Realtime ve collab katmanları bu olayla açık bağlantıları keser (V10).
5. `items` aynı olaya abonedir: erişimi düşen kişi bağlı bir sayfanın sahibiyse ve hedefi hâlâ göremiyorsa bağlantıyı kaldırır (V13). Olay tabanlı olduğu için kısa bir gecikmeyle çalışır ve tekrar teslimde güvenlidir.

### 6.5 Önizleme (V7)
`POST /access/preview` uç noktası, bir eylemin (bağla, hedefe bağla, üye ekle) **sonucunda erişim kazanacak** kullanıcıların listesini döndürür. Hedefe bağlamada D8'in reddettiği bağ 422 ile, sebep `item_id` alanının kodu olarak döner. Bu hesap, aynı saf fonksiyonun bir "ya şöyle olursa" (what-if) çağrısıdır. İstemci, onay diyaloğunu bu listeyle gösterir.

### 6.6 Gelecek: Zanzibar geçişi
Tüm yetki kontrolleri `PermissionService` arayüzünden geçer: `check`, `list_accessible`, `explain`, `preview`. `access_relations` tablosu zaten tuple formatında olduğu için SpiceDB'ye geçiş, tuple'ların kopyalanması ve bu arayüzün arkasındaki implementasyonun değiştirilmesinden ibarettir (bkz. ADR-0004).

## 7. Takip motoru ve ilerleme hesapları

### 7.1 ProgressProvider
İlerlemeye katkı veren her nesne türü şu arayüzü uygular:
```rust
trait ProgressProvider {
    /// [range] aralığı için: toplam beklenen, gerçekleşen, bugüne kadar beklenen
    fn progress(&self, item: ItemId, range: DateRange, today: LocalDate) -> Progress;
}
struct Progress { done: f64, total: f64, expected_to_date: f64 }
```

### 7.2 Türlere göre hesap
- **Görev:** `total = alt kırılım sayısı`, `done = tamamlanan alt kırılım`. `expected_to_date`, görevin başlangıç ve bitiş tarihleri arasında doğrusal olarak hesaplanır. Görevin tarihleri yoksa hedefin aralığı kullanılır.
- **Rutin:** Aralık = hedef aralığı ∩ rutin aralığı (D5).
  - `total = Σ (aralıktaki her planlı tekrar) × günlük hedef × (individual modda sorumlu sayısı)`
  - `done = Σ min(o tekrardaki gerçekleşen, o tekrarın hedefi)`. Bir günde hedefin üstüne çıkmak başka bir günün eksiğini kapatmaz. Kısmi günler sayılır (R4).
  - `expected_to_date`, bugüne kadarki planlı tekrarların toplam hedefidir.
- **Takip (artmalı):** `done = min(toplanmış değer, hedef)`, `total = hedef`. `expected_to_date` doğrusal hesaplanır.
- **Takip (sınırın altında kalmalı):** Uyum oranı = sınır içinde kalan dönem sayısı / geçen dönem sayısı. Henüz bitmemiş dönem, sınır aşılmadıysa uyumlu sayılır.

- **Takipte dönemler:** Günlük, haftalık ve aylık takipler aralık içinde dönem dönem ölçülür: `total = hedef × dönem sayısı`, `done = Σ min(dönem değeri, hedef)`. Rutinlerde olduğu gibi bir dönemin fazlası başka dönemin eksiğini kapatmaz. Aralığın kestiği dönem tam hedefini korur. Sınırlı takipte `done` uyumlu dönem, `total` ve `expected_to_date` başlamış dönem sayısıdır.
- **Takipte başarı:** Artmalı takip tüm dönemlerde hedefe ulaşınca başarılıdır. Sınırlı takip ancak aralık bittiğinde ve hiçbir dönem sınırı aşmadıysa başarılıdır.

### 7.3 Hedef
```
r_i = clamp(done_i / total_i, 0, 1)            # nesnenin gerçekleşen oranı
e_i = clamp(expected_to_date_i / total_i, 0, 1) # nesnenin beklenen oranı
R   = Σ r_i / n                                # Gerçekleşen (D4); eşit ağırlık (D3, 2026-12-06)
E   = Σ e_i / n
Tempo = E > 0 ? R / E : 1                       # 1.0 = planda
```
- `n`, hesaba katılan nesne sayısıdır. Elle ağırlık yoktur (D3).
- `total_i = 0` olan nesneler hesaba katılmaz ve arayüzde "henüz başlamadı" etiketiyle gösterilir.
- Hesap sonucunun yanında her nesnenin katkı dökümü de döner (D6).

### 7.4 Streak (R9)
Rutinin planlı tekrarları sondan başa doğru taranır. **Tam** tamamlanan her tekrar seriyi 1 artırır, ilk eksik tekrarda tarama durur. Bugünün tekrarı henüz tamamlanmadıysa atlanır, seriyi bozmaz. Modlara göre:
- `pool` modunda: ortak sayaç hedefe ulaştıysa tekrar tamam sayılır.
- `individual` modunda: tüm sorumlular kendi hedefine ulaştıysa tekrar tamam sayılır. Seri ortaktır (R10).

### 7.5 Geriye dönük işaretleme (R7)
Bir kayıt için şu koşul aranır: `local_date ≥ bugün(rutin saat dilimi) − 3 gün` ve `local_date ≤ bugün`. Bu kontrol sunucu tarafında yapılır.

## 8. Tekrar motoru (`recurrence` crate)
- Saf bir kütüphanedir. Girdi: plan sürümleri (`rrule`, `valid_from`, `valid_to`), saat dilimi ve tarih aralığı. Çıktı: tekrar tarihleri listesi.
- Tekrarlar veritabanında **saklanmaz**, ihtiyaç anında hesaplanır. Sadece tamamlamalar (kayıtlar) saklanır.
- "Ayın 31'i" gibi bazı aylarda olmayan günler RFC'ye uygun şekilde atlanır. "Ayın son günü" için `BYMONTHDAY=-1` kullanılır.
- Rotasyon: Tekrarın sorumlusu = `rotation[(tekrar sırası) mod n]`. Takas kayıtları (`overrides`) bu hesaptan önce uygulanır.

## 9. Defterler: gerçek zamanlı düzenleme
- İstemci, `/collab/:page_id` adresine bir WebSocket açar. Bağlantı kurulurken oturum doğrulanır ve sayfada VIEW yetkisi kontrol edilir. EDIT yetkisi yoksa bağlantı salt okunur modda açılır.
- Sunucuda yrs ile y-sync protokolü konuşulur. Gelen her güncelleme önce `page_updates` tablosuna yazılır, ardından diğer bağlı istemcilere iletilir.
- Sıkıştırma: 200 güncellemede bir veya 10 dakikada bir, bir iş kuyruğu görevi güncellemeleri birleştirerek bir `page_snapshots` kaydı oluşturur. Bu sırada arama için `plain_text` de çıkarılır.
- Sürüm geçmişi snapshot'lardan oluşur. Eski bir sürüme dönmek, o sürümün içeriğini **yeni bir güncelleme olarak** uygulamaktır; geçmiş silinmez.
- **Süreç sayfasına sunucudan satır ekleme (T3):** Bir kayıt notla birlikte girildiğinde, `notebooks` modülü sunucu tarafında yrs ile sayfaya tarihli bir paragraf ekler. Paragrafın blok id'si kayıttaki `note_block_id` alanına yazılır.
- **Erişim düşerse:** `AccessRevoked` olayı gelince ilgili collab bağlantısı kapatılır (V10).
- **Editör şeması sürümlüdür.** Şema değişiklikleri için dönüştürme (migration) fonksiyonları yazılır.

### 9.1 Yeni istemcinin editörü
Hazır bir zengin metin editörü kullanılmaz (ADR-0032). Katmanlar birbirinden ayrıdır:

| Katman | Sorumluluk |
|---|---|
| Belge | `yrs` belgesinin tipli görünümü. Bugünkü sayfa şemasını okur ve yazar; **tanımadığı düğüm ve öznitelikleri korur**, silmez. |
| Komutlar | Yazma, silme, bölme, biçim, liste, geri al. Arayüzsüz test edilir. Geri alma yalnız kişinin kendi değişikliklerini kapsar. |
| Yerleşim | Blokların ölçülmesi, imleç ve seçim koordinatları. `parley` ile ölçüm, Slint `Text` ile çizim (ADR-0034). |
| Girdi | Klavye, IME, dokunma, pano. Gizli bir `TextInput` klavyeye odaktaki bloğu gösterir; seçim tutamaçları ve menü bizimdir (ADR-0035). |
| Bağlantı | `/collab` üzerinde y-sync ve canlı imleçler (awareness). |

- Aynı sayfa geçiş boyunca eski web editörüyle eş zamanlı düzenlenebilir olmalıdır; uyumluluk testleri T8.6.11'dedir.
- Tablolar (T8.6.5) ve gömülü içerik (T8.6.7) ayrı bloklardır. Oynatıcılar uygulama içinde oynatılmaz; kapak, başlık ve kaynak gösteren kart dokununca tarayıcıda ya da kendi uygulamasında açılır (`Y4`).

### 9.2 Eski istemcinin editörü (geçiş bitene kadar)
Web'de TipTap ve `y-websocket`; mobilde WebView içindeki 10tap ve soket aktarımı (ADR-0019).

## 10. Gerçek zamanlı kanal ve bağlantı politikası

### 10.1 `/ws` kanalı
- Her istemcinin bir WS bağlantısı vardır. Bağlantı kurulurken sunucu saati gönderilir ve istemci kendi saatiyle arasındaki farkı hesaplar (Work Session için).
- Sunucu, istemciye `item.changed {id, kind}`, `notification.new`, `session.timer` gibi olaylar iter. İstemci bu olaylarla ilgili sorguları geçersiz kılar ve veriyi tazeler. **Veri WS üzerinden taşınmaz; WS sadece "bu değişti" bilgisi verir** (Work Session timer durumu bunun istisnasıdır).
- Birden fazla sunucu örneği çalıştığında olaylar Postgres `LISTEN/NOTIFY` ile örnekler arasında yayılır.

### 10.2 Bağlantı katmanı (istemci)
Kurallar iki istemcide de aynıdır; eski istemcide `src/connectivity`, yenisinde `core` (T8.2.4). Bağlantının koptuğu üç kaynaktan anlaşılır: işletim sistemi olayları, WS canlılık sinyali (25 saniye ping, 10 saniye zaman aşımı) ve başarısız HTTP istekleri. Durum makinesi:

```
BOOTING ──(bağlantı yok)──▶ OFFLINE_BLOCKED (cold start ekranı, "Tekrar dene")
BOOTING ──(ok)──▶ ONLINE ──(kopma)──▶ RECONNECTING (tam ekran kilit katmanı; artan aralıklarla yeniden deneme)
RECONNECTING ──(ok)──▶ ONLINE (+ tüm sorgular geçersiz kılınır ve tazelenir)
```

- **Yazma işlemleri (mutasyonlar):** Her mutasyon istemcide üretilen bir `idempotency_key` taşır, böylece aynı işlem iki kez kaydedilmez. İşlem başarısız olursa hata gösterilir ve form içeriği korunur. **Otomatik çevrimdışı kuyruk yoktur.**
- **Yeni istemcide** (`client_core::connection`) kararları saf bir durum makinesi verir; tek bir arka plan görevi uygular. Oturum açıkken 25 saniyede bir ping dışında trafik ve zamanlayıcı yoktur, oturum kapalıyken hiçbiri çalışmaz.
  - İşletim sisteminin bildirimleri `client_platform::system`'den gelir (T8.2.15): ağ değişimi dört platformda, uykudan uyanma masaüstünde, ön plana dönüş mobilde. Android'de `ACCESS_NETWORK_STATE` izni gerekir.
  - Ön plana veya uykudan dönüşte, ağ değişince ve bir istek yanıtsız kalınca bağlantı hemen doğrulanır; yanıt 10 saniyede gelmezse kopmuş sayılır.
  - HTTP çalışıp soket açılamıyorsa (araya giren proxy) uygulama canlı güncelleme olmadan çalışır; soket artan aralıklarla yeniden denenir ve açılınca veriler tazelenir.
  - Açık nesnenin kanalı izlenir. Erişim bağlantı açıkken ya da kopukken kalkarsa `AccessLost` bildirilir ve ekran kapanır (`V10`).
- **Sayfa belgesi:** Kopma anında yerel belgede kalan güncellemeler, yeniden bağlanınca y-sync ile kendiliğinden gönderilir (BP4). Kilit katmanı açık olduğu sürece editör salt okunurdur.

### 10.3 Durum katmanı (yeni istemci, T8.2.5)
- Sunucu verisi `core`'da, sorgu anahtarıyla tutulur. Her kaydın durumu bellidir: yükleniyor, hazır, tazeleniyor, hatalı. Ekranlar veriyi ayrıca saklamaz.
- `/ws` olayı ilgili anahtarları geçersiz kılar; yalnız ekranda kullanılan sorgular hemen yeniden istenir. Yeniden bağlanınca hepsi geçersiz sayılır.
- Veri **yalnız bellektedir**; diske yazılmaz (ADR-0003). Cihazda kalıcı olan yalnız oturum token'ı (güvenli depo) ve cihaz tercihleridir (tema, etiket filtresi, pencere konumu).
- Ağ ve hesap işleri arka plandaki iş parçacıklarında yürür. Arayüz iş parçacığı beklemez; sonuçlar ona Slint'in olay döngüsü üzerinden iletilir.
- Listeler arayüze **fark olarak** aktarılır (satır ekle, sil, değiştir). Böylece kaydırma konumu ve odak korunur, ekran baştan çizilmez.
- Aynı sorgu için aynı anda tek istek gider; istek sürerken gelen olaylar, kaç tane olursa olsun, bir istek daha doğurur. Yeniden bağlanınca yoldaki eski istekler beklenmeden bırakılır.
- İyimser düzenleme, sunucunun yanıtından ayrı bir katmanda durur ve her yeni yanıta yeniden uygulanır. Hata olursa yalnız o düzenleme kalkar; başarılı olursa, değişikliği içeren yanıt gelene kadar kalır.
- Okuma istekleri geçici hatada en çok iki kez kendiliğinden yinelenir. 403 ve 404 yanıtı ile `AccessLost`, eldeki içeriği siler (`V10`).
- Kimsenin kullanmadığı veri 1 dakika sonra, oturum değişince hepsi hemen silinir.
- Boştayken iş yapılmaz: sürekli çalışan zamanlayıcı ve animasyon bulunmaz; görünmeyen pencere veri tazelemez.
- Mutasyonlar otomatik tekrarlanmaz. Kullanıcı başarısız bir gönderimi aynı içerikle yinelerse aynı idempotency key kullanılır. İçerik değişirse veya sunucu işlemi kesin olarak reddettiyse (ör. 403, 422) sonraki gönderim yeni bir işlemdir ve yeni anahtar alır; yoksa sunucu, reddin nedeni ortadan kalksa da 24 saat aynı yanıtı verir.
- Yanıt en çok 30 sn beklenir; süre dolarsa işlem hata ile biter (`BP3`). Sunucu token'ı reddederse oturumu `core` tek noktadan kapatır; kabuk bunu dinleyip giriş ekranını açar.
- Bağlantı TLS ile kurulur (`rustls`). Masaüstü ve iOS işletim sisteminin güvendiği sertifikalara güvenir; Android'de bunun için Java köprüsü gerektiğinden kök sertifikalar uygulamanın içindedir.

## 11. Work Session senkronu
- Timer durumu sunucuda tutulur ve sunucu bu konuda tek otoritedir: `state`, `started_at`, `accumulated_ms`, `planned_ms`.
- İstemci kalan süreyi kendisi hesaplar: `planned − (accumulated + (now_server − started_at))`. Saniye başı mesaj gönderilmez.
- Duraklat, devam et, durdur ve dilim değiştir komutları HTTP ile gönderilir. Sunucu durumu günceller ve `session.timer` olayını tüm katılımcılara yayınlar.
- Pomodoro süresinin bitişi hem istemcide (yerel bildirim) hem sunucuda (zamanlanmış iş + push bildirimi) ele alınır.

## 12. Arama
- `items` tablosundaki başlık ve açıklama alanlarından, ayrıca `page_snapshots.plain_text` alanından bir `tsvector` üretilir. Türkçe yapılandırma ve `unaccent` uzantısı kullanılır. Yazım hatalarına tolerans için `pg_trgm` eklenir.
- Her arama sorgusu `item_access` ile filtrelenir (AR2).
- Her modül kendi tablosunu arar ve `kernel::search::SearchSource` arayüzünü uygular: `items` başlık, açıklama ve çağıranın kendi etiketleri (E2); `notebooks` sayfa içeriği. `search` crate'i sonuçları nesne bazında birleştirir, sıralar ve nesneleri `ItemsService` ile yükler (ADR-0007). Belge ve sorgu iki okumanın birleşimidir: Türkçe kök + aksansızlaştırma ve aksansızlaştırılmış metnin kökü (T2.7.5).
- Ölçek gerektirirse Meilisearch'e geçilebilir: kaynaklar bu arayüzün arkasındadır.

## 13. Ek modül sistemi
```rust
struct ModuleManifest {
    key: &'static str,            // "subscriptions", "budget", "calories"...
    item_kinds: &'static [&'static str],
    migrations: &'static [Migration],
    routes: fn() -> Router,
    progress: Option<Box<dyn ProgressProvider>>,
    default_tracker_templates: &'static [TrackerTemplate],
}
```
- Modüller kullanıcı veya takım bazında açılıp kapatılır: `enabled_modules(owner, module_key)` (T6.1.1).
  - Kayıt (`ModuleRegistry`) ve tablo `items` crate'indedir, çünkü modül nesneleri birer nesnedir: türleri `module:<anahtar>` veya `module:<anahtar>-<ad>`.
  - Modül kayıtlı olmadıkça ve sahibi açmadıkça kapalıdır.
  - Sahibine (kişi ya da takım nesnesinde takım) kapalı modülün nesnesine kimse erişemez: `ItemAttrs::switched_off`, erişim hesabında nesneyi herkese kapatır. Böylece listeler, arama, aktivite ve tekil okumalar tek noktadan gizlenir. Açıp kapamak, sahibin o modüldeki nesnelerini aynı transaction'da yeniden hesaplar; tekrar açınca her şey eski haline döner.
  - Kapalı modülde yeni nesne oluşturulamaz (422).
  - Modülün kendi rotaları `items::modules::gate` arkasına takılır: modül çağıranın kendisi veya takımlarından biri için açık değilse 404 döner.
  - Takımda modülleri yalnız admin açıp kapatır (rol matrisi gibi).
- Sunucuda ek modüller, paket başına bir crate'te durur (ADR-0025): `finance` = bütçe + abonelik. Modül crate'i manifestini (`finance::BUDGET`) ve rotalarını verir; `app` manifesti `ModuleRegistry`'ye ekler, rotaları `items::modules::gate` arkasına takar. Modüller takip motorunun özelleşmiş halleridir (T4): bütçe kategorisi `module:budget` türünde, TL birimli, aylık, toplamalı ve "sınırın altında kalmalı" yönünde bir takiptir.
- Abonelik (T6.2.2) `module:budget-subscription` türünde bir nesnedir ve takip motoruna sığmayan tek parçası olan yenileme planı için `finance` kendi tablolarını açar: `subscriptions` (ücret, aylık/yıllık, ilk yenileme, hatırlatma günü, kategori) ve `subscription_renewals` (her yenileme günü için hatırlatma ve ücret yazma kaydı, ikisi de en fazla bir kez). Yenileme günleri saf fonksiyonlarla hesaplanır (`finance::subscriptions::renewal`, ayın son günü kayması dahil). Zamanlanmış `finance.sweep_subscriptions` işi (15 dakikada bir) oluşturanın saat diliminde, günü gelen ücreti `tracking` servisiyle kategoriye kayıt olarak yazar; yenileme satırının kilidi ve kayıt aynı işlemdedir. Sunucu kapalı kaldıysa en fazla 2 gün geriye yazar. Hatırlatma, yenilemeden `remind_days` gün önce yerel 09:00'da `finance.subscription_renewal_due` olayıyla `notifications`'a gider (`subscription_reminder` türü). Modül kapalıysa, nesne arşivde ya da çöpteyse veya kategori silinmişse ne ücret yazılır ne hatırlatılır.
- `lifestyle` (M3) sonraki modülleri toplar; her birinin kendi anahtarı vardır, ayrı açılıp kapanır, kendi tablosu yoktur. Dizi/film (T6.3.1, anahtar `series`): dizi `module:series`, film `module:series-film` türünde bir takiptir; birim bölüm (`episode`) ya da `film`, dönem "tümü", toplama "en yüksek", hedef bölüm sayısı (film için 1). Her kayıt kişinin izlediği son bölümdür; geri dönmek ilerlemeyi düşürmez. Arkadaşla paylaşılan dizide herkesin ilerlemesi `TrackerSummary::people` ile yan yana görünür (AK5). Kitap/kurs (T6.3.2, anahtar `books`): kitap `module:books` (birim sayfa), kurs `module:books-course` (birim ders) türünde, aynı yapıda bir takiptir. Dizi ve kitap ortak kısmı `lifestyle::progress::ProgressItems` üzerinden kullanır; birim, oluşturanın dilinde yazılır. İstemcide ikisinin ekranı `src/lib/modules/progress` altındaki ortak `ProgressScreen` ile çizilir. Kalori (T6.3.3, anahtar `calories`): `module:calories` türünde, kcal birimli, günlük, toplamalı ve "sınırın altında kalmalı" yönünde bir takiptir; bütçe kategorisinin gün bazlı halidir. Öğünler takip kaydı olarak girilir, öğünün adı kaydın notudur. Eşya (T6.3.4, anahtar `belongings`): takip değil, düz bir `module:belongings` nesnesidir; başlığı eşyanın kendisi, açıklaması yeridir. Böylece arama ve nesne ekranları yeri de gösterir; taşımak `PATCH /items/{id}` ile açıklamayı değiştirmektir. Fotoğraf yok (PRD §17).
- İstemcide modüller ekranını, ana sayfa widget'ını ve nesne kartını bir kayıt (registry) üzerinden kabuğa bildirir. Eski istemcide `features/modules/<ad>` klasöründedir; yenisinde her modül bir özellik crate'idir (T8.7.5).
- Abonelik takibi = tekrar kuralı (`recurrence`) + hatırlatma + bütçe takibine otomatik kayıt. Bütçe takibi = "sınırın altında kalmalı" yönünde bir takip.

## 14. Bildirimler ve arka plan işleri
- `jobs(id, kind, payload, run_at, attempts, locked_until, last_error)` tablosu, `FOR UPDATE SKIP LOCKED` ile çalışan işçiler tarafından tüketilir.
- Zamanlanmış işler:
  - rutin hatırlatmaları (kullanıcının saat dilimine göre),
  - unutulanlar taraması (günlük),
  - haftalık özet,
  - sayfa sıkıştırma,
  - hesap silme (30 gün sonra),
  - pomodoro bitişi.
- Bildirim kanalları (yeni istemci): masaüstünde uygulama açıkken `/ws` olayından üretilen sistem bildirimi (T8.8.2). Android'de yerel bildirimler (T8.8.8); kapalı uygulamaya push FCM iledir ve #166'dadır, en sona kalır. iOS push yoktur (ücretli Apple hesabı ister).
- *Eski istemci:* masaüstünde Tauri bildirim eklentisi, web'de Web Push.
- E-posta için işlemsel e-posta sağlayıcısı **Resend** kullanılır (ADR-0022, `kernel::email::ResendEmailSender`).

## 15. Kimlik doğrulama ve güvenlik
- Şifreler argon2id ile hash'lenir. E-posta doğrulaması ve şifre sıfırlama vardır.
- Oturum token'ı 256 bit rastgele bir değerdir; veritabanında SHA-256 hash'i saklanır.
  - Uygulamalar (yeni istemcinin tamamı, eski mobil ve masaüstü): `Authorization: Bearer`. HTTP, `/ws` ve `/collab` aynı başlıkla doğrulanır. Token işletim sisteminin güvenli deposunda durur: macOS ve iOS Keychain, Windows Credential Manager, Android Keystore (T8.2.6). Düz metin olarak dosyaya, loglara ve URL'ye yazılmaz; güvenli depo çalışmazsa saklanmaz. Windows'ta eski masaüstü uygulamasının oturumu devralınır. macOS'ta kayıt imzaya bağlı olduğu için devralınamaz ve sabit bir Apple kimliği olmadıkça her güncellemeden sonra yeniden giriş gerekir.
  - Eski web istemcisi (T8.9.6'ya kadar): `HttpOnly`, `Secure`, `SameSite=Lax` cookie. Cookie kullanıldığı için CSRF token gerekir.
- **Google ve Apple ile giriş (yeni istemci, T8.4.3):** Sistem tarayıcısında açılır (OAuth + PKCE) ve uygulamaya güvenli bir dönüş adresiyle döner; uygulama içinde WebView açılmaz. Platform başına dönüş yöntemi T8.4.3'te seçilir. Android'de Apple ile giriş sunulmaz.
- Çıkışta ya da oturum geçersizleşince bellekteki veri ve token silinir.
- Hız sınırları: giriş, arkadaşlık isteği, dürtme ve davet uç noktalarında (`tower-governor`).
- Tüm yetki kontrolleri `PermissionService` üzerinden yapılır. Her uç nokta için hem yetkili hem yetkisiz senaryo test edilir.
- Kişisel veriler loglara yazılmaz. Yeni istemcinin günlüğü yalnız cihazdadır; alanları bir izin listesiyle sınırlıdır (T8.2.10).

## 16. Test stratejisi
| Seviye | Ne test edilir | Araç |
|---|---|---|
| Saf mantık | erişim hesabı, tekrar üretimi, ilerleme, tempo, streak, geriye dönük işaretleme sınırı | `cargo test` + `proptest` |
| Entegrasyon | API uç noktaları + gerçek Postgres; özellikle V1–V12 kuralları | testcontainers |
| İstemci çekirdeği (yeni) | durum katmanı, oturum, bağlantı durum makinesi, biçimler; sahte sunucu ve saatle | `cargo test` + `proptest` |
| Editör (yeni) | rastgele komutlar, eş zamanlı düzenleme, bilinmeyen düğümlerin korunması, eski istemcinin belgeleri | `cargo test` + `proptest` |
| Arayüz (yeni) | bileşen etkileşimi, erişilebilirlik etiketleri, ekran görüntüsü karşılaştırması | `i-slint-backend-testing` ve Skia, ekransız (`client-testing`) |
| Uçtan uca (yeni) | gerçek sunucu ve boş veritabanıyla giriş ve canlı kanal | `client/scripts/end-to-end.sh` |
| Platform (yeni) | derleme ve açılış; klavye, bildirim, güncelleme gibi platform davranışları | CI derlemesi + simülatör/emülatör, gerekince gerçek cihaz |
| Eski istemci | mevcut testler; yeni test yatırımı yapılmaz | Vitest, jest-expo + React Native Testing Library |

Kapsam beklentisi: `access`, `tracking`, `recurrence` ve `goals` crate'lerinde dal kapsamı (branch coverage) ≥ %90.

## 17. Ortamlar ve dağıtım
- **local:** `docker compose up` ile Postgres, `cargo run` ile sunucu çalışır. Yeni istemci yerelde doğrudan çalışan bir masaüstü uygulamasıdır; komutları T8.2.1 ile `client/README.md`'ye yazılır. Eski web istemcisi gerekirse `pnpm dev` ile açılır.
- **canlı (ADR-0021):** Tek ortam, Türkiye'de tek VDS (`routune.dev`). Ortak edge Caddy (`infra/edge`) TLS'i sağlar ve siteleri yönlendirir. Uygulama `infra/production` altındaki Compose'tur: `server`, `web` (eski statik istemci, T8.9.6'ya kadar), `postgres`. `main`'e her merge GitHub Actions ile otomatik deploy edilir. Günlük `pg_dump` ve WAL arşivi S3 uyumlu depoya alınır (T0.7.3).
- **CI (GitHub Actions):**
  - Sunucu: `fmt`, `clippy -D warnings`, `test`.
  - Eski istemci kaldırılana kadar: `lint`, `typecheck`, `test` ve `api-types` güncel mi kontrolü.
  - Yeni istemci: aynı Rust kontrolleri ve dört platform için derleme (T8.2.9).
- **Yeni istemcinin sürümleri:**
  - macOS: universal `.dmg`; Windows: kurulum paketi (T8.8.3). Apple ve Windows kod imzası yoktur (ADR-0026).
  - Android: mevcut paket adı ve anahtarla imzalı APK (T8.8.5).
  - iOS: CI'da derlenir, yayınlanmaz (T8.8.9).
  - Linux paketi yoktur.
- **Güncelleme:**
  - Arayüz derlenmiş kod olduğu için OTA yoktur; her değişiklik yeni paket ister.
  - Masaüstü kendini günceller. Paketin imzası mevcut anahtarla doğrulanır, doğrulanmayan paket kurulmaz. Kurulu Tauri uygulamaları aynı kanaldan yeni uygulamaya geçirilir (T8.8.4); yöntem o görevde denenir.
  - Android yeni APK'yı bulur, indirir ve sistemin kurulum ekranını açar (T8.8.7).
  - Uyum bozulursa sunucudaki `MIN_VERSION_*` yükseltilir; eski uygulama "Yeni sürüm gerekli" ekranında kalır.
- **Eski istemcinin dağıtımı (geçiş bitene kadar):** web her deploy'da aynı koddan yeniden derlenir; Tauri ve Expo hatları (`desktop-v*`, `mobile-v*`, OTA) durur ama yeni sürüm çıkarılmaz.

## 18. Bilinen riskler
| Risk | Etki | Önlem |
|---|---|---|
| Kendi zengin metin editörümüz (imleç, seçim, IME, tablo) | Takvim, veri | En riskli parça. Spike T8.1.3; başarısız olursa geçiş durur ve seçenekler sahibe götürülür. |
| Slint'in mobil metin girişi ve ekran okuyucu desteği | Kullanıcı deneyimi | Spike T8.1.4; eksikler için platform köprüleri. |
| Slint'te sürükle-bırak ve uzun listeler | Kullanıcı deneyimi | Spike T8.1.5. |
| İki istemcinin aynı sayfayı düzenlemesi | Veri | Bilinmeyen düğümler korunur; karma kullanım testleri (T8.6.11). |
| Tauri'den yeni uygulamaya otomatik geçiş | Dağıtım | Canlı kullanıcıları etkilemeyen ayrı bir güncelleme adresinde denenir (T8.8.4). |
| OTA'nın kalkması | Düzeltme hızı | Masaüstünde otomatik, Android'de uygulama içi güncelleme; en düşük sürüm kontrolü. |
| Yjs belge şemasının evrimi | Veri | Şema sürümleme ve dönüştürme testleri. |
| Ortak düzenleme odaları tek süreçte tutulur (T2.5.2) | Ölçek | Tek sunuculu kurulumda sorun yok. Birden fazla sunucuya geçilirse oda durumu ve erişim kesme olayları (V10) sunucular arasında yayılmalı (ör. Postgres LISTEN/NOTIFY). |
| Takımlarda büyük ölçekte erişim yeniden hesaplama | Performans | Asenkron genişleme (§6.4); ölçek gerektirirse Zanzibar'a geçiş. |
| Rust'ta hazır paket eksikliği (kimlik doğrulama, iş kuyruğu) | Geliştirme hızı | Kapsamı dar tutulmuş kendi implementasyonlarımız. Gerekirse harici kimlik doğrulama servisi. |
| Mobilde mağaza içi satın alma zorunluluğu | Gelir | Monetizasyon fazında RevenueCat değerlendirilecek. |
