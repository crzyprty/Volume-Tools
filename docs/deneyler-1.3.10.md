# Volume Tools 1.3.10 · Deneyler ve kullanım

23 Aralık 2026 · Windows x64 · [Dolby karşılaştırması](dolby-atmos.md) · [Açık işler](hatalar.md)

## Dublaj menüleri

**Display & Dubbing** içinde **Local** seçin. İlk görünümde üç yerel listede onar seçenek var. **All models** önceki listeyi açar. Daha önce kaydedilmiş Auto, Windows veya başka bir seçim korunur. **Save** seçilen paketleri ve gerekli bağımlılıkları günceller. **Test** çeviri için hazır bir örnek gönderir. Çevrimiçi sağlayıcı bu isteği ücretlendirebilir. Yerel test için önce paketin indirilmesini bekleyin.

| Menü | Hızlı seçimler | Bu bilgisayarda doğrulama |
| --- | --- | --- |
| Provider | Auto, Local, Google, DeepL, Microsoft Translator, OpenAI, Groq, Mistral, DeepSeek, Custom API | Local ve Auto gerçek çeviri üretti. 9 ağ yolunun istek adresi, gerekli kimlik başlığı ve yanıt ayrıştırması yapay yanıtla sınandı. 7 hizmetin gerçek hesabı ve özel sunucu canlı denenmedi. Auto bir seçim yöntemi, Custom API kullanıcı tarafından belirlenen bağlantıdır. |
| Speech | Whisper Tiny Q5, Tiny Q8, Tiny, Base Q5, Base Q8, Base, Small Q5, Small Q8, Small, Large v3 Turbo Q5 | 10 ayrı ağırlık dosyasının özeti doğrulandı. Üretilen İngilizce örnekte her biri doğru dili ve beklenen anahtar sözcüğü verdi. Bunlar Whisper ailesinin farklı boyut ve hassasiyetleridir. |
| Translate | M2M100, Hy-MT3, OPUS TR→EN, EN→DE, DE→EN, EN→ES, ES→EN, EN→FR, FR→EN, EN→IT | 10 paketin her biri desteklediği dil yönünde beklenen sözcüğü üretti. Türkçeye çeviri için ilk iki model kullanılabilir. OPUS tek yönlü çalışır. |
| Voice | Supertonic 3 F1–F5 ve M1–M5 | 10 ayrı konuşmacı profili aynı motoru kullanır. 10 İngilizce ve 10 Türkçe sentezde ses oluştu. |

Tek cümlelik denemeler uzun konuşma kalitesi veya hata oranını ölçmez. Aşağıdaki hazırlık eksik hızlı seçimleri indirir. Büyük model dosyaları Git’e girmez.

~~~powershell
./.agents/qa.ps1 prepare
./scripts/prepare-ort.ps1
cargo test --locked --bin volume-tools prepare_quick_picks -- --ignored --nocapture
cargo test --locked --bin volume-tools exercise_quick -- --ignored --test-threads=1
cargo test --locked --bin volume-tools all_voice_styles_render -- --ignored
cargo test --locked --bin volume-tools provider_dispatch_with_synthetic_responses
~~~

## 2 · Gerçek sistem sesinde 3D, EQ ve Amp

**3D Custom Studio → Check effects** çalan sistem sesini iki saniyeye kadar RAM’de tutar. Tanılama ayrı kuyruk ve kontrol alanı kullanır. Aynı ses, gerçek yönlendiricinin [process_capture_bytes](../crates/volume-tools-router/src/live.rs) işlevinde önce nötr, sonra üç ayrı ayarla işlenir. Dinlenen ses, kayıt defteri ve varsayılan aygıt değiştirilmez. Sessizlik veya kayıp çıkış başarı sayılmaz.

[WASAPI geri yakalama](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) ve [çok düşük seviyeli stereo test](../.agents/check-system-audio.ps1) ile son denemede 60.480 kare işlendi. İşlenmiş ve nötr sinyal arasındaki farkın RMS değeri nötr sinyalin RMS değerine bölündü. 3D için 0,9227, altı bantlı EQ için 0,7234 ve korumalı Amp için 0,5625 ölçüldü. Amp sınamasında 125/100 oranı genişletilmiş eğride 1,5625 kazanç verdi. Sonuçlar bir kalite puanı vermez.

