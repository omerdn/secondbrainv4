# Routune istemcisi (Rust + Slint)

macOS, Windows, Android ve iOS için tek kod tabanı (ADR-0032). Sunucudan ayrı bir Cargo workspace'idir. Mimari: [ARCHITECTURE](../docs/ARCHITECTURE.md) §3.2 ve §4.

## Crate'ler

| Klasör | Paket | İçerik | Kullanabildiği crate'ler |
|---|---|---|---|
| `crates/core` | `client-core` | Oturum, HTTP, `/ws`, durum, dil, tercihler; Slint'e bağlanmaz | sunucunun `contracts` crate'i |
| `crates/ui` | `client-ui` | Tasarım sistemi ve **bütün** `.slint` dosyaları; tema `design/tokens`'tan üretilir | yok |
| `crates/platform` | `client-platform` | İşletim sistemi hizmetleri | `core` |
| `crates/testing` | `client-testing` | Test araçları; yalnız `dev-dependencies` içinde, her crate kullanabilir | `core` |
| `crates/editor` | `client-editor` | Zengin metin editörü | `core`, `ui` |
| `crates/features/*` | `feature-*` | Özellik başına bir crate | `core`, `ui` |
| `crates/app` | `client-app` | Kabuk, gezinme, giriş noktaları (`routune`) | hepsi |

Paketler `client-` önekini alır, çünkü `core` adlı bir bağımlılık Rust'ın kendi `core` kütüphanesini gölgeler.

İstek, yanıt ve `/ws` tipleri sunucuyla ortaktır ([`server/crates/contracts`](../server/crates/contracts)); istemcide yeniden yazılmaz, `client_core::contracts` üzerinden kullanılır. Sunucunun başka hiçbir crate'i kullanılmaz.

Kurallar `crates/app/tests/workspace_layout.rs` ile korunur: bağımlılık yönü, özelliklerin birbirine erişmemesi, `unsafe` ve `target_os` kullanılan yerler, sunucuyla aynı biçim ve lint ayarları.

## Sunucuya istek (`client_core::api`)

- Okuma `Api::get`, değiştirme `Api::submit` iledir. `submit` bir `Submission` ister; idempotency anahtarı oradan gelir, bu yüzden anahtarsız değişiklik gönderilemez. `Submission`, form ya da düğme yaşadığı sürece saklanır.
- Her hata `ApiError`'dır. Ekran metnini `failure`'a göre seçer; `message` İngilizcedir ve geliştirici içindir.
- 401 ele alınmaz: `Session` kendiliğinden `Ended` olur, kabuk `Session::subscribe` ile giriş ekranına döner.
- Log'a yalnız yöntem, yolun ilk parçası, durum ve süre yazılır. `contracts` tiplerini `Debug` ile loglamayın; içlerinde parola ve token olabilir.
- Platforma bağlı TLS ayarı `Platform` ile seçilir (`client_platform::current()`).

## Bağlantı ve canlı olaylar (`client_core::connection`)

- `Connection::state` ekranı belirler: `Blocked` "Bağlantı yok", `Reconnecting` kilit katmanı (`BP1`, `BP2`).
- `Connection::notices`: `Event` ilgili veriyi, `RefreshAll` her şeyi tazeletir; `AccessLost` gelen nesnenin ekranı kapanır (`V10`).
- Açık bir nesne için önce `watch(Channel::Item(id))`, sonra veri istenir; ekran kapanınca dönen `Watch` bırakılır. Oturum açınca kullanıcının kendi kanalı (`Channel::User`) da izlenmelidir.
- Testlerde `Timing` ile süreler kısaltılır; gerçek soketli örnekler `crates/core/tests/connection.rs`'dedir.
- `log` crate'inin en ayrıntılı seviyesi derlemede kapalıdır: WebSocket kütüphanesi orada token'ı yazar.

## Sunucu verisi (`client_core::state`, `client_ui::rows`)

