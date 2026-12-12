# Mimari Karar Kayıtları (ADR)

> Her kararın kaydı burada tutulur. Bir karar değiştirilecekse eski kayıt silinmez: durumu **Geçersiz (yerine ADR-XXXX)** olarak işaretlenir ve yeni bir kayıt eklenir.
> Format: Bağlam → Karar → Sonuçlar → Değerlendirilen alternatifler.

---

## ADR-0001 · Tek workspace, etiket bazlı ayrım
**Durum:** Kabul · 2026-11-21

- **Bağlam:** Kullanıcının kişisel, arkadaşla ortak ve takım nesneleri var. Bunları ayrı workspace'lere bölmek, kontrolü tek bir yerde toplama amacıyla çelişiyor.
- **Karar:** Tek bir workspace olacak. Ayrım şu araçlarla yapılacak:
  - kişisel ve takım etiketleri,
  - arkadaş ve takım filtreleri,
  - kayıtlı görünümler.
  
  Takım etiketleri ayrı listelerde değil, renk ve stil ile ayrışır.
- **Sonuçlar:** Görünürlük, workspace sınırlarına değil nesne bazlı yetki modeline dayanmak zorunda (ADR-0004). Takım ayarları bir workspace değil, bir ayarlar ekranı olacak.
- **Alternatifler:** Ayrı workspace'ler. Bağlamı böldüğü için reddedildi.

## ADR-0002 · Hibrit stack: Expo + react-native-web arayüz, Tauri masaüstü, Rust sunucu
**Durum:** Kabul · 2026-11-21  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: arayüz (Expo + react-native-web), masaüstü (Tauri) ve TypeScript tip paylaşımı (`ts-rs`) maddeleri geçersizdir. Sunucunun Rust (axum, sqlx, PostgreSQL) olması geçerlidir.

- **Bağlam:** Hedef platformlar web, masaüstü, iOS ve Android. Her platform için ayrı kod yazılmak istenmiyor. Performans önemli ve Rust tercih ediliyor. Ancak saf Rust arayüz kütüphaneleri (Dioxus, Slint vb.) mobilde ve zengin metin editöründe henüz olgun değil.
- **Karar:**
  - Arayüz: Expo (React Native) + react-native-web ile tek kod tabanı.
  - Masaüstü: Web çıktısı Tauri 2 ile paketlenir.
  - Sunucu: Rust (axum, sqlx, PostgreSQL).
  - Tip paylaşımı: TypeScript tipleri Rust'tan `ts-rs` ile üretilir.
- **Sonuçlar:**
  - Rust, en çok değer kattığı yerde kullanılıyor: sunucu, yetki ve ilerleme hesapları, CRDT sunucusu ve masaüstü kabuğu.
  - Arayüz React ekosisteminin genişliğinden yararlanıyor.
  - Bedeli: Rust'ta bazı hazır paketler yok (kimlik doğrulama, iş kuyruğu), bunları kendimiz yazacağız.
- **Alternatifler:**
  - Saf Rust arayüz: olgunluk eksikliği nedeniyle reddedildi.
  - Flutter: TS/Rust ekosisteminin dışında kaldığı ve CRDT desteği zayıf olduğu için reddedildi.
  - Tamamen TypeScript (Node backend): Rust tercihi ve tip güvenliği nedeniyle reddedildi.
  - Electron: Tauri daha hafif olduğu için reddedildi.

## ADR-0003 · Sadece çevrimiçi
**Durum:** Kabul · 2026-11-21

- **Bağlam:** Çevrimdışı düzenleme ve sonradan birleştirme, senkronizasyon çatışmaları ve yüksek geliştirme maliyeti getiriyor.
- **Karar:**
  - Bağlantı yoksa uygulama açılmaz.
  - Bağlantı koparsa uygulama kilitlenir.
  - Mutasyonlar idempotent yapılır.
  - Otomatik çevrimdışı kuyruk olmaz.
  - Bağlantı kontrolü saniye başı yapılmaz; işletim sistemi olayları, WS ping'i ve başarısız istekler kullanılır.
- **Sonuçlar:** Çevrimdışı senkronizasyonla ilgili sorunların (çatışma, erişimi kaldırılmış birinin çevrimdışı düzenlemesi vb.) tamamı ortadan kalkar. Yjs yine de kullanılır, ama amacı **eşzamanlı çevrimiçi düzenlemede** veri kaybını önlemek.
- **Alternatifler:**
  - Tam çevrimdışı çalışma (local-first): maliyetli olduğu için reddedildi.
  - Salt okunur önbellek: kullanıcının internet var sanıp yanılmasına yol açacağı için reddedildi.

## ADR-0004 · Yetki: Postgres'te Zanzibar tarzı ilişkiler + türetilmiş erişim önbelleği
**Durum:** Kabul · 2026-11-21

- **Bağlam:**
  - Görünürlük, birbirine zincirlenen ilişkilerle belirleniyor: sahip, üye, takım rolü, defter üyeliği, bağlantı yoluyla miras.
  - Listeleme ve arama sorgularının hızlı olması gerekiyor.
  - Ayrı bir yetki servisi (SpiceDB/OpenFGA) şu an gereksiz işletme yükü getirir.
- **Karar:**
  - Erişimi etkileyen ilişkiler `access_relations` tablosunda, tuple formatında tutulur. Bu tablo tek doğruluk kaynağıdır.
  - Etkin yetkiler `item_access` tablosunda önceden hesaplanmış olarak tutulur.
  - Erişim hesaplaması saf bir fonksiyondur.
  - Tüm yetki kontrolleri `PermissionService` arayüzünden geçer.
- **Sonuçlar:**
  - Listeleme sorguları basit bir JOIN ile yapılır.
  - "Bunu neden görüyorum?" ve önizleme özellikleri doğal olarak sağlanır.
  - Ölçek gerektirirse SpiceDB'ye geçiş birkaç haftalık iştir: tuple'lar kopyalanır ve arayüzün arkasındaki implementasyon değiştirilir.
- **Alternatifler:**
  - Şimdiden SpiceDB: erken bir karmaşıklık getirdiği için reddedildi.
  - Postgres RLS: zincirli miras kurallarını RLS ile yazmak zor olduğu için reddedildi.

## ADR-0005 · Defterlerde CRDT: Yjs (istemci) + yrs (sunucu)
**Durum:** Kabul · 2026-11-21  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: yalnız istemcideki editör seçimi (TipTap + Yjs) geçersizdir; yeni istemcide belge `yrs` ile tutulur. CRDT kararı, sunucu, saklama ve sürümlenen sayfa şeması geçerlidir.

- **Bağlam:** Birden fazla kişinin aynı sayfayı aynı anda düzenlemesi sırasında veri kaybı olmamalı.
- **Karar:**
  - Editör: TipTap + Yjs.
  - Sunucu: yrs ile y-sync protokolü.
  - Güncellemeler sadece ekleme şeklinde (append-only) saklanır, periyodik olarak snapshot alınır.
  - Süreç sayfasına sunucu tarafından satır eklenebilir.
- **Sonuçlar:**
  - Karakter düzeyinde birleştirme yapılır ve veri kaybı olmaz.
  - Sürüm geçmişi elde edilir.
  - Editör şemasının sürümlenmesi gerekir.
- **Alternatifler:**
  - Operational Transformation (OT): sunucu tarafı karmaşıklığı nedeniyle reddedildi.
  - Kilitleme veya "çakışan kopya" üretmek: kullanıcı deneyimini bozduğu için reddedildi.
  - Liveblocks gibi yönetilen servisler: maliyet ve bağımlılık nedeniyle reddedildi.

## ADR-0006 · Takip motoru çekirdekte
**Durum:** Kabul · 2026-11-21

- **Bağlam:** Rutinler, görevler, hedefler ve ek modüllerin hepsi "sayılarla ilerleme" kavramına dayanıyor. Her biri için ayrı hesap mantığı yazmak spagetti koda yol açar.
- **Karar:**
  - Tek bir takip motoru olacak. Takip; birim, hedef değer, dönem, toplama yöntemi ve yön alanlarından oluşur. Takibe girilen değerler kayıt olarak tutulur.
  - İlerlemeye katkı veren her nesne türü `ProgressProvider` arayüzünü uygular.
  - Kayıt notları süreç sayfasında yaşar (tek kaynak).
  - Pazarlamada "tracker" kelimesi kullanılmaz, bunun yerine modüller sunulur.
- **Sonuçlar:** Yeni bir takip modülü, sadece bir takip şablonu ve bir arayüzden oluşur. Hedef hesabı tek bir yerde yaşar.
- **Alternatifler:** Her modülün kendi ilerleme hesabı: tekrarlı kod ve tutarsızlık nedeniyle reddedildi.

## ADR-0007 · Modüler monolit ve katı modül sınırları
**Durum:** Kabul · 2026-11-21

- **Bağlam:** Ürün ERP ve SaaS gibi modüler büyüyecek. Ekip küçük ve mikroservislerin işletme maliyeti yüksek.
- **Karar:**
  - Tek bir sunucu süreci çalışır, her domain modülü ayrı bir crate'tir.
  - Bir modül başka bir modülün tablolarına erişemez.
  - Modüller arası iletişim, servis arayüzleri ve outbox tabanlı domain olaylarıyla yapılır.
  - İstemci tarafında da `features/*` klasörleri arasında import kısıtı vardır.
- **Sonuçlar:** Kod tabanı modül modül anlaşılabilir kalır. İleride bir modül gerekirse ayrı bir servise çıkarılabilir.
- **Alternatifler:** Mikroservisler (erken) ve sınırsız monolit (spagetti riski) reddedildi.

## ADR-0008 · Tekrar kuralları RRULE ile; tekrarlar saklanmaz
**Durum:** Kabul · 2026-11-21

- **Karar:**
  - Tekrar kuralları RFC 5545 RRULE formatında tutulur.
  - Plan değişiklikleri için kurallar sürümlenir (`routine_schedules`).
  - Tekrar tarihleri ihtiyaç anında hesaplanır; veritabanında sadece tamamlamalar (kayıtlar) saklanır.
  - Her rutinin kendi saat dilimi vardır.
- **Sonuçlar:**
  - Plan değiştiğinde geçmiş bozulmaz.
  - Veritabanında milyonlarca boş tekrar satırı birikmez.
  - Tekrar hesapları saf fonksiyonlar olduğu için kolayca test edilir.

## ADR-0009 · Redis yok: Postgres tabanlı iş kuyruğu ve LISTEN/NOTIFY
**Durum:** Kabul · 2026-11-21

- **Bağlam:** Sistemde olabildiğince az sayıda servis olsun isteniyor ve şu anki ölçek küçük.
- **Karar:**
  - Arka plan işleri, `FOR UPDATE SKIP LOCKED` ile çalışan Postgres tabanlı bir iş tablosundan yürütülür.
  - Birden fazla sunucu örneği arasında olay yayını Postgres `LISTEN/NOTIFY` ile yapılır.
- **Sonuçlar:** İşletilecek tek veri servisi Postgres olur. Yük artarsa ileride Redis veya NATS eklenebilir.

## ADR-0010 · Hedef ilerlemesi: ağırlıklı ortalama, "gerçekleşen + tempo" birlikte
**Durum:** Kabul · 2026-11-21

- **Karar:**
  - `R = Σw·r / Σw` ve `Tempo = R / E` (formüller ARCHITECTURE §7).
  - Rutinler hedefe sadece tarih kesişimi içindeki tekrarlarla katkı verir.
  - Günlük katkı hedefle sınırlanır (hedefin üstüne çıkmak başka günü kapatmaz). Kısmi günler sayılır.
  - Streak sadece tam tamamlanan tekrarlarla ilerler.
