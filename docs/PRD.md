# Ürün Gereksinimleri Dokümanı (PRD)

> Proje: **secondbrainv4** (çalışma adı) · Sürüm: 1.1 · Tarih: 2026-12-12
> Bu doküman ürünün **ne** yapacağını tanımlar. **Nasıl** yapılacağı [ARCHITECTURE.md](ARCHITECTURE.md)'de, alınan kararların gerekçeleri [DECISIONS.md](DECISIONS.md)'de, sıralama [ROADMAP.md](ROADMAP.md)'de.
> Kurallar numaralıdır (ör. `G3`, `R5`). Issue'lar ve PR'lar bu numaralara atıf yapmalıdır.

---

## 1. Vizyon ve problem

İnsanlar hayatlarında aynı anda pek çok süreci yürütür: bir enstrüman öğrenmek, bir kursu takip etmek, ev işleri, iş görevleri, arkadaşla izlenen bir dizi. Ara verildiğinde **"nerede kalmıştım, kimle, hangi hedef için?"** sorusunun cevabı kaybolur.

- Rutin uygulamaları sadece rutinleri,
- Görev uygulamaları sadece görevleri,
- Not uygulamaları sadece notları takip eder.

Hiçbiri birbirine bağlı değildir ve bu yüzden bağlam kopar.

**Ürünün amacı:** Görevleri, rutinleri, hedefleri, sayısal takipleri ve notları **tek bir merkezde, birbirine bağlı** olarak yöneten; kişisel, arkadaşla ortak ve takım kullanımını **tek bir workspace** içinde destekleyen bir "hayat işletim sistemi" (Life OS).

## 2. Ürün ilkeleri

1. **Tek workspace.** Kişisel, ortak ve takım alanları ayrı workspace'ler değildir. Ayrım etiketler ve filtrelerle yapılır.
2. **Bağlam sürekliliği.** Her nesnenin son durumu ve süreç geçmişi tek bakışta görülebilir.
3. **Mahremiyet önce gelir.** Kullanıcı, bir eylemin görünürlüğü genişleteceğini o eylemi **yapmadan önce** bilir.
4. **Sayılar önemlidir.** İlerleme hesapları doğru, açıklanabilir ve tutarlıdır.
5. **Modülerlik.** Yeni takip türleri (kalori, dizi, bütçe…) çekirdeği değiştirmeden eklenir.
6. **Sadece çevrimiçi.** İnternet yoksa uygulama kullanılmaz (bkz. §14). Bu yüzden veri kaybı ve senkronizasyon çatışması yaşanmaz.

### 2.1 Arayüz ilkeleri *(2026-12-04, sahip kararı, E7.6, ADR-0028)*
- `UX1` İşlemler önce **ikonla** anlatılır (ekle, sil, temizle, düzenle, kalın, italik, kapat…). Tek bir ikon ailesi ve tek bir anlam sözlüğü kullanılır. Her ikonun erişilebilirlik etiketi vardır; anlamı hover'a bağlı değildir (ADR-0012). Birincil ve geri alınamaz eylemler (kaydet, silme onayı, oturumu kapat) metinli kalır. *(2026-12-11, sahip kararı, E7.8)* İkon ailesi, tasarım dilinin (`UX14`) kendi çizgi simge setidir; Ionicons'un yerini alır (ADR-0031).
- `UX2` **Kritik olmayan** kural uyarıları yalnız kullanıcı kuralı çiğnemeye kalktığında, ilgili alanın yanında görünür ve ihlal kalkınca kaybolur (ör. `G2`: son alt kırılımı silmeye kalkınca). **Kritik** uyarılar her zaman ve eylemden önce görünür: veri kaybı, geri alınamaz silme ve görünürlüğün genişlemesi (ilke 3).
- `UX3` Nesne detayları (görev, rutin, hedef, takip, modül nesneleri) ayrı sayfa yerine, açıldığı ekranın üstünde **açılır pencerede (modal)** açılır. Detayın adresi (URL) değişir ve paylaşılabilir; adresle gelindiğinde nesnenin modül ekranı arkada, modal üstte açılır. Geri, Esc ve dışarı dokunma modalı kapatır. Defter sayfaları bu kuralın dışındadır (`Y6`). *(2026-12-11, sahip kararı, E7.8)* Geniş ekranda detay, ortadaki pencere yerine **sağdan açılan bir panelde** (drawer) açılır; arkadaki ekran görünür kalır. Dar ekranda tam ekran açılır. Adres, geri ve Esc davranışı aynıdır. *(2026-12-12, ADR-0032)* Uygulamada tarayıcı adresi yoktur: paylaşılabilen adres `routune://` bağlantısıdır; kural aynıdır.
- `UX4` Modallar ve form pencereleri kompakttır ve geniş ekranı kullanır: alanlar uzun tek bir sütun yerine gruplar halinde yan yana dizilir. Dar ekranda tam ekran pencere olarak açılır.
- `UX5` Detayda üyeler bir **kişi** ikonundan, nesne ayarları bir **çark** ikonundan açılır. *(2026-12-06, sahip kararı, E7.7)* Bağlantılar ve etiketler detayın ana ekranındadır (`UX12`); çarkta ana ekrana taşınmayan ayarlar kalır, kalmadıysa çark gösterilmez.
- `UX6` Geniş ekranda uygulamanın tepesinde bir **üst çubuk** bulunur: arama, takvim, arkadaşlar, bildirimler (okunmamış rozetiyle) ve kullanıcı menüsü (ayarlar, bildirim tercihleri, hesap, çıkış). *(2026-12-06, sahip kararı, E7.7)* Ayarlar ayrı bir sayfa değil, ortada açılan bir modaldır; dar ekranda tam ekran açılır. Kenar çubuğu yalnız modüller arası gezinmeye kalır. Dar ekranda alt sekmeler ve "Daha fazla" korunur; üst satırda arama, bildirimler ve kullanıcı menüsü ikonları durur. *(2026-12-11, sahip kararı, E7.8)* Üst çubukta arama (⌘K), takvim, bildirimler ve kullanıcı menüsü durur; etiket şeridi üst çubuktaki yerinde kalır ve tasarım diliyle renklendirilir. Arkadaşlar kenar çubuğuna geçer. Kenar çubuğu üç gruptur: **Odak** (Bugün, Görevler, Rutinler, Hedefler), **Takip** (Takipler, Çalışma oturumu, Defterler, ek modüller), **Düzen** (Takımlar, Arkadaşlar, Şablonlar, Etiketler, Görünümler ve sabitlenmiş görünümler); Arşiv ve Çöp kutusu en altta, sessiz durur. Dar ekranda kenar çubuğu çekmeceye dönüşür; alt sekmelerin ortasında "+" (yeni ekle) bulunur.
- `UX7` Geçişler kısa ve anlamlıdır (açılma, kapanma, sıra değişimi, uyarının girişi); sistemin "hareketi azalt" ayarında kapanır.
- `UX8` *(2026-12-04, sahip kararı)* Ayarlar'da tema seçilir: **Sistem** (varsayılan, işletim sisteminin temasını izler), **Açık**, **Koyu**. *(2026-12-11, sahip kararı, E7.8)* Temaların adı **Gündüz** (açık) ve **Akşam** (koyu) olur. Dördüncü seçenek **Otomatik**: cihazın saatine göre 19:00'da Akşam, 07:00'de Gündüz; geçiş uygulama açıkken de olur. Seçim cihaza özeldir; sunucuda tutulmaz ve uygulama yeniden açılınca korunur. Modallar dahil tüm arayüz seçilen temayı kullanır.
- `UX9` *(2026-12-06, sahip kararı, E7.7)* **Tarih biçimi** bir hesap tercihidir: `GG.AA.YYYY` (varsayılan), `YYYY.AA.GG`, `AA/GG/YYYY`, `YYYY-AA-GG`. Tarih gösterilen ve girilen her yer bu biçimi kullanır. Tarih alanına rakam yazılır, ayraçlar kendiliğinden gelir; yanında takvimden seçmek için bir düğme bulunur. Saat alanlarında saat ve dakika ayrı alanlardır.
- `UX10` *(2026-12-06, sahip kararı, E7.7)* Kaydırma çubukları ince ve temaya uygundur.
- `UX11` *(2026-12-06, sahip kararı, E7.7)* Görev, rutin ve hedef **adım adım** oluşturulur; son adımda tüm alanlar tek ekranda görünür ve düzenlenebilir. Hedefte görev, rutin ve takip arayıp bağlama isteğe bağlı adımlardır. Takip oluşturma tek ekrandır (`K5`).
- `UX12` *(2026-12-06, sahip kararı, E7.7)* Görev, rutin, hedef ve takip detayında **bağlı nesneler**, sağdaki etiketler kutusunun altında tür ikonu ve adıyla, tıklanabilir bir liste olarak görünür.
- `UX13` *(2026-12-06, sahip kararı, E7.7)* Kişi ekleme yerlerinde arkadaş listesi aranabilir ve kutucuklarla birden çok kişi tek seferde seçilir.
- `UX14` *(2026-12-11, sahip kararı, E7.8)* Arayüz **Routune tasarım dili 1.0**'ı izler (`design/`, ADR-0031): renk, yazı, aralık, köşe ve gölge değerleri birebir alınır; her etkileşimli öğenin üzerine gelince, basılı, klavye odağı ve devre dışı durumları vardır; geçişler 150 ms. Tasarım bu PRD ile çelişirse **PRD esastır**. Etkileşim yine hover'a bağlı olamaz (ADR-0012): üzerine gelince yalnız görünüş değişir, eylemler hover olmadan da görünür veya bir menüden açılır.
- `UX15` *(2026-12-11, sahip kararı, E7.8)* Ses ve ton: arayüz tek dilde konuşur (Görev, Rutin, Hedef, Not), kullanıcıya "sen" diye hitap eder, suçlamaz ("1 gün gecikti" yerine "Dün bitecekti"), düğme fiille biter. Boş bir alan neden boş olduğunu ve sonraki adımı söyler. Bağlantı kopunca "Bağlantı koptu. Yeniden bağlanınca devam edebilirsin." yazar; çevrimdışı kayıt sözü verilmez (`BP1`, ADR-0003).

