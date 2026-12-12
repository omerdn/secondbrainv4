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
4. Sunucu adresi hazır gelir (`https://api.routune.dev`). Kendi hesabınızla girin; uygulama yalnız okur, görevlerinizi listeler.
5. Bakılacaklar: pencere açılıyor mu, Türkçe harfler ve yazı netliği, kaydırma, "Akşam" düğmesi, boştayken Görev Yöneticisi'nde CPU.