- **Sonuçlar:** Hedef ilerlemesi doğru, açıklanabilir ve motive edici olur. Tempo göstergesi, henüz başlamamış rutinlerin hedefi düşük gösterip kullanıcının moralini bozmasını engeller.

## ADR-0011 · Defter → Sayfa; iki sahiplik türü
**Durum:** Kabul · 2026-11-21

- **Bağlam:** Notların dağınıklığı ve paylaşımla ilgili mahremiyet sorunları.
- **Karar:**
  - Notlar "Defterler" olarak yeniden yapılandırılır: Defter → Sayfa.
  - Sahiplik türleri **kişisel** (arkadaşlarla paylaşılabilir) ve **takım** olmak üzere ikidir. Ayrı bir "ortak defter" türü yoktur.
  - Düzenleme yetkisi sahiplik değildir. Bağlama, üye ekleme ve silme yetkileri sadece sahipte vardır.
  - Gizli bağlantıların varlığı hiçbir şekilde gösterilmez.
- **Sonuçlar:** Paylaşımın büyük kısmı defter düzeyinde, açık ve görünür şekilde olur. Sayfa düzeyinde miras yoluyla gelen erişim istisna olarak kalır ve öncesinde uyarı gösterilir.
- **Alternatifler:** Ayrı bir ortak defter türü. Paylaşım sırasında sayfaları taşımayı gerektireceği için reddedildi.

## ADR-0012 · Önce web, ama baştan mobile hazır
**Durum:** Kabul · 2026-11-21  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: önce web ve React Native bileşenleri maddeleri geçersizdir. **Hover'a bağlı etkileşim kullanılmaması geçerlidir** (PRD `UX1`, `UX14`).

- **Karar:**
  - Geliştirme ve test büyük ölçüde web üzerinde yapılır, ancak arayüz baştan React Native bileşenleriyle yazılır.
  - Sadece DOM'da çalışan kütüphaneler ve hover'a bağlı etkileşimler kullanılmaz.
  - Her epic sonunda iOS simülatöründe kısa bir doğrulama yapılır.
- **Sonuçlar:** Mobile geçerken arayüzü yeniden yazmak gerekmez.

## ADR-0013 · Dosya yükleme yok; embed
**Durum:** Kabul · 2026-11-21

- **Karar:**
  - Sayfalarda YouTube, Google Drive, Spotify, SoundCloud embed'leri ve link önizlemesi desteklenir.
  - Kullanıcıların dosya yüklemesine izin verilmez.
- **Sonuçlar:** Depolama maliyeti ve yükleme sırasında güvenlik taraması yükü oluşmaz. İleride kotalı dosya yükleme ücretli bir özellik olabilir.

## ADR-0014 · Kişisel kanban; görev ilerlemesi alt kırılımlardan hesaplanır
**Durum:** Kabul · 2026-11-21

- **Karar:**
  - Kanban sütunları ve görevlerin bu sütunlardaki yeri her kullanıcı için ayrıdır.
  - Görevin gerçek ilerlemesi sadece alt kırılımlardan hesaplanır.
  - Her görevin en az bir alt kırılımı olmak zorundadır; alt kırılım eklenmezse görev başlığıyla otomatik oluşturulur.
  - Birden fazla kişiye atanmış bir alt kırılımı, atananlardan biri işaretlediğinde tamamlanmış olur.
- **Sonuçlar:** Görevler hedeflere her zaman sayısal katkı verir. Bir kullanıcının panosunu düzenlemesi diğer kullanıcıları etkilemez.

## ADR-0015 · Work Session hiçbir şeyi tamamlamaz; ortak timer, kişisel log
**Durum:** Kabul · 2026-11-21

- **Karar:**
  - Work Session bağımsız bir modüldür.
  - Dilimler isteğe bağlı olarak bir nesneye bağlanır.
  - Süreler sadece istatistik olarak saklanır, hiçbir nesneyi kendiliğinden tamamlamaz.
  - Ortak oturumda timer durumunu sunucu tutar, bağlı nesneyi her katılımcı kendisi seçer.

## ADR-0016 · Kimlik doğrulama: kendi implementasyonumuz
**Durum:** Kabul · 2026-11-21

- **Karar:**
  - Şifreler argon2id ile hash'lenir.
  - Oturum token'ları opaktır ve veritabanında hash'li saklanır.
  - OAuth ile Google ve Apple girişi desteklenir.
  - Web'de cookie, mobil ve masaüstünde Bearer token kullanılır.
- **Sonuçlar:** Harici bir servise bağımlılık ve kullanıcı başı ücret oluşmaz. Bu alan güvenlik açısından kritik olduğu için yoğun şekilde test edilmelidir.
- **Alternatifler:**
  - Clerk/Auth0: maliyet ve bağımlılık nedeniyle reddedildi.
  - Keycloak/Zitadel: ayrı bir servisi işletme yükü nedeniyle reddedildi. Gerekirse yeniden değerlendirilebilir.

## ADR-0017 · Stil: NativeWind + kendi bileşen kütüphanemiz
**Durum:** Kabul · 2026-11-21  
**Geçersiz (yerine ADR-0032)** · 2026-12-12: stil ve bileşenler Slint'te kurulur. Takım renginin tema üzerinden verilmesi ilkesi yeni tasarım sistemine taşınır. Eski istemci kaldırılana kadar (T8.9.7) onun kodu için geçerli kalır.

- **Karar:**
  - Stil için Tailwind tabanlı NativeWind kullanılır.
  - Tasarım token'ları ve bileşenler `packages/ui` altında tutulur.
  - Takım renkleri tema değişkenleriyle verilir.
- **Alternatifler:** Tamagui (daha karmaşık kurulum gerektirdiği için reddedildi), StyleSheet (tema yönetimi zahmetli olduğu için reddedildi).

## ADR-0018 · Kanban sürükle-bırak: Gesture Handler + Reanimated üzerinde ince bir katman
**Durum:** Kabul · 2026-11-22 (spike T0.6.1)  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: Gesture Handler ve Reanimated katmanı geçersizdir. Taşıma kararlarının saf fonksiyonlarda olması, 250 ms uzun basma, kenarda otomatik kaydırma ve "sütuna taşı" alternatifi yeni istemcide de aranır (T8.1.5, T8.5.1).

- **Bağlam:** Kişisel kanban (PRD `G6`) hem sütun içinde sıralama hem de sütunlar arası taşıma gerektiriyor. Aynı kod web'de (react-native-web) ve iOS'ta çalışmalı; sadece DOM'da çalışan kütüphaneler yasak (ADR-0012). ARCHITECTURE §18 bunu bilinen risk olarak işaretlemişti.
- **Karar:**
  - Hazır bir kanban/sürükle-bırak kütüphanesi kullanılmaz. `react-native-gesture-handler` (3.x, hook API: `usePanGesture`) ve `react-native-reanimated` (4.x) üzerinde ince, kendi katmanımız yazılır.
  - **Karar mantığı saf fonksiyonlardadır** (`apps/client/src/lib/dnd/board.ts`): bırakma hedefi (`dropTarget`), taşıma (`moveCard`), etkisiz bırakma (`isNoOp`), gösterge konumu (`indicatorPosition`). Birim testleriyle güvence altındadır; testler rastgele 500 taşımada kartların kaybolmadığını ve sıranın korunduğunu doğrular.
  - **Etkileşim:**
    - Dokunmatikte kart 250 ms basılı tutunca kalkar; böylece sütunlar normal kaydırmayla kayar.
    - Web'de fareyle birkaç piksel sürükleyince kart kalkar.
    - Kalkan kart, sütun kaydırma alanlarına kırpılmaması için panonun kökünde bir katmanda çizilir ve UI thread'de parmağı izler.
    - Kartın konumu ve sütun dikdörtgenleri sürükleme başlarken `measureInWindow` ile ölçülür. Bırakma hedefi hem hareket sırasında hem de bırakılan son noktadan hesaplanır; ölçüm bitmeden biten hızlı sürüklemelerde bırakma işlemi ölçümü bekler.
- **Sonuçlar:**
  - Prototip (`app/dev/kanban.tsx`, sadece geliştirme modunda) web'de ve iOS simülatöründe çalıştı: sütun içi sıralama ve sütunlar arası taşıma doğru konuma düşüyor.
  - Bağımlılık: `react-native-gesture-handler` eklendi ve kök layout `GestureHandlerRootView` ile sarıldı. Native modül olduğu için dev client yeniden derlenir.
  - T2.1.5 (kanban görünümü) bu katmanı kullanır. Prototipte olmayan ve T2.1.5'te yapılacaklar:
    - sürüklerken kenara gelince sütunun ve panonun otomatik kaydırılması,
    - uzun sütunlar için sanallaştırma (virtualization) ve buna uygun ölçüm,
    - erişilebilirlik alternatifi: ekran okuyucu ve klavye için "sütuna taşı" menüsü,
    - mobilde dokunsal geri bildirim (haptics).
  - Sunucuda kart sırası için kesirli sıralama anahtarı (fractional index) T2.1.5'te kararlaştırılır.
- **Alternatifler:**
  - `react-native-reanimated-dnd`: Draggable/Droppable ve tek liste sıralaması sunuyor ama sütunlar arası sıralı bırakma (ekleme konumu) yok; kanban için sütun başına ayrı bırakma alanları ve konum hesabını yine bizim yazmamız gerekirdi.
  - `react-native-sortables`: tek konteyner içinde güçlü, ama sütunlar arası taşıma o sürümde birinci sınıf desteklenmiyordu.
  - `react-native-draggable-flatlist`: yalnızca tek dikey liste.
  - `@dnd-kit` ve benzerleri: yalnızca DOM (ADR-0012 gereği reddedildi).

## ADR-0019 · Ortak düzenleme: y-sync sunucusu yrs'te, web'de TipTap, mobilde 10tap + soket aktarımı
**Durum:** Kabul · 2026-11-22 (spike T0.6.2; ADR-0005'i uygular)  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: istemci maddeleri (web'de TipTap, mobilde 10tap, WebView ve soket aktarımı) ile "yerel editör reddedildi" maddesi geçersizdir. `/collab`, y-sync, yetki ve saklama geçerlidir; yeni editör aynı belgeyi ve protokolü kullanır.

