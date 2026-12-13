# Routune — tasarım teslim paketi (Tasarım dili 1.0)

Bu klasör Routune'un yeni arayüz tasarımını içerir. Amaç: uygulamanın mevcut görünümünü bu tasarıma çevirmek. **Bu dosyalar çalışan kod değil, referans kaynaktır.** Değerleri (renk, boşluk, köşe, yazı boyutu) buradan birebir al; yapıyı projenin kendi bileşen sistemiyle kur.

Görsel önizleme (tasarım tuvali): https://claude.ai/code/artifact/c4b33592-34a8-46d9-9a5b-154ca8241841

> **Tek kaynak:** yeni istemcinin teması derlemede `tokens/tokens.css`'ten üretilir; değer orada değişir. Dosyanın "Bileşen durumları" bölümü pakete sonradan, `EtkilesimDurumlari` ekranından eklendi (T8.3.1).
>
> **Uygulama hedefi (ADR-0032):** tasarım Slint bileşenleri olarak kurulur (E8.3). Aşağıdaki CSS, Tailwind ve HTML notlarından yalnız değerler ve davranış alınır; `<button>`, `aria-label`, `lang="tr"` gibi web karşılıkları Slint'in erişilebilirlik rolleri, etiketleri ve dil ayarıyla sağlanır.

---

## Klasör yapısı

```
tokens/
  tokens.css            CSS değişkenleri (Gündüz + Akşam teması), temel stiller
  tailwind.preset.js    Aynı değerler Tailwind ön ayarı olarak (CSS değişkenlerine bağlı)
ekranlar/
  temel/
    TasarimDili-Temeller.dc.html     İlkeler, ses ve ton, renk paleti, tür renkleri
    TasarimDili-YapiTaslari.dc.html  Tipografi, aralık, köşe, derinlik, temel bileşenler, hareket, erişilebilirlik
    Bugun-Masaustu.dc.html           Bugün ekranı (Gündüz)
    Bugun-Mobil.dc.html              Bugün ekranı, mobil 390 px (Akşam teması)
  bilesenler/
    Sidebar.dc.html                  Kenar menü (prop: active = bugun | gorevler | rutinler | …)
    Topbar.dc.html                   Üst çubuk (arama, takvim, bildirim, profil)
  sayfalar/
    Gorevler.dc.html                 Pano görünümü, filtreler, kart, sütun ekle
    Rutinler.dc.html                 Rutin kartları, +1, son 7 gün, seri
    Hedefler.dc.html                 Hedef kartı, ilerleme halkası, bağlama, açıklama paneli
    Takipler.dc.html                 Otomatik takip (çalışma süresi) + takip türü seçimi
    CalismaOturumu.dc.html           Oturum başlatma, istatistikler, geçmiş
    CalismaOturumu-OdakModu.dc.html  Aktif oturum, tam ekran sayaç (Akşam teması)
    Defter.dc.html                   Sayfa listesi + editör + "/" blok menüsü
  pencereler/
    YeniGorev.dc.html                Yeni görev penceresi
    YeniRutin.dc.html                Yeni rutin penceresi
    GorevDetay.dc.html               Sağdan açılan görev detayı paneli
    KomutPaleti.dc.html              ⌘K komut paleti
    EtkilesimDurumlari.dc.html       Tüm hover / basılı / odak / devre dışı / yükleniyor durumları,
                                     form hataları, pano kartı durumları, menü, bildirim, onay, boş durumlar
```

## .dc.html dosyalarını okuma

- Her dosya tek bir ekranın HTML'i. Stiller **satır içi** (`style="…"`) yazılı; değerler oradan okunur.
- `<x-dc>` sarmalayıcıdır, görmezden gel. `<helmet>` içinde yazı tipi bağlantısı ve hover sınıfları (`.btn-p:hover` vb.) var.
- `<dc-import name="Sidebar" active="gorevler">`: `bilesenler/Sidebar.dc.html` bileşeninin o noktaya yerleştiği anlamına gelir.
- `Sidebar.dc.html` içindeki `<sc-for>`, `<sc-if>` ve `{{ … }}`: döngü, koşul ve değer yer tutucusu. Menü öğelerinin listesi ve etkin öğe stili dosyanın altındaki `renderVals()` içinde.
- `<script src="./support.js">` ve `data-dc-script` bloğu tasarım aracına ait; uygulamaya taşınmaz.
- Pencere dosyalarında arkadaki gri kutular yalnızca bağlamı göstermek için; uygulanacak olan pencerenin kendisi.

## Uygulama sırası (önerilen)

