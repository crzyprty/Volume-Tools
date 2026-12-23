# 1.3.11 yerel dublaj ve kanal yönlendirmesi

## Nereden başlamalı?

**Display & Dubbing → Local** içinde dil çiftine tıklayın. Solda konuşulan dili, sağda dublaj dilini seçin. Bu değişiklikler ana ekrandaki dil seçimleriyle ortaktır ve hemen uygulanır. **Save** model tercihlerini kaydeder. Güncellemeler açıksa eksik paketleri indirir. **Test** sabit bir cümleyi çevirir. Mikrofon, ses tanıma ve hoparlör çıkışını sınamaz.

| Konuşma → hedef | Speech | Translate | Voice |
| --- | --- | --- | --- |
| İngilizce → Türkçe | Moonshine Tiny | M2M100 | Fahrettin, Fettah veya DFKI |
| Türkçe → İngilizce | Whisper Small Q5 | OPUS TR → EN | Lessac |
| Almanca → Türkçe | FastConformer | Hy-MT3 | Supertonic 3 |
| Rusça → İngilizce | Dolphin Base | M2M100 | Lessac |

Tablo uyumlu seçim örneklerini gösterir. Her satır için uçtan uca dinleme ölçümü yapılmadı. Otomatik dil algılamada sabit yönlü OPUS paketi konuşma dilini belirler. Yalnız İngilizce destekleyen bir tanıyıcıda kaynak İngilizce olur. Sabit bir kaynak yoksa çok dilli yeni CPU modellerinde konuşulan dili elle seçin.

## Hızlı menüler

| Speech | Uygulamada kaynak dil seçimi |
| --- | --- |
| Whisper Small Q5 | Çok dilli, otomatik algılama |
| Qwen3-ASR 0.6B | GPU işçisi hazır olana kadar veya çalışamazsa Whisper yedeği |
| Omnilingual ASR 300M | Menüden kaynak seçin. Dil başına doğruluk değişebilir. |
| SenseVoice | Çince, İngilizce, Japonca, Korece |
| Moonshine Tiny | İngilizce |
| Parakeet 110M | İngilizce |
| FastConformer | İngilizce, Almanca, İspanyolca, Fransızca |
| Zipformer CTC | İngilizce |
| Dolphin Base | Çince, Rusça, Japonca, Korece, Tayca, Vietnamca, Malayca, Endonezce |
| Citrinet 512 | İngilizce |

**Translate** iki çok dilli model ve sekiz ayrı yön için eğitilmiş OPUS paketi sunar. M2M100 ve Hy-MT3 çok dillidir. OPUS yönleri TR → EN ile EN → DE, CS, ES, FI, FR, RU ve IT seçenekleridir. İngilizceden Türkçeye çevirirken çok dilli bir model seçin.

**Voice** listesinde Supertonic 3, Supertonic 2 F1 ve sekiz ayrı Piper ses modeli vardır. DFKI, Fahrettin ve Fettah Türkçe, Lessac İngilizce, Thorsten Almanca, Siwis Fransızca, Davefx İspanyolca ve Irina Rusça seslendirir. Supertonic 2 F1 Türkçeyi desteklemez. Windows sesleri, diğer Supertonic profilleri ve eski Whisper sürümleri **All models** altında kalır.

Yeni modeller [sherpa-onnx tanıma](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models) ve [seslendirme](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) paketlerinden gelir. [Katalog](../src/dubbing/offline_catalog.rs) arşivlerin ve çıkarım dosyalarının boyutlarını ve SHA-256 özetlerini içerir. Modeller kurulum paketine eklenmez. Model lisansları pakete göre değişir.

## PCM ve SpeechMask