- **Bağlam:** Defter sayfaları gerçek zamanlı ve kayıpsız ortak düzenlenecek (PRD `Y3`, ADR-0005). Mobilde editörün WebView içinde çalışması bilinen bir riskti (ARCHITECTURE §18). Spike'ta üç şey denendi: sunucu tarafında yrs ile y-sync, web'de iki tarayıcı, iOS'ta 10tap-editor.
- **Karar:**
  - **Sunucu** (`notebooks::collab`, `GET /collab/{page_id}`):
    - yrs 0.28 (`sync` özelliği) ile y-sync protokolü konuşulur: sync step 1/2, update ve awareness (canlı imleçler). Her sayfa için bellekte bir `Awareness` (Yjs belgesi) tutulur.
    - Belge ve awareness değişiklikleri gözlemcilerle o sayfanın tüm bağlantılarına yayınlanır.
    - Bağlantı kapanınca o bağlantının imleçleri silinir.
    - El sıkışma `/ws` gibi doğrulanır: bearer token, ya da web'de çerez ve izinli Origin.
    - İstemci tarafında standart `y-websocket` sağlayıcısı değişiklik yapmadan çalışır.
  - **Web:** TipTap (DOM) + `@tiptap/extension-collaboration` + `collaboration-caret`, `y-websocket` ile. Kod `CollabEditor.web.tsx` platform dosyasındadır. ADR-0012'deki "sadece DOM kütüphanesi yok" kuralının bilinçli istisnası budur: editör web'de DOM'da, mobilde WebView'da DOM'dadır; uygulamanın geri kalanı React Native bileşenleriyle kalır.
  - **Mobil:** 10tap-editor'ın "advanced setup"ı. `apps/client/editor-web/`, TenTap köprüleri ile TipTap Collaboration'ı tek bir HTML dosyasına derler (Vite + singlefile; `pnpm editor:build`). Bu dosya WebView'a `customSource` olarak verilir.
    - **Kimlik doğrulama sorunu:** WebView soketi kendisi doğrulayamaz: çerezi yoktur, Authorization başlığı gönderemez, Origin'i `null`'dır. Oturum token'ı WebView'a da girmemelidir.
    - **Çözüm: soket aktarımı.** WebView'daki y-websocket, 10tap köprüsü üzerinden çerçeveleri aktaran sahte bir soket kullanır (base64, JSON mesajlar). Gerçek `/collab` bağlantısını React Native bearer token ile açar. Her aktarılan bağlantının WebView'ın seçtiği bir kimliği vardır; eski kimliğe ait mesajlar yok sayılır. Bu, sayfa açılışta değiştiğinde eski soketin kapanışının yeni bağlantıyı düşürmesini engelliyor.
  - **10tap'in web paketi kaynaktan derlenir:** `@10play/tentap-editor/web` kendi TipTap kopyasını içinde taşıyor; Collaboration eklentisi farklı bir `@tiptap/core` görünce çöküyor (`editor.utils` undefined). Vite'ta `@10play/tentap-editor/src/webEditorUtils`'e alias verilip `@tiptap/core`, `@tiptap/pm`, `yjs` ve React tekilleştirilir. TenTap'in geçmiş (undo/redo) köprüsü kullanılmaz; geçmişi Yjs tutar.