```rust
// Sorgu bir kez, fonksiyon olarak yazılır; her ekran aynısını kullanır.
fn task(id: Uuid) -> Query<Task> {
    Query::new(format!("/tasks/{id}")).about(Topic::Item(id))
}

let mut observer = store.observe(&task(id));      // arayüz iş parçacığında çağrılabilir
slint::spawn_local(async move {
    while observer.changed().await {              // `false`: oturum değişti, ekran kapanır
        let snapshot = observer.snapshot();       // veri + yükleniyor, hazır, tazeleniyor, hatalı
        rows.set(/* (anahtar, satır) */);
    }
})?;
```

- Ekran veriyi saklamaz; `Observer`'ı açık kaldığı sürece tutar, kapanınca bırakır. Aynı sorguyu isteyenler tek isteği paylaşır. Kimsenin kullanmadığı veri 1 dakika sonra, oturum değişince her şey hemen silinir.
- `Topic` verinin ne hakkında olduğunu söyler: `/ws` olayı ve kendi değişikliklerimiz aynı konudaki sorguları tazeletir. Canlı kanalın bildirmediği yeni bir veri türü için `Topic`'e değer eklenir. Tek bir nesnenin içeriği mutlaka `Topic::Item(id)` taşır; erişim kalkınca bununla silinir (`V10`).
- Değişiklik `store.submit(&mut submission, Mutation::new(change).edit(&sorgu, …).affects([konu]))` ile gönderilir. `edit` sonucu hemen gösterir, hata olursa geri alınır. Düzenleme yeni gelen yanıtlara yeniden uygulanır; bu yüzden sonucu yazar ("bitti = evet"), farkı değil ("tersine çevir", "bir ekle").
- Kabuk, pencere gizlenince ve uygulama arka plana geçince `set_visible(false)` çağırır; gizliyken veri tazelenmez.
- Listeler `Rows` ile gösterilir: yeni listenin tamamı verilir, Slint'e yalnız farklar iletilir. Anahtar nesnenin kimliğidir, sırası değil.
- Kendi durumunu taşıyan `session.timer` olayı sorguları tazeletmez; oturum özelliği onu `Connection::notices`'tan alır.

## İşletim sistemi olayları (`client_platform::system`)

- Kabuk bağlantıyı başlattıktan sonra ana iş parçacığında bir kez `system::follow(&connection)` çağırır. Başka dinleyiciler `system::listen` ile eklenir (tema gibi). Ağ değişimi, uykudan uyanma (masaüstü) ve ön plana dönüş (mobil) bağlantıya iletilir; bağlantı hemen doğrulanır.
- Olayları sistem bildirir; yoklama ve zamanlayıcı yoktur (`BP5`). Kayıt başarısız olursa uygulama çalışmaya devam eder, kopmayı ping ile fark eder.
- Android bunun için `ACCESS_NETWORK_STATE` izni ister; kullanıcıya soru gösterilmez. Dinleyici `java/SystemEvents.java`'dır: `build.rs` derler, kütüphanenin içinden yüklenir. `client-platform`'u Android için derlemek bu yüzden JDK ve SDK ister (Slint de ister).
- Windows'ta "ağ var" demek, dışarı giden bir rota var demektir; sanal makine ağları sayılmaz.

## Oturumun saklanması (`client_platform::session`)

- Kabuk açılışta bir kez `keep(session, TokenStore::default())` çağırır: son oturumu geri getirir, sonra her girişi saklar, oturum bitince siler. Döndüğünde ilk ekran seçilebilir.
- Depo: macOS ve iOS'ta Keychain, Windows'ta Credential Manager, Android'de Keystore anahtarıyla şifreli dosya. Depo çalışmazsa token hiçbir yere yazılmaz; oturum uygulama kapanana kadar sürer.
- Windows, aynı kayıt okunurken yapılan yazma ve silmeyi "başarılı" deyip kaybedebilir (T8.2.16). Bu yüzden depoya yalnız `SecureStore` üzerinden erişilir: çağrıları sıraya sokar ve her değişikliği geri okuyarak doğrular.
- Hiçbir çağrı sistem penceresi açmaz. Çağrılar yavaş olabilir; arayüz iş parçacığında yapılmaz.
- **macOS:** kayıt, onu yazan derlemenin imzasına bağlıdır. Ücretli Apple kimliği olmadan her yeni sürüm "başka uygulama" sayılır: eski sürümün ve eski masaüstü uygulamasının kaydını okuyamaz, kullanıcı bir kez yeniden giriş yapar. Karar T8.8.4'te.
- **Windows:** eski masaüstü uygulamasının oturumu devralınır.