1. **Tasarım değişkenleri:** `tokens/tokens.css` (veya Tailwind ön ayarı). Yazı tipleri: Bricolage Grotesque (başlık), Figtree (metin), Newsreader (yalnızca defter metni).
2. **Temel bileşenler:** Button (birincil, ikincil, sessiz, yumuşak, tehlikeli × varsayılan, hover, basılı, odak, devre dışı, yükleniyor), Input, Textarea, Select, Checkbox, Switch, SegmentedControl, FilterPill, Badge, Card, TaskCircle, RoutinePips, Tooltip, Menu, Toast, Dialog, Drawer, EmptyState. Referans: `pencereler/EtkilesimDurumlari.dc.html` ve `temel/TasarimDili-YapiTaslari.dc.html`.
3. **Uygulama iskeleti:** kenar menü (Odak / Takip / Düzen grupları, Arşiv ve Çöp altta), üst çubuk.
4. **Ekranlar:** Bugün → Görevler → Rutinler → Hedefler → Takipler → Çalışma oturumu (+ odak modu) → Defter.
5. **Pencereler:** Yeni görev, Yeni rutin, Görev detayı, ⌘K.
6. **Akşam teması, geçişler, klavye kısayolları.**

## Kurallar

- **Değerleri yuvarlama.** Dosyadaki px, renk ve gölge değerlerini birebir kullan; uygun bir değişken varsa onu kullan.
- **Örnek veri gerçek veri değildir.** Ekranlardaki içerik (deneme8, rutin12, proje teslimi, tarihler, sayılar) yalnızca örnek. Her şey mevcut API/veri katmanından gelmeli. `[alt adım adı]` gibi köşeli parantezli metinler yer tutucudur.
- **Mevcut davranışı bozma.** Bu iş görsel bir yeniden tasarım; veri modeli ve API'ye ancak bir ekran gerçekten gerektiriyorsa dokun ve bunu ayrıca belirt.
- **Durumlar zorunlu.** Her etkileşimli öğe hover, basılı (`active`), klavye odağı (`focus-visible`) ve devre dışı durumlarını içerir. Geçişler 150 ms ease-out.
- **Erişilebilirlik:** gerçek `<button>`, `<a>`, `<label>` kullan; simge düğmelerinde `aria-label`; dokunma alanı en az 44 × 44 px; metin kontrastı en az 4.5:1; durum hiçbir zaman yalnızca renkle anlatılmaz.
- **Duyarlı tasarım:** masaüstü ekranlar 1440 px'te çizildi; dar ekranda kenar menü alta veya çekmeceye iner. Mobil düzen için `temel/Bugun-Mobil.dc.html` örnek alınır (alt sekme çubuğu + ortada "+" düğmesi).
- **Türkçe büyük harf:** sayfada `lang="tr"` olmalı (`text-transform: uppercase` ile i → İ).
- **Sayılar** `font-variant-numeric: tabular-nums` ile.

## Metin değişiklikleri (ses ve ton)

| Yer | Şimdi | Yeni |
|---|---|---|
| Bugün başlığı | Bugün | İyi akşamlar/İyi günler, {ad} + günün tek cümlelik özeti |
| Geciken bölümü | Gecikenler | Önce bunu hallet |
| Gecikme bilgisi | 1 gün gecikti | Dün bitecekti |
| Rutin eylemi | İşaretle | +1 (aria-label: "… bir tekrar ekle") |
| Boş: yaklaşan | Önümüzdeki 7 günde bitecek görev yok. | Önümüzdeki 7 gün sakin. Küçük bir görev planlamak için iyi bir zaman. |
| Boş: hedef | Bugün süren hedef yok. | Şu an süren bir hedefin yok. + "Hedef oluştur" |
| Pano sütunu | In progress | Sürüyor |
| Üst çubuktaki etiketler | task · not · rutin · hedef · görev | Üst çubuktan kaldırıldı; tek dil, tek kavram: Görev, Rutin, Hedef, Not |
| Alt kırılım | 0/1 alt kırılım | 0/1 alt adım |

## Tasarımda olan, uygulamada henüz olmayan şeyler

Bunlar görsel değişimden ayrı işlerdir; ayrı ele alınmalı ve onay alınmadan veri modeline eklenmemelidir:

- Hızlı ekleme alanında doğal dil ayrıştırma (`#etiket`, `@yarın`, `!önemli`)
- Görevlerde pano / liste geçişi ve hızlı filtreler
- Rutinlerde "belirli günler" ve "haftada X kez" sıklıkları, günlük tekrar sayısı, hatırlatma saati
- Rutin kartında son 7 gün ve seri
- Takip türleri (sayı, evet/hayır, süre, ölçek)
- Odak modunda not satırı (not, oturum bitince Gelen kutusuna eklenir) ve +5 dk
- Defterde "/" blok menüsü, "Görev oluştur" bloğu
- ⌘K komut paleti ve klavye kısayolları (N yeni görev, R yeni rutin, O oturum, J/K satır gezme, X tamamla)
- Tamamlama sonrası "Geri al" bildirimi