- **Sonuçlar:**
  - Uçtan uca çalıştı: iki tarayıcı aynı sayfayı düzenledi; sonradan katılan güncel içeriği aldı; canlı imleçler göründü. iOS simülatörü ile tarayıcı arasında iki yönlü canlı düzenleme ve imleçler çalıştı.
  - Mobil editör paketi yaklaşık 1 MB (gzip ~310 KB). Üretilen `editorHtml.js` repoya girmez; derleme betiği EAS/üretim yapılarında çalıştırılmalı (E2.5 / dağıtım işi).
  - Web ↔ iOS gecikmesi simülatörde 1–2 saniyenin altında gözlemlendi; köprüde base64 ve JSON maliyeti var. Gerçek cihazda ölçülmesi E2.5'te.
  - **Spike'ta olmayan, E2.5'te yapılacaklar:**
    - sayfa yetkisi (VIEW/EDIT, salt okunur mod) ve `PermissionService`,
    - kalıcılık (`page_updates`, snapshot, sürüm geçmişi; ADR-0005),
    - odaların bellekten atılması,
    - `AccessRevoked` ile bağlantı kapatma (V10),
    - mobilde araç çubuğunun klavyeyle birlikte görünmesi (spike'ta klavye araç çubuğunu kapatıyor),
    - BP4: kopma sonrası yerel değişikliklerin gönderilmesi; y-websocket ve Yjs bunu doğal olarak yapar, kilit katmanıyla birlikte doğrulanmalı.
  - Uç nokta spike'ta sadece `COLLAB_SPIKE_ENABLED=true` iken bağlanıyordu; T2.5.2 yetki ve kalıcılığı ekleyince bayrak kaldırıldı ve uç nokta her zaman bağlanır.
- **Alternatifler:**
  - Token'ı URL'de ya da `Sec-WebSocket-Protocol` başlığında WebView'a vermek: token WebView'a ve loglara sızar; reddedildi.
  - Yjs'i React Native tarafında çalıştırıp WebView'a sadece ProseMirror adımlarını göndermek: iki taraflı ProseMirror ↔ Yjs eşlemesini yeniden yazmak gerekir; reddedildi.
  - Mobilde yerel (native) bir zengin metin editörü: TipTap şemasıyla uyum ve Yjs bağlaması yok; reddedildi.
  - Hazır y-sync sunucusu (Hocuspocus, Node): ikinci bir dil ve süreç demek, yetki ve kalıcılığın Rust tarafında olması gerekiyor (ADR-0005, ADR-0007); reddedildi.

## ADR-0020 · Masaüstü: Tauri 2 paketlenmiş web çıktısı, bearer oturum, WebSocket Rust eklentisinden
**Durum:** Kabul · 2026-11-22 (spike T0.6.3; ADR-0002'yi uygular)  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: Tauri ve WebView maddeleri geçersizdir. Bearer oturum, token'ın işletim sisteminin güvenli deposunda durması ve WebSocket'in `Authorization` başlığıyla Rust'tan açılması geçerlidir.

- **Bağlam:** Masaüstü uygulaması web çıktısını Tauri 2 ile paketleyecek (ADR-0002). Web istemcisi oturumu `HttpOnly; Secure; SameSite=Lax` bir çerezle, `/ws` el sıkışmasını da çerez ve izinli Origin ile doğruluyor. Paketlenmiş uygulama kendi origin'inden çalıştığı için bu yaklaşımın masaüstünde çalışıp çalışmadığı belirsizdi.
- **Ölçüm** (`apps/desktop`, macOS, Tauri 2.12, WKWebView; `app/dev/desktop.tsx` tanılama ekranı sonuçları stdout'a raporlar):
  - Uygulama macOS'ta açılıyor; sayfa `tauri://localhost/...` origin'inden yükleniyor.
  - Sunucu CORS listesi `tauri://localhost`'u kabul etmediği için tüm istekler engellendi ve uygulama "Bağlantı yok" ekranında kaldı. Bu yüzden #97 açıldı.
  - API ve uygulama aynı sitedeyken (`http://localhost:8080`) çerez de bearer da çalıştı: WebKit `tauri://localhost` ile `http://localhost`'u aynı site sayıyor.
  - **Üretimdeki gibi farklı sitede** (API `http://127.0.0.1:8080`):
    - çerez modu: kayıt 201, `/me` **401**, `/ws` **reddedildi** (çerez siteler arası isteklerde gönderilmiyor),
    - bearer modu: `/me` **200**,
    - WebView'ın kendi WebSocket'i Authorization header gönderemediği için reddedildi,
    - Tauri'nin WebSocket eklentisi (Rust, `tauri-plugin-websocket`) header ile bağlandı ve `hello` aldı.
- **Karar:**
  - Masaüstü, web çıktısını **paketler** (uzaktaki web adresini yüklemez) ve oturumu **bearer token** ile taşır. ARCHITECTURE §15'teki "mobil ve masaüstü: Authorization: Bearer" kuralı ölçümle doğrulandı. Çerez yaklaşımı masaüstünde kullanılmaz.
  - `/ws` ve `/collab` bağlantıları masaüstünde `tauri-plugin-websocket` ile Rust tarafından açılır. Bağlantı katmanındaki `SocketFactory` soyutlamasına bir Tauri uyarlaması yazılır.
  - Token işletim sisteminin güvenli deposunda saklanır (macOS Keychain, Windows Credential Manager, Linux Secret Service); E4.1'de bir Tauri komutuyla yapılır.
  - Sunucu Tauri origin'lerini (`tauri://localhost`, `http(s)://tauri.localhost`) CORS'ta kabul eder (#97). Bearer istekleri çerez taşımadığı için bu origin'lerin çerezli istek yetkisi kazanması risk oluşturmaz.
- **Sonuçlar:**
  - İstemcide oturum taşıma seçimi üç platforma çıkar: web için çerez, iOS/Android için bearer (secure-store), masaüstü için bearer (Keychain) ve Rust WebSocket. Tauri ortamı `__TAURI_INTERNALS__` ile algılanır.
  - Debug `.app` yaklaşık 38 MB; release boyutu ve imzalama/notarization E4.1'de.
  - Spike iskeleti `apps/desktop` (Tauri 2 kabuğu, ikonlar, WebSocket izni) E4.1'in başlangıç noktasıdır. `spike_report` komutu ve `/dev/desktop` tanılama ekranı yalnızca geliştirme içindir ve E4.1'de kaldırılır.
- **Alternatifler:**
  - Tauri penceresinde uzaktaki web uygulamasını yüklemek: çerezler birinci taraf olur ve istemci değişmez. Ama Tauri IPC'si uzak içeriğe açılır ve sürüm masaüstü yayınından kopar; güvenlik nedeniyle reddedildi.
  - Çerezi `SameSite=None` yapmak: WebKit'in üçüncü taraf çerez engeli (ITP) yine engeller; web'in CSRF korumasını da zayıflatır. Reddedildi.
  - Token'ı WebSocket URL'sinde ya da `Sec-WebSocket-Protocol` başlığında göndermek: token loglara sızabilir; Rust eklentisi header gönderebildiği için gerek yok. Reddedildi.
  - Electron: ADR-0002'de reddedildi; spike bu kararı değiştirecek bir sorun göstermedi.

## ADR-0021 · Barındırma: Türkiye'de tek VDS, tek ortam, ortak edge proxy, merge'de otomatik deploy
**Durum:** Kabul · 2026-11-22 (sahibin onayıyla; ARCHITECTURE §17'deki ayrı "staging/beta" ortamının yerine geçer)

- **Bağlam:**
  - E0.7 için bir sunucu ve alan adı gerekiyordu.
  - Sahip Türkiye'de bir VDS aldı (4 çekirdek, 6 GB, 50 GB SSD, Debian 13) ve `routune.dev` alan adını Cloudflare'den kaydetti. Uygulamanın adı **routune**.
  - Sahip aynı sunucuda başka Docker servislerini (ör. n8n) de çalıştırmak istiyor.
  - Gerçek kullanıcı gelene kadar ayrı bir staging ortamına gerek görmüyor: canlı ortam şimdilik staging işlevi görecek.
- **Karar:**
  - **Tek ortam:** `main`'e giren her değişiklik canlıya deploy edilir (`.github/workflows/deploy.yml`). Dallar `main`'e girmeden hiçbir şey canlıya çıkmaz.
  - **Modüler sunucu:**
    - `/opt/edge` (`infra/edge`): 80/443'ü dinleyen tek container olan ortak Caddy. TLS'i (Let's Encrypt) o sağlar ve `sites/*.caddy` dosyalarını okur.
    - Her uygulama ayrı bir Compose klasöründe çalışır (`/opt/routune` = `infra/production`, ileride `/opt/n8n`…). Dış `edge` Docker ağına benzersiz bir adla bağlanır ve kendi veritabanını kendi iç ağında tutar.
  - **Deploy:**
    - İmajlar GitHub Actions'ta derlenir ve SSH ile `deploy` kullanıcısına kopyalanır. Registry kullanılmaz.
    - Sunucuda `deploy.sh` imajları yükler, `current` olarak etiketler, servisleri `--wait` ile başlatır, `/health` kontrolü yapar ve son 3 sürümü geri alma için saklar.
    - Sırlar sunucudaki `/opt/routune/.env` dosyasında durur. Deploy anahtarı ve host bilgisi GitHub secrets'tadır.
  - **Sunucu güvenliği** (`infra/server/bootstrap.sh`): sadece anahtarla SSH, ufw (22/80/443), fail2ban, otomatik güvenlik güncellemeleri.
  - DNS Cloudflare'de, kayıtlar **DNS only**. Cloudflare proxy'si kullanılmaz; TLS ve WebSocket doğrudan Caddy'de sonlanır.
- **Sonuçlar:**
  - Veri Türkiye'de kalır. Sunucu tarafında KVKK yurt dışı aktarım sorunu doğmaz. Yedeklerin nereye alınacağı (T0.7.3) bu açıdan ayrıca değerlendirilir.
  - Canlıda geliştirme yapıldığı için migration'lar geriye uyumlu yazılır (genişlet → taşı → daralt). Geri alma imaj etiketiyle yapılır, migration geri alınmaz.
  - Gerçek bir e-posta sağlayıcısı (aday: Resend) bağlanana kadar sunucu `APP_ENV=staging` ve `EMAIL_DRIVER=log` ile çalışır.
  - Gerçek kullanıcılar gelince ayrı bir staging ortamı, aynı yapıya ikinci bir uygulama klasörü olarak eklenebilir (`/opt/routune-staging`, başka alt alan adları).
  - Paylaşılan sunucuda kaynaklar ortak. Başka servisler routune'u etkilememeli; gerekirse Compose'ta bellek sınırı verilir.
- **Alternatifler:**
  - Ayrı staging ve production: şimdilik gereksiz maliyet ve bakım. Gerçek kullanıcılarla birlikte yeniden değerlendirilecek.
  - Dokploy veya Coolify gibi bir panel: n8n kurulumu kolaylaşır, ama panel 0,5–1 GB bellek kullanır ve deploy mantığı repodan panele taşınır. Reddedildi; ileride görsel izleme için hafif bir araç (Portainer) eklenebilir.
  - Container registry (GHCR) ile pull: paket görünürlüğü ve sunucuya ek bir token gerekir. SSH ile imaj aktarımı tek sunucu için daha sade.
  - Cloudflare proxy'si (turuncu bulut): DDoS koruması sağlar, ama TLS modu, WebSocket ve gerçek istemci IP'si için ek ayar gerekir. Gerekirse ileride açılır.
  - Hetzner gibi AB merkezli sağlayıcılar: daha ucuz, ama KVKK yurt dışı aktarım yükü getiriyor.

## ADR-0022 · İşlemsel e-posta: Resend
**Durum:** Kabul · 2026-11-22 (sahibin seçimi; ARCHITECTURE §14'teki açık kararı kapatır)

- **Bağlam:** Doğrulama ve şifre sıfırlama e-postaları şimdiye kadar sadece loga yazılıyordu (`EMAIL_DRIVER=log`). Canlı ortamda (ADR-0021) gerçek gönderim gerekiyor. Sahip Resend'i seçti; kendi mail sunucusunu kurmak da ileride düşünülebilir.
- **Karar:**
  - `kernel::email::ResendEmailSender`, Resend HTTP API'sine (`POST https://api.resend.com/emails`, Bearer anahtar) düz metin e-posta gönderir. Modüller sağlayıcıyı bilmez; `EmailSender` arayüzü değişmez.
  - Yapılandırma: `EMAIL_DRIVER=resend`, `RESEND_API_KEY` (sır, sunucudaki `.env`), `EMAIL_FROM` (ör. `Routune <noreply@routune.dev>`). Eksikse sunucu açılmaz. `resend` sürücüsü `production`'da izinlidir.
  - Gönderici alan adı `routune.dev`, Resend'de doğrulanır (Cloudflare'de SPF/DKIM kayıtları).
  - Kişisel veri: anahtar, alıcı ve gövde loglara ve hata mesajlarına girmez. Hata sadece HTTP durum kodunu ya da bağlantı hatasının türünü taşır.
  - HTTP istemcisi `reqwest` 0.13 (rustls); sentry zaten aynı sürümü kullandığı için ek bir TLS yığını gelmez.
- **Sonuçlar:**
  - Resend kayıtları KVKK açısından yurt dışına aktarım sayılır (alıcı adresi ve e-posta içeriği ABD'deki sağlayıcıya gider). Gerçek kullanıcılar gelmeden önce aydınlatma metninde belirtilmeli; gerekirse AB bölgesi ya da Türkiye'de bir sağlayıcı seçilebilir. Sürücü arayüzü sayesinde sağlayıcı değişikliği tek bir dosyada kalır.
  - Gönderim şimdilik istek içinde, senkron yapılır (mevcut davranış). Sağlayıcı yavaşlarsa veya hata verirse, ileride gönderim `jobs` kuyruğuna taşınıp yeniden denenebilir.
- **Alternatifler:**
  - SMTP (`lettre`) ile kendi sunucumuz ya da başka bir sağlayıcı: alan adı itibarı, IP ısındırma ve spam yönetimi gerektirir. Erken aşamada gereksiz yük.
  - Postmark, SES, Mailgun: benzer yetenekler; sahip Resend'i tercih etti.

## ADR-0023 · Dağıtım ve güncellemeler: mağazasız beta, masaüstünde otomatik güncelleme, mobilde OTA
**Durum:** Kabul · 2026-11-22 (sahibin onayıyla; ROADMAP F4'teki E4.1 ve E4.2'nin bir kısmını öne çeker, T4.2.5'teki EAS Build'in yerine geçer). ADR-0026 (2026-12-04): iOS paketleri yalnız deneme amaçlıdır; mağaza yayını ve TestFlight değerlendirmesi kalktı.  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: mobil OTA, Linux paketleri, Tauri güncelleyicisi ve dağıtılan iOS paketleri maddeleri geçersizdir. Mağazasız dağıtım, kendi CI'ımız, imzası doğrulanan masaüstü güncellemesi, mevcut imza anahtarları ve en düşük sürüm kontrolü geçerlidir.

- **Bağlam:**
  - Sahip uygulamayı mağazalara yüklemeden, kurulum paketleriyle arkadaşlarına dağıtmak istiyor.
  - Ücretli Apple Developer hesabı yok ve şimdilik alınmayacak.
  - Güncellemelerin olabildiğince tek merkezden yönetilmesi isteniyor: web zaten her merge'de güncelleniyor (ADR-0021), masaüstü Discord gibi kendini güncellemeli.
- **Karar:**
  - **Masaüstü:**
    - Tauri paketleri (`.dmg`, `.exe`, AppImage) GitHub Actions'ta üretilip GitHub Releases'a yüklenir (T4.1.3).
    - Uygulama `tauri-plugin-updater` ile açılışta güncelleme kontrolü yapar, imzalı paketi indirir, kurar ve yeniden başlar (T4.1.4). Güncelleme imza anahtarı Tauri'nin kendi anahtarıdır (GitHub secret); Apple ya da Windows sertifikası gerekmez.
    - Paketler imzasızdır; ilk kurulumdaki işletim sistemi uyarısı beta notlarında anlatılır.
  - **Mobil paketler:** EAS Build yerine kendi CI'ımız kullanılır (T4.2.5).
    - Android: kalıcı bir anahtarla imzalı APK. Yeni sürümler eskisinin üstüne kurulabilir.
    - iOS: simülatör `.app` zip'i ve imzasız `.ipa`. Kullanıcı imzasız IPA'yı Sideloadly/AltStore ile kendi ücretsiz Apple ID'siyle imzalar; bu imza 7 günde bir yenilenir.
  - **Mobil OTA:** JS ve arayüz güncellemeleri `expo-updates` ile kurulu uygulamaya uzaktan gelir. Güncellemeler kendi sunucumuzdan (Expo Updates protokolü) ve deploy hattından yayınlanır (T4.2.6). Native değişiklikler runtime sürümünü artırır ve yeni paket gerektirir.
  - **Minimum sürüm:** Sunucu platform başına desteklenen en düşük istemci sürümünü bildirir; eski uygulamalar yeni sürümü indirme ekranı gösterir (T4.2.7).
  - **Masaüstünde oturum:** ADR-0020'deki bearer token ve Rust WebSocket kararı T4.1.1'de uygulanır. Token işletim sisteminin güvenli deposunda tutulur (`keyring` crate'i).
- **Sonuçlar:**
  - Kullanıcılar çoğu güncellemeyi yeniden kurulum yapmadan alır. Yeni APK/IPA sadece native değişikliklerde gerekir.
  - Kendi OTA sunucumuz bir uç nokta ve deploy adımı daha demek; karşılığında üçüncü taraf hesabı gerekmez ve veri bizde kalır.
  - İmzasız iOS dağıtımı geniş kitleye uygun değildir; geniş bir beta ya da mağaza aşamasında Apple Developer Program (TestFlight) yeniden değerlendirilir.
  - Mağazaya ilk yüklemeden önce bundle id'ler (`app.secondbrain.*`) gözden geçirilmeli; mağazaya çıktıktan sonra değiştirilemezler.
- **Alternatifler:**
  - EAS Build ve EAS Update: kurulumu hızlı, ama Expo hesabı ve üçüncü taraf hizmeti gerektirir. Kendi CI ve sunucumuz tercih edildi; gerekirse geçiş kolaydır.
  - TestFlight ve notarization: ücretli Apple hesabı gerektirir; şimdilik reddedildi.
  - Masaüstünde uzak web adresini yüklemek (her zaman güncel): ADR-0020'de güvenlik nedeniyle reddedildi.

## ADR-0024 · Web öncelikli geliştirme; platform paketleri ve native özellikler en sona
**Durum:** Kısmen geçersiz · 2026-11-22 (sahibin onayıyla; ADR-0023'ün altyapısını korur, sürüm çıkarma zamanlamasını değiştirir). ADR-0026 (2026-12-04): masaüstü bildirimleri (T4.1.2) en sondan çıktı; ADR-0026'daki işler için yeni native kod ve paket serbest; iOS ile ilgili maddeler geçersiz. Web öncelikli geliştirme ve diğer `zamanlama:en-son` işleri geçerli.  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: web öncelikli geliştirme ve doğrulama maddeleri de geçersizdir. Ücretli Apple hesabı isteyen iş yapılmaması, push'un yalnız Android'de FCM ile olması, Android'de Apple ile giriş sunulmaması, beta geri bildirimlerinin GitHub'dan toplanması ve `zamanlama:en-son` etiketi geçerlidir.

- **Bağlam:**
  - Uygulama tüm fazlar bitince arkadaşlara beta olarak gönderilecek. O zamana kadar ihtiyaç, işlevleri çalışan bir uygulama.
  - Her platformda ayrı kontrol ve ara sürüm çıkarmak iş yükünü ve maliyeti artırıyor.
  - Ücretli Apple Developer hesabı yok ve alınmayacak (ADR-0023).
- **Karar:**
  - Geliştirme ve doğrulama web'de yapılır. `main`'e düzenli merge edilir; sahip küçük kontrolleri https://app.routune.dev üzerinden yapar.
  - Masaüstü (`desktop-v*`) ve mobil (`mobile-v*`) paketleri tüm fazlar bitene kadar çıkarılmaz. İlk beta paketleri en sonda üretilir. ADR-0023'teki CI, otomatik güncelleme, OTA ve minimum sürüm altyapısı olduğu gibi kalır.
  - Platform kontrolü (iOS simülatörü, Android, masaüstü) sadece kritik ve platforma özgü davranışlarda yapılır; epic kapanışındaki kontrol web'dedir.
  - Native özellikler ve platform işleri en sona bırakılır ve board'da `zamanlama:en-son` etiketiyle işaretlenir: masaüstü bildirimleri (T4.1.2), mobil uyumluluk turu (T4.2.1), mobil editör (T4.2.2), Android push (T4.2.3), Android'de Google ile giriş (T0.4.11), uygulama içi geri bildirim (T4.3.4).
  - Ücretli Apple Developer hesabı gerektiren hiçbir iş yapılmaz (ör. iOS push, TestFlight). iOS imzasız IPA ile desteklenmeye devam eder.
  - Mobil push sadece Android'de, Firebase Cloud Messaging ile yapılır; ayrıntılı karar T4.2.3'te ayrı bir ADR olarak yazılır.
  - Android'de Apple ile giriş sunulmaz; Android'deki seçenekler e-posta + şifre ve Google'dır.
  - Beta geri bildirimleri şimdilik GitHub issue'larıyla toplanır.
- **Sonuçlar:**
  - İş yükü ve CI maliyeti düşer; geri bildirim döngüsü web üzerinden hızlanır.
  - Platforma özgü hatalar geç fark edilebilir. Bunu azaltmak için kritik native davranışlar yine kontrol edilir ve beta öncesine bir uyumluluk turu (T4.2.1) konur.
  - React Native bileşen kuralı (ADR-0012) sürdüğü için arayüz kodu platformlara taşınabilir kalır.
- **Alternatifler:**
  - Her epic sonunda iOS simülatöründe kontrol ve düzenli ara sürümler: zaman ve maliyet nedeniyle şimdilik reddedildi.

## ADR-0025 · Ek modüller sunucuda paket başına bir crate'te, takip motorunun üstünde
**Durum:** Kabul · 2026-12-03 (T6.2.1; ARCHITECTURE §13'ü uygular, mevcut bir kararı değiştirmez)

- **Bağlam:**
  - ARCHITECTURE §13 modüllerin manifest ve rotalarla çekirdeğe bağlandığını söylüyor, ama sunucuda nerede duracaklarını söylemiyor.
  - PRD T4'e göre ek modüller takip motorunun özelleşmiş halleri. PRD M2'deki ilk paket bütçe ve abonelik takibi.
- **Karar:**
  - Her modül paketi kendi crate'inde durur. İlki `finance`: bütçe (T6.2.1) ve abonelik (T6.2.2).
  - Modül crate'i manifestini ve rotalarını dışa verir. `app` manifesti `items::ModuleRegistry`'ye ekler, rotaları `items::modules::gate` arkasına takar.
  - Modül nesneleri `module:<anahtar>` türünde birer nesnedir. Sayısal kısmı `tracking` taşır (kayıtlar, dönem, kalan miktar). Modül crate'i, gerekmedikçe kendi tablosunu açmaz; servis arayüzleriyle çalışır (ADR-0007).
  - Bütçe kategorisi TL birimli, aylık, toplamalı ve "sınırın altında kalmalı" yönünde bir takiptir. Harcama kayıtları takip uçlarından girilir.
- **Sonuçlar:**
  - Yeni paket yeni bir crate demektir: ARCHITECTURE §3 listesi ve `workspace_layout` testi güncellenir.
  - Kayıt, dönem ve "sınırı aştı" hesabı tek yerde kalır. Bütçe, "Takipler" ekranındaki genel takiplerle aynı motoru kullanır.
- **Alternatifler:**
  - Modülleri `tracking` crate'inin içine koymak: hatırlatma ve abonelik gibi işler `tracking`'e yeni bağımlılıklar getirirdi; reddedildi.
  - Her modül için ayrı tablolar ve hesaplar: takip motorunu tekrarlardı; reddedildi.

## ADR-0026 · iOS'a çıkış yok, imzasız paketler; bazı en-son ve sürüm işleri öne alındı
**Durum:** Kabul · 2026-12-04 (sahip kararı; ADR-0024'ü kısmen geçersiz kılar, ADR-0023'ü daraltır)  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: "iOS'a özgü iş yapılmaz" maddesi ile web'e dayanan maddeler (iOS kullanıcılarının web'i kullanması, web öncelikli geliştirme) geçersizdir: iOS dağıtılmaz, ama derlemeye ve dağıtıma hazır tutulur. Mağazasız ve imzasız dağıtım geçerlidir.

- **Bağlam:**
  - Sahip iOS'ta yayın yapmamaya ve mağazalara çıkmamaya karar verdi.
  - Bazı işler beta için yeterince değerli bulundu ve "en son" ile "sürüm" sütunlarından öne alındı.
- **Karar:**
  - **iOS:** iOS platformuna çıkış iptal. App Store yayını askıda, Play Store yayını yok. iOS için yalnız imzasız `.ipa` ve simülatör zip'i deneme amaçlı üretilmeye devam eder; iOS'a özgü iş yapılmaz.
  - **İmza:** Kod imzalama (Apple notarization, Windows imzası, T7.4.1) yapılmaz. Masaüstü paketleri imzasız çıkar. Tauri güncelleme imzası (ADR-0023) ve Android APK anahtarı aynen sürer.
  - **Öne alınan işler** (bu sırayla):
    1. T7.3.3 · Şablon galerisi altyapısı (ödeme ve herkese açık yayımlama yok).
    2. T7.2.3 · Uygulama içi takvimin C1'e göre gözden geçirilmesi (dış entegrasyon yok).
    3. T4.1.2 · Masaüstü bildirimleri.
    4. T7.3.1 · Wrapped: haftalık, aylık ve yıllık (OZ2–OZ6).
    5. T7.3.2 · Widget'lar: Android ana ekran widget'ı ve macOS menü çubuğu (iOS yok).
    6. T7.4.3 · Masaüstü otomatik güncellemenin imzasız paketlerle uçtan uca denenmesi.
  - Bu işler için yeni native kod, paket, izin ve SDK eklenebilir. Bitince yeni `desktop-v*` ve `mobile-v*` paketleri çıkarılır.
  - Diğer `zamanlama:en-son` ve `zamanlama:sürüm` işleri yerinde kalır. Web öncelikli geliştirme (ADR-0024) sürer.
- **Sonuçlar:**
  - iOS kullanıcıları web uygulamasını kullanır; imzasız IPA yalnız deneme içindir.
  - İmzasız masaüstü paketlerinde Gatekeeper ve SmartScreen uyarıları kalıcıdır; kurulum notlarında anlatılır.
  - Native değişiklikler (bildirim eklentisi, tray, Android widget) kurulu uygulamalara OTA ile gitmez; yeni paket gerekir.
- **Alternatifler:**
  - Apple Developer Program ile TestFlight ve notarization: maliyet ve iOS'tan vazgeçilmesi nedeniyle reddedildi.

## ADR-0027 · Uygulama geneli etiket filtresi istemcide, görünür nesne kimlikleriyle
**Durum:** Kabul · 2026-12-04 (sahip kararı: PRD E5–E8)

- **Bağlam:**
  - Sahip, etiketlerin uygulamanın tepesinde bir şeritte durmasını ve seçilince görevler, rutinler, hedefler, takipler, defterler, Bugün ve takvimin birlikte süzülmesini istedi (E5, E6).
  - Etiketler `items` crate'inde. Diğer modüller `item_tags` tablosuna SQL ile erişemez (ADR-0007). Her modülün liste ucuna etiket filtresi eklemek, her birine `ItemsService` üzerinden ayrı bir sorgu ve ayrı testler demekti.
  - Modül yanıtlarının hepsi nesneyi (`item.id`) ya da kimliğini (`task_id`) taşıyor.
- **Karar:**
  - `items` crate'i tek bir uç sunar: `GET /tags/item-ids?tag_ids=…`. Çağıranın görebildiği, seçili etiketlerden en az birini taşıyan aktif nesnelerin kimliklerini döner. Etiketler de çağıranın görebildikleriyle sınırlıdır (E2, E3). Mevcut filtre sorgusu yeniden kullanılır.
  - İstemcide seçim uygulama geneli bir durumda tutulur ve cihazda saklanır (E7). Her ekran kendi listesini bu kimlik kümesiyle süzer. Bu yalnız bir arayüz tercihidir; veri önbelleği değildir (ADR-0003'e aykırı değil).
  - Kimlik kümesi `item.changed` olaylarında ve etiket takma/çıkarmada tazelenir.
- **Sonuçlar:**
  - Yeni bir modül ekranı etiket filtresine tek bir kancayla katılır; sunucuda modül uçları değişmez.
  - Kimlik listesi büyüyebilir; uç bir üst sınır uygular. Sınır aşılırsa istemci filtreyi uygular ama kullanıcıyı uyarır.
- **Alternatifler:**
  - Her modül ucuna `tag_ids` parametresi: sunucuda süzme daha az veri taşır, ama yedi uç ve yedi test kümesi ister, her yeni modülde tekrarlanır; reddedildi.
  - Tamamen istemcide, her nesnenin etiketlerini ayrı ayrı çekmek: istek sayısı nesne sayısıyla büyür; reddedildi.


## ADR-0028 · Arayüz sadeleştirme: kabukta detay modalı, tek ikon ailesi, geniş/dar kırılımı, tasarım skill'leri
**Durum:** Kabul · 2026-12-04 (sahip kararı: PRD `UX1`–`UX7`, `E5`, `E5a`, `E6`, `G7`, `Y6`, `W7`; epic E7.6)  
**Kısmen geçersiz (yerine ADR-0031)** · 2026-12-11: "Tek ikon ailesi: Ionicons" maddesi ve detay modalının geniş ekranda ortalanmış panel olması geçersizdir; anlam sözlüğü, adresle açılan kabuk modalı ve diğer maddeler geçerlidir.  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: React Native'e, rota adreslerine ve Reanimated'e bağlı uygulama ayrıntıları geçersizdir. Detayın açıldığı ekranın üstünde kalması, anlam sözlüğü, kırılımlar ve hareketi azaltma geçerlidir.

- **Bağlam:**
  - Sahip arayüzü çok metin ağırlıklı buldu: düğmeler metinli, kural uyarıları sürekli görünüyor, nesne detayları ayrı sayfada açılıyor ve yerleşim geniş ekranı verimli kullanmıyor.
  - İstemci kabuğu (`app/(app)/_layout.tsx`) bir `Slot`; detaylar `/tasks/[id]`, `/routines/[id]`, `/goals/[id]`, `/trackers/[id]`, `/items/[id]` gibi kardeş rotalar. Detaya gidince arkadaki ekran kayboluyor.
  - Detaylar bildirim, arama, Bugün ve takvim gibi farklı ekranlardan da açılıyor. Modal, açıldığı ekranın üstünde durmalı (`UX3`).
  - İstemcide `@expo/vector-icons` içinden Ionicons zaten birkaç yerde kullanılıyor; `react-native-reanimated` kurulu.
  - Sahip tasarım için iki skill verdi: Impeccable (genel tasarım ilkeleri ve denetim) ve transitions.dev (geçiş animasyonları).
- **Karar:**
  - **Detay modalı kabukta:** Kabukta tek bir detay modalı bulunur. Açık nesne adreste bir arama parametresiyle taşınır (ör. `?detail=task:<id>`); parametre değişince modal açılır, kaldırılınca kapanır. Böylece modal hangi ekrandan açıldıysa onun üstünde durur, adres paylaşılabilir, tarayıcının geri tuşu modalı kapatır. Eski `/tasks/[id]` gibi adresler modülün ekranına bu parametreyle yönlenir; mevcut bağlantılar (bildirimler, e-postalar, masaüstü bağlantıları) bozulmaz. Detay bileşenleri ekran değil, modal içeriği olarak yazılır. Geniş ekranda ortalanmış geniş panel, dar ekranda tam ekran pencere (`UX4`).
  - **Tek ikon ailesi:** Ionicons. Anlam sözlüğü (`ekle → add`, `sil → trash-outline`, `ayarlar → settings-outline`, `üyeler → people-outline`…) `src/lib/icons.ts` içinde tek yerdedir; ekranlar ikon adını değil anlamı kullanır. `packages/ui`'deki `IconButton` erişilebilirlik etiketini zorunlu tutar (`UX1`, ADR-0012). Yeni ikon paketi eklenmez.
  - **Kırılım:** Mevcut `useBreakpoint` kullanılır. Üst çubuk ve geniş detay paneli kenar çubuğunun göründüğü `md` (768 px) ve üzerindedir. Defterlerin iç sol menüsü (`Y6`) ve oturum widget'ları (`W7`) için üç sütun sığmalı; bunlar `lg` (1024 px) ve üzerindedir. Altında bugünkü dar ekran gezinmesi korunur.
  - **Hareket:** transitions.dev tarifleri web CSS'idir; arayüz React Native'de yazıldığı için (ADR-0012) tariflerin süre ve eğrileri `packages/ui`'de hareket belirteçlerine çevrilir ve Reanimated ile uygulanır. Sistemin "hareketi azalt" ayarında geçişler kapanır (`UX7`).
  - **Tasarım skill'leri:** Proje kapsamında `.claude/skills/` altında kuruludur: `impeccable` (sahibin onayıyla tam kurulum: kapalı kaynaklı, sha256 doğrulamalı motor `~/.impeccable/bin` altına iner; hook'ları git'e girmeyen `.claude/settings.local.json`'dadır) ve transitions.dev'den yalnız ağ çağrısı yapmayan `transitions-dev` ile `transitions-polish`. `transitions-agent`, `refine-live` ve `transitions-ui-generation` ağa çıktığı için kurulmadı. Sürümler `skills-lock.json`'da sabittir. Her UI görevi Impeccable ilkeleriyle gözden geçirilir; E7.6'nın son görevinde tam denetim yapılır.
- **Sonuçlar:**
  - Detay ekranları modal içeriğine dönüşür; detayın kendi rotası yalnız yönlendirme olarak kalır.
  - Yeni bir modül nesnesi detayı, sözlüğe bir tür ekleyerek modala katılır.
  - Impeccable motoru kapalı kaynaktır; okunamaz. Güncellemesi bilinçli yapılır (`npx impeccable install --force`) ve yeni motor yine manifestteki özetle doğrulanır.
- **Alternatifler:**
  - Modül başına expo-router yığını ve `transparentModal` detay rotası: adresle gelindiğinde liste arkada açılır, ama bildirim, arama veya Bugün'den açılan detay kullanıcıyı modülün ekranına taşır; modal açıldığı ekranın üstünde kalmaz. Ayrıca beş modülün dosya yapısını değiştirir; reddedildi.
  - Adresi değiştirmeyen, yalnız durumda tutulan modal: paylaşılabilir bağlantı ve geri tuşu kaybolur (`UX3`); reddedildi.
  - Lucide gibi ikinci bir ikon paketi: yeni paket ve mobilde yeni native sürüm demek; Ionicons gereken metaforları karşılıyor; reddedildi.

## ADR-0029 · Sahiplik merkezli paylaşım: hedef yoluyla üyelik, sayfa üyeliği, sahiplik devri, role göre miras erişim
**Durum:** Kabul · 2026-12-06 (sahip kararı: PRD `N5`, `D8`–`D10`, `R14`, `Y7`, `Y8`, `V2`, `V3`; epic E7.7)

- **Bağlam:**
  - Beta denemesinde paylaşılan bir görevi kendi hedefine bağlamak "kaydedilemedi" ile bitti; hedefe eklenen kişi bağlı nesneleri göremedi; nota eklenen kişi sayfayı ancak bütün defterle görebildi.
  - Hedef üyelerini bağlı nesnelere yaymak ile başkasının nesnesini hedefe bağlamak birlikte, üçüncü bir kişinin nesnesini sahibinin rızası olmadan başkalarına açabiliyordu.
- **Karar:**
  - **İlke:** Bir nesneyi başkalarına yalnız sahibi açabilir. Bağlama ve taşıma, sahip olmayan için hiçbir zaman yeni erişim açmaz.
  - **Hedefe bağlama (`D8`):** K1 (hedef ve nesne aynı sahibin), K2 (nesnenin üyeleri = hedefin üyeleri, yeni erişim yok), K3 (sahip veya sorumlunun paylaşılmamış kendi nesnesi). Kontrol `PermissionService`'tedir.
  - **Üyeliğin kaynağı:** Üyelik satırı kaynağını taşır: doğrudan veya `via_goal(goal_id)`. Aynı kişi iki kaynaktan da üye olabilir; erişim kaynaklardan biri varken sürer. Hedeften çıkma veya bağın kalkması yalnız o hedefin kaynağını siler (`D9`). Hedef yoluyla gelen üyelik hedefte kalındıkça elle silinemez.
  - **Bekleyen erişim (`D10`):** K2 ile bağlı, sahibi başkası olan nesneye hedefin yeni üyesi eklenemiyorsa nesnenin sahibine istek gider; istek bekleyen kişiye nesne V9 gereği gösterilmez, hedefin yalnız toplam yüzdesi gösterilir.
  - **Sayfa üyeliği ve yerleşim (`Y7`, `Y8`):** Sayfanın kendi üyeleri olur (V2'ye eklenir). Sahip olmayanın defterindeki yeri kişisel bir yerleşimdir (kullanıcı, sayfa, defter); erişim hesabına girmez. Sahibin taşıması erişimi değiştirir ve V7/V8 akışından geçer.
  - **Role göre miras (`V3`):** Bağlantı yoluyla gelen sayfa yetkisi nesnedeki rolü izler: sahip ve sorumlu düzenler, izleyici görüntüler. Gerçek zamanlı kanal da salt okunur bağlanır.
  - **Rutin–takip bağı (`R14`):** Yalnız aynı sahip ve aynı üyelerle kurulur; üye değişiklikleri iki yana yansıtılır. Kayıt, rutin modülünün outbox olayıyla takip modülünde idempotent yazılır (ADR-0007).
  - **Sahiplik devri (`N5`):** Doğrudan, onaysız; yalnız mevcut üyeye. Eski sahip sorumlu olur. Erişim yeniden hesaplanır (V8).
- **Sonuçlar:**
  - `access` crate'inde üyelik kaynağı ve yeni koşullar proptest ile güvenceye alınır; V1–V13 testleri genişler.
  - Migration'lar geriye uyumlu: mevcut üyelikler "doğrudan" kaynaklı sayılır.
- **Alternatifler:**
  - Başkasının nesnesini bağlayan kişinin hedefine nesne sahibini otomatik izleyici eklemek: ters yönde (hedef üyelerinin nesneye yayılması) sahibin rızası olmadan erişim açıyordu; reddedildi.
  - Paylaşılan sayfaları ayrı bir "Benimle paylaşılanlar" bölümünde göstermek: sahip, notun kullanıcının kendi defter yapısında durmasını istedi; reddedildi.

## ADR-0030 · İstemci Expo/React Native'de kalır; GPUI'ye geçiş rafa kalktı
**Durum:** Kabul · 2026-12-06 (sahip kararı)  
**Geçersiz (yerine ADR-0032)** · 2026-12-12: istemci Expo/React Native'de kalmaz. GPUI'nin mobilde olmaması gerekçesi geçerliliğini korur; seçilen araç GPUI değil Slint'tir.

- **Bağlam:** Sahip, istemcinin tamamen Rust'a (GPUI) taşınmasını ve tek dille web, mobil ve masaüstüne çıkılmasını sordu. Araştırma (2026-12): GPUI yalnız masaüstünde olgun (crates.io 0.2.x); web desteği deneysel, mobil desteği yok, ekran okuyucu desteği yayımlanmış sürümde yok. Discord masaüstünü GPUI ile yeniden yazıyor, mobilde native arayüz kullanıyor. Ortak zengin metin editörü Rust'ta hazır değil.
- **Karar:** İstemci tek Expo/React Native kod tabanında kalır (web, mobil; masaüstünde Tauri). Ürün bittikten sonra masaüstü için kısa bir GPUI denemesi değerlendirilebilir; web ve mobil kararı en erken 2027 ortasında yeniden açılır.
- **Sonuçlar:** Geri bildirim işleri (E7.7) tek kod tabanında yapılır, web'de doğrulanır ve OTA ile kurulu uygulamalara gider.

## ADR-0031 · Tasarım dili 1.0: belirteçler, gömülü yazı tipleri, react-native-svg simgeleri, sağ detay paneli
**Durum:** Kabul · 2026-12-11 (sahip kararı: PRD `UX1`, `UX3`, `UX6`, `UX8`, `UX14`, `UX15`, `G3a`, `H7`; epic E7.8). ADR-0028'in ikon ve detay paneli maddelerinin yerini alır.  
**Kısmen geçersiz (yerine ADR-0032)** · 2026-12-12: uygulama maddeleri (`tokens.ts`, `@expo-google-fonts`, `react-native-svg`, `data-theme`) geçersizdir. Tasarım dili 1.0, gömülü yazı tipleri, kendi simge seti, sağ detay paneli ve "çelişkide PRD esastır" geçerlidir.

- **Bağlam:**
  - Sahip, uygulamanın görünümünü "Routune tasarım dili 1.0" paketine çeviriyor (`design/`: belirteçler, ekranlar, bileşen durumları). Paket referanstır, çalışan kod değildir; değerler birebir alınır.
  - Stil sistemi NativeWind ve `packages/ui` belirteçleridir (ADR-0017). Renkler `--color-*` değişkenleriyle temaya bağlanır; mobil CSS dosyası okumaz.
  - Tasarım kendi çizgi simgelerini kullanıyor; ADR-0028 tek ikon ailesi olarak Ionicons'u seçmişti.
  - Tasarım kimi yerlerde PRD ile çelişiyor (tek satırdan görev, liste görünümü, hover'da görünen eylemler, çevrimdışı kayıt sözü).
- **Karar:**
  - **Belirteçler** `design/tokens` değerlerinden `packages/ui/src/tokens.ts`'e birebir taşınır; tek kaynak orası kalır. Gündüz açık, Akşam koyu temadır. Web'de etkin tema `<html data-theme="aksam">` ile de işaretlenir. Eski renk adları geçiş süresince yeni rollere yönlenir ve E7.8'in sonunda kaldırılır (genişlet → taşı → daralt).
  - **Yazı tipleri** (Bricolage Grotesque, Figtree, Newsreader) `@expo-google-fonts` paketleriyle uygulamaya gömülü gelir; Google'ın sunucusundan yüklenmez (kullanıcının IP adresi üçüncü tarafa gitmez). Bu paketler native kod içermez.
  - **Simgeler** tasarım dilinin setidir ve `react-native-svg` ile çizilir. Anlam sözlüğü `src/lib/icons.ts`'te kalır; ekranlar simge adını değil anlamı kullanır, simge düğmeleri erişilebilirlik etiketini zorunlu tutar.
  - **Detay paneli:** geniş ekranda sağdan açılır, dar ekranda tam ekrandır (`UX3`). Adres parametresiyle açılma (ADR-0028) aynen kalır.
  - **Çelişkide PRD esastır** (`UX14`): tek satırdan görev yok (`G2`, `H7`), yalnız kanban (`G7`), hover yalnız görünüşü değiştirir (ADR-0012), çevrimdışı kayıt sözü yok (ADR-0003).
- **Sonuçlar:**
  - `react-native-svg` yeni bir native pakettir. Mobil parmak izi (`runtimeVersion.policy: fingerprint`) değişir; kurulu mobil uygulamalar bu noktadan sonraki OTA güncellemelerini almaz, eski sürümle çalışmaya devam eder ve yeni görünüm onlara bir sonraki `mobile-v*` sürümüyle gider (ADR-0024, en sonda). Web ve masaüstü her deploy'da günceldir.
  - Veri modeli isteyen tasarım parçaları (öncelik, "haftada X kez", en iyi seri, duraklatılan rutin, yeni takip türleri, odak notu, defterde görev bloğu) bu ADR'nin kapsamında değildir; her biri sahibin onayıyla ayrı iş olur.
  - *(2026-12-12, sahip kararı)* Bu listeye sonradan eklenen üç parça açıldı: rutin kartında son 7 gün şeridi (`R15`), hedefe "tamamlandı" durumu (`D11`), oluştururken hedef seçimi (`D12`). Diğerleri kapalı kalır.
- **Alternatifler:**
  - Tasarım simgelerini bir simge fontuna çevirmek: native paket gerektirmezdi ama sahip simgelerin birebir çizilmesini seçti; reddedildi.
  - `tokens.css`'i doğrudan içe aktarmak: mobilde çalışmaz ve tek kaynak ilkesini bozar; reddedildi.
  - Yazı tiplerini Google Fonts CDN'inden yüklemek: üçüncü tarafa istek ve gizlilik riski; reddedildi.

## ADR-0032 · İstemci tamamen Rust + Slint; web dondurulur
**Durum:** Koşullu kabul · 2026-12-12 (sahip kararı; epic'ler E8.1–E8.9). Yön kararı ve web'in dondurulması hemen geçerlidir. **Slint'in kesin kabulü T8.1.6'ya (#678) bağlıdır:** spike sonuçları (T8.1.2–T8.1.5) yetersizse E8.2 başlamaz ve seçenekler sahibe götürülür.

- **Bağlam:**
  - Bugünkü istemci Expo/React Native'dir: web'de tarayıcıda, masaüstünde Tauri'nin WebView'ında çalışır; mobilde yalnız sayfa editörü WebView'dadır. Masaüstünde boşta yaklaşık 470 MB bellek ölçüldü (0.2.0, macOS, tüm süreçler, tek ölçüm).
  - Sahip, WebView ve tarayıcı motoruna dayanan istemciyi bırakıp tek dilde, düşük CPU ve bellekle çalışan bir uygulama istiyor. Uzun vadeli yatırım olarak, hazır olmayan parçaları (ör. editör) kendimiz yazmayı kabul ediyor.
  - ADR-0002 ve ADR-0030 saf Rust arayüzü mobil olgunluk nedeniyle elemişti. Slint 1.19 (2026-11) Android ve iOS'ta çalışıyor; kalan riskler spike'larla denenir.
- **Karar:**
  - **Araç:** İstemci Rust ve Slint ile yeniden yazılır. WebView, Electron ve Chromium kullanılmaz.
  - **Platformlar:** macOS, Windows, Android ve iOS. **Linux kapsam dışıdır**; yeni Linux paketi çıkmaz. iOS dağıtılmaz, derlemeye ve dağıtıma hazır tutulur; ücretli Apple hesabı isteyen iş yapılmaz.
  - **Web:** Yeni geliştirme yapılmaz, yeni sürüm yayınlanmaz. Canlıdaki son sürüm, kurulu kullanıcılar ve e-posta bağlantıları için T8.9.6'ya (#752) kadar açık kalır. Kritik bir hata ya da güvenlik açığı çıkarsa istisna sahibe sorulur.
  - **Geçiş:** Eski istemci, yenisi özellik eşitliğine ulaşana kadar repoda durur (T8.9.2), sonra kaldırılır (T8.9.7). Bu sürede sunucu uçları ve sayfa belgeleri iki istemciyle de uyumlu kalır.
  - **Editör:** Hazır bir zengin metin editörü kullanılmaz. `yrs` belgesi üzerinde kendi editörümüz yazılır; mevcut sayfalar ve `/collab` aynen kullanılır. Metin yerleşimi kütüphanesi T8.1.3'te seçilir.
  - **Kaynak kullanımı:** Düşük CPU ve bellek hedeftir. Sayısal geçme şartı ve ayrı bir ölçüm çalışması yoktur (sahip kararı). Windows için ölçüt, sürümün derlenmesi ve çalışmasıdır; gereken yerde sahip gerçek Windows bilgisayarında dener.
  - **Güncelleme:** Arayüz artık derlenmiş koddur; OTA ile gönderilemez. Her değişiklik yeni paket ister.
  - **Yapı (öneri; adlar T8.1.6'da kesinleşir):** sunucudan ayrı bir `client/` Cargo workspace'i ve iki tarafın kullandığı ortak sözleşme crate'i (ARCHITECTURE §3.2).
- **Slint lisansı:**
  - Slint üç lisansla sunulur: GPLv3, ücretsiz (Royalty-free 2.0) ve ticari. Ücretsiz lisans kullanılır.
  - **Atıf şarttır:** ya uygulamanın üst menüsünden ulaşılan "Hakkında" ekranında `AboutSlint` bileşeni ya da herkese açık bir sayfada Slint rozeti gösterilir. Web kapanacağı için `AboutSlint` seçilir (T8.4.5). Bu bileşen dağıtılan ilk pakette de bulunmalıdır.
  - Gömülü sistemlerde kullanılamaz, Slint tek başına dağıtılamaz ve uygulama Slint API'sini dışarı açamaz. İleride kullanıcı eklentisi düşünülürse bu sınır hesaba katılır.
- **Sonuçlar:**
  - Tek dil: sunucu ve istemci aynı DTO'ları paylaşır, TypeScript üretimi kalkar.
  - Bedeli: bütün ekranlar yeniden yazılır. React ekosisteminin hazır parçaları (editör, sürükle-bırak, OTA) kaybolur.
  - E-posta doğrulama, şifre sıfırlama ve yasal metin adresleri web uygulamasına dayanıyor; web kapanmadan önce sunucunun verdiği küçük sayfalara taşınır (T8.9.1).
  - Gömülü oynatıcılar (`Y4`) WebView ister; nasıl gösterileceği T8.1.6'da karara bağlanır.
- **Etkilenen kayıtlar:**

  | ADR | Durum |
  |---|---|
  | 0017, 0030 | Geçersiz |
  | 0002, 0005, 0012, 0018, 0019, 0020, 0023, 0024, 0026, 0028, 0031 | Kısmen geçersiz; geçerli kalan kısım kendi kaydında yazar |
  | 0016, 0021 | Geçerli. Web çerezi ve `web` container'ı T8.9.5–T8.9.6'da kalkar |
  | 0003, 0007, 0027 | Geçerli; yeni istemci de uyar |

- **Alternatifler:**
  - **egui:** Anlık kip (immediate mode) çalışır; tasarım dilini birebir çizmek, zengin metin ve erişilebilirlik için çok iş ister. Mobil desteği zayıf bulunduğu için elendi.
  - **iced:** Masaüstünde güçlü, ama Android ve iOS için resmî ve olgun bir desteği yok; elendi.
  - **Flutter:** Mobilde olgun, ama dili Dart'tır ve kendi motorunu taşır. Tek dil hedefini karşılamadan bütün istemciyi yeniden yazdırırdı; kazanç yetersiz bulundu.
  - **GPUI:** Mobil desteği yok (ADR-0030).
  - **Bugünkü istemcide kalmak:** En ucuz yol; WebView'ın bellek yükü kalıcı olacağı için sahip reddetti.

## ADR-0033 · Yeni istemcinin platform zemini: Slint 1.19, winit ve Skia
**Durum:** Öneri · 2026-12-12 (T8.1.2 spike sonucu; kesin kabul T8.1.6'da)

- **Bağlam:** ADR-0032 istemciyi Slint'e taşıyor. Tek kod tabanının dört platformda derlenip çalıştığını ve hangi çizicinin kullanılacağını denemek gerekiyordu. Deneme uygulaması (`spikes/slint`): giriş, sunucudan 500 satırlık görev listesi, Gündüz/Akşam teması.
- **Sonuç:**

  | Platform | Derleme | Çalıştırma | Boştayken CPU |
  |---|---|---|---|
  | macOS (arm64) | Geçti | Geçti | 30 saniyede 0,01 sn işlemci süresi |
  | iOS (simülatör, iOS 27) | Geçti, Xcode projesi gerekmedi | Geçti; ekran klavyesi alanları örtmüyor | %0 |
  | Android (arm64 emülatör) | Geçti, Gradle gerekmedi | Geçti; ekran klavyesi alanları örtmüyor | %0 |
  | Windows (x64) | Geçti (CI) | Sahibin bilgisayarında denenecek | Aynı denemede bakılacak |

- **Çiziciler:**

  | | Skia | FemtoVG | Yazılım |
  |---|---|---|---|
  | Platform | Dördü de; Android'de tek seçenek | macOS, Windows, iOS | macOS, Windows, iOS |
  | Derleme | Hazır ikili indirir. Windows'ta statik CRT ile, Android'de eski NDK ile hazır ikili yoktur ve derleme kırılır ya da çok uzar | Ek bağımlılık yok | Ek bağımlılık yok |
  | Görünüm (macOS, 500 satır) | Doğru | Gözle fark yok | Gözle fark yok |
  | Bellek ayak izi (macOS, tek ölçüm) | 123 MB | 145 MB | 108 MB |

- **Karar (öneri):**
  - **Skia** her platformda varsayılan çizicidir: Android zaten başka seçenek vermiyor, tek çizici platformlar arası fark riskini azaltır.
  - **Yazılım çizicisi** masaüstünde yedek olarak pakete girer (ekran kartı sürücüsü sorunlu bilgisayarlar için).
  - Pencere katmanı masaüstünde ve iOS'ta winit, Android'de `android-activity`'dir (NativeActivity).
  - TLS için `rustls` + `ring` ve gömülü kök sertifikalar kullanılır; işletim sistemi doğrulayıcısı Android'de ek JNI kurulumu ister.
  - Android derlemesi **NDK r30** kullanır; Windows derlemesi dinamik CRT ile yapılır.
- **Bilinen eksikler:**
  - Windows paketi Visual C++ çalışma kütüphanesine ihtiyaç duyar; T8.9.3'teki kurulum paketi bunu içermelidir.
  - Slint 1.19'un Android arka ucunda ekran okuyucu desteği yoktur; T8.1.4'te ele alınır.
  - Uygulama boyutu: macOS ikilisi 22 MB (üç çizici birlikte), Windows 29 MB, Android APK 18 MB.
- **Alternatifler:**
  - **FemtoVG varsayılan:** derlemesi kolaydır, ama Android'de yoktur; iki farklı çiziciyle yaşamak gerekirdi.
  - **Yalnız yazılım çizicisi:** belleği en azdır, ama büyük pencerede ve animasyonda yük işlemciye biner; varsayılan olarak seçilmedi.

## ADR-0034 · Editör: belge `yrs`, yerleşim `parley`, çizim Slint `Text`
**Durum:** Öneri · 2026-12-12 (T8.1.3 spike sonucu; kesin kabul T8.1.6'da)

- **Bağlam:** Slint'te hazır zengin metin düzenleme bileşeni yok (1.19'daki `StyledText` yalnız gösterir). ADR-0032 kendi editörümüzü yazmayı seçti; bunun mümkün olup olmadığı geçişin en büyük riskiydi.
- **Denenen:** `spikes/slint` içinde paragraf, başlık, kalın/italik, madde ve yapılacaklar listesi, seçim, geri alma ve `/collab` bağlantısı olan bir editör.
- **Sonuç: yapılabilir.**
  - **Eş zamanlı düzenleme:** Slint ve bugünkü web editörü aynı sayfada, aynı başlığın içine aynı anda yazdı. Yalnız yazmada 700 harfin 700'ü, yazma ve Enter birlikteyken 696 harfin 696'sı korundu. Silme, biçim, liste ve geri almanın da karıştığı denemelerde iki tarafın belgesi birebir aynı çıktı.
  - **Bilinmeyen içerik:** tablo ve bağlantı kartı, tanınmayan blok, satır içi düğüm, öznitelik ve biçimler korunuyor (200 rastgele senaryo + iki editörlü 79 senaryo, otomatik test).
  - **Yazma gecikmesi:** 10.000 kelimelik sayfada tuş başına belge + yerleşim + ekran modeli ortanca 2,3–3,1 ms, en kötü 4,2 ms (macOS, release). Ekrana çizilene kadar ortanca 7,3 ms, en kötü 12,3 ms (FemtoVG; Skia macOS'ta kare bildirimi vermediği için ölçülemedi).
- **Karar (öneri):**
  - **Yerleşim `parley` ile yapılır.** Slint 1.19 da içeride aynı kütüphaneyi ve yazı tipi koleksiyonunu kullanır. Her satır parçası, `parley`'in verdiği konuma konan sıradan bir Slint `Text` öğesidir; kendi çizim kodumuz yoktur.
  - **Yazı tipleri gömülü olmalıdır.** Sistem yazı tipinde iki taraf farklı optik boyut seçti ve parçalar üst üste bindi; gömülü Figtree'de birebir oturdu. Tasarım dili zaten gömülü yazı tipi istiyor (ADR-0031).
  - **Girdi gizli bir `TextInput` üzerinden alınır:** odaktaki bloğun düz metnini taşır, klavye, IME ve otomatik düzeltme onun üzerinden gelir, fark belgeye uygulanır.
  - Yalnız görünen bloklar ekrandadır; yalnız değişen bloklar yeniden ölçülür.
- **Uygulamada dikkat edilecekler:**
  - `yrs` düğüm referansı bir güncellemenin ötesine taşınmaz; düğüm kimliği (ID) saklanır. Uzaktan silinen düğüme eski referansla bakmak spike'ta çökmeye yol açtı.
  - Yjs'te bir elemanın türü değişmez. Paragrafı başlığa ya da listeye çevirmek elemanı kopyalayıp yenisiyle değiştirir; **tam o anda** aynı paragrafa başkasının yazdığı harfler kaybolabilir. Yöntemin sınırıdır; bugünkü editörde ayrıca denenmedi.
  - `parley` ve Slint'in yazı tipi arayüzü (`unstable-fontique-012`) kararlı sayılmaz; Slint sürümü yükseltilirken birlikte güncellenir.
- **Kalan iş:** E8.6'daki görevler ve boyutları gerçekçi. Spike'ta olmayanlar: tablo düzenleme, "/" menüsü, biçimli pano (düz metin çalışıyor), gömülü içerik, canlı imleçlerin çizimi, ekran okuyucuda blok yapısı, sağdan sola diller. En belirsiz ikisi tablolar (T8.6.5) ve mobil editördür (T8.6.8).
- **Alternatifler:**

  | Seçenek | Değerlendirme |
  |---|---|
  | Blok başına bir `TextInput` | Klavye ve erişilebilirlik hazır gelir; ama tek alanda kalın/italik karışamaz ve bloklar arası seçim olmaz. Elendi. |
  | `parley` + kendi çizimimiz (görüntüye) | Tam denetim verir; glif çizimi, bellek ve keskinlik bizim işimiz olur. Gerek kalmadı. |
  | `cosmic-text` | Olgun ve kendi editör parçası var; ama ayrı bir yazı tipi sistemi ve kendi çizimimizi ister, ölçüleri Slint'inkiyle tutmaz. Denenmedi, belgelerine göre elendi. |

## ADR-0035 · Mobil metin girişi ve erişilebilirlik: eksikler ve köprüler
**Durum:** Öneri · 2026-12-12 (T8.1.4 spike sonucu; kesin kabul T8.1.6'da)

- **Bağlam:** Slint metin alanlarını ve klavyeyi kendisi yönetir. Standart alanların ve kendi editörümüzün (ADR-0034) telefonda yeterli olup olmadığını denemek gerekiyordu.
- **Deneme ortamı:** Android 17 emülatörü (Gboard, İngilizce), iOS 27 simülatörü (Türkçe Q klavye), macOS. Gerçek telefon denenmedi.
- **Sonuç:**

  | | Android, Slint alanı | Android, editör | iOS, Slint alanı | iOS, editör |
  |---|---|---|---|---|
  | Türkçe karakter | Gösterim doğru; "ç" tuşa uzun basarak yazıldı, Türkçe klavye denenmedi | Aynı | Çalışıyor | Çalışıyor |
  | Öneri çubuğu | Çalışıyor | Çalışıyor | Yok | Yok |
  | Otomatik düzeltme | Ayrı denenmedi (aynı yol) | Çalışıyor | Yok | Yok |
  | Uzun basınca seçim, tutamaç, menü | Çalışıyor (platformun kendisi) | Çalışıyor (bizim çizdiğimiz) | Yok | Çalışıyor (bizim çizdiğimiz) |
  | Kopyala / yapıştır | Menü çıkıyor; yapıştırma ayrı denenmedi | Çalışıyor | Menü yok | Çalışıyor, bloklar arası da |
  | Odaktaki alan klavyenin üstünde | Evet | Evet | Evet | Evet |

- **Ekran okuyucu:**

  | Platform | Durum |
  |---|---|
  | Android, TalkBack | **Kullanılamaz.** Slint 1.19.1 Android'de erişilebilirlik ağacı vermiyor; sistem yalnız boş bir görünüm görüyor. |
  | macOS, VoiceOver | Öğe ağacı doğru: düğme adları, seçili durumlar, liste satırları, metin alanı. VoiceOver'ın kendisiyle sesli gezinme denenmedi. |
  | iOS, VoiceOver | Bağdaştırıcı derlemede var; simülatörde VoiceOver olmadığı için denenmedi. |
  | Windows, Narrator | Sahibin bilgisayarında denenecek. |

- **Karar (öneri):**
  - **Editörün seçim tutamaçlarını ve Kes/Kopyala/Yapıştır menüsünü kendimiz çizeriz.** Platformun menüsü yalnız odaktaki `TextInput`'un üstünde açılır; editörde bu alan gizlidir. Aynı kod Android ve iOS'ta çalışır.
  - **Klavye ile belge arasında tek bir eşleme durumu tutulur:** klavyenin gördüğü metin, oluşturulan (henüz kesinleşmemiş) parça ve imleç birlikte değerlendirilir. İlk sürümde metin ve imleç ayrı ayrı gönderiliyordu ve Android'de Enter'dan sonra imleç yanlış yere kayıyordu. Yeni hâli otomatik testle korunuyor.
  - **TalkBack desteği olmadan Android sürümü erişilebilirlik koşulunu (`UX1`) karşılamaz.** Önce upstream beklenir: [slint-ui/slint#14976](https://github.com/slint-ui/slint/pull/14976) çalışan bir uygulama içeriyor ve incelemede. T8.9 öncesine yetişmezse o değişiklik kendi Slint kopyamıza alınır.
  - **iOS'ta öneri ve düzeltme için** `UITextInput` gerekir: [rust-windowing/winit#4595](https://github.com/rust-windowing/winit/pull/4595). iOS dağıtılmadığı için engel sayılmaz, beklenir.
- **Yazacağımız köprüler:** editör tutamaçları ve menüsü (spike'ta var, T8.6.8'de ürün kalitesine gelir); editördeki her bloğun ekran okuyucuya ayrı öğe olarak verilmesi (bugün yalnız odaktaki blok görünüyor); gerekirse TalkBack için Slint yaması.
- **Uygulamada dikkat edilecekler:**
  - Gizli alan tamamen kırpılırsa Slint odağı geri alır; alanın görünür bir parçası kalmalı, yalnız imleci kırpma dışında olmalıdır.
  - Simgeler yazı tipi karakteriyle değil SVG ile çizilir: "☑" Android'de boş kutu çıktı. Kod yazı tipi de gömülür.
  - Bilinen açık upstream hataları: Enter'ın bazen kaybolması ([slint-ui/slint#15368](https://github.com/slint-ui/slint/issues/15368)), SwiftKey sorunları ([slint-ui/slint#9240](https://github.com/slint-ui/slint/issues/9240)), alan değişince klavyenin kapanıp açılması ([slint-ui/slint#14968](https://github.com/slint-ui/slint/issues/14968)).
- **Alternatif:** metin alanlarını platformun yerel bileşenleriyle (Android `EditText`, iOS `UITextView`) Slint penceresinin üstüne koymak. Tüm bu eksikleri kapatır ama iki platforma özgü kod, katman ve kaydırma uyumsuzluğu getirir; upstream ilerlerken gerekmez.

## ADR-0036 · Kanban, uzun listeler ve hareket Slint'te
**Durum:** Öneri · 2026-12-12 (T8.1.5 spike sonucu; kesin kabul T8.1.6'da)

- **Bağlam:** Kanban sürükle-bırak (`G6`), binlerce satırlık listeler ve kısa geçişler (`UX7`) eski istemcide Gesture Handler ve Reanimated ile yapılıyordu (ADR-0018). Slint'te hazır bir pano yok.
- **Denenen:** sunucudaki 1.000 görev, dört sütun; `spikes/slint`, "Pano" sekmesi.
- **Sonuç: yapılabilir.**
  - **Taşıma:** fareyle (macOS) ve basılı tutarak (iOS simülatörü, Android emülatörü) sütunlar arasında çalıştı; Android'de sütun içinde de denendi. Kenarda bekleyince sütun ve pano kendiliğinden kayıyor. Yeni sıra sunucuya yazılıyor; hata olursa sunucudaki sıra geri yükleniyor (hata yolu denenmedi).
  - **Kaydırma ile çakışma yok:** hızlı çekiş kaydırır, yaklaşık 250 ms basılı tutmak kartı kaldırır.
  - **Boşta:** taşımadan sonra macOS'ta 20 saniyede 0,03 sn, Android'de 0–0,01 sn, iOS simülatöründe 15 saniyede 0 sn işlemci süresi.

  | 1.000 kartta kaydırma | Sonuç |
  |---|---|
  | macOS, FemtoVG | Kare başına çizim komutları ortanca 0,57 ms, %99 1,38 ms, en kötü 2,16 ms (ekran kartının süresi dahil değil) |
  | macOS, Skia | Kare süresi ölçülemedi (bildirim gelmiyor); 5 saniyede 1,65 sn işlemci (FemtoVG 0,73 sn) |
  | Android emülatörü, süzülme | 61 kare/sn |
  | Android emülatörü, parmak basılıyken | **32–38 kare/sn**; karelerin yarısından çoğu 33 ms. Android'in Ayarlar uygulaması aynı emülatörde 61 kare/sn |
  | iOS simülatörü | Gözle akıcı, ölçülmedi |

- **Karar (öneri):**
  - Hedef ve sıra hesabı Slint'ten bağımsız saf Rust fonksiyonlarıdır; 500 rastgele taşımada kart kaybolmadığı ve sunucuya doğru komşunun gittiği test edilir.
  - Her sütunda sabit sayıda kart öğesi vardır, kaydırınca yalnız gösterdikleri kart değişir. Basışı kartın değil sütunun alanı izler; aksi hâlde kart ekrandan çıkınca sürükleme kopar.
  - **İç içe iki `Flickable` kullanılmaz.** Slint 1.19.1 her birinde basışı 100 ms bekletir; panoda hızlı dikey çekiş dokunma sayılıp kartı açıyordu. Yatay çekişi kendimiz yönetiriz ve pano bir sütuna oturur.
  - Sürüklemeden taşıma yolu hep vardır: kart ayrıntısındaki "Sütuna taşı" (`UX1`).
  - Geçişler 170–240 ms'dir ve tek bir "hareketi azalt" bayrağıyla kapanır. Slint sistem ayarını kendi kaydırmasında dikkate alır; bizim animasyonlarımıza aktarmak T8.3'ün işidir.
- **Açık risk:** Android'de parmak basılıyken kare atlanıyor. Düz listede de aynı olduğundan ve kare başına işlemci yaklaşık 2,5 ms kaldığından neden çizim yükü değil, kare zamanlamasıdır. Bulduğum ilk çare (basılıyken animasyon sürdürmek) işe yaramadı. Emülatöre özgü olup olmadığı **gerçek telefonda** ölçülmeden bilinemez; oradaysa upstream'e bildirilir ve Android döngüsüne yama gerekir.
- **Kısıt:** kartlar sabit yüksekliktedir. Değişken yükseklik için editördeki gibi yükseklik tablosu gerekir.