## 3. Hedef kitle ve sıralama

1. **Bireysel kullanıcılar ve arkadaşlar** (ilk hedef): hobiler, öğrenme, alışkanlıklar, ortak izlenen diziler.
2. **Aile ve ev** (doğal genişleme): ev işi rotasyonu, ortak rutinler, ortak harcama.
3. **Takımlar** (sonraki aşama): iş görevleri, periyodik iş rutinleri, efor takibi.

## 4. Sözlük

| Terim | Anlamı |
|---|---|
| **Nesne** | Uygulamadaki her takip edilebilir şeyin ortak tabanı: görev, rutin, hedef, takip, defter, sayfa ve modül nesneleri. |
| **Görev** | Başlangıç/bitiş tarihi olabilen, en az bir alt kırılımı olan iş. |
| **Alt kırılım** | Görevin to-do maddesi. Görevin ilerlemesi alt kırılımlardan hesaplanır. Arayüzde **alt adım** olarak adlandırılır *(2026-12-11)*. |
| **Rutin** | Tekrar kuralına göre tekrarlanan ve her tekrarı işaretlenen iş. |
| **Tekrar** | Bir rutinin belirli bir güne düşen örneği (ör. "21 Kasım'daki çöp atma"). |
| **Hedef** | Başlangıç ve bitiş tarihi zorunlu olan, bağlı nesnelerin ilerlemesinden oluşan amaç. |
| **Takip** | Sayısal ilerleme tanımı: birim, hedef değer, dönem, toplama yöntemi, yön. |
| **Kayıt** | Bir takibe girilen tek veri noktası (+1 bardak, +25 dk, −450 TL). |
| **Defter** | Sayfaları gruplayan not defteri. Sahibi bir kişi veya bir takımdır. |
| **Sayfa** | Defterdeki tek bir not. Birden fazla kişi gerçek zamanlı düzenleyebilir. |
| **Süreç sayfası** | Bir nesnenin varsayılan sayfası. |
| **Bağlantı** | Bir sayfanın veya nesnenin başka bir nesneye bağlanması (link). Ek bir işlevi yoktur, ancak görünürlüğü etkiler (bkz. §7). |
| **Work Session** | Pomodoro ve kronometre dilimlerinden oluşan çalışma oturumu. |
| **Etiket** | Filtreleme için nesnelere takılan işaret. Sahibi bir kişi veya bir takımdır. |
| **Kayıtlı görünüm** | Kaydedilmiş filtre. Workspace'lerin yerini tutar. |

## 5. Çekirdek kavramlar

### 5.1 Nesne, sahiplik ve üyelik
- `N1` Her nesnenin tek bir **sahibi** vardır: bir kişi ya da bir takım.
- `N2` Bir nesneye kişiler şu rollerle bağlanabilir:
  - **sahip / yönetici:** nesneyi paylaşabilir, silebilir, üye ekleyip çıkarabilir.
  - **sorumlu (atanan):** işi yapması beklenen kişi.
  - **izleyici:** görür ama işin sorumlusu değildir.
- `N3` Bir nesneyi oluşturan kişi, otomatik olarak onun sorumlusu olmak zorunda değildir. Bu özellikle takımlarda önemli: yönetici bir rutin oluşturup başkalarını sorumlu yapabilir.
- `N4` Silme işlemi önce çöp kutusuna gider (30 gün). Arşivleme ayrı bir durumdur.
- `N5` *(2026-12-06, sahip kararı, E7.7)* **Sahiplik devri:** Sahip; görev, rutin, hedef, takip ve defterini o nesnenin mevcut bir üyesine doğrudan devredebilir. Devri alanın onayı istenmez, bildirim gider. Eski sahip sorumlu olarak kalır. Mahremiyetin dayanağı sahipliktir: bir nesneyi başkalarına yalnız sahibi açabilir (ADR-0029).

