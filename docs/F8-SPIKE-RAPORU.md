# F8 geçiş kapısı: spike raporu

T8.1.6 (#678) · 2026-12-12 · Durum: **onaylandı** (sahip, 2026-12-12)

## Sonuç ve öneri

Slint'e geçiş teknik olarak yapılabilir; en büyük risk olan kendi editörümüz çalıştı ve bugünkü web editörüyle aynı sayfayı birlikte düzenledi. **Öneri: E8.2'ye geçilmesi.** Onaydan önce Windows paketinin gerçek bir bilgisayarda açılması gerekir; hiçbir Windows denemesi yapılmadı.

Geçişi durdurmayan ama bilerek kabul edilmesi gereken iki risk var:

1. **Android'de ekran okuyucu bugün çalışmıyor.** Slint 1.19.1 TalkBack'e boş ekran veriyor. Düzeltme upstream'de incelemede ([slint-ui/slint#14976](https://github.com/slint-ui/slint/pull/14976)). Yetişmezse Slint'in yamalı bir kopyasını kullanırız.
2. **Android'de parmakla kaydırırken kare atlanıyor** (emülatörde 32–38 kare/sn; bırakınca 61). Gerçek telefonda ölçülmeli.

## Kriterler

| Görev | Kriter | Durum |
|---|---|---|
| T8.1.2 Platformlar | macOS, iOS simülatörü ve Android'de açılış, giriş, liste, tema | Karşılandı (Android: emülatör) |
| | Windows paketi sahibin bilgisayarında açılır | **Bekliyor**: paket CI'da derleniyor |
| | Çiziciler karşılaştırılır, ADR yazılır | Karşılandı (ADR-0033) |
| T8.1.3 Editör | Aynı sayfa web editörüyle eş zamanlı düzenlenir; tanınmayan içerik korunur; gecikme ölçülür | Karşılandı (ADR-0034) |
| T8.1.4 Mobil metin | Türkçe, düzeltme, öneri, pano, tutamaç denenir | Denendi. Android'de çalışıyor (Türkçe klavyeyle denenmedi); iOS'ta öneri ve düzeltme yok |
| | Klavye açılınca alan görünür | Karşılandı |
| | TalkBack, VoiceOver, Narrator ile gezinme | **Kısmen**: TalkBack çalışmıyor; VoiceOver'da yalnız öğe ağacı doğrulandı; Narrator bekliyor |
| | Eksikler ve köprüler, ADR | Karşılandı (ADR-0035) |
| T8.1.5 Pano ve hareket | Taşıma, kenar kaydırma, uzun basma, 1.000 kart, boşta CPU | Karşılandı (ADR-0036); Android kare hızı açık risk |

Hiçbir deneme gerçek telefonda yapılmadı.

## Eski istemciye göre

| | Eski (Expo, Tauri) | Yeni (Slint spike) |
|---|---|---|
| Masaüstünde bellek | Yaklaşık 470 MB (0.2.0, tüm süreçler, tek ölçüm) | 108–145 MB (spike, 500 satır, tek ölçüm). Tam uygulama değildir, artacaktır |
| Boştayken CPU | Ölçülmedi | Sıfıra yakın |
| Paket | — | macOS 22 MB, Windows 29 MB, Android 20 MB (sıkıştırılmamış program dosyası ve APK) |
| Editör | Hazır bileşen (TipTap), mobilde WebView | Bizim kodumuz: bakım da bizim |
| Mobil güncelleme | Havadan (OTA) | Her değişiklik yeni paket |

## Karar: gömülü oynatıcılar (`Y4`)

WebView olmadan YouTube, Spotify, SoundCloud ve Drive oynatıcıları uygulamanın içinde çalışamaz. **Öneri:** kapak görseli, başlık ve kaynağı gösteren bir kart; dokununca içerik tarayıcıda (varsa kendi uygulamasında) açılır. Belgedeki kayıt değişmez. Bu, `Y4`'ün "embed'ler desteklenir" ifadesini daralttığı için PRD değişikliğidir ve onay ister.

Alternatif, yalnız bu iş için platform WebView'ını pencerenin üstüne koymaktır; ADR-0032'nin WebView yasağını deler ve kaydırma ile katman sorunları getirir.

## F8 planında önerilen değişiklikler

ROADMAP ve issue'lara işlendi (T8.2.11 #761, T8.2.12 #762).

| Görev | Değişiklik |
|---|---|
| Yeni: T8.2.11 | Android'de TalkBack: upstream değişikliğini izlemek, yetişmezse yamalı Slint kullanmak · M |
| Yeni: T8.2.12 | Gerçek Android telefonda kare hızı, klavye ve editör denemesi; kare atlama sürüyorsa düzeltme · M |
| T8.3.2 | Simgeler SVG, kod yazı tipi de gömülü (Android'de eksik karakter görüldü) · M, aynı |
| T8.3.7 | Sistemin "hareketi azalt" ayarını bizim animasyonlara aktarma; editördeki her bloğun ekran okuyucuya verilmesi · M → L |
| T8.5.1 | Pano kuralları ve etkileşimi spike'ta var · L, aynı |
| T8.6.7 | Yalnız kart gösterimi (yukarıdaki karar onaylanırsa) · M, aynı |
| T8.6.8 | Tutamaç, menü ve klavye eşlemesi spike'ta var; iOS önerileri upstream'e bağlı · L, aynı |

Diğer görev ve boyutlar gerçekçi görünüyor. En belirsiz iki iş tablolar (T8.6.5) ve mobil editördür (T8.6.8).

## Eski istemciye bağlı açık işler

Sahip önerileri onayladı; "Kapat" yazanlar 2026-12-12'de kapatıldı.

| Issue | Öneri |
|---|---|
| #78 Android'de Google ile giriş | Kapat; T8.4.3 (#699) karşılıyor |
| #164 Android uyumluluk turu | Kapat; T8.8.6 (#742) ve T8.9.2 (#748) karşılıyor |
| #166 FCM ile anlık bildirim | Açık kalsın; sunucu tarafı geçerli, istemci tarafı Slint'e göre yeniden yazılır |
| #167 Web Push | Kapat; web kapsam dışı |
| #171 Uygulama içi geri bildirim | Açık kalsın; arayüzü Slint'te yapılır |
| #173 Beta kurulum kılavuzu | Kapat; eski paketleri anlatıyor, yenisi T8.9.3 (#749) ile yazılır |
| #395 Stripe ile ödeme | Açık kalsın, v1 sürümünde; "web" kısmı tarayıcıda açılan ödeme sayfasına daraltılır |

## Bilinmesi gerekenler

- **Eş zamanlı tür değişimi:** biri paragrafı başlığa veya listeye çevirirken başkasının tam o anda aynı paragrafa yazdığı harfler kaybolabilir (Yjs'in sınırı). Karışık bir denemede web'in 417 harfinden 13'ü eksik çıktı; kesin nedeni ayrıştırılmadı. Yalnız yazma ve Enter denemelerinde kayıp olmadı. T8.6.11'de ele alınır.
- **Windows** paketi Microsoft Visual C++ Redistributable ister; kurulum paketi (T8.8.3) bunu içermelidir.
- **Adresler:** `UX3` ve `Y6`'daki paylaşılabilir adres yeni istemcide `routune://` bağlantısı olarak yorumlandı.
- **Web** T8.9.6'ya kadar dondurulmuş hâlde açık kalır; kritik hata veya açık çıkarsa size sorulur.
- **Merge:** #756–#759 birbirinin üstüne kurulu. Sahip, Windows denemesini beklemeden merge edilmesini onayladı; #674 ve #676 açık kaldı.

## Sahibin kararları (2026-12-12)

1. E8.2'ye geçiş onaylandı; ADR-0032 ile 0033–0036 "Kabul" oldu.
2. `Y4`: oynatıcılar tarayıcıda açılan karttır.
3. Windows paketi daha sonra denenecek ([adımlar](../spikes/slint/README.md)); sorun çıkarsa ayrı iş olarak düzeltilir.
4. #78, #164, #167 ve #173 kapatıldı.
