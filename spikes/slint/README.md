# Slint spike'ları (E8.1)

Geçici deneme kodu (ADR-0032). Ürün kodu değildir, kendi Cargo workspace'idir ve zorunlu CI kontrollerine girmez. E8.2'de yeni istemci kurulunca silinir.

## Çalıştırma

Önce yerel sunucu (`pnpm db:up`, `cargo run -p app`) ve bir yerel test hesabı gerekir. Hesabı ve 500 görevi betik oluşturur; e-posta ve şifreyi boşlukla ayırıp `.local` dosyasına yazın (git'e girmez):

```bash
python3 scripts/seed.py <e-posta> <şifre> 500
```

| Platform | Komut |
|---|---|
| macOS | `cargo build --release --bin slint-spike`, sonra `./scripts/run-mac.sh` |
| iOS simülatörü | `./scripts/ios-sim.sh` → `target/SlintSpike.app` |
| Android (arm64) | `ANDROID_HOME=… ANDROID_NDK_HOME=… ./scripts/android.sh` → `target/slint-spike.apk` (NDK r30 gerekir) |
| Windows | `cargo build --release --bin slint-spike` |

`spike/**` dallarına push, Windows ve Android paketlerini derler (`.github/workflows/slint-spike.yml`); paketler çalışmanın "Artifacts" bölümündedir.

Yardımcı değişkenler: `SPIKE_LOGIN="sunucu|e-posta|şifre"` doğrudan giriş yapar, `SPIKE_SNAPSHOT=dosya.png` ekranı yazıp çıkar, `SPIKE_DARK=1` Akşam temasını açar, `SLINT_BACKEND=winit-skia|winit-femtovg|winit-software` çiziciyi seçer.

## Windows'ta deneme

1. Son çalışmanın `slint-spike-windows` paketini indirip açın.
2. `slint-spike.exe` dosyasını çalıştırın. İmzasız olduğu için SmartScreen uyarırsa "Ek bilgi → Yine de çalıştır".
3. `VCRUNTIME140.dll` eksik derse Microsoft Visual C++ Redistributable (x64) kurulmalıdır.
4. Sunucu adresi hazır gelir (`https://api.routune.dev`); kendi hesabınızla girin. **Dikkat:** "Sayfa" sekmesinde yazdıklarınız ve "Pano"da taşıdığınız kartlar gerçek hesabınıza kaydolur. Önce web'den boş bir deneme sayfası açın ve yalnız onda yazın; panoda taşıdığınız kartı geri koyun.
5. **Görevler:** pencere açılıyor mu, Türkçe harfler ve yazı netliği, kaydırma, "Akşam" düğmesi.
6. **Sayfa:** deneme sayfasında yazma, Enter, fareyle seçme, Ctrl+B, Ctrl+C / Ctrl+V, Ctrl+Z.
7. **Pano:** bir kartı fareyle başka sütuna taşıyın; alt kenarda bekleyince sütun kayıyor mu.
8. **Narrator** (Ctrl+Win+Enter ile açılır ve kapanır): Tab ile gezinirken düğme adlarını ve alanları okuyor mu.
9. Boştayken Görev Yöneticisi'nde CPU.

## Editör denemesi (T8.1.3)

Kod `src/editor/` altındadır: `doc.rs` (belge), `layout.rs` (yerleşim), `core.rs` (imleç ve komutlar), `view.rs` (pencere ve `/collab`). Testler: `cargo test --release --lib`.

- Boş bir sayfayı doldurmak: `TOKEN=… cargo run --release --example fill -- ws://127.0.0.1:8080 <sayfa id> 10000`
- `SPIKE_PAGE=n` girişten sonra n. sayfayı açar; `SPIKE_SERVER` sunucuyu değiştirir.
- `SPIKE_TYPE=200` 200 tuşa basar ve gecikmeyi yazar. `SPIKE_COUNT=letters|enter` yalnız `Q` yazar (kayıp sayımı), `SPIKE_STORM=1` karışık işlem yapar, `SPIKE_DUMP=dosya` sonda belgeyi yazar.

Web editörüyle eş zamanlı denemede iki istemci **aynı sunucu sürecine** bağlanmalıdır; düzenleme odaları sunucunun belleğindedir.

## Pano denemesi (T8.1.5)

Kurallar `src/board.rs`, görünüm `ui/board.slint`. `SPIKE_TAB=4` panoyu açar. `SPIKE_DEMO=board|board-mid|board-edge` kart taşır, `SPIKE_BENCH=1` kaydırıp kare sürelerini yazar (`SLINT_BACKEND=winit-femtovg` ile; Skia macOS'ta bildirim vermez). Android'de kare hızı ölçerken emülatör `-gpu host` ile açılmalıdır; varsayılan yazılımsal çizimde her uygulama yaklaşık 6 kare/sn'dir.