**Açık sınır** — Sanal aygıt Kod 52 ile engelleniyor. İşlenmiş Windows sesinin sanal aygıttan gerçek kulaklığa ulaştığı bu makinede gösterilemedi. Sürücü veya Windows güvenlik ayarları değiştirilmedi.

## 3 ve 4 · Konuşma ve kulaklık

3D haritasındaki dişli **Listening profile** alanını açar. Ses ayarları çalışan 3D yolunda etkilidir. **Reset profile** bu gruptaki ayarları sıfırlar.

- **Dialogue clarity** 240–4200 Hz bölgesini öne çıkarır. **Center level** −12 ile +6 dB arasında bağımsız ayarlanır. 5.1 ve 7.1’de yalnız merkez işlenir. Stereoda ortak kısım kullanılır. Ortaya yerleştirilmiş müzik de etkilenebilir.
- **Head size** seçilen HRTF profilindeki kafa yarıçapını ±%20, **Ear cues** kulak kepçesi ipuçlarını ±%30 ayarlar. Filtre önbelleği ayar değişince yenilenir. Bu yöntem ölçülmüş kişisel bir HRTF üretmez.
- Ortadan gelen rahat seviyedeki konuşmayı dinlerken daha baskın kulağın **Left trim** veya **Right trim** değerini azaltın. İki kulak için sınır −12 ile 0 dB. Sonra genişlik ve ön/arka ayrımını küçük adımlarla deneyin. Bu elle yapılan bir denge ayarıdır.

## 5 · Windows Spatial Audio

**Output** seçilen fiziksel aygıtın karma biçimini ve dinamik nesne kapasitesini sorgular. **Object test** iki saniyelik düşük seviyeli bir ses çalar. **Windows Spatial Audio for dubbed speech** açıkken dublaj tek bir dinamik nesne olarak öne yerleştirilir. Akış açılmazsa olağan PCM yolu kullanılır. İlk blok verildikten sonraki arızada cümle baştan oynatılmaz.