### 5.2 Etiketler
- `E1` Etiketin sahibi bir **kişi** (kişisel etiket) ya da bir **takım** (takım etiketi) olabilir.
- `E2` Kişisel etiketleri sadece sahibi görür. Ortak bir nesneye kişisel etiket takılsa bile diğer üyeler o etiketi görmez.
- `E3` Takım etiketlerini takım üyeleri görür. Takım etiketleri, takımın rengi ve ayırt edici bir stille gösterilir. Ayrım ayrı listelerle değil, UI ile yapılır.
- `E4` Kenar çubuğundaki **Etiketler** ekranı etiket yönetimi içindir: kullanıcının görebildiği tüm etiketler listelenir; kişisel etiketler burada oluşturulur, yeniden adlandırılır, rengi değiştirilir ve silinir. Takım etiketlerini yalnız yetkisi olanlar yönetir (TK3), diğer üyeler salt okunur görür. *(2026-12-04: etikete göre nesne listeleme E5–E6'daki üst şeride taşındı.)*
- `E5` Uygulamanın tepesinde, ortada, yatay kaydırılabilen bir **etiket şeridi** bulunur ve kullanıcının görebildiği tüm etiketleri gösterir. Dar ekranda (kenar çubuğu yokken) arama çubuğunun hemen altında durur. *(2026-12-04, E7.6:)* Geniş ekranda şerit, üst çubuğun (`UX6`) alt kenarına ortalanmış, yarısı üst çubuğa yarısı içeriğe taşan bir kutudadır. Taşan kenarlar solar; sol ve sağ oklar bir sayfa kaydırır, uçta pasifleşir; dokunarak kaydırma da çalışır.
- `E5a` Şeridin sırası **kullanıcının kendi sırasıdır**; başka bir sıralama seçeneği yoktur (sahip kararı 2026-12-05). Kullanıcı sırayı Etiketler ekranında sürükle-bırak veya yukarı/aşağı düğmeleriyle dizer. Yeni etiketler sona eklenir. Sıra sunucuda, kullanıcı başına tutulur; takım etiketlerinin sırası da yalnız o kullanıcıyı etkiler.
- `E6` Şeritte etiket seçilince uygulama geneli bir filtre açılır: görevler (kanban ve takvim), rutinler, hedefler, takipler, defterler, Bugün ve takvim yalnız seçili etiketlerden **en az birini** (VEYA) taşıyan nesneleri gösterir. Hiç etiket seçili değilse filtre yoktur. Filtre açıkken bu görünür ve tek dokunuşla temizlenebilir. Arama, bildirimler ve kayıtlı görünümler kendi filtreleriyle çalışır. *(2026-12-04, E7.6:)* Etiket arama kutusundan da seçilebilir: yazarken eşleşen etiketler sonuçların üstünde ayrı bir grupta önerilir (`#` ile başlayınca yalnız etiketler), seçilen etiket şeritteki seçimle aynı filtreye eklenir ve arama kutusunda kaldırılabilir bir çip olarak görünür. Yalnız kullanıcının görebildiği etiketler önerilir (`E2`, `E3`). Etiket seçmek nesne aramasının (`AR1`) sonuçlarını değiştirmez.
- `E7` Şeritteki seçim cihazda hatırlanır. Silinen veya artık görünmeyen etiketler seçimden sessizce düşer.
- `E8` Her nesne türü (görev, rutin, hedef, takip, defter) oluşturulurken ve düzenlenirken etiket eklenebilir.

### 5.3 Filtreler ve kayıtlı görünümler
- `F1` Uygulama genelinde filtreleme yapılabilir: etiket, nesne türü, kişi ("seçtiğim arkadaşlarla ortak olanlar"), takım, tarih, durum.
- `F2` Filtreler **kayıtlı görünüm** olarak saklanabilir ve kenar çubuğuna sabitlenebilir.
- `F3` Arkadaş filtresinde sadece arkadaş olunan kişiler seçilebilir.

### 5.4 Bağlantılar
- `B1` Sayfalar görevlere, rutinlere, hedeflere ve takiplere bağlanabilir. Görevler, rutinler ve takipler hedeflere bağlanabilir (`D8`). Rutinler takiplere bağlanabilir (`R14`).
- `B2` Bağlantının kendisi bir işlev taşımaz. Görünürlüğe etkisi §7'de tanımlıdır.
- `B3` Bir sayfanın metni içinde bir nesneye atıf yapmak (`@görev`) bağlantı **değildir** ve kimseye erişim vermez.

### 5.5 Takip ve kayıt (çekirdek motor)
- `T1` **Takip**, şu alanlardan oluşan bir tanımdır (ad ve isteğe bağlı açıklamayla birlikte):
  - **birim:** adet, dakika, sayfa, bölüm, kalori, TL…
  - **hedef değer**
  - **dönem:** günlük, haftalık, aylık, toplam veya hedef aralığı
  - **toplama yöntemi:** toplam, sayım, son değer, en yüksek değer
  - **yön:** artmalı (kitap sayfası) ya da sınırın altında kalmalı (bütçe, kalori)
- `T2` **Kayıt**, bir takibe girilen değerdir. İsteğe bağlı olarak kısa bir not taşıyabilir.
- `T3` ~~Kayıt notu, nesnenin süreç sayfasına tarihli bir satır olarak eklenir.~~ *(2026-12-06, sahip kararı, E7.7)* Kayıt notu kayıtla birlikte saklanır ve yalnız takibin kayıtlar listesinde görünür; sayfa oluşturmaz.
- `T4` Rutinler, görevler ve hedefler ilerleme hesabını bu motor üzerinden yapar. Ek modüller (kalori, dizi, bütçe…) da bu motorun özelleşmiş halleridir.
- `T5` Kullanıcı genel amaçlı bir "Takip" nesnesi oluşturabilir. Ürün pazarlamada ise "kitap takibi", "kurs takibi", "kalori takibi" gibi modüller olarak sunulur.

### 5.6 Süreç sayfası
- `S1` Her nesnenin isteğe bağlı bir süreç sayfası olabilir. İlk not yazıldığında otomatik oluşur. *(2026-12-06: kayıt notu artık süreç sayfası oluşturmaz, `T3`.)*
- `S2` Süreç sayfası bir defterin içinde durur:
  - kişisel nesnelerde kullanıcının varsayılan defterinde,
  - takım nesnelerinde takımın varsayılan defterinde.
- `S3` Nesne kartında ve detayında **son kayıt / son durum satırı** görünür ("Barre'da kaldım · 3 gün önce").

### 5.7 Aktivite geçmişi
- `A1` Nesneler üzerindeki her anlamlı değişiklik (oluşturma, tamamlama, atama, paylaşım, bağlama) aktivite olarak kaydedilir: kim, ne, ne zaman.
- `A2` Kullanıcı, sadece görebildiği nesnelerin aktivitelerini görür.

## 6. Modüller (çekirdek ürün)

### 6.1 Ana sayfa: "Bugün"
- `H1` Bugünün rutinleri; doğrudan buradan işaretlenebilir.
- `H2` Yaklaşan ve geciken görevler.
- `H3` Aktif hedefler: gerçekleşen ilerleme ve tempo.
- `H4` **Unutulanlar:** X gündür dokunulmayan aktif nesneler (X ayarlanabilir, varsayılan 7).
- `H5` Son durum satırlarıyla birlikte "Kaldığın yerden devam et" listesi.
- `H6` Açık bir Work Session varsa onun kısa görünümü.
- `H7` *(2026-12-11, sahip kararı, E7.8)* Bugün'ün üstünde bir **hızlı ekleme** alanı bulunur (N tuşu odaklar). Tek satırdan görev oluşturmaz (`G2`): Enter, yazılan metni başlık olarak taşıyan "Yeni görev" penceresini açar. Doğal dil ayrıştırma (`#etiket`, `@yarın`) yapılmaz (§17).

### 6.2 Görevler
- `G1` Bir görevde şunlar bulunur: başlık, açıklama, başlangıç ve bitiş tarihi (opsiyonel), etiketler, bağlı sayfalar, üyeler.
- `G2` Her görevin **en az 1 alt kırılımı** vardır. *(2026-12-06, sahip kararı, E7.7)* Alt kırılım eklenmeden görev oluşturulamaz; kullanıcı denerse alanın yanında uyarı çıkar (`UX2`). Başlıktan otomatik alt kırılım oluşturulmaz.
- `G3` Görevin tamamlanma yüzdesi = tamamlanan alt kırılım / toplam alt kırılım.
- `G3a` *(2026-12-11, sahip kararı, E7.8)* Görev satırındaki daire ve klavyede **X**, görevin **tüm alt kırılımlarını** tamamlar. Ardından 5 saniyelik "Geri al" bildirimi çıkar; geri alınınca yalnız bu işlemle tamamlanan alt kırılımlar eski hâline döner.
- `G4` Alt kırılımlara ayrıca bir veya birden fazla kişi atanabilir. Atanan kişilerden **biri** işaretlediğinde alt kırılım tamamlanmış olur.
- `G5` Göreve ortak eklendiğinde ortağa bir davet bildirimi gider. Ortak kabul ederse eklenir, reddederse hiçbir şey olmaz.
- `G6` **Kanban kişiseldir.**
  - Her kullanıcının kendi sütunları vardır ve özelleştirilebilir.
  - Bir görevin kullanıcının hangi sütununda durduğu sadece o kullanıcıyı ilgilendirir. Görevin gerçek ilerlemesini etkilemez (`G3`).
  - Kullanıcıya yeni bir ortak görev geldiğinde, görev o kullanıcının ilk sütununa düşer.
- `G6a` *(2026-12-06, sahip kararı, E7.7)* Kanban sütununun başlığında: sütunu renklendiren renk paleti, sütunu sola/sağa taşıyan oklar, ada dokununca açılan yeniden adlandırma alanı ve soluk ama hep görünen silme ikonu (ADR-0012). Silme onay ister; sütundaki görevler **Gelen kutusu**na taşınır. Gelen kutusu ilk sütundur; silinemez ve taşınamaz. Sütun için ayrı bir "seçenekler" menüsü yoktur.
- `G7` Görünümler: kanban ve takvim. *(2026-12-04, E7.6: liste görünümü kaldırıldı.)* Kartlarda görünür bir "Taşı" düğmesi yoktur; kart sürükle-bırakla taşınır, ekran okuyucu ve klavye ile "sütuna taşı" menüsü açılabilir (ADR-0012).

### 6.3 Rutinler
- `R1` Tekrar türleri:
  - günlük,
  - haftalık (seçili günler),
  - aylık (seçili günler, ör. 15 ve 20; "ayın son günü" de seçilebilir),
  - yıllık (seçili tarihler),
  - "her N günde/haftada bir".
- `R2` Başlangıç ve bitiş tarihi opsiyoneldir. Rutinin bir **saat dilimi** vardır; günün ne zaman bittiği bu saat dilimine göre belirlenir.
- `R3` **Günlük hedef sayısı:** bir rutin günde birden fazla kez yapılabilir (ör. su iç 8/gün). Varsayılan 1.
- `R4` **Kısmi tamamlama sayılır:** 8 hedefli bir günde 5 yapıldıysa, o gün 5 olarak sayılır (haftada 13/25 gibi).
- `R5` Ortak rutinlerde tamamlanma modu seçilir:
  - **Ortak sayaç** (`pool`): Kim yaparsa yapsın, ortak sayaca eklenir.
  - **Herkes ayrı** (`individual`): Her sorumlu kendi hedefini tamamlamak zorundadır.
  - *(2026-12-06, sahip kararı, E7.7)* Arayüzde modlar günlük hedefe göre cümleyle anlatılır. Hedef 1: "Biri yapsa yeter" / "Herkes yapmalı" / "Sırayla". Hedef N>1: "Toplam N kez (kim yaparsa)" / "Herkes N'er kez" / "Sırayla".
- `R5a` *(2026-12-06, sahip kararı, E7.7)* Tamamlanma modu plan gibi **sürümlüdür** (`R11`). Mod değişikliği bugünden itibaren geçerlidir; geçmiş günler kendi zamanındaki modla hesaplanır, ısı haritası ve streak bozulmaz. Bugün yapılmış kayıtlar kişiye ait olarak yeni moda taşınır.
- `R6` **Nöbet/rotasyon modu:** Her tekrarın sorumlusu, sıralı üye listesinden döner şekilde belirlenir (her tekrarda veya her hafta). Kişiler aralarında takas yapabilir.
- `R7` **Geçmişe dönük işaretleme** en fazla **3 gün** geriye yapılabilir. Bu kural sunucu tarafında, rutinin saat diliminde uygulanır.
- `R8` **Isı haritası:** GitHub katkı karelerine benzer bir görünüm. Kare rengi o günün tamamlanma oranına göre koyulaşır.
- `R9` **Streak:** Ardışık **planlanmış** tekrarların **tam** tamamlanmasıdır. Planlanmamış günler seriyi bozmaz, kısmi günler ise seriyi devam ettirmez. Bugünün tekrarı, gün bitene kadar seriyi bozmaz.
- `R10` Ortak rutinlerin streak'i ortaktır. Bunun için ayrı bir "ortak streak" özelliği yoktur.
- `R11` Rutinin planı değiştirildiğinde geçmiş tekrarlar ve geçmiş ısı haritası korunur.
- `R12` Bir rutine sayfa bağlanabilir ve kişiler (sorumlu, izleyici) eklenebilir. Rutinlerin alt kırılımı yoktur.
- `R13` Rutinler için hatırlatma saatleri tanımlanabilir (bildirim gönderilir).
- `R14` *(2026-12-06, sahip kararı, E7.7)* **Rutin–takip bağı:** Rutin oluşturulurken veya düzenlenirken "Takibe işle" seçilip bir veya birden çok takip bağlanabilir. Bağ yalnız rutinin ve takibin **sahibi aynı kişiyse** ve **üyeleri aynıysa** kurulur; karışık bağ yoktur (ortak rutin–kişisel takip gibi). Bağlıyken birine eklenen veya çıkarılan kişi diğerine de eklenir veya çıkarılır; işlemi yapan önceden uyarılır. Her tamamlamada tamamlayan kişiye miktar sorulur (son değer önceden dolu, "Kaydetme" seçilebilir) ve kayıt bağlı takiplere yazılır. Tamamlama geri alınınca kayıt silinir; kayıt silinince tamamlama kalır. Takibe kayıt girmek rutini tamamlamaz.
- `R15` *(2026-12-12, sahip kararı, E7.8)* Rutinler ekranındaki kartta bugünle biten **son 7 günün şeridi** görünür. Tam tamamlanan, kısmen yapılan (`R4`), yapılmayan ve planlanmamış günler birbirinden yalnız renkle değil, şekille de ayrılır. Şerit yalnız gösterir; geçmişe dönük işaretleme rutinin detayından yapılır (`R7`).

### 6.4 Hedefler
- `D1` Başlangıç ve bitiş tarihi **zorunludur**.
- `D2` Hedefe görevler, rutinler, takipler ve (modüller aracılığıyla) modül nesneleri bağlanabilir. Sayfa da bağlanabilir, ancak sayfalar ilerlemeye etki etmez.
- `D3` İlerleme, bağlı nesnelerin oranlarının **ortalamasıdır**; her nesne eşit ağırlıktadır. *(2026-12-06, sahip kararı, E7.7)* Elle ağırlık verilmez; büyük bir görev, alt kırılımlarıyla büyüklüğünü anlatır. Formüller [ARCHITECTURE.md §7](ARCHITECTURE.md)'de.
- `D4` İki gösterge birlikte gösterilir:
  - **Gerçekleşen:** tüm dönem üzerinden, ör. "%30".
  - **Tempo:** bugüne kadar beklenen ilerlemeye göre, ör. "Planın %95'indesin".
- `D5` Rutinler hedefe, sadece **hedef ve rutin tarih aralıklarının kesişimi** içindeki tekrarlarla katkı verir.
- `D6` Hedef ekranında her bağlı nesnenin katkısı ayrı ayrı görünür. Hesap açıklanabilir olmalıdır.
- `D7` *(2026-12-06, sahip kararı, E7.7)* Hedefin başlangıç ve bitiş tarihleri oluşturulduktan sonra da, tarihin yanındaki kalem ikonundan değiştirilebilir. İlerleme ve tempo yeniden hesaplanır.
- `D8` *(2026-12-06, sahip kararı, E7.7)* **Hedefe nesne bağlama:** Yalnız hedefin sahibi ve sorumluları bağlayabilir. Şu koşullardan biri sağlanmalıdır:
  - **K1:** Bağlayan hedefin sahibidir ve nesnenin de sahibidir.
  - **K2:** Nesnenin üyeleri hedefin üyeleriyle aynıdır. Bağlayanın nesnenin sahibi olması gerekmez.
  - **K3:** Bağlayan hedefin sahibi veya sorumlusudur; nesne kendisinindir ve kimseyle paylaşılmamıştır.
  - Hedefte olmayan birini içeren nesne bağlanamaz. Koşul sağlanmazsa sebebi alanın yanında söylenir (`UX2`).
- `D9` *(2026-12-06, sahip kararı, E7.7)* **Hedef yoluyla üyelik:** K1 ve K3 ile bağlanan nesneye hedefin üyeleri **izleyici** olarak, "hedef yoluyla" eklenir; bağlayan önceden uyarılır (`V7`). Hedefe yeni üye eklenince bu nesnelere de eklenir. Hedef yoluyla eklenen kişi hedefte kaldıkça nesneden çıkarılamaz. Hedeften çıkınca veya bağ kalkınca yalnız hedef yoluyla gelen üyelikleri düşer; doğrudan üyelikleri kalır.
- `D10` *(2026-12-06, sahip kararı, E7.7)* **Bekleyen erişim:** Hedefe sonradan eklenen kişi, sahibi başkası olan (K2 ile bağlanmış) bir nesneyi göremiyorsa nesnenin sahibine "Bu kişiyi de ekle" isteği gider. Kabul edilene kadar kişi o nesneyi hedefte görmez (`V9`), hedefin toplam yüzdesini görür. Hedef ekranında kişinin avatarında sarı bir uyarı üçgeni görünür; dokununca veya üstüne gelince "X'i göremiyor, sahibinin onayını bekliyor" yazar.
- `D11` *(2026-12-12, sahip kararı, E7.8)* **Tamamlandı durumu:** Hedefin sahibi ve sorumluları hedefi elle "tamamlandı" olarak işaretler ve yeniden açabilir. Hedef kendiliğinden tamamlanmaz; ilerleme ve tempo hesabı (`D3`, `D4`) ile bağlı nesneler bundan etkilenmez. Tamamlanan hedef Hedefler ekranında "Tamamlanan" sekmesinde durur, Bugün'ün aktif hedeflerinde (`H3`) görünmez. Tamamlama aktivite olarak kaydedilir (`A1`).
- `D12` *(2026-12-12, sahip kararı, E7.8)* **Oluştururken hedef seçimi:** Yeni görev ve yeni rutin pencerelerinde isteğe bağlı bir "Hedef" alanı bulunur. Yalnız kullanıcının bağlayabileceği (`D8`), tamamlanmamış hedefler önerilir. Hedefin başka üyeleri varsa bağlamadan önce uyarılır (`D9`, `V7`). Bağlama başarısız olursa nesne yine oluşur ve kullanıcıya söylenir.

### 6.5 Takipler
- `K1` Kullanıcı genel bir takip oluşturabilir (`T1`). Kayıt girerken değeri ve isteğe bağlı bir notu yazar.
- `K2` "Sınırın altında kalmalı" yönündeki takiplerde (bütçe, kalori) dönem içi kullanım ve kalan miktar gösterilir.
- `K3` Takip geçmişi grafikle gösterilir.
- `K4` *(2026-12-06, sahip kararı, E7.7)* Kayıt (kaydı giren veya takibin sahibi) ve takip (sahibi) silinebilir. Silinen takip çöp kutusuna gider (`N4`).
- `K5` *(2026-12-06, sahip kararı, E7.7)* Takip tek ekranda oluşturulur. Önce hazır kalıplar sunulur: **Biriktir**, **Sınırda kal**, **Kaç kez yaptım**, **Son değeri izle**, **En iyi değerim**. Form "Her hafta en az 3 kez" gibi cümle şeklinde doldurulur, dönemler günlük dille anlatılır. Toplama yöntemi gibi teknik seçenekler kapalı bir "Gelişmiş" bölümündedir.

### 6.6 Defterler ve sayfalar
- `Y1` Not modülünün yapısı **Defter → Sayfa** şeklindedir. Bir kullanıcının birden fazla defteri olabilir.
- `Y2` İki sahiplik türü vardır:
  - **Kişisel defter:** Sahibi kişidir. Varsayılan olarak sadece sahibi görür. Sahibi, arkadaşlarını deftere ekleyebilir; bu durumda defter UI'da "ortak" rozetiyle görünür. *(2026-12-06, sahip kararı, E7.7)* Sahip, deftere eklemeden **tek bir sayfaya** da kişi ekleyebilir (`Y7`).
  - **Takım defteri:** Sahibi takımdır. Görünürlük defter bazında seçilir: tüm takım veya seçili kişiler.
- `Y3` Sayfalar gerçek zamanlı olarak birden fazla kişi tarafından düzenlenebilir. **Hiçbir koşulda veri kaybı olmaz.** Canlı imleçler gösterilir ve sürüm geçmişinden eski bir sürüme dönülebilir.
- `Y4` Zengin metin desteklenir: başlıklar, listeler, yapılacaklar listesi, kod, alıntı, tablo. *(2026-12-06, sahip kararı, E7.7)* Tabloda satır ve sütun eklenir ve silinir; tablo içinde tablo oluşturulamaz; hücredeki metin satır kaydırır, içerik alanından taşmaz. Araç çubuğunda imlecin bulunduğu biçim seçili görünür. Dış kaynak embed'leri de desteklenir: YouTube, Google Drive, Spotify, SoundCloud ve link önizlemesi. *(2026-12-12, sahip kararı, T8.1.6)* Yeni istemcide oynatıcılar uygulamanın içinde oynatılmaz: kapak, başlık ve kaynağı gösteren bir kart olur, dokununca içerik tarayıcıda ya da kendi uygulamasında açılır. **Dosya yükleme yoktur** (bkz. §17).
- `Y5` Sayfa sahipliği: Sayfanın sahibi, bağlı olduğu defterin sahibidir. **Düzenleme yetkisi sahiplik değildir** (bkz. §7).
- `Y6` *(2026-12-04, E7.6)* Yerleşim: geniş ekranda **defter → sayfa listesi → açık sayfa**. Ana kenar çubuğunun yanında bir iç sol menü bulunur: en üstte açık defterin adı ve defterler arası açılır geçiş (yeni defter ve defter ayarları dahil), altında o defterin sayfaları; açık sayfa sağda durur. Son açılan defter ve sayfa hatırlanır, adres (URL; uygulamada `routune://` bağlantısı, `UX3`) defteri ve sayfayı taşır. Dar ekranda defter → sayfalar → sayfa sırasıyla ilerlenir.
- `Y7` *(2026-12-06, sahip kararı, E7.7)* **Varsayılan defter ve paylaşılan sayfa:** Her kullanıcının silinemeyen (yeniden adlandırılabilir) bir varsayılan defteri vardır. Bir kişiyle paylaşılan sayfa, o kişinin varsayılan defterinde görünür. Sahip olmayan kişi için sayfanın defterdeki yeri yalnız kendisine ait bir **yerleşimdir**; kimseye erişim vermez ve sahipliği değiştirmez (`Y5`).
- `Y8` *(2026-12-06, sahip kararı, E7.7)* **Sayfa taşıma:** Sahip, sayfasını kendi defterleri arasında taşıyabilir. Ortak bir deftere taşıyınca o defterin üyeleri sayfaya erişim kazanır (önce `V7` uyarısı); ortak defterden çıkarınca erişimi kalkacak kişiler önceden gösterilir. Sahip olmayan kişi, yerleşimini yalnız kendi özel defterleri arasında taşıyabilir.
- `Y9` *(2026-12-06, sahip kararı, E7.7)* Sayfanın üstünde sabit bir çubuk bulunur: bağlı nesneler küçük çipler halinde, eklenen kişiler avatarlarıyla, o an sayfayı açık tutanlar soldan sağa yeşil bir noktayla. Bağlama seçicisinde her sonucun türü (görev, rutin, hedef, takip) görünür.

### 6.7 Work Session
- `W1` Bir oturum, kullanıcı **"Oturumu kapat"** diyene kadar açık kalır. Oturum, ardışık **dilimlerden** oluşur.
- `W2` Dilim modları:
  - **pomodoro** (geri sayım; çalışma, kısa mola ve uzun mola süreleri ayarlanabilir ve *(2026-12-06)* oturum içinde sonradan da değiştirilebilir),
  - **kronometre** (ileri sayım),
  - **mola**.
- `W3` Bir dilim oluşturulurken isteğe bağlı olarak bir nesne seçilir (görev, rutin, takip…). Duraklatıldığında veya durdurulduğunda bağlı nesne değiştirilebilir; bu değişiklik **yeni bir dilim** başlatır.
- `W4` Oturumun altında dilimlerin log'u görünür ("45 dk · Gitar kursu → 5 dk mola → 25 dk · Rapor"). *(2026-12-06, sahip kararı, E7.7)* Duraklatma, devam ve durdurma saatleriyle birlikte loglanır; her dilimin çalışma ve mola süresi görünür.
- `W5` Work Session **hiçbir şeyi kendiliğinden tamamlamaz**. Süreler istatistik olarak kaydedilir: günlük toplam, nesne bazında toplam, geçmiş oturumlar. *(2026-12-06)* Nesne bazında: toplam süre, oturum sayısı ve ortalama oturum süresi; bugün, bu hafta ve tümü.
- `W6` **Ortak oturum:**
  - Arkadaşlar veya aynı nesnenin üyeleri aynı timer'ı görür. Herkes duraklatabilir ve durdurabilir.
  - Bağlı nesneyi her katılımcı **kendisi** seçer, herkesin log'u kendine aittir.
- `W7` *(2026-12-04, E7.6)* Yerleşim: geniş ekranda oturum (zamanlayıcı, kontroller, dilim log'u) solda; bugünün toplamı, nesne bazında toplam ve geçmiş oturumlar (`W5`) sağda dar, daraltılabilir widget'lardadır. İstatistik için ayrı bir sayfa yoktur. Dar ekranda widget'lar oturumun altında katlanabilir bölümlerdir.
- `W8` *(2026-12-06, sahip kararı, E7.7)* Pomodoro süresi bitince ne olacağı **oturumun** bir ayarıdır: "Durdur ve kaydet" (varsayılan) veya "Saymaya devam et" (aşan süre ayrıca gösterilir).
- `W9` *(2026-12-06, sahip kararı, E7.7)* Pomodoro bitince bildirim gönderilir; isteğe bağlı olarak zil sesi çalar.
- `W10` *(2026-12-06, sahip kararı, E7.7)* Work Session'a girince önce açık oturumların listesi görünür (kişisel ve ortak); oturum açma ve katılma buradan yapılır. Ortak oturum daveti bildirim merkezine düşer. Biri oturumu herkes için kapatınca diğerlerine "Oturum kapandı" ve "Oturumlara dön" gösterilir.

### 6.8 Takvim
- `C1` Uygulamanın kendi takvim görünümü vardır: görevlerin başlangıç/bitiş tarihleri, rutin tekrarları ve hedef aralıkları (gün, hafta ve ay görünümleri).
- `C2` Dış takvim entegrasyonu ilerideki bir fazda gelecek (bkz. ROADMAP): iCal feed, ardından Google ve Apple Takvim.

### 6.9 Global arama
- `AR1` Tüm nesne başlıkları, açıklamalar, sayfa içerikleri ve etiketler aranabilir. Türkçe dil desteği vardır.
- `AR2` Sonuçlar **sadece kullanıcının görebildiği** nesnelerden gelir.

### 6.10 Şablonlar *(2026-12-06, sahip kararı, E7.7)*
- `ŞB1` Şablonlar yalnız **hedef şablonudur**. Görev, rutin, takip ve defter için ayrı şablon yoktur.
- `ŞB2` Hedef şablonu, hedefi ve bağlı görevlerini (alt kırılımlarıyla), rutinlerini, takiplerini ve sayfa iskeletlerini, hedefin başlangıcına göre göreli tarihlerle taşır. "Bu hedefi şablon olarak kaydet" ile oluşturulur. Şablondan oluşturulan her şey kullanıcının sahipliğindedir ve birbirine bağlıdır.
- `ŞB3` Şablon seçili arkadaşlarla veya tüm arkadaşlarla paylaşılır (`V1`). Şablon ekranında "Paylaştıklarım" ve "Benimle paylaşılanlar" bölümleri vardır. Herkese açık galeri sürüm işidir.

## 7. Paylaşım ve görünürlük kuralları

Bu bölüm ürünün en kritik bölümüdür. Her kural, sunucu tarafında otomatik testlerle güvence altına alınmalıdır.

- `V1` **Paylaşım ön koşulu:** Bir kişiyle nesne paylaşmak için o kişiyle **arkadaş** olmak veya **aynı takımda** olmak gerekir.
- `V2` **Sayfayı görebilenler** = defterin üyeleri ∪ sayfanın üyeleri *(2026-12-06, `Y7`)* ∪ sayfanın bağlı olduğu **her** nesneyi görebilenler.
- `V3` Bağlantı yoluyla (miras) gelen erişim, kişinin bağlı nesnedeki rolünü izler: *(2026-12-06, sahip kararı, E7.7)* nesnenin sahibi ve sorumlusu sayfayı **görüntüler ve düzenler**, izleyicisi yalnız **görüntüler**. Miras erişim paylaşma, bağlama, üye yönetimi ve silme yetkisi **vermez**. Sayfaya bağlanan nesne, sayfayı gören diğer kişilere açılmaz; bağlarken bu bilgi gösterilir.
- `V4` **Sayfayı bir nesneye bağlama** yetkisi sadece sayfanın sahibinde vardır. Takım sayfalarında bu yetki, yetkilendirilmiş rollere de verilebilir. Bağlayan kişinin hedef nesneyi de görebiliyor olması gerekir.
- `V5` **Ortak bir nesneye üye ekleme** yetkisi sadece nesnenin sahibinde vardır. Takımlarda bu yetki rol matrisinden ayarlanır.
- `V6` Bir sayfayı veya nesneyi **silme** yetkisi sadece sahipte vardır.
- `V7` **Önceden uyarı:**
  - Görünürlüğü genişletecek her eylemden önce, kimlerin yeni erişim kazanacağı açıkça gösterilir ve onay istenir. Örnek: *"Bu sayfayı bağlarsan Ayşe ve Mehmet de görebilecek."*
  - Bu durum, bağlı sayfaları olan bir nesneye üye eklerken de geçerlidir. Örnek: *"Bu göreve bağlı 2 sayfa da bu kişiyle paylaşılacak."*
  - *(2026-12-06)* Uyarı yeni erişim kazanılacak nesneleri adları ve türleriyle listeler; üye eklenen nesnenin kendisi sayılmaz. Kimse yeni erişim kazanmıyorsa uyarı gösterilmez.
- `V8` **Otomatik yeniden hesaplama:** Şu durumlardan herhangi birinde erişim yeniden hesaplanır: bağlama ya da bağlantı kaldırma, üye ekleme ya da çıkarma, defter üyeliği değişikliği, takım rolü değişikliği, takım nesnesinin görünürlük modunun değişmesi. Kaldırılan bir bağlantıyla gelen erişim **otomatik olarak düşer**.
- `V9` **Gizli bağlantılar görünmez:** Bir sayfayı görebilen ama bağlı olduğu nesneyi göremeyen kişi, o bağlantının **varlığından bile haberdar olmaz**. Başlık, sayı veya "erişiminiz olmayan bağlantı" gibi bir ibare gösterilmez.
- `V10` **Erişim kaybı:** Erişimi kalkan bir kullanıcının açık oturumları anında kesilir. Örneğin açık bir sayfa düzenleme bağlantısı varsa sonlandırılır.
- `V11` **"Bunu neden görüyorum?"** Kullanıcı bir nesneye hangi yoldan eriştiğini görebilir: sahip, üye, takım rolü veya bağlantı.
- `V12` **Takım nesnelerinin görünürlük modu** oluşturulurken seçilir:
  - **Tüm takım**,
  - **Sadece atananlar.** Bu modda oluşturan kişi, atananlar ve yönetici ile üstündeki roller görür.
- `V13` **Sahibin erişimi düşen bağlantı kalkar:** Sayfa sahibi, sayfasının bağlı olduğu bir nesneyi artık göremiyorsa o bağlantı otomatik olarak kaldırılır ve bağlantıyla gelen erişim düşer (V8). Böylece sahibin göremediği (V9) bir bağlantı, sayfayı başkalarına açık bırakmaz.

## 8. Arkadaşlık ve sosyal özellikler

- `AK1` Arkadaşlık isteği gönderilebilir, kabul veya reddedilebilir. Arkadaşlıktan çıkarma ve **engelleme** yapılabilir.
- `AK2` İstek spamına karşı hız sınırı uygulanır. Reddedilen bir isteğin bekleme süresi dolmadan aynı kişiye tekrar istek gönderilemez. Engellenen kişi istek gönderemez, dürtemez ve paylaşım yapamaz.
- `AK3` **Dürtme:** Bir kişi aynı kişiyi günde en fazla **1 kez** dürtebilir.
- `AK4` **Emoji tepkisi:** Arkadaşların tamamladığı rutinlere, görevlere ve kayıtlara emoji ile tepki verilebilir.
- `AK5` Arkadaşla ortak takip edilen nesnelerde (ör. dizi) iki tarafın ilerlemesi yan yana görünür.
- `AK6` *(2026-12-06, sahip kararı, E7.7)* **Kullanıcı adı:** Kayıtta ad yerine kullanıcı adı alınır; ayrı bir görünen ad yoktur. Boşluk içermez; harf (Türkçe dahil), rakam, `.` ve `_` içerebilir. Büyük/küçük harfe ve Türkçe karakterlere duyarsız benzersizdir: `ı/i`, `ö/o`, `ü/u`, `ç/c`, `ş/s`, `ğ/g` aynı harf sayılır (`Ali`, `ALİ`, `alı`, `Çağrı`, `cagri` gibi adlar çakışır). Kullanıcı adı yazıldığı gibi gösterilir. Ayarlar'dan değiştirilebilir; bırakılan ad 30 gün başkasına verilmez. Arkadaş ekleme ve kişi arama yalnız kullanıcı adıyla yapılır; e-posta gizlidir ve hiçbir yerde başka kullanıcıya gösterilmez.

## 9. Takımlar

- `TK1` Takım oluşturulabilir. Takımın bir adı, rengi ve isteğe bağlı bir logosu olur.
- `TK2` **Katılım:** Takıma eklenen kişiye bildirim gider. Kişi kabul ederse takıma katılır, reddederse katılmaz. Takım içi atamalar ise onaysız, doğrudan yapılır.
- `TK3` Roller: **admin, yönetici, üye, misafir.** Admin, **rol × yetki matrisini** düzenler. Matristeki yetkilere örnekler: nesne oluşturma, atama yapma, üye davet etme, takım etiketi yönetme, takım defteri oluşturma, aktivite log'unu görme.
- `TK4` Yöneticinin oluşturduğu nesnelerde sorumlular ayrıca seçilir. Oluşturan kişi sorumlu olmak zorunda değildir (`N3`). Yönetici ve üstündeki roller, tamamlanma durumunu her zaman görebilir.
- `TK5` **Takım ayarları sayfası:** Admin ve yöneticiler üyeleri, rolleri, yetki matrisini, etiketleri ve defterleri buradan yönetir. Bu bir workspace değil, bir ayarlar ekranıdır.
- `TK6` **Takım panosu:** Takım filtresiyle açılan bir görünüm. Takımın aktif hedefleri, rutin uyumu, geciken görevler ve aktivite log'u burada görünür.
- `TK7` Bir kişi takımdan ayrıldığında takıma ait nesneler takımda kalır ve kişinin bu nesnelere erişimi düşer.

## 10. Bildirimler

- `BL1` Kanallar:
  - uygulama içi bildirim merkezi,
  - push (masaüstü ve mobil),
  - e-posta (kritik bildirimler ve özetler için).
- `BL2` Bildirim türleri: davetler (görev, rutin, hedef, defter, sayfa ve oturum ortaklığı, takım katılımı), daveti reddedilen kişiye red bildirimi (arkadaşlık istekleri hariç; *2026-12-06*), atamalar, rutin hatırlatmaları, dürtme, emoji tepkisi, paylaşım değişiklikleri, "unutulanlar" hatırlatması, haftalık özet.
- `BL3` Kullanıcı her bildirim türü için kanal tercihini ayarlayabilir.
- `BL4` *(2026-12-06, sahip kararı, E7.7)* Okunan bildirimler ana listeden çıkar ve "Okundu" sekmesinde görünür. Yanıtlanmış bir davetin bildiriminde Kabul/Reddet düğmeleri kalmaz, sonuç yazar.

## 11. Özetler

- `OZ1` **Haftalık özet:** Tamamlanan rutinler, streak'ler, hedeflerdeki ilerleme, nesne bazında Work Session süreleri ve unutulanlar.
- `OZ2` **Wrapped:** Biten haftanın, ayın ve yılın görsel özeti. Paylaşılabilir bir görsel olarak dışa verilir (ADR-0026).
- `OZ3` Wrapped, haftalık özetle (`OZ1`) aynı hesapları kullanır: tamamlanan görevler ve rutinler, en uzun streak, hedeflerdeki ilerleme, Work Session süreleri.
- `OZ4` Wrapped yalnız kişinin kendi verisini ve görebildiği nesneleri içerir (`V1`–`V12`). Paylaşılan görselde yalnız toplamlar ve kişinin sahibi olduğu nesnelerin başlıkları yer alır; başkalarının nesne başlıkları görsele girmez.
- `OZ5` Ana sayfada biten dönemin Wrapped kartı, sonraki dönem boyunca görünür.
- `OZ6` Wrapped görseli cihazda üretilir; sunucuda görsel saklanmaz (`§17`, dosya yükleme yok).

## 12. Ek modüller

- `M1` Ek modüller çekirdek motorun üzerine kurulur. Kullanıcı veya takım bazında açılıp kapatılabilir. İleride ücretli paketlere dahil edilebilir.
- `M2` İlk modül paketi:
  - **Abonelik takibi:** Yenileme tarihleri, aylık veya yıllık tekrar ve hatırlatma. Abonelik ücreti bütçeye otomatik kayıt olarak düşer.
  - **Aylık bütçe takibi:** "Sınırın altında kalmalı" yönünde bir takip. Kategori bazlı olabilir.
- `M3` Sonraki modüller: kalori takibi, dizi/film takibi (arkadaşla ortak ilerleme), kitap ve kurs takibi, eşya takibi ("evde neyi nereye koydum").

## 13. Hesap, mahremiyet ve yasal

- `HS1` Kayıt yöntemleri: e-posta + şifre, Google ile giriş, Apple ile giriş.
- `HS2` **Hesap silme akışı:**
  1. Kullanıcıya, sahibi olduğu ortak nesnelerin sahipliğini devretmesi veya ortaklıklardan çıkması için rehberlik edilir.
  2. Kullanıcı bunları yapmazsa, **30 gün** sonra sahiplik en eski ortağa otomatik devredilir ve hesap silinir (KVKK/GDPR silme hakkı).
- `HS3` Kullanıcı verilerini dışa aktarabilir (JSON ve Markdown).
- `HS4` Ürün tıbbi kayıt sistemi değildir ve o şekilde konumlandırılmaz.
- `HS5` Gizlilik politikası ve KVKK aydınlatma metni, kapalı betadan önce hazır olmalıdır.
- `HS6` *(2026-12-06, sahip kararı, E7.7)* Ayarlar'da kullanıcı adı (`AK6`) ve şifre değiştirilebilir. Şifre değişince diğer oturumlar kapanır.

## 14. Bağlantı politikası (sadece çevrimiçi)

- `BP1` Uygulama açılırken bağlantı yoksa içeriğe girilmez. "Bağlantı yok" ekranı ve "Tekrar dene" butonu gösterilir. Önbellekten de bir şey gösterilmez.
- `BP2` Uygulama açıkken bağlantı koparsa, ekranı kapatan bir katman çıkar ("Bağlantı koptu, yeniden bağlanılıyor…") ve hiçbir işlem yapılamaz. Bağlantı geldiğinde katman kalkar ve veriler tazelenir.
- `BP3` Kopma anında gönderilmekte olan bir işlem sessizce kaybolmaz: ya onaylanır ya da "kaydedilemedi" hatası gösterilir. Formda yazılanlar korunur.
- `BP4` Bir sayfada kopmadan hemen önce yazılan değişiklikler, bağlantı gelince otomatik olarak gönderilir.
- `BP5` Bağlantı kontrolü saniye başı yapılmaz. Kontrol, işletim sistemi olayları, WebSocket canlılık sinyali ve başarısız istekler üzerinden yapılır.

## 15. Platformlar ve dağıtım

- `PL1` *(2026-12-12, sahip kararı, ADR-0032)* Platformlar: **macOS, Windows, Android ve iOS**. Hepsi tek bir Rust + Slint kod tabanından çıkar; WebView ve tarayıcı motoru kullanılmaz. iOS **dağıtılmaz**, derlemeye ve dağıtıma hazır tutulur. **Linux ve web kapsam dışıdır.**
  - Web uygulamasına yeni geliştirme yapılmaz ve yeni sürüm yayınlanmaz. Canlıdaki son sürüm, yeni uygulama hazır olup kullanıcılar geçene kadar açık kalır (T8.9.6).
- `PL2` *(2026-12-12, sahip kararı)* Arayüz baştan dört platform için yazılır ve dar ekran, dokunma, klavye ve ekran okuyucu her ekranda birlikte ele alınır. Yeni uygulama, eskisinin karşıladığı her kuralı karşılamadan onun yerini almaz (T8.9.2).
- `PL3` **Kapalı beta** eş-dost çevresiyle yapılır. *(2026-12-12)* Dağıtım için `.dmg` (macOS), `.exe` (Windows) ve `.apk` (Android) üretilir. Güncellemeler yeni paketle gelir: masaüstü kendini günceller, Android yeni paketi bulup kurulumu başlatır.
  - Masaüstü paketlerinde Apple ve Windows kod imzası yoktur (ADR-0026). İşletim sistemi uyarıları kurulum notlarında anlatılır.
- `PL4` Mağaza yayını yoktur: App Store yayını askıda, Play Store yayını yapılmaz (ADR-0026).

## 16. Gelir modeli (taslak)

- `GM1` Freemium + abonelik. Ücretli paket adayları: ek modül paketleri, takım özellikleri, gelişmiş özetler ve istatistikler, ileride dosya yükleme kotası.
- `GM2` **Kısıt:** Apple ve Google, uygulama içinde satılan dijital aboneliklerde kendi ödeme sistemlerinin kullanılmasını şart koşar. Bu yüzden mobilde mağaza içi satın alma (IAP) gerekir; masaüstünde ödeme sağlayıcı (Stripe vb.) kullanılabilir. Detaylar monetizasyon fazında netleşecek.
- `GM3` Paket içerikleri ve fiyatlar henüz belirlenmedi.

## 17. Kapsam dışı ve backlog

**Kapsam dışı (kararlaştırıldı):**
- Çevrimdışı kullanım (`BP1`–`BP5`).
- Yapay zekâ özellikleri: maliyet nedeniyle şimdilik yok.
- Dosya, ses ve fotoğraf yükleme: embed ile çözülür.
- Tıbbi kayıt kullanımı.

**Backlog (sonraki fazlar):**
- Notion'dan tek yönlü içe aktarma (Notion → uygulama).
- Google ve Apple Takvim ile iki yönlü entegrasyon.
- Doğal dille nesne oluşturma.
- Kotalı dosya yükleme (ücretli).
- Zanzibar tabanlı yetki servisine geçiş (sadece ölçek gerektirirse).
- Todoist, Habitica ve benzeri uygulamalardan içe aktarma.