## Tasarım değerleri ve tema (`Theme`, `client_core::theme`)

- Renk, yazı boyutu, aralık, köşe, gölge ve süreler tek yerdedir: [`design/tokens/tokens.css`](../design/tokens/tokens.css). Derleme (`crates/ui/build_theme.rs`) bunlardan `Theme`'i üretir; adlar aynıdır. Yeni değer oraya eklenir, ekrana sayı veya renk yazılmaz. Tanınmayan bir değer derlemeyi durdurur.
- `.slint` içinde `import { Theme } from "theme.slint";`, sonra `Theme.ink`, `Theme.space-4`, `Theme.shadow-card.blur`. İki katmanlı gölge ve odak halkaları `-1` ve `-2` diye ayrılır. Üretilen dosya `target` içindedir; editörün Slint eklentisi onu bulamayabilir.
- **Yazı tipleri** `crates/ui/fonts`'tadır ve programa gömülür: başlıkta Bricolage Grotesque, metinde Figtree (varsayılan), defterde Newsreader, kodda JetBrains Mono. Adları `Theme.font-*`'tan alınır. Hepsi OFL lisanslıdır, lisans metni yanındadır. Yeni bir kalınlık dosyasıyla birlikte `components/text.slint`'e eklenir. Emoji ve ₺ (Figtree'de yok) sistemden gelir; Windows bayrak emojisi yerine ülke kodu gösterir.
- Slint satırın dışına taşan harfi keser. Newsreader'ın kendi satırı "İ" ve "Ğ" için alçaktır; defter metninde `line-height-factor: 1.7` (tasarımın değeri) verilir. `crates/ui/tests/fonts.rs` tasarımın satırlarında her harfe yer olduğunu denetler.
- **Simgeler** `icons.slint`'tedir: `Icon { icon: Icons.delete; }`. Ekran çizimi değil anlamı ister; olmayan anlam derlenmez. `Icon` ekran okuyucuya görünmez, etiketi çevresindeki düğme taşır (`UX1`). Yeni simge 24 × 24 ızgarada, 1,8 kalınlıkta SVG yoludur; `crates/ui/tests/icons.rs` çizimin ızgarada kaldığını denetler.
- **Bileşenler** `components/`'tadır: `AppText` ve `LabelText`, `Button`, `IconButton`, `TextField`, `Card` ve `CardButton`, `TagChip` ve `TagButton`, `Avatar`, `Checkbox`, `Switch`, `Tabs`, `EmptyState`, `InlineWarning`. Slint'in kendi `Text`'i ekranda kullanılmaz; satır yüksekliğini `AppText` verir.
- Basılan her şey `Pressable`'dan türer: fare, dokunma, Boşluk ve Enter, ekran okuyucu eylemi ve odak halkası oradadır. Mobilde küçük çizilenin dokunma alanı 44 pt'ye genişler; komşu düğmelerin arasını buna göre bırakın. `IconButton`'ın `label`'ı zorunludur, eksikse test kırılır (`UX1`).
- `Checkbox`, `Switch` ve `Tabs` değerini kendisi değiştirmez: `toggled` ya da `selected` isteği bildirir, değeri sahibi yazar.
- **Katmanlar** (`components/layers.slint`): `Dialog` (dar ekranda tam ekran veya alt sayfa, `narrow`), `ConfirmDialog` (odak "Vazgeç"te başlar), `DetailPanel` (sağda, dar ekranda tam ekran), `Drawer` (solda). Menü `Menu` ve `MenuButton`'dır (`menu.slint`). Sahibi `show()` ile açar; Esc, Android geri tuşu ve dışarı dokunma kapatır, odak açıldığı öğeye döner. Yeni bir katman `Layer`'dan türer, bunları yeniden yazmaz.
- **Seçiciler**: `DateField` (`date-field.slint`; yazılan rakamlara ayraç koyar, takvimi vardır), `TimeField` (saat ve dakika ayrı), `Select` (alan veya `chip`; 10'dan uzun listede arama çıkar), `PeoplePicker` (aranır, çoklu seçim), `ColorPicker` ve `ColorMenu`. Tarih ve saat alanının `unfinished` özelliği, yazılanın henüz geçerli bir değer olmadığını söyler: form bu durumda kaydedilmez. `Select`, `PeoplePicker` ve renk seçiciler değeri kendileri değiştirmez, ne istendiğini bildirir. Listeler `ChoiceList` ile sadece görünen satırları üretir (`std-widgets`'taki `ListView` temayı bilmez); açılır yüzeyler `Popover`'ın içindedir.
- **Seçicilerin hesapları** (biçim, takvim, arama, renk adları) `client-core`'dadır; `slint/values.slint` bunları sorar, `crates/app/src/values.rs` bağlar. Örnek pencereli testler `client_testing::core` ile aynı hesapları kullanır.
- **İpucu:** `IconButton` kendi `label`'ını ve varsa `shortcut`'ını gösterir (fareyle 400 ms, dokunmada uzun basma, klavye odağı). Ayrı bir şey yazılmaz.
- **Bildirim:** `client_ui::toasts::Toasts::show(Toast::done("…").action("Geri al", …))`. 5 saniye durur, en çok üçü görünür, üzerine gelince bekler.
- Pencerenin son öğesi `Foreground`'dur: bildirimleri ve ipucunu çizer, pencerenin ölçülerini `Screen`'e yazar. Katmanlar çentik payını ve klavyeyi `Screen`'den okur; klavyenin kapladığı yer boyutundan değil konumundan bulunur, çünkü iOS gizlediği klavyenin boyutunu sıfırlamaz.
- **Hareketi azalt** (`UX7`): `animate` blokları ayar açıkken kendiliğinden atlanır. Slint ayarı Windows ve Android'de kendisi okur, macOS ve iOS'ta `client_platform::motion` bildirir.
- Yeni bileşen `crates/ui/tests/components.slint`'e ve `components.rs`'deki listeye eklenir. Test onu gerçek olaylarla her duruma sokar ve `states-*.png` tablosuna çizer; sütunlar: olağan, üzerine gelince, basılı, klavye odağı, devre dışı, yükleniyor.
- `Theme.bg` gibi renkler tema değişince kendiliğinden değişir. Slint'in hazır bileşenleri (`std-widgets`) bu renkleri bilmez ve seçilen temayı değil sistemi izler; ekranlarda kullanılmaz.
- `ThemeSwitch` (`crates/app`) tercihe ve saate göre `Appearance.look`'u seçer. Otomatik tema bir sonraki 07:00 veya 19:00 için tek bir zamanlayıcı kurar; cihaz uykudan uyanınca ve uygulama öne gelince saate yeniden bakar.