[Windows nesne akışı](https://learn.microsoft.com/en-us/windows/win32/coreaudio/render-spatial-sound-using-spatial-audio-objects) testi 48 kHz mono float kabul etti. Aygıt 128 dinamik yuva bildirdi. İlk testteki bellek yönetimi düzeltildikten sonra hareketli nesne ve dublaj açılışı beş kez geçti. Bu deney aynı anda 128 nesne kullanmadı. Volume Tools kendi nesnesini gönderir. Oyun veya filmden gelen karışık PCM ile özgün nesne verisi geri alınamaz. Dolby akış kodlaması ve çözümü eklenmedi.

## 6 · Hoparlör çıkışları

[Windows kanal maskesi](https://learn.microsoft.com/en-us/windows/win32/api/mmreg/ns-mmreg-waveformatextensible) çıkış açılırken korunur. 8 kanal, 7.1 veya 5.1.2 olabilir. 5.1.2 için 0x3F veya 0x60F tabanı ile üst ön ya da üst arka çift, 7.1.4 için 0x2D63F kabul edilir. Tanınmayan düzenlerde stereo istenir. **Speaker height mix** üst kanallara verilen payı değiştirir. Başlangıçta sıfırdır. Merkez ve LFE bu dağıtıma girmez. Yükseklik kanalları eldeki PCM’den türetilir.

Testler 8 ve 12 kanalda sıra, seviye, üst kanalları kapatma ve aynı sayıda kanalla farklı maske durumunu kapsar. Mevcut aygıt 48 kHz, iki kanal ve 0x3 maskesi bildirdi. Gerçek 5.1.2 ve 7.1.4 hoparlör çıkışları doğrulanamadı.

## 7 · Zaman, işlemci ve kör dinleme

**DSP timing** her ayarda 20 ısınma bloğundan sonra 5.000 adet 10 ms stereo bloğu işler. GetThreadTimes ile ölçülen işlemci süresi 50 saniyelik ses süresine bölünür. Yüzde bir mantıksal çekirdeğe göredir. Kod çözme, işletim sistemi kuyruğu, aygıt ve kulaklık gecikmesi bu ölçüme girmez.

| Ayar | Ortanca ms | p95 ms | p99 ms | CPU | 10 ms’yi aşan blok |
| --- | ---: | ---: | ---: | ---: | ---: |
| Nötr | 0,0522 | 0,0567 | 0,0647 | %0,500 | 0 |
| 3D | 0,4370 | 0,4875 | 0,5416 | %4,125 | 0 |
| EQ | 0,0866 | 0,0930 | 0,1083 | %0,781 | 0 |
| Amp | 0,0496 | 0,0522 | 0,0637 | %0,469 | 0 |

İlk darbe tepkisi dört ayarda da 1,250 ms sonra görüldü. Bu değer ile bir bloğu işlemek için geçen süre ayrı ölçümlerdir. Fiziksel uçtan uca gecikme ölçülmedi.

~~~powershell
cargo build --locked --release -p volume-tools-router
./target/release/volume-tools-router.exe --probe
./target/release/volume-tools-router.exe --spatial-probe
./target/release/volume-tools-router.exe --benchmark
./.agents/check-system-audio.ps1
cargo test --locked -p volume-tools-router --lib windows_dynamic_object_stream -- --ignored
~~~

### ABX nasıl hazırlanır?

Windows’un [etkin uzamsal ses biçimi](https://learn.microsoft.com/en-us/uwp/api/windows.media.audio.spatialaudiodeviceconfiguration.activespatialaudioformat) ve [Dolby Atmos for Headphones kimliği](https://learn.microsoft.com/en-us/uwp/api/windows.media.audio.spatialaudioformatsubtype.dolbyatmosforheadphones) eşleşti. Windows çıkışına önde ±30° konumlarında dinamik nesne gönderildi. İki yanda 24’er düşük seviyeli darbeden 512 örneklik kısa yanıtlar hesaplandı. Geri yakalanan ham ses kaydedilmedi. İki yön için artık enerji oranları %1,05 ve %1,17. %1,5 üstü veya yönsüz kayıt reddedilir.

Yakın ve uzak kulak enerjisi farkı bu iki yönde Windows çıkışında 10,01 ve 9,99 dB, Volume Tools Balanced Studio filtresinde 6,03 ve 6,03 dB oldu. Daha büyük fark daha doğru konum anlamına gelmez. Windows ölçümü o anda açık olan tüm çıkış işlemlerini içerebilir. Bu deney Dolby motorunu diğer Windows işlemlerinden ayrı ölçmez.

Aynı yapay müzik bu kısa yanıtlarla işlendi. Yakın kulaktaki tepe hizalandı ve iki kulağın kendi aralarındaki gecikme korundu. RMS farkı 0,1 dB’den az. Algılanan ses yüksekliği birebir aynı olmayabilir. Oda, uzun yankı, hareket ve gerçek film nesneleri bu deneye dahil değil.

~~~powershell
# Sessiz ortamda çalıştırın. Kısa ve düşük seviyeli darbeler çalar.
cargo test --locked -p volume-tools-router --lib spatial_impulse_comparison -- --ignored --nocapture
# Sonraki adım Python 3 ve NumPy gerektirir. Varsayılan etiket Windows Spatial Audio.
python -B .agents/prepare_abx.py
python -B .agents/blind_abx.py --self-test
node .agents/check-abx.cjs
~~~

**--atmos-confirmed** yalnızca ölçüm sırasında ilgili çıkışta Atmos etkinliği doğrulandıysa hazırlama komutuna eklenir. **target/spatial-audit/VolumeTools-ABX.html** çevrimdışı çalışır. İki WAV ve türetilen kısa yanıtlar yerel kalır. Önceden ayrı alınmış iki eşzamanlı stereo PCM16 WAV için **python .agents/blind_abx.py --volume-tools vt.wav --dolby atmos.wav --trials 12** kullanılabilir.

Kayıtlara yeniden uzamsal efekt uygulamadan, aynı kulaklık ve düşük sesle dinleyin. Her turda A ve B yeniden karıştırılır. X ikisinden birinin kopyasıdır. Ayırt etme ve tercih ayrı kaydedilir. Tarayıcıdaki otomasyon yalnız arayüzü sınadı. İnsan dinleyici puanı ve kazanan yok.
