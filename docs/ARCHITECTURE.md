# Mimari Doküman

> Sürüm: 1.0 · Tarih: 2026-11-21
> Gereksinimler: [PRD.md](PRD.md) · Kararların gerekçeleri: [DECISIONS.md](DECISIONS.md)
> Bu doküman yaşayan bir dokümandır. Mimari bir karar değiştiğinde önce DECISIONS.md'ye yeni bir ADR eklenir, sonra bu doküman güncellenir.

---

## 1. Genel bakış

```
┌────────────────────────────── İstemci (tek kod tabanı) ──────────────────────────────┐
│  Expo (React Native) + react-native-web                                              │
│   ├─ iOS / Android  → native build (Expo)                                            │
│   ├─ Web            → expo export (statik web)                                       │
│   └─ Masaüstü       → aynı web çıktısı, Tauri 2 (Rust) kabuğunda                     │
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

## 2. Teknoloji yığını

| Katman | Seçim | Not |
|---|---|---|
| Dil (istemci) | TypeScript (strict) | |
| Arayüz | Expo (güncel SDK) + Expo Router + react-native-web | Tek kod tabanı. Web'de geliştirilir, mobilde periyodik olarak doğrulanır. |
| Stil | NativeWind (Tailwind) + kendi bileşen kütüphanemiz (`packages/ui`) | Tema token'ları; takım renkleri CSS değişkeni ve tema olarak verilir. |
| Sunucu durumu | TanStack Query | WebSocket olaylarıyla geçersiz kılınır (invalidation). |
| UI durumu | Zustand | Sadece yerel UI durumu için. Sunucu verisi burada tutulmaz. |
| Listeler | FlashList | |
| Editör | TipTap (ProseMirror) + Yjs. Mobilde TipTap, WebView içinde çalışır (10tap-editor). | |
| Masaüstü | Tauri 2 | Web build'ini paketler. Rust tarafı ileride bildirim, kısayol ve otomatik güncelleme için kullanılır. |
| Sunucu | Rust (stable), tokio, axum, tower | |
| Veritabanı erişimi | sqlx | Derleme zamanında kontrol edilen SQL. Migration'lar sqlx-cli ile. |
| Veritabanı | PostgreSQL 17 | `pg_trgm`, `unaccent`, Türkçe tam metin arama. |
| CRDT | Yjs (istemci) + yrs (sunucu) | y-sync protokolü. |
| Tekrar kuralları | RFC 5545 RRULE (`rrule` crate) | |
| Tip paylaşımı | `ts-rs` | Rust DTO'larından TypeScript tipleri üretilir: `packages/api-types`. |
| Kimlik doğrulama | Kendi implementasyonumuz | argon2id; opak oturum token'ı (veritabanında hash'li saklanır); OAuth (Google, Apple) için `oauth2` crate. |
| Arka plan işleri | Postgres tablosu + `FOR UPDATE SKIP LOCKED` | Redis yok (ADR-0009). |
| Gözlemlenebilirlik | `tracing` + OpenTelemetry | Hata takibi için Sentry. |
| Test | Rust: `cargo test`, `proptest`, testcontainers. TS: Vitest (saf TS paketleri), jest-expo + React Native Testing Library (RN bileşenleri). E2E: Playwright (web). | Vitest, React Native'in Flow kaynaklarını işleyemez; RN tarafında Expo'nun resmî Jest preset'i kullanılır. |
| Monorepo | pnpm workspaces + Turborepo (TS) · Cargo workspace (Rust) | |
| CI | GitHub Actions | |
| Dağıtım (staging ve beta) | Docker Compose: tek VPS + Caddy (TLS) + Postgres | Yedekler S3 uyumlu depoya alınır. |

## 3. Repo yapısı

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
6. **İstemcide de aynı kural:** `features/x` klasörü `features/y`'nin iç dosyalarını import edemez; sadece public girişini (`@/features/y`, yani `index.ts`) kullanabilir. Paylaşılan kod `packages/*` veya `src/lib` altında durur ve hiçbir feature'ı import etmez. Bu kural `@secondbrain/config` içindeki ESLint kuralı `secondbrain/feature-boundaries` ile zorlanır (göreli yolları da çözer; `features/modules/<ad>` her biri ayrı feature sayılır).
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

## 10. Gerçek zamanlı kanal ve bağlantı politikası

### 10.1 `/ws` kanalı
- Her istemcinin bir WS bağlantısı vardır. Bağlantı kurulurken sunucu saati gönderilir ve istemci kendi saatiyle arasındaki farkı hesaplar (Work Session için).
- Sunucu, istemciye `item.changed {id, kind}`, `notification.new`, `session.timer` gibi olaylar iter. İstemci bu olaylarla ilgili TanStack Query sorgularını geçersiz kılar ve veriyi tazeler. **Veri WS üzerinden taşınmaz; WS sadece "bu değişti" bilgisi verir** (Work Session timer durumu bunun istisnasıdır).
- Birden fazla sunucu örneği çalıştığında olaylar Postgres `LISTEN/NOTIFY` ile örnekler arasında yayılır.

### 10.2 Bağlantı katmanı (istemci: `src/connectivity`)
Bağlantının koptuğu üç kaynaktan anlaşılır: işletim sistemi olayları (NetInfo / `navigator.onLine`), WS canlılık sinyali (25 saniye ping, 10 saniye zaman aşımı) ve başarısız HTTP istekleri. Durum makinesi:

```
BOOTING ──(bağlantı yok)──▶ OFFLINE_BLOCKED (cold start ekranı, "Tekrar dene")
BOOTING ──(ok)──▶ ONLINE ──(kopma)──▶ RECONNECTING (tam ekran kilit katmanı; artan aralıklarla yeniden deneme)
RECONNECTING ──(ok)──▶ ONLINE (+ tüm sorgular geçersiz kılınır ve tazelenir)
```

- **Yazma işlemleri (mutasyonlar):** Her mutasyon istemcide üretilen bir `idempotency_key` taşır, böylece aynı işlem iki kez kaydedilmez. İşlem başarısız olursa hata gösterilir ve form içeriği korunur. **Otomatik çevrimdışı kuyruk yoktur.**
- **Yjs:** Kopma anında yerel belgede kalan güncellemeler, yeniden bağlanınca y-sync ile kendiliğinden gönderilir (BP4). Kilit katmanı açık olduğu sürece editör salt okunurdur.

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
- İstemcide modüller `features/modules/<ad>` klasöründe durur. Rota, ana sayfa widget'ı ve nesne kartı bileşenini bir kayıt (registry) üzerinden çekirdeğe bildirir.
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
- Push bildirimleri: mobilde Expo Push, masaüstünde Tauri bildirim eklentisi, web'de Web Push. E-posta için işlemsel e-posta sağlayıcısı **Resend** kullanılır (ADR-0022, `kernel::email::ResendEmailSender`).

## 15. Kimlik doğrulama ve güvenlik
- Şifreler argon2id ile hash'lenir. E-posta doğrulaması ve şifre sıfırlama vardır.
- Oturum token'ı 256 bit rastgele bir değerdir; veritabanında SHA-256 hash'i saklanır.
  - Web: `HttpOnly`, `Secure`, `SameSite=Lax` cookie. Cookie kullanıldığı için CSRF token gerekir.
  - Mobil ve masaüstü: `Authorization: Bearer`. Token cihazda güvenli depoda saklanır. Masaüstünde WebSocket bağlantıları Tauri'nin Rust eklentisiyle açılır (ADR-0020).
- Hız sınırları: giriş, arkadaşlık isteği, dürtme ve davet uç noktalarında (`tower-governor`).
- Tüm yetki kontrolleri `PermissionService` üzerinden yapılır. Her uç nokta için hem yetkili hem yetkisiz senaryo test edilir.
- Kişisel veriler loglara yazılmaz.

## 16. Test stratejisi
| Seviye | Ne test edilir | Araç |
|---|---|---|
| Saf mantık | erişim hesabı, tekrar üretimi, ilerleme, tempo, streak, geriye dönük işaretleme sınırı | `cargo test` + `proptest` |
| Entegrasyon | API uç noktaları + gerçek Postgres; özellikle V1–V12 kuralları | testcontainers |
| İstemci | hook'lar, bileşenler, bağlantı durum makinesi | Vitest + React Native Testing Library |
| E2E | kritik akışlar (kayıt, görev oluşturma, paylaşım ve uyarı, birlikte düzenleme) | Playwright (web) |

Kapsam beklentisi: `access`, `tracking`, `recurrence` ve `goals` crate'lerinde dal kapsamı (branch coverage) ≥ %90.

## 17. Ortamlar ve dağıtım
- **local:** `docker compose up` ile Postgres çalışır, `cargo run` ile sunucu ve `pnpm dev` ile istemci (web) başlar.
- **canlı (ADR-0021):** Tek ortam, Türkiye'de tek VDS (`routune.dev`). Ortak edge Caddy (`infra/edge`) TLS'i sağlar ve siteleri yönlendirir. Uygulama `infra/production` altındaki Compose'tur: `server`, `web` (statik istemci), `postgres`. `main`'e her merge GitHub Actions ile otomatik deploy edilir. Günlük `pg_dump` ve WAL arşivi S3 uyumlu depoya alınır (T0.7.3).
- **CI (GitHub Actions):**
  - Rust: `fmt`, `clippy -D warnings`, `test`.
  - TS: `lint`, `typecheck`, `test`.
  - `api-types` güncel mi kontrolü: üretilen dosyalarda fark varsa CI başarısız olur.
  - Web build ve Playwright testleri.
- **Release:**
  - Masaüstü: Tauri build (GitHub Actions matrisi: macOS, Windows, Linux).
  - Mobil: EAS Build (`.ipa`, `.apk`).

## 18. Bilinen riskler
| Risk | Etki | Önlem |
|---|---|---|
| react-native-web'de sürükle-bırak (kanban) | Kullanıcı deneyimi | Spike T0.6.1 tamamlandı: Gesture Handler + Reanimated üzerinde ince katman (ADR-0018). |
| Mobilde WebView içinde çalışan editörün performansı | Kullanıcı deneyimi | Spike T0.6.2: 10tap + soket aktarımı ile web ↔ iOS ortak düzenleme çalıştı (ADR-0019). Gerçek cihazda gecikme ölçümü ve mobil araç çubuğu E2.5'te. |
| Yjs belge şemasının evrimi | Veri | Şema sürümleme ve dönüştürme testleri. |
| Ortak düzenleme odaları tek süreçte tutulur (T2.5.2) | Ölçek | Tek sunuculu kurulumda sorun yok. Birden fazla sunucuya geçilirse oda durumu ve erişim kesme olayları (V10) sunucular arasında yayılmalı (ör. Postgres LISTEN/NOTIFY). |
| Takımlarda büyük ölçekte erişim yeniden hesaplama | Performans | Asenkron genişleme (§6.4); ölçek gerektirirse Zanzibar'a geçiş. |
| Rust'ta hazır paket eksikliği (kimlik doğrulama, iş kuyruğu) | Geliştirme hızı | Kapsamı dar tutulmuş kendi implementasyonlarımız. Gerekirse harici kimlik doğrulama servisi. |
| Mobilde mağaza içi satın alma zorunluluğu | Gelir | Monetizasyon fazında RevenueCat değerlendirilecek. |