## Cihaz tercihleri (`client_core::preferences`)

- Tema (`UX8`) ve kullanıcı başına seçili etiketler (`E7`) cihazda düz bir JSON dosyasında durur; sunucu bilmez. Yeni tercih, `Preferences` içinde yeni bir alandır.
- Yalnız seçim ve kimlik (UUID) saklanır; kullanıcının yazdığı metin saklanmaz, çünkü dosya şifreli değildir. `crates/core/tests/preferences.rs` yeni alanda derlenmez ve bunu hatırlatır.
- `DevicePreferences::update` dosyayı hemen yazar, `subscribe` değişikliği bildirir. Bozuk dosya ya da tanınmayan değer varsayılana döner, açılışı engellemez.

## Günlük ve çökme kaydı (`client_platform::logs`)

| Platform | Tercihler | Günlük |
|---|---|---|
| macOS | `~/Library/Application Support/Routune` | `~/Library/Logs/Routune` |
| Windows | `%LOCALAPPDATA%\Routune` | `%LOCALAPPDATA%\Routune\logs` |
| iOS, Android | uygulamanın özel klasörü | aynı yerde `logs` |

- `routune.log` ile iki eski dosya tutulur, her biri en çok 1 MB. Hiçbir yere gönderilmez.
- Yalnız kendi crate'lerimizin satırları yazılır; kütüphaneler adres ya da başlık yazabilir.
- Değerler mesajın içine değil, alan olarak yazılır: `tracing::warn!(%error, "…")`. İzin verilen alanlar `crates/app/tests/log_lines.rs` içindedir; başlık, e-posta ve token için alan yoktur.
- Çökmede zaman, sürüm ve kod satırı yazılır. Çalışırken oluşturulan panik mesajı yazılmaz, çünkü kullanıcının metnini içerebilir. Kayıt sonraki açılışta günlüğe "there was a panic in the last run" satırıyla eklenir.
- Geliştirme derlemesinde aynı satırlar terminale de yazılır.