- Windows nesne sesi kullanılmadığında mono dublajın gideceği kanal, aygıtın bildirdiği hoparlör bitlerinin sırasından belirlenir. Ön merkez önceliklidir. Merkez yoksa yalnız tanımlı ön sol ve sağ kullanılır. Geçerli maskede ön hoparlör yoksa oynatma hata verir.
- Maske yoksa veya bit sayısı kanal sayısıyla uyuşmazsa ilk iki kanal ön çift kabul edilir. Tek kanalda tek çıkış kullanılır. Hatalı aygıt beyanında fiziksel sıra garanti edilemez.
- Yönlendirici 8 kanallı 7.1 ile 5.1.2 düzenlerini maskeyle ayırır. Desteklenmeyen çıkış düzenlerinde stereo seçer. 7.1.4 çıkışın yükseklik katmanı temel kanallardan türetilir.
- SpeechMask stereo girişte ortak sinyali, çok kanallı girişte ön merkezi süzer. Merkezdeki müziğin ve efektlerin de konuşma bandı azalabilir. Ayrı konuşmacı ayrıştırması yapılmaz.
- Dört PCM biçimi, 5.1 yan ve arka, 7.1, 5.1.2 ön ve arka yükseklik, 7.1.4 maskeleriyle denetlendi. 48 kHz canlı DSP testinde 0,1 tepe değerli 1 kHz merkez sinyali için ikinci yarıda 0,055 altında tepe ve diğer kanallarda örnek eşitliği aranır.

## Deneyi yineleme

Geliştirici PowerShell oturumunda README derleme önkoşullarını hazırlayın. Standart testler için `./.agents/qa.ps1 rust` çalıştırın. Aşağıdaki isteğe bağlı deneyler eksik modelleri indirmek için birkaç GB ağ ve disk kullanabilir. Testler yalnızca sabit metinler ve üretilmiş ses kullanır.

Cargo test ikilisini derleme ayarlarına göre ayrı bir klasöre koyabilir. Windows bu klasörde ONNX Runtime bulamazsa sistemdeki eski bir DLL'yi yükleyebilir. Aşağıdaki PowerShell 7 komutları test ikilisinin yolunu Cargo'dan alır ve kurulumda kullanılan DLL'leri yanına kopyalar. Arşivlerin açılmasını hızlandırmak için yalnızca bzip2 bağımlılığında optimizasyon açılır.

```powershell
$ErrorActionPreference = 'Stop'
./scripts/prepare-ort.ps1
$config = 'profile.dev.package.libbz2-rs-sys.opt-level=3'
$artifacts = cargo test --config $config --locked --bin volume-tools --no-run --message-format=json | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Test derlenemedi' }
$exe = ($artifacts | Where-Object { $_.target.name -eq 'volume-tools' -and $_.executable -and $_.profile.test }).executable
if (!$exe) { throw 'Test ikilisi bulunamadı' }
$dir = Split-Path -Parent $exe
Copy-Item target/inference/*.dll -Destination $dir -Force
Copy-Item target/debug/sherpa-onnx-c-api.dll -Destination $dir -Force
foreach ($test in 'prepare_quick_picks', 'exercise_offline_models', 'exercise_quick') {
    cargo test --config $config --locked --bin volume-tools $test -- --ignored --nocapture --test-threads=1
    if ($LASTEXITCODE) { throw "$test başarısız" }
}
```

Piper testinde sekiz sinyalin boş olmadığı ve örnek özetlerinin farklı olduğu doğrulanır. Yeni tanıyıcılarda Dolphin için Rusça, diğerlerinde İngilizce örnek verilir. `exercise_offline_models` her tanıyıcıdan boş olmayan metin ve doğru dil kodu bekler. Anahtar kelime eşleşmesi ayrıca kaydedilir. İlk koşuda sekiz tanıyıcı da kelimeyi buldu. Yeniden üretilen örnekte SenseVoice kelimeyi kaçırdı, diğer yedisi buldu. Bu gözlem genel doğruluk ölçümü olarak kullanılamaz.

Fiziksel 5.1.2 ve 7.1.4 dinlemesi, uçtan uca gecikme, GPU yedeğinin devreye girdiği süre ve sürücü imzası bu deneyin dışında kalır.