## Dil ve biçimler (`client_core::i18n`)

- Metinler `crates/core/locales/tr.json` ve `en.json`'dadır, programa derlenir. Bir dilde eksik anahtar, boş metin ya da farklı `{{yer tutucu}}` derlemeyi durdurur. Çoğullar `<anahtar>_one` ve `<anahtar>_other` yazılır, son ek olmadan kullanılır.
- `.slint` içinde `Texts.t("nav.today")`, `Texts.fill(…)`, `Texts.count(…)`. Anahtar açık yazılır; var olduğunu `crates/app/tests/texts.rs` denetler. Dil değişince bu metinler kendiliğinden yenilenir.
- Rust'ta `language.text(key!("nav.today"))`, `fill`, `count`; olmayan anahtar derlenmez. Çalışırken oluşan adlar için `Key::find`. Rust'ta hazırlanan metin ve tarihler, `Localization::subscribe` değişiklik bildirince yeniden oluşturulur.
- Hesap yüklenince, değişince ve oturum bitince `Localization::follow` çağrılır. Oturum yokken cihazın dili ve varsayılan tarih biçimi geçerlidir.
- Gün `Locale::day`, yazılan gün `mask_day` ve `parse_day`, saat `Language::time`, sayı `Language::number` ve `amount` ile yazılır (`UX9`).
- Büyük/küçük harf için `str::to_lowercase` değil `Language::lowercase` ve `uppercase`; listede aramak için `i18n::contains`.

## Yeni özellik eklemek

1. `crates/features/<ad>` (paket `feature-<ad>`) oluşturun; `features/tasks` örnektir.
2. Ekranı `crates/ui/slint/features/<ad>/` altına yazın. Başka özelliğin dosyasını import etmeyin; ortak parça `ui` içinde özellik klasörlerinin dışına çıkar.
3. `crates/ui/src/lib.rs` içinde özellikle aynı adda bir modül açıp üretilen tipleri oradan verin. Özellik yalnız kendi modülünü kullanır.
4. Ekranı `app.slint`'e, bağlantıyı `crates/app`'e ekleyin.

`.slint` dosyaları crate'lere bölünmez: Slint 1.19.1'de bu derleme biçimi deneyseldir ve ortak `Theme` her crate'te ayrı bir kopya olur; tema değişince özellik ekranları değişmez (T8.2.1'de denendi).

## Testler

Testler ekran, ağ ya da gerçek saat beklemez. Araçlar `client-testing` crate'indedir (T8.2.8).

| Ne | Nasıl | Örnek |
|---|---|---|
| Sunucuyla konuşma | `server::serve(&[answer(200, "{}"), refusal(409, "conflict")])`: yanıtları yazılı yerel sunucu, gelen istekleri saklar | `crates/core/tests/api.rs` |
| Verisi olan sunucu | `backend::Backend`: yola göre yanıt, bekletilen yanıt, `/ws` olayı, kopma, istek sayısı | `crates/core/tests/state.rs` |
| Saat | Saate bakan kod `client_core::clock::Clock` alır; testte `TestClock::at("2026-12-13T09:30:00+03:00")`, `advance` ile ilerler | `crates/testing/src/clock.rs` |
| Arayüz | `ui::start()`, sonra `ui::element(&window, "Etiket")`, `click`, `type_text`, `press`; animasyon ve zamanlayıcı `ui::advance` ile ilerler | `crates/testing/tests/ui.rs` |
| Ekran görüntüsü | `ui::assert_screenshots(&window, env!("CARGO_MANIFEST_DIR"), "ad")`: Gündüz ve Akşam, geniş ve dar | `crates/app/tests/screens.rs` |
| Gerçek sunucu | `./scripts/end-to-end.sh` (Docker ister): boş bir veritabanıyla sunucuyu açar, giriş testini çalıştırır, hepsini siler | `crates/core/tests/end_to_end.rs` |

```rust
#[test]
fn saving_shows_the_new_title() {
    ui::start(); // her testte bir kez, ilk pencereden önce
    let window = client_app::window(Locale::default()).unwrap();
    ui::click(&ui::element(&window, "Yeni görev"));
    ui::type_text(&window, "Rapor");
    ui::press(&window, slint::platform::Key::Return);
    ui::element(&window, "Rapor");
}
```

- Öğeler erişilebilirlik etiketiyle bulunur; bulunamayan bir düğme ekran okuyucu için de eksiktir (`UX1`).
- Bir ekran bilerek değiştiyse referansları `UPDATE_SCREENSHOTS=1 cargo test -p client-app --test screens` ile yenileyin ve resimlere bakıp commit'leyin. Fark çıkınca yeni resim ve farkın haritası `target/screenshots`'a yazılır; CI'da "screenshots" adıyla indirilir.
- Referanslar macOS'ta üretilir. Harf kenarları her macOS sürümünde biraz farklı yumuşatılır; karşılaştırma kenar piksellerinin en çok %1'inde küçük farkı kabul eder, başka hiçbir farkı etmez. Sürüm, tarih gibi değişen şeyler testte sabitlenir.
- Olay döngüsü isteyen kod (`slint::spawn_local`) için `crates/app/tests/texts.rs` örnektir; o türden bir dosyada tek test olabilir.

## Yerel kontroller

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets --all-features -- -D warnings && cargo test --workspace
```

## Derleme

Komutlar `client/` içinde çalıştırılır. Rust sürümü kökteki `rust-toolchain.toml`'dan gelir.

| Platform | Gerekenler | Komut | Çıktı |
|---|---|---|---|
| macOS | Xcode komut satırı araçları | `cargo run` (sürüm: `cargo build --release`) | `target/release/routune` |
| Windows (x64) | Visual Studio Build Tools (C++) | `cargo build --release` | `target/release/routune.exe` |
| iOS simülatörü | Xcode, `rustup target add aarch64-apple-ios-sim` | `./scripts/ios-sim.sh` | `target/Routune.app` |
| Android (arm64) | SDK, NDK r30, JDK, `rustup target add aarch64-linux-android` | `ANDROID_HOME=… ANDROID_NDK_HOME=… ./scripts/android.sh` | `target/routune-debug.apk` |

- Windows'ta `+crt-static` kullanılmaz: o ayar için hazır Skia ikilisi yoktur (ADR-0033).
- Android'de NDK r30'dan eskisiyle Skia derlemesi kırılır (ADR-0033).
- Buradaki Android ve iOS kimliği (`dev.routune.client`) yalnız geliştirme içindir; gerçek kimlik, simge ve imza T8.8.5 ile T8.8.9'dadır.
- CI (`.github/workflows/client.yml`) her PR'da başlar ve PR'ın etkilemediği işleri atlar: kontroller ve testler macOS'ta, Windows ve Android paketleri, iOS simülatör derlemesi, gerçek sunucuyla giriş testi. Sunucu değişiklikleri de giriş testini çalıştırır. Hepsinin sonucu tek satırda, `Client` kontrolündedir.
- Önbelleği yalnız `main` yazar, PR'lar okur. `Cargo.lock` değiştiren bir PR bu yüzden daha uzun sürer.
- Windows ve Android paketleri çalışmanın "Artifacts" bölümündedir; 7 gün durur.
