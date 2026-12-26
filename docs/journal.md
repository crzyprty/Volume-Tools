# Volume Tools çalışma günlüğü

Her iş için bu dosyanın başına tarih, amaç, değişen dosyalar, denenen komutlar, test sonuçları ve sıradaki işi ekleyin. [Komut tablosu](console.md) kısa sonuçları, [GitHub Actions](https://github.com/crzyprty/Volume-Tools/actions) sunucudaki derleme çıktısını saklar. Parolaları, ham konuşmaları, imzalama dosyalarını ve kişisel yolları eklemeyin.


## 26 Aralık 2026 · Clean ve RAW tutarlılık deneyi

**Kapsam.** [1.3.24 raporuna](dolby-atmos-karsilastirma-1.3.24.md#kazanc) ses aygıtı açmadan çalıştırılabilen Rust örneğini, beş sinyal ve kazanç koşulunu, ayrıca kanal düşüşleri için dört kabul örneğini ekledim. Uygulama kodu aynı sürümde. `cargo test --locked -p volume-tools-router --lib -- --test-threads=2` ile 108 test geçti, 5 isteğe bağlı test atlandı.

**Tekrar ve sonuç.** `cargo build --locked --release -p volume-tools-router` ile oluşan kitaplığı kullanırken ilk `rustc` denemeleri Cargo dizin yapısı, Windows komut satırı uzunluğu, eksik makro ve LTO ayarı nedeniyle E0463 ve LNK1107 verdi. Bağımlılıkları bir yanıt dosyasından okuyup `-Clto=thin -Ccodegen-units=1` ile yeniden derledim. `target/spatial-audit/gain-study.exe` ve rapordaki çalıştırma örneği aynı sayıları üretti. Gecikme hizalandıktan sonra paket büyüklükleri arasında 30/30 eşleşme sağlandı. %100’de sekiz eşzamanlı kanalı toplarken RAW +8,73 dBFS, Clean −2,57 dBFS örnek tepesi verdi. Sıradaki doğrulama bağımsız bir tepe ölçeri, fiziksel uç ve dinleyici deneylerini kapsıyor.

**Ek doğrulama.** Aynı on stereo çıkışı `target/spatial-audit/gain-crosscheck.exe` üzerinden bellekte NumPy 2.5.4 ile 8×, 16× ve 32× örnekleyerek hesapladım. 32× sonucunda beş Clean örneği tam ölçeğin altında kaldı. En yüksek tepe −1,42 dB, VT tahmininden fark yaklaşık 0,19 dB. Raporun yerel bağlantıları, beş tablosu ve ölçüm hücreleri kontrol edildi.

## 26 Aralık 2026 · 1.3.24 için Dolby Atmos karşılaştırması

**Kapsam.** [Türkçe rapor](dolby-atmos-karsilastirma-1.3.24.md) için ekli dört belgeyi, güncel ses yolunu ve Dolby, Microsoft, ITU belgelerini inceledim. README’ye güncel rapor bağlantısı eklendi. `git fetch origin`, `git log -5`, dal karşılaştırması ve `.agents/qa.ps1 status` ile kaynak tabanı `b282b45` doğrulandı. [Windows QA](https://github.com/crzyprty/Volume-Tools/actions/runs/51957841877) başarılı, yayın işi atlanmış. İnceleme gününde son genel yükleyici [v1.3.14](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.14).

**Kontroller.** `cargo build --locked --release -p volume-tools-router`, `.agents/spatial-audit.ps1` (11/11), `cargo test --locked -p volume-tools-router --lib clean_` (7/7) ve `python -B .agents/blind_abx.py --self-test` geçti. Yönlendiricinin `--self-test` denemesinde RAW +50 dB ve kasıtlı iki sınır aşımı doğrulandı. `--benchmark` tek koşuda 3D için p99 0,6702 ms, dört koşulda toplam 20.000 blokta 10 ms aşımı sıfır verdi. İlk kaynak aramasında PowerShell yol sözdizimi hata verdi, dosyalar ayrı adlarla okundu.

**Aygıt ve sonraki iş.** `--probe` iki etkin çıkıştan rota planladı. `--spatial-probe` fiziksel uçta 16 bit PCM / 48 kHz, stereo ve 128 dinamik nesne kapasitesi bildirdi. İlk kabuk WinRT türünü bulamadı. Windows PowerShell 5.1’de ses çıkışı arayüzü bire bir eşleştirildi ve etkin Dolby Atmos for Headphones biçimi ayrıca okundu. İnsan dinlemesi, fiziksel gecikme ve 7.1.4 hoparlör testi açık. Raporda giriş ve çıkışın ayrı tanılanması, imzalı sanal uç ve dublajla fonun birlikte ölçülmesi için kabul deneyleri var.

## 26 Aralık 2026 · 1.3.24 Dublaj seçenekleri, 3D sahne ve kurulum

**Kapsam** — `git status -sb`, `git fetch origin`, `git log -5 --oneline --decorate` ve Actions denetiminde başlangıç `b24721e` idi. Kullanıcının ekran görüntüsündeki dört listeye onar seçenek eklendi. Önceden bulunan Mixkit kaynak ve günlük değişiklikleri bu commit dışında tutuldu. Çalışma klasöründen derlenen yerel kurulumlar bu değişikliği de içeriyor.

**Dublaj** — `src/dubbing.rs`, `src/main.rs` ve `src/dubbing/` altındaki kataloglar, model doğrulaması, Smart Match, seslendirme, çeviri işçisi ve testler güncellendi. 21 sağlayıcı için seçim ve çevrimiçi sohbet hizmetleri için ayrı anahtar/model ayarları var. Yerel Speech, Translate ve Voice listelerinde 20'şer satır var. Dil uyumsuzluğu açıklanıyor. Türkçede 16 uyumlu satır var. Windows seçeneği yüklü sese bağlı. On sabit [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) profili aynı paketi kullanıyor. [Piper](https://github.com/k2-fsa/sherpa-onnx/releases/tag/tts-models) kataloğu 19 sese çıktı. [Whisper](https://huggingface.co/ggerganov/whisper.cpp), [HY-MT1.5](https://huggingface.co/tencent/HY-MT1.5-1.8B), [mBART-50](https://huggingface.co/facebook/mbart-large-50-many-to-many-mmt) ve [Riva](https://huggingface.co/nvidia/Riva-Translate-4B-Instruct-v2) dahil model ve sağlayıcı belgeleri incelendi. Yeni çeviri paketleri Python 3.12 kullanıyor. Dosya sürümleri ve SHA-256 değerleri `text_model_assets.rs` içinde sabit.

**3D** — `src/stage.rs` ve `src/main.rs` içinde eski kayıtların silinmesi ve sessiz/solo durumlarının sıfırlanması engellendi. Boş veya geçersiz etkin yuva için kayıtlı sahneye dönüş eklendi. Manuel konumlar ile canlı otomatik konumlar ayrıldı. `crates/volume-boss-dsp/src/lib.rs` içinde düşük frekansta yan sinyalin işareti, çok kanallı otomatik yön, ön kanalların ayrı bant konumları ve filtre önbelleği düzeltildi. 7.1 kulaklık geçişinde aynı filtre iki kez çalışmıyor. `crates/volume-tools-router/src/{live,diagnostics}.rs` yükseklikleri kapatırken mevcut 15 ms'lik geçişi kullanıyor.

**Denemeler** — `.agents/qa.ps1 prepare`, `scripts/prepare-ort.ps1`, `npm ci --ignore-scripts` çalıştı. İlk `.agents/qa.ps1 rust` denemesinde eski test 3D kapanır kapanmaz mutlak sessizlik bekledi. Artık %50 yükseklikte ilk örnekleri, geçişin sonunu ve sonraki paketin tamamını denetliyor. Yeni kulaklık denemesinde merkez yayılımı sağ yönü maskeledi. Yayılım filtrelenmiş ön sinyale göre düzeltildi ve iki yönde sınandı. Son Rust koşusunda 528 test geçti, 71 isteğe bağlı test atlandı. `.agents/qa.ps1 web` ile 360, 1280 ve 1920 pikselde 6 test geçti. `README.md`, `assets/{faq,privacy}.html` ve `qa/web/help.spec.js` güncellendi. `git diff --check` temiz. `cargo fmt --all -- --check` mevcut genel biçim farklarını da bildiriyor, ilgisiz dosyalar biçimlendirilmedi.

**Model doğrulaması** — İlk Piper koşusunda Windows'un eski ONNX DLL'i kullanıldı. Kurulumda kullanılan doğrulanmış DLL'lerle `verify_piper_cli` 19 sesi, `all_voice_styles_render` 10 Supertonic 3 profilini ses üreterek doğruladı. `selected_translation_smoke` denemesinde Türkçe çeviriye açıklama ekleyen küçük Qwen adayı çıkarıldı. HY-MT1.5 1.8B, HY-MT2 1.8B ve mBART-50 İngilizceden Türkçeye denendi. On yeni çeviri modelinin 66 yapılandırma ve metin kodlama dosyasının özetleri, model sınıfları ve istek biçimleri doğrulandı. Diğer yedi modelle tam çeviri yapılmadı. Servislerin herkese açık model uçları ve yerel istek testleri kontrol edildi. Anahtarlı ücretli çağrı yapılmadı.

**Kurulum ve sonraki iş** — Ana paket ve ASR için Cargo dosyaları, kilitler, `build.rs` ve `installer/VolumeTools.iss` 1.3.24'e yükseltildi. `.agents/qa.ps1 setup` ile `scripts/build-setup.cmd`, DSP ve RAW öz sınamaları geçti. ASR bağlayıcısı LNK4098 uyarısı üretti. Ana uygulama, ASR ve iki kurulum dosyası 1.3.24.0 olarak doğrulandı. `../dist/VolumeTools-Setup.exe` imzasız, 21.824.937 bayt, SHA-256 `70CA12935C96D93EFA885B8C8D279D23A634175D30642DBAD8FA26CB81D38E10`. `VolumeTools-Setup-Test.exe` geçerli yerel test imzalı, 21.826.760 bayt, SHA-256 `B891022F54DA5B434E2DF461968E01FF793E75C8FB3E220F552B5234047F6ECD`. GitHub QA sonucunu denetle. Canlı fiziksel çok kanallı donanım, anahtar gerektiren hizmetler ve kalan büyük modeller ayrıca denenebilir. Sürücü ve uygulama kurulmadı, genel sürüm yayımlanmadı.

## 26 Aralık 2026 · 1.3.23 Clean çıkış, aygıt biçimi ve rota sürekliliği

**Başlangıç ve amaç** — Güncel `main` üzerine Dolby Atmos ile tarafsız karşılaştırmayı ve yüksek ses isteğinin dahili, USB, kablolu ve Bluetooth çıkışlarında daha tutarlı davranmasını ele aldım. Yeni geliştirme 1.3.23 olarak paketlendi. Önceden var olan Mixkit duvar kâğıdı değişikliği korunuyor.

**Değişen alanlar** — `crates/volume-tools-router/src/{lib,live,master,meter,outputs,spatial,device_format}.rs` içinde Clean/RAW modu, bağlı ileri-bakış koruması, 12 kanal yatağı, yükseklik geçişi, paket kenarı köprüsü, stereo konuşma maskesi, aygıt formatı sorgusu ve ölçer nesil sınırı güncellendi. `src/{engine_control,main,listening_panel}.rs` Clean anahtarını, etkin aygıt ve biçim görünümünü, true-peak geçmişini ve 3D oda kapalı durumunu gösteriyor. Sürüm dosyaları Cargo kilitleri, `build.rs`, ASR paketi ve Inno Setup ile 1.3.23'e yükseltildi.

**Biçim ve ses politikası** — Yeni profillerde Clean açık. Clean yalnız gerektiğinde bağlı kazanç azaltımı yapıyor ve kısa ileri-bakış gecikmesi ekliyor. RAW açıkça seçilebiliyor ve taşma yapabilir. 24-bit/48 kHz zorla seçilmedi. Windows `PKEY_AudioEngine_DeviceFormat` ile aygıtın bildirdiği biçim okunuyor, DSP 32-bit float çalışıyor. Bluetooth HFP'nin 8/16 kHz'e geçebileceği yardım ve raporda açıklandı.

**Denemeler** — İlk tam workspace testinde `whisper-rs-sys` eski CMake üreticisi nedeniyle başarısız oldu. Yalnız `target/debug/build/whisper-rs-sys` oluşturma klasörü temizlenip test tekrarlandı. `cargo test --locked --workspace --no-fail-fast` başarıyla tamamlandı. Router hedefinde 108 test geçti, 5 test yok sayıldı. `git diff --check` içerik hatası vermedi. `cargo fmt --all -- --check` tüm geçmiş dosyalardaki biçim farkları nedeniyle temiz sonuç vermedi, bu işte ilgili kaynaklar derlenip test edildi ve geçmiş dosyalar topluca yeniden biçimlendirilmedi.

**Belgeler ve web** — `README.md`, `assets/faq.html`, `assets/privacy.html`, `qa/web/help.spec.js` Clean/RAW, aygıt biçimi ve Bluetooth sınırlarıyla eşitlendi. Yeni tarafsız rapor `docs/dolby-atmos-karsilastirma-1.3.23.md` olarak yazıldı. `docs/console.md` QA komutlarıyla güncellendi. Web QA 6/6 geçti.

**QA ve paket** — `.agents/qa.ps1 check` başarılı oldu. `.agents/qa.ps1 rust` 509 testi geçti, 71 testi atladı. İlk `.agents/qa.ps1 setup` Release CMake önbelleğindeki Ninja üreticisi nedeniyle 101 ile durdu. Yalnız `target/release/build/whisper-rs-sys` klasörü temizlendi ve tekrar başarılı oldu. DSP/RAW kontrolleri geçti. İki kurulum da 1.3.23 olarak üretildi.

- `VolumeTools-Setup.exe` (NotSigned) SHA-256 `7C03696003978C45550401CD661AA4D6531935FC64D71DBBB74429C31CA1797C`
- `VolumeTools-Setup-Test.exe` (yerel test imzası Valid) SHA-256 `F0CAFA326E24009C3B8D1EA4EA569E0CA1854C3FA99A6E4314ABB96567CFC236`

**Sıradaki iş** — Kaynak, yeni rapor ve günlük birlikte commit edilip yetkili uzak depoya gönderilecek. Uzak ağaç, Actions durumu ve commit sonrası kurulum özetleri kontrol edilecek. Gerçek Bluetooth codec, 24-bit DAC ve uçtan uca ABX ölçümü bu çalışmanın dışında kaldı.

## 26 Aralık 2026 · 1.3.22 kısa replikler, yerel sesler ve duvar kâğıdı

**Başlangıç** — git fetch origin, status, log ve Actions kontrolüyle edebd00 esas alındı. Önceki iş akışı bekliyordu. Önceden var olan Mixkit çalışması ve kayıtları commit dışında korundu, yerel kurulumda mevcut.

**Dublaj** — src/dubbing/input.rs ve pipeline.rs kısa konuşma veya akış kesilmesi sonrası beklemeyi 360 ms yerine 240 ms yaptı. Müzik altında son konuşma kontrolü 800 ms pencereyle 120 ms aralıkta çalışıyor. Yüksek efekt sonrası düşük seviyeleri korumak için enerji eşiği düşürüldü. Sürekli ses 4 saniyede kesiliyor. İlk denemede ara duraklama testi iki parça üretti. Orta uzunluktaki cümlelerin 2,5 saniyelik eşiğine dönülüp azami parça süresi 3,4 yerine 4 saniyeye ayarlandı. Kısa replik, efekt, duraklama ve veri kaybı testleri geçti. Gerçek oyun, mikrofon ve uçtan uca gecikme ölçümü yapılmadı.

**Seçimler** — src/main.rs ve src/dubbing altındaki models, offline_catalog, phonemizer, smart_match dosyaları güncellendi. Set source kaldırıldı. Auto için on çok dilli seçim var. Elle dil isteyen eski seçim Auto altında Whisper Small Q5'e taşınır. Save, Update açıkken seçili paketlerin eşitlemesini başlatır. Voice içinde tek Pokka ve tek Supertonic var. İtalyanca Paola arşiv ve içerik özetleri doğrulandı. On seçenek yedi ayrı Piper sesi içeriyor. README, assets yardım ve gizlilik sayfaları, qa/web/help.spec.js ile sürüm dosyaları güncellendi.

**Duvar kâğıdı** — src/wallpaper.rs içinde Live ve Static onar kaynak, ortak yalnız Wikimedia. curl ile video başlıkları denendi. static_menu_streams_distinct_images testinde on kaynaktan ikişer farklı görüntü açıldı. public_wallpaper_providers_return_playable_media önce Wikimedia arama yoğunluğu nedeniyle başarısız oldu. Daha küçük sorgu ve bilinen konularda doğrudan Commons kategori yedeği sonrası geçti.

**Doğrulama** — prepare, prepare-ort.ps1, npm ci --ignore-scripts çalıştı. İlk katalog sayıları ve gizlilik sayfasındaki eksik Paola bilgisi düzeltildi. Son .agents/qa.ps1 rust 509 geçti, 71 atlandı. Chrome web 6/6, window_fit 3/3 ve git diff --cached --check geçti. VT_TEST_DUBBING_DIR altında verify_piper_cli dokuz paketi doğruladı. .agents/qa.ps1 setup ile DSP, RAW ve iki kurulum kontrol edildi. 1.3.22.0 SHA-256 özetleri aşağıda.

- VolumeTools-Setup.exe (NotSigned) b683533ce2519f1ab0e961737a5df6173a321e37a441b9e86416b813ec7f97a4
- VolumeTools-Setup-Test.exe (yerel test imzası Valid) ead09f55643e032cc203816fb8437dc3c2cba8b37eb3664556c8f42c898bf817

**Sonraki adım** — Uzak ağaç ile Actions durumunu kontrol et. Oyun içi konuşma ve müzik karışımında gecikme ile yanlış tetiklemeleri ölç.

## 26 Aralık 2026 · 1.3.21 yerel dublaj listeleri

**Başlangıç** — git status, fetch origin ve log ile 4ae229e doğrulandı. Önceki Actions bekliyordu. Önceden var olan Mixkit değişiklikleri ve günlük satırları commit dışında korundu. Yerel kurulum bu Mixkit kodunu içerir.

**Kapsam** — src/main.rs, src/dubbing.rs ve src/dubbing içindeki katalog, model, pipeline, Smart Match ve test dosyalarında Speech, Translate ve Voice listeleri onar seçeneğe indirildi. M2M100 ve Supertonic 3 listede birer tane. Önceki ayarlar korunuyor. Dil isteyen tanıyıcılarda kaynak seçimi açılıyor. Rematch ve tahmini toplam indirme yazısı kaldırıldı. Tek Smart Match kutusu kapatılıp açıldığında elle yapılan seçimler sıfırlanıyor. README, assets/faq.html, assets/privacy.html ve qa/web/help.spec.js güncellendi. Ana paket, ASR, kilit dosyaları, build.rs ve Inno Setup sürümü artırıldı.

**Çeviri** — translation_assets.rs, translation_worker.rs ve translation_worker.py ile altı model için ayrı Python 3.12 ortamı, sabit paketler ve doğrulanan dosyalar eklendi. NLLB-200 ONNX kullanıyor. Hugging Face dosya bilgileri kontrol edildi. TranslateGemma ile VoxNexus erişim onayı ve HF_TOKEN gerektiriyor. Erişimli iki model, MADLAD ve Index 9B gerçek ağırlıklarla denenmedi.

**Kontroller** — prepare, scripts/prepare-ort.ps1 ve npm ci --ignore-scripts tamamlandı. İlk E0500 ödünç alma hatası giderildi. PLaMo testinde tekrarlanan çıktı için üretim önbelleği kapatıldı. cargo test selected_translation_smoke ile PLaMo, Index 2B ve NLLB ayrı ayrı geçti. İlk rust ve setup çalıştırmasında hizmet derlemesi E0583 verdi. Modül yolu açıkça tanımlandı. Tekrarda 505 Rust testi geçti, 71 atlandı. window_fit 3/3 ve web 6/6 geçti. git diff --cached --check temiz. Geçici model klasörünün temizliği engellendi, target altında kaldı.

**Paket** — .agents/qa.ps1 setup ile scripts/build-setup.cmd, DSP ve RAW kontrolleri başarılı. İki kurulum da 1.3.21.0. SHA-256 değerleri aşağıda.

- VolumeTools-Setup.exe (NotSigned) B97AF5E05D4BDAD01C3372693C62BF6C8613B60B86B58C4054F657C4C825D7C7
- VolumeTools-Setup-Test.exe (yerel test imzası Valid) 217B29C0FB0DFF9B354E30856134FA218865211A9F04597A256DEA64548D247F

**Sonraki adım** — Uzak ağaç ve Actions kontrolü, izinli modellerle uçtan uca ses denemesi. Kurulum yapılmadı.

## 26 Aralık 2026 · 1.3.20 otomatik dil algılama ve ses profilleri

**Başlangıç** — git fetch origin, status ve log ile 9f8abee doğrulandı. Önceki Actions bekliyordu. Yerel Mixkit kodu, eski günlük ve konsol kayıtları korundu. Yerel kurulum Mixkit değişikliğini içeriyor, commit dışında tutuldu.

**Değişiklik** — src/dubbing/models.rs, pipeline.rs, voice_model.rs ve src/main.rs içinde Speech için otomatik dil algılayan on seçenek, Translate için on seçim ve hedef dile göre sıralanan on Voice profili. OPUS otomatik kaynakta M2M100 kullanır. Supertonic 3 desteklenen hedefte Pokka eksikse ek profiller sunar. Önceki kayıtlar okunur. Sıralama kullanım önerisidir. Tam model karşılaştırması yapılmadı. README, yardım, gizlilik, qa/web/help.spec.js, Cargo paketleri, kilitler, build.rs ve Inno sürümü güncellendi.

**Denetim** — .agents/qa.ps1 prepare ve scripts/prepare-ort.ps1, rust (503 geçti, 69 atlandı), cargo test --locked --bin volume-tools window_fit (3/3), npm ci --ignore-scripts ve web (Chrome 6/6) geçti. Supertonic ve Pokka model kartları incelendi. Yerel model klasörüne tekrar erişilemeyince ayrı test dizininde 16 Supertonic dosyası SHA-256 ile doğrulandı. all_voice_styles_render --ignored ile Türkçe ve İngilizce on profil ses verdi. Büyük geçici test paketi temizlendi. Yerel HTML karşılaştırma dosyasının ilk kontrolünde yanlış Node işlev adı kullanıldı. pathToFileURL ile Chrome 10 ayrı ses ve 360 piksel genişliği doğruladı. Her Speech modelinde canlı dil tespiti sınanmadı.

**Paket** — .agents/qa.ps1 setup ve scripts/build-setup.cmd geçti. Kullanılmayan kod ve bağlayıcı uyarıları var. DSP ve RAW geçti. Get-AuthenticodeSignature ve Get-FileHash ile 1.3.20.0 kurulumları denetlendi.

- VolumeTools-Setup.exe imzasız, SHA-256 1560B708D4C4D6B3C32BA2CF7F4CE2456118EC0100A523B82AD22D45C97D8FC7
- VolumeTools-Setup-Test.exe yerel test imzası geçerli, SHA-256 9B7E2F62E84A7727E091EB54E86FB5A31485BF3267D264D4FB1192199580F3A1

**Sonraki adım** — git diff --cached --check, push ve fetch sonrası uzak ağaç ve Windows Actions kontrolü. Gerçek cihazda çok dilli konuşma sınanmalı.

## 26 Aralık 2026 · 1.3.19 Smart Match, Hugging Face ve çevrim içi duvar kâğıtları

**Başlangıç** — git fetch origin, status ve log ile 3e1cf78 doğrulandı. Önceki Actions bekliyordu. Yerel Mixkit kodu ve eski günlük kayıtları korundu, bu commit dışında tutuldu. Yerel kurulum bu Mixkit değişikliğini de içeriyor.

**Dublaj** — src/main.rs, src/dubbing.rs ve src/dubbing altındaki smart_match, models, phonemizer, translate ve tests güncellendi. Speech 20, Translate 10, Voice 10. Smart Match varsayılan açık. Speech ve dil değişikliklerinde donanıma göre öneri üretir. Elle değiştirilen iki alanı ayrı tutar. Rematch sabitlemeyi kaldırır. Dosya boyutları üzerinden yaklaşık eksik paket boyutu gösterilir. Save ile sadece seçili modeller ve gerekli bağımlılıkları indirilir. Qwen için Whisper yedeği gereklidir. 20 adayın model kartları incelendi ve yerel değerlendirme hazırlandı. Yeni motor eklenmedi.

**Sağlayıcı** — Hugging Face üçüncü sıraya geldi. 11 sağlayıcı, ayrı korunan anahtar, model ve izin bağlantısı. Resmî Inference Providers belgeleri ile model listesinden Qwen/Qwen3.5-9B kontrol edildi. Harici ücretli istek yapılmadı. Sahte yanıtlarla hedef ve kimlik doğrulama başlığı sınandı. README, yardım, gizlilik, qa/web/help.spec.js, Cargo paketleri, kilitleri, build.rs ile Inno sürümü güncellendi.

**Duvar kâğıdı** — src/wallpaper.rs içinde Static menüsü yeniden düzenlendi. Her iki modda Wikimedia var. NSF statik menüden çıkarıldı. WallpaperHub, Kaboompics ve Free Nature Stock ilk ağ kontrolünde HTTP 403 döndürdü. İlk tam dosya denemesi kullanıcı isteğiyle durduruldu ve 17 geçici test resmi silindi. Çevrim içi oynatma dosya tabanlı Windows yoluna düşmüyor. Yeni ağ testi yalnızca bellekte farklı adresler, görüntü başlıkları ve no-store kontrolü yapar. Tüm kategoriler ve uzun süreli masaüstü oynatma sınanmadı.

**Test ve paket** — .agents/qa.ps1 prepare, scripts/prepare-ort.ps1, rust, npm ci --ignore-scripts ve web geçti. Son Rust sonucu 503 geçti, 69 atlandı. Chrome 6/6. cargo test --locked --bin volume-tools window_fit ile 3/3, static_menu_ -- --include-ignored --nocapture ile 2/2 ve 10 kaynaktan 20 ayrı görsel adresi doğrulandı. .agents/qa.ps1 setup ve scripts/build-setup.cmd geçti. Kullanılmayan kod uyarıları var. DSP ve RAW denetimleri geçti. Get-AuthenticodeSignature ve Get-FileHash ile 1.3.19.0 kurulumları denetlendi.

- VolumeTools-Setup.exe imzasız, SHA-256 DCE100D0008715DD66D10C80BD7DAE8384E255EB5ADDB561A755E3F595591C9A
- VolumeTools-Setup-Test.exe yerel test imzası geçerli, SHA-256 7EA2554ECD76CD31D12814E9D3C5951BEBE9CE57B9F193EB109D83B4F1EC698E

**Sonraki adım** — git diff --cached --check, push, fetch ve uzak ağaç karşılaştırması sonrası Windows Actions sonucunu izleyin. Gerçek cihazda dil geçişleri ve gecikme ölçülmeli.

## 26 Aralık 2026 · 1.3.18 OpenRouter ve tek OPUS seçimi

**Başlangıç** — git fetch origin, status ve log ile 4071e9d doğrulandı. Önceki Actions devam ediyordu. Yerel Mixkit kodu ve eski günlük kayıtları korundu, yeni commit dışında tutuldu. Yerel kurulum bu Mixkit değişikliğini de içeriyor.

**Kapsam** — src/dubbing.rs, src/main.rs, src/dubbing/translate.rs ve tests.rs içinde ikinci sağlayıcı OpenRouter oldu. Ayrı korumalı anahtar ve model kaydı kullanıyor. Google Cloud Translation kaydı Local olarak açılıyor. Google AI Studio korunuyor. OpenRouter model dizininde openai/gpt-4.1-mini doğrulandı. Ücretli istek yapılmadı, sohbet bağlantısı yapay yanıtla denendi.

**Yerel modeller** — src/dubbing altındaki local_catalog.rs, models.rs, local.rs ve pipeline.rs içinde 20 Speech, 10 Translate, 10 Voice seçeneği korundu. Tek OPUS seçeneği 27 yönü kapsıyor. Eski yön kayıtları tek seçeneğe taşınıyor. Otomatik kaynak ve eşleşmeyen yönler M2M100 kullanıyor. Yalnızca seçilen çeviri paketi indiriliyor. M2M100 için altı ek hassasiyet sürümü tanımlandı. Hugging Face sabit sürümündeki 12 dosyanın boyut ve SHA-256 alanları ile HTTP 206 yanıtları doğrulandı. Tam ağırlıklar indirilmedi. Tüm sürümlerle gerçek çeviri ve canlı mikrofon doğrulaması sonraki adım. README, yardım, gizlilik, qa/web/help.spec.js, Cargo paketleri ve kilitleri, build.rs ve Inno sürümü güncellendi.

**Testler** — .agents/qa.ps1 prepare ve scripts/prepare-ort.ps1 çalıştı. İlk rust ve setup denemelerinde CMake Visual Studio ile mevcut Ninja önbelleği çakıştı. Developer PowerShell ve Ninja ile tekrarlandı. Son Rust testlerinde 499 geçti, 68 atlandı. npm ci --ignore-scripts ve .agents/qa.ps1 web ile Chrome 6/6 geçti. Son .agents/qa.ps1 setup ve scripts/build-setup.cmd başarılı. Kullanılmayan kod uyarıları var. DSP ve RAW kontrolleri geçti. Get-AuthenticodeSignature ve Get-FileHash ile 1.3.18.0 kurulumları denetlendi.

- VolumeTools-Setup.exe imzasız, SHA-256 236F50307DB88E37283635EF1D53FCDC248EDCB1982ADF3C8E180FEE2D6D83CB
- VolumeTools-Setup-Test.exe yerel test imzası geçerli, SHA-256 6F02F6CEB921FB29F3F093D1C984F9965A74EEC4D1089013576D8720FAB597FE

**Sonraki adım** — git diff --cached --check, push, fetch ve uzak ağaç karşılaştırması sonrası Windows Actions sonucunu izleyin.

## 26 Aralık 2026 · 1.3.17 kaynaklar, yerel çeviri ve seslendirme

**Başlangıç** — git fetch origin, status ve log ile 63d4268 doğrulandı. Önceki Windows denetimi 51920600542 başarılı. Daha önceki yerel Mixkit değişikliği, günlük ve konsol kayıtları korundu. Kurulum çalışma kopyasındaki Mixkit değişikliğini de içerir.

**Duvar kâğıdı** — src/wallpaper.rs içindeki Static menüsünde tam on çevrim içi kaynak var. Free Nature Stock yerine Wallhaven ilk sırada. Güvenli içerik ve en az 1920×1080 filtresi var. Eski ortak anahtar bu hizmete gönderilmiyor. Live sırası ve yerel dosyalar korundu. .agents/qa.ps1 prepare, scripts/prepare-ort.ps1, rust ve setup ile ara derleme tamamlandı. cargo test --locked --bin volume-tools public_wallpaper_providers_return_playable_media -- --ignored iki denemede de geçti.

**Araştırma** — Hugging Face model kartları ve Open TTS Leaderboard v1.11.1 üzerinde sabit sesli MiniMax sonuçlarıyla 50 ses seçeneği incelendi. Veri deposuna doğrudan istek reddedildiği için yayımlanan tablo arayüzü kullanıldı. 33 adayın ölçümü, diğer 17 adayın kartları ve iki ses örneği yerel HTML raporunda. Chrome’da 10 ve 50 satır, filtreleme, ses uzunluğu ve mobil genişlik doğrulandı. Python ile ayrı test klasöründe sherpa-onnx 2.0.4 ve pokka-tts 1.0.5 kuruldu. İlk tokenizers sürümü uyumsuzdu, 0.23.3 ile denendi. Kokoro sözlükte sözcük atladı. Kitten ve Kokoro için fonem girişi düzeltildi. Nabra giriş hazırlığı başarısız oldu, hız puanı verilmedi. Pokka Mini Fransızca tekrar ve Pokka Almanca son ses denemeleri kısa tek cümlelerde uzun sessizlik kontrolüne yol açtı.

**Uygulama** — src/main.rs, src/dubbing.rs ve src/dubbing altındaki models, local, local_catalog, model_assets, pipeline, speech, translate, tests, pokka ve pokka_assets güncellendi. Provider on hizmet, Speech yirmi, Translate ve Voice onar seçenek. Auto çevrim içi servisi kaldırıldı. Eski Auto kayıtları Local kullanıyor. Google Cloud Translation ve Google AI Studio anahtarları ayrı. Whisper Large ailesindeki altı dosyanın model kimlikleri, boyutları ve SHA-256 kayıtları sabit Hugging Face sürümüyle karşılaştırıldı. Hy-MT3 7B yarım duyarlıklı ONNX önbelleğiyle destekleniyor. Pokka ve Mini için Rust CPU motoru ve doğrulanan paketler eklendi. Yerel Japonca okuma desteği olmadan sırasıyla 24 ve 14 dil sunuluyor. Paketler seçimle hazırlanıyor. İki Cargo paketi, kilitler, build.rs, Inno sürümü, README, yardım ve gizlilik sayfaları ile qa/web/help.spec.js güncellendi.

**Denemeler** — cargo test --locked --bin volume-tools ile hy7_translation, exercise_quick_translations ve pokka_native_speech ayrı --ignored çalıştırmalarında geçti. On çeviri seçeneği gerçek modelle sınandı. Son ses testinde İngilizce, Almanca, Fransızca ve Türkçe için yedi kombinasyon doğrulandı. Kısa Fransızca ve Almanca örneklerindeki uzamalar giderildi. Son .agents/qa.ps1 rust toplamı 497 geçti, 68 atlandı. window_fit ilk tekrarda çalışan ses testi yüzünden dosya kilidine takıldı, ayrı tekrarda 3/3 geçti. npm ci --ignore-scripts ve .agents/qa.ps1 web ile Chrome 6/6 geçti. Ücretli servisler yapay yanıtlarla denendi. Canlı mikrofon, tüm dil çiftleri ve tüm sesler denenmedi.

**Paket** — Son .agents/qa.ps1 setup ve scripts/build-setup.cmd geçti. Kullanılmayan kod ve bağlayıcı uyarıları var. DSP ve RAW sınamaları geçti. Get-AuthenticodeSignature ve Get-FileHash ile 1.3.17.0 doğrulandı. Test için indirilen geçici büyük model ağırlıkları temizlendi.

- VolumeTools-Setup.exe imzasız, SHA-256 F77CA464B0B05B7F4CA8C3FFE23C475CC02BE5D5D8A925DA4BEBBE31F5C1D60D
- VolumeTools-Setup-Test.exe yerel test imzası geçerli, SHA-256 63ECF82371B526ECB008FAE38415CE72EA662DDE705A718113633C2B46865572

**Sonraki adım** — git diff --cached --check sonrası push, fetch ve uzak ağaç kontrolü. Windows Actions sonucunu izleyin. Doğal uzun duraklar ve gerçek cihazda dublaj gecikmesi ayrıca sınanmalı.

## 26 Aralık 2026 · 1.3.16 Speech, sağ tıkla yapıştırma ve tüm duvar kâğıdı katalogları

**Kapsam** — git fetch origin, status ve log ile 195f6e0 tabanı doğrulandı. Önceki Windows denetimi 51916979770 başarılı. Yerel Mixkit değişiklikleri korundu. src/main.rs, src/dubbing altındaki models, whisper_catalog, offline_catalog, offline, qwen ve recognition dosyaları güncellendi. Speech listesine Qwen3-ASR 1.7B, Omnilingual 1B v2, Cohere Transcribe, Parakeet TDT v3 ile altı çok dilli Whisper seçeneği eklendi. Kalite öncelikli modeller üstte, daha hafif seçenekler altta. Eski kayıtlar ve olağan indirme listesi korundu. On ek seçenek Save ve Update ile hazırlanıyor. URL, uç nokta, API anahtarı ve model kimliği alanlarında Paste ortak menüye bağlandı. README, yardım ve gizlilik sayfaları, qa/web/help.spec.js ile iki Cargo paketi, kilitler, build.rs ve Inno sürümü güncellendi.

**Model denemeleri** — GitHub sürüm paketleri ile Hugging Face sabit sürümlerinin boyut ve SHA-256 değerleri doğrulandı. İlk ses dosyası 24 kHz olduğundan 16 kHz referans seçildi. Qwen 1.7B GPU çalışanı hem otomatik hem sabit İngilizce ile metin üretti. İlk ONNX denemesinde Windows sistemindeki eski çalışma zamanı yüklendi. Paketlenen 1.32 kitaplığıyla ayrı test süreci kullanıldı. Cohere 2 Nano, sherpa-onnx 2.0.4 ile boyut uyuşmazlığı verdi ve listeden çıkarıldı. Son cargo test --locked --bin volume-tools multilingual_packs_decode_reference_speech -- --ignored denemesinde Omnilingual, Parakeet ve Cohere aynı konuşmayı çözdü. Altı Whisper seçeneğinde dosya kayıtları denetlendi. Model dosyaları Git dışında tutuldu.

**Duvar kâğıdı** — src/wallpaper.rs ve src/wallpaper/catalogs.rs içinde tek seçenekli Unsplash kategorisi dahil tüm Live ve Static kataloglarında önce kategori, tükenirse aynı sağlayıcıdan diğer içerikler seçiliyor. Bu durumda başlıkta (All) görünüyor. Akışta açılmayan bağlantılar ve geçerli görsel ayrı izleniyor. Başarısız denemeler sınırlı, yeni istekte eski hatalar temizleniyor. Wallhaven, Pixabay ve Wikimedia statik aramalarında da yüklenemeyen adresler eleniyor. Tüm kataloglar için seçili kategori önceliği, tükenme ve tüm adresler elendiğinde tekrar yapılmaması sınandı. Python ile sınırlı medya yanıtı kontrolünde 49/49 statik ve 61/69 canlı adres geçti. Menü dışındaki WallsFlow 5 bağlantıda HTTP 403, ESO 3 bağlantıda HTTP 429 döndürdü.

**Doğrulama** — .agents/qa.ps1 prepare, scripts/prepare-ort.ps1 ve npm ci --ignore-scripts geçti. İlk web testinde gizlilik sayfasındaki eski sayı nedeniyle üç deneme başarısız oldu. Metinler eşitlenince son iki web çalışması Chrome'da 6/6 geçti. Son .agents/qa.ps1 rust toplamı 494 geçti, 64 atlandı. cargo test --locked --bin volume-tools window_fit 3/3 geçti. İlk public_wallpaper_providers_return_playable_media --ignored çalışmasında Wikimedia yoğunluk yanıtı boş sonuç sanıldı ve Internet Archive zaman aşımına uğradı. Wikimedia aramalarına geçici hata denemesi, Archive yanıtına tamponlu okuma ve daha uzun süre eklendi. Aynı ağ testi 1/1 geçti.

**Paket** — Önceki paketleme bitmeden başlatılan .agents/qa.ps1 setup denemesi ONNX dosyası kilitli olduğundan durdu. Tekrarında scripts/build-setup.cmd, DSP ve RAW geçti. Kullanılmayan kod ve bağlayıcı uyarıları var. Get-AuthenticodeSignature ve Get-FileHash ile 1.3.16.0 doğrulandı. Yerel paketler çalışma kopyasındaki Mixkit desteğini içeriyor.

- VolumeTools-Setup.exe imzasız, SHA-256 7082DB4700D7419B55EF9A327C36B2270D374C9BA0A3A0DEF05812E72F0FAE56
- VolumeTools-Setup-Test.exe yerel test imzası geçerli, SHA-256 C1F6529A69C2A02AB69B6CBEDA8101D7475903EC694AB353B3EFBC0A7BE89DC0

**Translate ve Voice araştırması** — Hugging Face model kayıtları ve kartları üzerinden 50 çeviri ve 50 seslendirme adayı tarandı. Bulunamayan kayıtlar çıkarıldı. İlk onar öneri yerel HTML raporuna kondu. İlk Node denemesinde yanlış modül yolu düzeltildi, kök Playwright ve Chrome ile 20, 100 ve filtreli tek satır kontrolü geçti. Yeni çeviri veya ses motoru kurulmadı.

**Sonraki adım** — git diff --cached --check sonrası git push, fetch ve uzak ağaç kontrolü. Windows Actions sonucu izlenmeli. Tüm dillerde doğruluk, canlı dublaj gecikmesi ve masaüstünde sağ tık elle denenmedi. Index-Translate 2B ve ZONOS3-Mini için aynı anda bellek ve gecikme ölçümü öneriliyor.

## 26 Aralık 2026 · 1.3.15 yerel paket doğrulaması

866afb2 git push ile gönderildi, git fetch ve rev-parse ile uzak ağaç eşleşti. [Windows denetiminde](https://github.com/crzyprty/Volume-Tools/actions/runs/51916979770) web denemeleri geçti, Rust çalışması başladı. cargo test --locked --bin volume-tools ile window_fit 3/3, yerel Mixkit akış kontrolü --ignored ile 1/1 geçti. Son .agents/qa.ps1 setup ve scripts/build-setup.cmd başarılı. Kullanılmayan kod uyarıları var. DSP ve RAW öz sınamaları geçti. Get-AuthenticodeSignature ve Get-FileHash ile 1.3.15.0 doğrulandı. Yerel paketler çalışma kopyasındaki Mixkit desteğini içeriyor.

- VolumeTools-Setup.exe imzasız, SHA-256 `11A23677082A66E3171D38E197807994CBB1EDB0DFC0B679FD297EE1B80E4278`
- VolumeTools-Setup-Test.exe yerel test imzası geçerli, SHA-256 `7762379640D5F988E9B3234D1AB713750FA3A19202959C2BAFED1EDB3A1622BB`

## 26 Aralık 2026 · 1.3.15 Studio kaydı ve duvar kâğıdı geçişleri

**Başlangıç** — git status, fetch origin ve log ile 67db00b doğrulandı. gh bulunamadığı için API üzerinden önceki Windows denetiminin (51847209890) başarılı olduğu kontrol edildi. Yerel Mixkit değişiklikleri çalışma kopyasında korundu.

**Studio** — src/main.rs ve src/studio_slots.rs içinde on ayar tek kayıtla mod başına saklanıyor. Kaydırıcı ve Reset önizleme yapıyor, Save sonucu Saved veya Retry olarak görünüyor. Önceki ortak kayıt ait olduğu moddan okunabiliyor. Ana uygulama, ASR çalışanı, kilitler, build.rs ve Inno sürümü 1.3.15 oldu.

**Duvar kâğıdı** — src/wallpaper.rs ve src/wallpaper/platform_categories.rs içinde eş başlıklı öğeler kaynaklarına göre ayrıldı. Yerel dosyalarda ve taranan sayfalarda önce yeni, liste tükendiğinde en eski öğe tercih ediliyor. Static çevrimiçi geçmişi Back ve Next ile gezilebiliyor. src/main.rs içinde Repeat ve Rotate etiketleri ayrıldı.

**Denemeler** — .agents/qa.ps1 prepare ve scripts/prepare-ort.ps1 geçti. İlk Python düzenlemesinde kodlama hatası UTF-8 ile giderildi. Whisper için Ninja ile çakışan Visual Studio CMake önbellekleri ayrıldı. Ortak ayar modülündeki E0425 sonrasında Studio kodu uygulamaya taşındı. İlk setup tekrarı ve DSP öz sınaması geçti. Son .agents/qa.ps1 rust sonucunda 493 geçti, 62 atlandı. Studio mod geçişi, ortak başlıklı içerik, geçmiş sırası ve çevrimiçi gezinme sınandı. git diff --check temiz. Gerçek masaüstü ve tüm dış sağlayıcılarda uzun süreli döngü denemesi bekliyor.

**Araştırma** — Microsoft donanım programı, OSSign ve EV ücretleri ile Qwen, Whisper ve NVIDIA konuşma modellerinin teknik belgeleri incelendi. Donanım üzerinde model karşılaştırması ve Microsoft sürücü imzası bekliyor.

## 26 Aralık 2026 · Dolby Atmos ve Volume Tools 1.3.14 karşılaştırması

**Amaç ve dosyalar** — Paylaşılan üç Markdown belgesindeki iddialar 1.3.14 kaynaklarıyla karşılaştırıldı. [Türkçe rapor](dolby-atmos-karsilastirma-1.3.14.md) kullanım senaryolarını, tutarlılık bulgularını, yapay zekâ için sıralı işleri ve kör deney tasarımını içeriyor. README, `docs/dolby-atmos.md`, `docs/dolby-atmos-kapsamli-rapor.md`, bu günlük ve `docs/console.md` güncellendi. Uygulama, paket, aygıt ve Windows ayarları değişmedi.

**İnceleme** — `git status -sb`, `git fetch origin`, `git log -5 --oneline --decorate`, `git rev-list --left-right --count HEAD...origin/main` ve `git diff --stat v1.3.14..HEAD` ile 63bd054 tabanı doğrulandı. GitHub API üzerinden Latest, açık kayıtlar ve [son QA ile yayın](https://github.com/crzyprty/Volume-Tools/actions/runs/51847209890) kontrol edildi. Dolby, Microsoft ve ITU kaynakları okundu. `rg`, `Get-Content`, `Get-CimInstance`, `Get-PnpDeviceProperty` ve Windows Runtime sorguları kullanıldı. İlk uzamsal biçim sorgusunda kısa MMDevice kimliği boş sonuç verdi. Aygıt arayüzü kimlikleriyle yeniden sorgulandı. Sanal bağdaştırıcı ve çıkış sorun kodu 0. İki fiziksel çıkışın uzamsal biçimleri farklı. Rota planlanabildi. Uçtan uca ses doğrulanmadı.

**Kontroller** — `./.agents/qa.ps1 status`, `./.agents/spatial-audit.ps1`, `python -B .agents/blind_abx.py --self-test`, `cargo test --offline --locked --release -p volume-tools-router -p volume-boss-dsp --no-fail-fast -- --test-threads=1` ve `cargo build --offline --locked --release -p volume-tools-router` çalıştırıldı. 71 + 11 + 99 test geçti, 5 aygıt testi atlandı. Betikteki 11 deney tekrar sayılmadı. Yönlendiricide `--probe`, `--spatial-probe`, `--self-test` ve üç kez `--benchmark` çalıştı. 60.000 blokta 10 ms aşımı yok. Kurulum ve genel sürüm üretilmedi.

**Ek deneyler ve sonraki iş** — Geçici Rust deneyinde ilk bağlantı denemeleri makro bağımlılığı ve LTO nedeniyle başarısız oldu. Derlenen DLL dizinleri ve ThinLTO ile düzeldi. 3D için sıfırlarla genişletilen stereoda konuşma maskesinin etkisiz kaldığı ve tepe sırasına göre farklı öneri verildiği tekrarlandı. Rapordaki ek test mevcut kaynak işlevleriyle beklendiği gibi başarısız oldu. Yalnız deneyde en büyük tepeyi karşılaştıran koşul ile geçti. Kaynak değişmedi. Python belge denetiminde bir satır aralığı düzeltildi. `git diff --check` satır sonu uyarıları dışında temiz. Sırada iki kalıcı regresyon testi, etkin çıkış bilgisinin tutarlılığı, temiz sistemde kurulum ve dinleyicili karşılaştırma var.

## 26 Aralık 2026 · Yerel proje temizliği ve Git eşitleme

**Kapsam** — Kullanıcının isteğiyle çalışma klasörünün tamamı ölçüldü. Geçici derlemelerle birlikte yaklaşık 45,06 GB olan toplam dosya boyutu 390 MB'a indi. Yaklaşık 44,67 GB dosya kaldırıldı. Bu ölçüm klasör içeriğini esas alır. Sabit bağlantılar ve eşitleme nedeniyle fiziksel diskteki alan değişimi farklı olabilir.

**İşlem** — `git fetch origin`, `git status -sb`, `git ls-files` ve `git rev-list --left-right --count HEAD...origin/main` ile kaynak ve uzak durum denetlendi. Eski Windows kopyası ve başlatıcının debug ve release çıktıları ile etkin deponun derleme önbelleği, hedef kontrolü ve `cargo clean --dry-run` sonrasında temizlendi. Etkin klasör için açık hedef parametresiyle yapılan denemede Cargo eksik CACHEDIR.TAG uyarısı verdi. `cargo metadata` ile kök ve olağan hedef dizini doğrulandı, dev ve release profilleri varsayılan hedefte temizlendi. Eski derleme yedeği, geçici model kopyaları, yinelenen indirmeler, eski kurulum denemeleri, test sonuçları, yeniden kurulabilir Node paketleri ve eski günlükler kaldırıldı.

**Korunan dosyalar** — Eski sürücü derleme dizinlerinde betiğin açtığı ayrı Git klasörleri bulundu. Gizli klasörler ve toplu temizleme kısıtı nedeniyle yalnızca üretilen dosyalar seçildi. Son sürücü adayı, imzalama malzemeleri, yedekler ve kaynaklar korundu. Geçmiş Windows kopyasının ayrı Git geçmişine ve kaydedilmemiş çalışmalarına dokunulmadı. Uygulamanın kullanıcı model önbelleği korundu.

**Doğrulama** — Ana kurulumun SHA-256 değeri GitHub Latest v1.3.14 ve SHA256SUMS.txt ile eşleşti. İki kurulumun sürümü 1.3.14.0 ve yerel test imzası geçerli. Uygulama kodu veya paket değişmedi. Derleme önbelleğini yeniden üretmemek için derleme ve testler tekrarlanmadı. Sonraki geliştirmede README'deki bağımlılık hazırlama komutlarıyla başlanabilir.

## 26 Aralık 2026 · 1.3.14 genel yayın doğrulaması

**Yayın** — Kaynak ve günlük `bde19e9` ile main dalına gönderildi. `git fetch origin` ve ağaç karşılaştırması eşleşti. Kullanıcının yerel ve genel dağıtım onayıyla `release.yml` üzerinde publish seçildi. [Otomatik Windows QA](https://github.com/crzyprty/Volume-Tools/actions/runs/51847208516) ve [elle başlatılan QA ve yayın](https://github.com/crzyprty/Volume-Tools/actions/runs/51847209890) başarıyla tamamlandı. [v1.3.14](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.14) etiketi `bde19e94b0af2ae65446e574c04ef073fc05b8a4` kaynak kaydına işaret ediyor. Sürüm notlarına Türkçe onarım raporu ve sürücü koşulları eklendi.

**Kontroller** — GitHub API, `git fetch origin --tags`, `git rev-parse`, `curl.exe`, `Invoke-WebRequest`, `Get-FileHash` ve `Get-AuthenticodeSignature` kullanıldı. Latest ve sürüm bağlantıları üzerinden iki ayrı indirme doğrulandı. Kurulum 1.3.14.0, 19.966.759 bayt, yayıncı imzasız. GitHub varlık özeti, SHA256SUMS.txt ve iki indirme aynı SHA-256 değerini verdi. Doğrulanan dosya ve sağlama toplamı `../dist/` dizinine alındı. Buradaki `VolumeTools-Setup.exe` özeti `23F17DE1528227DF74B0920E302DAD45C865F8D9730331DA92D76D2060E70539`. Yerel test dosyası önceki imza ve özetini korudu. Genel yayına eklenmedi.

**Sınır** — Yerel test model kopyalarının klasör temizliği engellendi. Büyük kopyalar yalnızca kaynakla SHA-256 eşitliği kontrol edilerek dosya bazında kaldırıldı. Kullanıcı önbelleği korundu. Sıradaki donanım doğrulaması, imzalı sanal sürücüyle fiziksel dinleme ve temiz Windows kurulumudur.

## 25 Aralık 2026 · 1.3.14 RAW kazanç, dublaj ve kurulum

**Kapsam** — Kullanıcı salt yüksek kazanç, onar farklı seçenek, ayrı onarım raporu, yerel kurulum ve herkese açık Latest yayını istedi. [Onarım raporu](onarim-raporu-1.3.14.md) davranışları ve sınırları özetliyor. Önceki günlükte paragraf sonuna kaymış belge başlığı da düzeltildi.

**Ses** — `src/main.rs`, `src/engine_control.rs` ve `crates/volume-tools-router/src/{lib,master,live,diagnostics,main}.rs` değişti. Amp seçimi ve yeniden bağlantı eski limiter bitlerini geri getirmiyor. Amp kapalı varsayılanı yalnız yeni tercihler için geçerli. Eski yüksek ayar ilk geçişte %100'e alınır. %1000'de paneldeki hatalı +100 dB yerine ölçülen 316,23 kat ve +50 dB gösterilir. OVER yalnızca öneri verir. 1.3.13 raporundaki paket bağımsızlığı canlı RAW kazancında da bu sürümde tamamlandı. Duck, dublaj komutuyla çalışır.

**Dublaj ve dağıtım** — `src/dubbing/{models,offline,phonemizer}.rs`, Cargo dosyaları, `scripts/build-setup.cmd`, lisans bildirimleri ve `docs/lisanslama.md` güncellendi. 1.13.8 yerine eSpeak NG içermeyen sherpa-onnx 2.0.4 kullanıldı. Windows x64 arşivi üst projenin özetiyle karşılaştırıldı. Piper aracı doğrudan kaynağından model eşitlemesiyle alınır. Program ve üç DLL her çalıştırmada özet kontrolünden geçer. Ana program ve ASR yardımcısı, kilit dosyaları, Windows kaynakları ve Inno betiği 1.3.14 oldu. Yardımcıdaki eksik PE sürümü için `crates/volume-tools-asr/build.rs` eklendi. Windows QA hem yardımcıyı hem ana dosyaları denetliyor. Otomatik test ve elle yayın ayrı kuyruklarda çalışır, elle yayınlar kendi aralarında sıralı kalır.

**Komutlar ve hatalar** — `git fetch origin`, durum, geçmiş ve Actions denetimi sonrası `./.agents/qa.ps1 prepare`, `./scripts/prepare-ort.ps1`, `npm ci --ignore-scripts`, `cargo update -p sherpa-onnx --precise 2.0.4` çalıştı. İlk RAW komut satırı denemesinde Windows yığını yetmedi. Tanılama ayrı iş parçacığına alındı, dört tanılama testi ve öz sınama geçti. Siwis, fr-fr yerine pakette bulunan fr ile düzeldi. Cargo test süreci sistemdeki eski ORT 1.17'yi yükleyince durdu. `scripts/test-offline.ps1` doğrulanmış DLL'leri gerçek test programının yanına koyup Cargo ile çalıştırıyor. Geçici model kopyasında sekiz Piper dönüşümü, on ses, on konuşma tanıma ve on çeviri başarılı oldu. Test verisi ve indirilen programlar depoya eklenmedi.

**Sonuç** — `./.agents/qa.ps1 rust` ile 490 geçti, 61 atlandı, hata yok. Ana uygulama 210, yönlendirici 99 test geçti. Ek `cargo test --locked --bin volume-tools` filtrelerinde window_fit 3, spatial_tests 2 ve route 4 başarılı. README, FAQ, gizlilik ve Playwright beklentileri eşitlendi. `./.agents/qa.ps1 web` Chrome 360, 1280 ve 1920 pikselde 6/6 geçti. `./.agents/qa.ps1 setup` iki kez başarılı. Bağlayıcının LIBCMT uyarısı ve kullanılmayan kod uyarıları var. DSP ve gerçek RAW paket yolu bellekte sınandı. İki kasıtlı taşma sonrası kazanç değişmedi. `--probe` Kod 52 bildirdi. Çalışan sanal aygıtta fiziksel dinleme, temiz kurulum ve sürücü değişikliği yapılmadı.

**Yerel paketler ve sıradaki iş** — Uygulama, ASR ve iki kurulum 1.3.14.0 olarak doğrulandı. Yerel derleme SHA-256 değerleri imzasız ana paket için `7CAAE2325CAC4A6E2964AD02EB540FEF59621816088CFD222F07AB08896DC51D`, yerel test imzası geçerli paket için `AA723BE60BA75B3DDCD7BCE67B4384C95FD64F8A578ECF52C7D49EB35A62B82C`. Sırada main gönderimi, elle yayın, etiket ve genel kurulumun doğrulanması var.

## 25 Aralık 2026 · 1.3.13 doğrusal yüksek kazanç ve setup güncellemesi

**Amaç** — Kullanıcının limiter olmadan yalnızca doğrusal ses yüksekliği istemi, 1000% seviyesinin gerçekten yüksek çalışması ve düzeltilen hataların ayrı bir Markdown raporunda verilmesi.

**Değişiklikler** — `crates/volume-tools-router/src/lib.rs` RAW canlı rotada `Master` lookahead ve seviye bağımlı limiter katmanını bypass ediyor, çıkış gecikmesini sıfır raporluyor ve yüksek kazancı olduğu gibi ölçüyor. `crates/volume-tools-router/src/live.rs` yeniden bağlanma varsayılanını RAW moda aldı. `src/main.rs` yeni varsayılanı doğrusal kazanç yaptı, 25–1000% açıklamasını güncelledi. README, FAQ ve gizlilik sayfaları limiter koruması açıklamalarını doğrusal kazanç ve kalibrasyon uyarısıyla değiştirdi. `docs/onarim-raporu-1.3.13.md` bulunan hataları, düzeltmeleri, sınamaları ve sınırları topluyor. Sürüm dosyaları 1.3.13’e yükseltildi.

**Not** — Kullanıcının istediği gibi normal arayüz yolu limiter kullanmıyor. Eski korumalı mod iç API uyumluluğu için tutuldu, varsayılan akış onu seçmiyor. 1000% dijital kazançtır, fiziksel dB SPL ölçümü kalibrasyon olmadan garanti edilemez.

**Komutlar ve sonuçlar** — `.agents/qa.ps1 rust` exit 0 oldu. Router hedefinde 96 test geçti, 5 test atlandı. Uygulama hedefinde 69 test geçti, 24 test atlandı. Yeni RAW kazanç testi 1/1 başarılı. `.agents/qa.ps1 web` Chrome’da 360, 1280 ve 1920 pikselde 6/6 başarılı oldu. İlk web koşusu eski `+100 dB before linked peak protection` beklentisi nedeniyle başarısız oldu, test beklentisi yeni doğrusal kazanç metnine çekilince tekrar başarılı oldu. `.agents/qa.ps1 setup` exit 0 oldu. DSP öz sınaması ve korumalı çıkış öz sınaması başarılı.

**Paket ve uzak durum** — `../dist/VolumeTools-Setup.exe` 1.3.13, imzasız, SHA-256 `B64DC615DF311D2905085585517D97497DE05E0CD48B4E937AE6AACC7269545E`. `../dist/VolumeTools-Setup-Test.exe` 1.3.13, `CN=Volume Tools Development` test imzası geçerli, SHA-256 `60675A28FC1D9616087CA5C9F2CD89D30A1B681E6BE54509591DD8B750C78271`. Windows ses sürücüsü bu makinede Kod 52 ile engelli, fiziksel hoparlör dinlemesi yapılamadı. Kaynak, rapor ve setup değişiklikleri `254b741` commit’iyle `origin/main` dalına gönderildi. GitHub Actions koşusu [51837437730](https://github.com/crzyprty/Volume-Tools/actions/runs/51837437730) web, Rust ve setup adımlarını başarıyla tamamladı.

## 25 Aralık 2026 · 1.3.12 ses, dublaj listeleri ve kesinti onarımı

**Amaç** — Kullanıcının sesin patlak/cızırtılı olması, kazancın yükselmemesi ve dublaj menülerinin birbirinden farklı olmasıyla ilgili raporunu kaynak kodundan incelemek. Dört yerel dublaj menüsünü onar farklı seçenekle sınırlamak ve güvenli ses yolunu düzeltmek.

**Değişiklikler** — `crates/volume-tools-router/src/master.rs` bas frekanslarında periyot içi kazanç pompalamasını kaldırdı. Korunan kazanç artık örnek paketinin uzunluğuna bağlı değil. `crates/volume-tools-router/src/live.rs` WASAPI lookahead gecikmesine hizalı kesinti geçişleri, sessiz paket geçişleri, yeniden başlatma, başlangıç tamponu ve saat farkı rezervi ekledi. `src/audio.rs`, `src/hotkeys.rs` ve `src/main.rs` fiziksel çıkışta Volume kapatırken sesi zorla %100 yapmayı veya sessizden çıkarmayı engelliyor. Sanal sürücü çalışmıyorsa istenen değer ile gerçek Windows seviyesi kartta ayrı gösteriliyor.

`src/dubbing/models.rs` Speech, Translate ve Voice listelerini onar farklı öğeye indirdi. Eski kaydedilmiş seçenekler kullanıcı değiştirene kadar korunuyor. Dil yönü uyuşmazlığında Save devre dışı kalıyor ve nedeni gösteriliyor. Standart model eşitlemesi seçili ve bu listelerdeki paketlerle sınırlandı, gerekli geri dönüş modeli korunuyor. `src/dubbing.rs`, `src/dubbing/speech.rs`, `src/dubbing/voice_model.rs` ve `src/dubbing/recognition.rs` dublaj çıkışında ortak tepe koruması, konuşma başına seviye ayarı, 0.75–2.00 hız sınırı, Anti-pop geçişi ve yerel tanıyıcıya kontrollü kenar payı ekledi. `README.md`, yardım/gizlilik sayfaları ve `qa/web/help.spec.js` eski All models, 30 GB ve hatalı ses sürgüsü açıklamalarından arındırıldı. Sürüm dosyaları 1.3.12’ye yükseltildi.

**Komutlar ve sonuçlar** — `git fetch origin`, `git status -sb` ve uzak karşılaştırma temiz tabanla başladı, uzak `main` ile eşitlendi. `./.agents/qa.ps1 prepare`, `./scripts/prepare-ort.ps1` ve `npm ci --ignore-scripts` başarılı. `./.agents/qa.ps1 web` Chrome’da 360, 1280 ve 1920 pikselde 6/6 başarılı. Son `./.agents/qa.ps1 rust` sonucu uygulama hedefinde 205, yönlendiricide 95, DSP ve yardımcı hedeflerde ek testlerle birlikte tüm çalışan testlerde 0 hata. Ayrıca yerel önbellekteki on ses ve on çeviri paketi sınandı. İlk kısa cümle model denemesinde Omni, Sense, Moonshine ve Zipformer anahtar sözcüğü kaçırdı. Tanıyıcı kenar payı ve seviye düzenlemesinden sonra aynı koşu Small, Qwen, Omni, Sense, Moonshine, Parakeet, FastConformer, Zipformer ve Citrinet için başarılı oldu. Qwen GPU koşusu RTX 5060 Laptop Vulkan üzerinde hazırlandı.

`./.agents/qa.ps1 setup` başarılı. `target/release/volume-tools-router.exe --self-test` ve ek korumalı çıkış öz sınaması başarılı. `../dist/VolumeTools-Setup.exe` 1.3.12, imzasız, SHA-256 `9C21FA5A0D6B70F6E8F03DFC520DE6C09DFAAD31619D38C58FBC49448F494FBC`. `../dist/VolumeTools-Setup-Test.exe` 1.3.12, yerel test imzası geçerli, SHA-256 `AB978336C8C83485984C9D040E439B314E91746C253C434A558F354F22AB4E38`. `git diff --check` yalnız satır sonu uyarıları verdi, içerik hatası vermedi.

**Sınırlar ve sıradaki iş** — Bu makinede Volume Tools sanal aygıtı Windows tarafından Kod 52 imza engeliyle devre dışı. Fiziksel hoparlörde gerçek dinleme, temiz makinede sürücü kurulumu ve cihazlar arası kör ses kıyası yapılmadı. Paketleme yerel test imzasıyla denetlendi, genel yayıncı imzası alınmadı. Yeni yayın veya Git push yapılmadı.

## 25 Aralık 2026 · Static ve Live için Wikimedia

76ecaf4 tabanında src/wallpaper.rs içindeki iki menüde ESA Hubble yerine Wikimedia seçilebilir. Eski kayıtlar Live 117 ve Static 118 için Wikimedia'ya yönlendirilir. Diğer dokuz kaynağın sırası korunur. .agents/qa.ps1 prepare, scripts/prepare-ort.ps1 ve .agents/qa.ps1 rust başarılı. On benzersiz sağlayıcı ve kayıt geçişini sınayan test dahil 463 geçti, 59 atlandı, hata yok. git diff --check geçti. Gerçek masaüstünde çevrimiçi medya oynatma sınanmadı. .agents/qa.ps1 setup ve DSP öz sınaması geçti. Get-FileHash ve Get-AuthenticodeSignature ile yerel 1.3.11.0 paketleri denetlendi. Standart imzasız, test imzası geçerli. Yeni yayın yapılmadı.

## 25 Aralık 2026 · Studio, dublaj, simgeler ve duvar kâğıdı listeleri

**Arayüz** — src/main.rs içinde Conf ve Save görünümü, iki sütunlu sağlayıcı alanları, Folder ana klasörü, DPI değiştikçe simge örnekleme, piksel hizası ve WGPU kenar yumuşatma düzenlendi. Studio başlığı 440 × 40, Save ile Reset 66 × 24. Reset ve çift tıklama seçilen modun değerlerini kullanır. Oda boyutu DSP ölçeğine göre en yakın yüzdeye çevrilir. src/stage.rs harita metinlerini kaldırır. src/listening_panel.rs Studio kaydırıcılarını kullanır.

**Kaynaklar** — src/wallpaper.rs içindeki iki menü için onar katalog seçildi. Python ile bağlantılardan dosya başlığı okundu. WallsFlow videoları ile bazı resim kaynakları başarısız oldu. OpenCV ile seçilen her kaynağın ilk örneği açıldı. 10 video karesi ve 10 resim doğrulandı. Dosyalar depoya eklenmedi.

**QA** — git fetch origin sonrası taban 84c2415. .agents/qa.ps1 prepare ve scripts/prepare-ort.ps1 geçti. Sağlayıcı formundaki Rust ödünç alma hatası düzeltildi. Eşzamanlı paketlemede ONNX ve test imzalama kilitleri görüldü, sonraki derlemeler sıraya alındı. .agents/qa.ps1 rust son çalışmasında 463 geçti, 59 atlandı, 0 hata. cargo test --locked --bin volume-tools window_fit 3/3. Harita etkileşimi, 10 mod ve dört simge ölçeği sınandı. git diff --check başarılı. Fiziksel ekran, gerçek masaüstü oynatma ve anahtarlı servisler denenmedi.

**Paketleme** — .agents/qa.ps1 setup ve DSP öz sınaması geçti. Get-FileHash ve Get-AuthenticodeSignature ile iki yerel 1.3.11 paketi doğrulandı. Standart imzasız 3473C7EB2791F865DCFF8574066639F8B693FC0048D049CAE0912643A34928BC. Test imzası geçerli C7EE64616C84CFB2BC33E8836F14416BB95A97C8FB58D762960396761708B6C7. Yeni yayın yapılmadı.

## 25 Aralık 2026 · 3D Studio ve kurulum doğrulaması

**Kapsam** — src/main.rs içinde mevcut birleştirilmiş yerleşim korundu. Listening Profile telemetrinin altında aynı kartta. Conf ve Save düğmeleri, temel profil kaydı ve sade listeler düzenlendi. src/dubbing/models.rs hızlı listeyle sınırlı ilk denemeden sonra tüm menüleri tarıyor. src/stage.rs, assets/faq.html ve assets/privacy.html güncellendi.

**Denemeler** — git fetch origin ile 13471fc doğrulandı. Visual Studio ve Ninja çakışması nedeniyle başarısız olan Whisper release CMake build klasörü ayrıldı. VS x64 ve Ninja ile .agents/qa.ps1 prepare, scripts/prepare-ort.ps1, rust (460 geçti, 59 atlandı), cargo test --locked --bin volume-tools window_fit (3/3), npm ci --ignore-scripts ve web (Chrome 6/6) başarılı. setup iki kez geçti, DSP OK. Kullanılmayan kod ve bağlayıcı uyarıları sürüyor. Get-FileHash ve Get-AuthenticodeSignature ile yerel 1.3.11 paketleri denetlendi.

- Standart imzasız ABEE6D83ACC925F0945F5490A40E3DFB786F9C23E7D6770360E4269B12ADF2E0
- Test imzası geçerli 9ACDDD2733AD6620CFC9877A11D6BE0966486E22724677DD8FD71692CE2B03CC

**Devam** — Kurulum çalıştırılmadı. Görsel kontrol, tam katalog indirmesi ve fiziksel ses testi bekliyor. Yeni uygulama sürümü yayımlanmadı.
## 25 Aralık 2026 · Otomatik tam model eşitlemesi ve sade model menüsü

**Amaç** — Update etkin olduğunda seçili tek model yerine katalogdaki tüm çevrimdışı modelleri doğrulayarak indirmek, model satırındaki Test ve dil kısayolunu kaldırmak, 3D mod listesini sadeleştirmek.

**Değişiklikler** — `src/dubbing/models.rs` artık Whisper varyantlarını, Qwen, M2M100, Hy-MT3, OPUS yönlerini, Supertonic paketlerini ve katalogdaki ASR/voice arşivlerini Update açıkken sırayla indirip SHA-256 ile doğruluyor. `src/main.rs` model satırındaki Test ve dil açılır menüsünü kaldırıyor, Custom Profile seçeneğini menüden çıkarıp sarı dişli ayar erişimini koruyor. `src/main.rs` ve `src/stage.rs` listelerdeki ayraç çizgilerini kaldırıyor.

**Kontrol** — `cargo check --locked --bin volume-tools` başarılı. Biçim kontrolü depoda önceden var olan çok sayıdaki rustfmt farkı nedeniyle temiz değil. Model indirme işlemi ağ ve disk alanına bağlıdır, bu nedenle tam katalog indirmesi bu kontrolde başlatılmadı.

**Sıradaki iş** — Windows arayüzünde tam katalog indirme ilerlemesini gözlemlemek ve fiziksel sesi sınamak.

## 25 Aralık 2026 · Sürücü derlemesi ve imzasız geliştirici ön sürümü

**Kapsam** — Ana dalda `git fetch origin`, `git status -sb` ve geçmiş karşılaştırmasıyla temiz `faf1052` ve [önceki başarılı çalışma](https://github.com/crzyprty/Volume-Tools/actions/runs/51652443159) doğrulandı. [Sürücü deposu](https://github.com/crzyprty/Volume-Tools-Driver) başlangıçta `8429ee3` üzerindeydi. `driver/.github/workflows/driver.yml` Windows 2022 ve WDK 26100 ile derler. Ön sürüm yayınlama işi yalnız sürümle eşleşen ön sürüm etiketinde ve güncel ana dalda çalışır. `driver/scripts/` içindeki derleme, doğrulama ve ön sürüm betikleri, INF, README, imza politikası ve [Türkçe yönerge](surucu-imzalama.md) güncellendi. Ana depodaki `scripts/build-driver.ps1` da aynı betiğe yönlendirildi. Çıktılar `driver/target/` altına yazılıyor.

**Sınamalar** — SYS üzerinde örnek DDK adı ve 10.0.10011.16384 sürümü bulundu. Ürün adı ve dosya sürümü yeni INF ile eşleştirildi. INF UTF-16 olarak korundu. İki giriş noktasıyla VS 18 ve WDK 28000 üzerinde derleme, InfVerif, Inf2Cat ve dört CAB üyesinin denetimi geçti. `verify-driver.ps1` ve `prepare-preview.ps1` değiştirilmiş INF'yi reddetti. Yanlış etiket de reddedildi. `./.agents/qa.ps1 prepare`, `./scripts/prepare-ort.ps1` ve `./.agents/qa.ps1 rust` başarılı. Test hedefleri toplamı 460 geçti, 59 atlandı, 0 başarısız. `./.agents/qa.ps1 setup` ile DSP öz sınaması ve paketleme geçti. Kullanılmayan kod uyarıları sürüyor. `Get-FileHash` ve `Get-AuthenticodeSignature` ile yerel 1.3.11.0 kurulumları kontrol edildi. Uygulama sürümü yayımlanmadı.

- İmzasız kurulum SHA-256 `268661E0F7A4A78DB61C7F26E198AAA3D1126FF04D2A510F3A73619E4BAFEEF8`
- Yerel test imzalı kurulum SHA-256 `5008AB03322738516A8CB10AAF06A04B8B9E0F6F0AAD54BE8DBC94CE88CAF982`

**Yayın** — [Ana dal](https://github.com/crzyprty/Volume-Tools-Driver/actions/runs/51683519438) ve [etiket derlemesi](https://github.com/crzyprty/Volume-Tools-Driver/actions/runs/51683695350) başarılı. [v2.0.1.1-preview.1](https://github.com/crzyprty/Volume-Tools-Driver/releases/tag/v2.0.1.1-preview.1) etiketi `cf576d9088f76b598c5b194dd2f47e347940da7f` kaynağına bağlı. Geçici DNS hatasından sonra GitHub API tekrar sorgulandı. İndirilen 83.544 baytlık ZIP'in SHA-256 değeri `D48222C8836FFC8FDDAB621E5BDE4EB0D3F85ACBEA5EDDEF6844805AABFC70F8` hem API hem özet dosyasıyla eşleşti. Yedi dosya, INF, SYS adı, sürüm ve mutlak PDB yolunun bulunmadığı denetlendi. Üretim denetimi imzasız paketi reddetti.

**Devam** — Başvurunun gönderildiği ve SignPath uygunluğu doğrulanmadı. Microsoft donanım imzası, temiz makinede normal güvenlik ayarlarıyla yükleme ve fiziksel ses sınamaları bekliyor. Sürücü kurulmadı, önyükleme ayarları değiştirilmedi.

## 24 Aralık 2026 · PolyForm Shield lisansını ana dala taşıma

## 24 Aralık 2026 · Sürücüyü ayrı MS-PL imza deposuna hazırlama

**Amaç** — Ana uygulamanın PolyForm Shield koşullarını değiştirmeden sanal sürücüyü ayrı bir MS-PL kaynak paketi ve ücretsiz imza başvurusu için hazırlamak. `driver/` içine bağımsız LICENSE, imza notları, doğrulama betiği ve kendi köküne göre çalışan derleme betiği eklendi. Ana uygulama yükleyicisi hâlâ sürücü kurmuyor.

**Dosyalar** — `driver/LICENSE`, `driver/signing.md`, `driver/.gitignore`, `driver/scripts/build-driver.ps1`, `driver/scripts/verify-driver.ps1` ve sürücü README'si güncellendi. Derleme betiği bağımsız depo kökünü kullanıyor, ZIP açma ve SHA-256 adımlarında .NET API'sine dayanıyor. Böylece Windows PowerShell ortamında bulunmayan `Get-FileHash` ve `Expand-Archive` bağımlılıkları kaldırıldı.

**Kontrol** — MS-PL metni sabit SysVAD kaynağıyla eşleştirildi. `cmd.exe` içinden Visual Studio 18 x64 geliştirici ortamında `driver/scripts/build-driver.ps1` üç denemeden sonra temiz tamamlandı. İlk denemede PowerShell ZIP açma overload'u, ikinci denemede göreli CAB yolu ve eski `Get-FileHash` komutu düzeltildi. Son koşuda InfVerif ve Inf2Cat hatasız, dört CAB üyesi özet kontrolü başarılı, CAB SHA-256 `F9271DA2670783ADF9BE9C48E8B6A944FA8CD64CCBEC8BB490FD6B494C8DE4DC` oldu. Ürün hâlâ imzasız adaydır. `scripts/verify-driver.ps1` imzasız katalogda başarısız olacak şekilde tasarlandı. Test modu veya önyükleme ayarı değiştirilmedi, aygıt kurulmadı.

**Sıradaki iş** — `driver/` ağacını `Volume-Tools-Driver` adlı ayrı GitHub deposuna taşımak ve SignPath Foundation başvurusu için gerekli politika ve depo bilgilerini kullanıcı onayıyla hazırlamak. Üretim imzası, EV sertifikası ve Microsoft Hardware Dev Center gönderimi bu çalışmada yapılmadı.

**Karar** — All Tools'un kendi uygulama kodu, araçları, testleri ve belgeleri için varsayılan lisans PolyForm Shield 1.0.0. Önceki MIT izinleri, sürücünün MS-PL lisansı ve harici bileşenlerin koşulları korundu. `9ca965c` hazırlığına ek olarak LICENSE, README, dört Cargo manifesti, npm manifesti ve kilit dosyası, teknik rapor ve lisans rehberi güncellendi. GitHub depo görünürlüğü ve mevcut sürüm etiketleri değişiklik kapsamı dışında.

**Kontrol** — `git fetch origin` ile ana dalın bb86f72 olduğu doğrulandı. Resmî Shield metni, eski MIT metni ve SysVAD lisansı kaynaklarıyla eşleşti. `cargo metadata --locked --no-deps` ile altı Rust paketinin, ayrıca npm ve Inno Setup ayarlarının kök LICENSE dosyasına başvurduğu doğrulandı. `npm ci --ignore-scripts`, `./.agents/qa.ps1 web` (Chrome 6/6) ve `./.agents/qa.ps1 rust` (460 başarılı, 59 atlandı) geçti. Hata görülmedi. İş akışında kurulum yükleme ve yayın için elle onay koşulları kontrol edildi. Gönderimden sonra uzak ağaç ve Windows QA kontrol edilecek. Yeni ikili sürüm planlanmadı.

## 24 Aralık 2026 · Lisans kapsamı, sürücü imzası ve depo yedeği

**Amaç** — Rakip ürünleri sınırlayan kaynak erişimi koşullarını eski izinlerden ayırmak ve Windows imzasına hazırlığı denetlemek. `git fetch origin` sonrasında taban bb86f72, son Windows QA başarılıydı. Anonim GitHub sorgusu aynı commit'i ve v1.3.11 sürümünü gösterdi. Lisans değişikliği geçmişte edinilmiş kopyaların izinlerini geri almaz.

**Dosyalar** — LICENSE, licenses, ASR manifesti, README, yardım ve gizlilik sayfaları, qa/web, driver/README, [lisans kapsamı](lisanslama.md) ve [imza adımları](surucu-imzalama.md) güncellendi. Yeni özgün uygulama çalışmaları için PolyForm Shield 1.0.0, önceden MIT ile dağıtılmış kod için mevcut izinler, SysVAD uyarlamaları için MS-PL belgelendi. Üç metin resmî Shield metni, v1.3.11 ve sabit SysVAD kaynağıyla karşılaştırıldı. GitHub iş akışında kurulum yükleme ve yayın elle başlatılan açık seçimle sınırlandı. YAML koşulları yerelde kontrol edildi.

**Yedek** — İlk `git bundle` denemesinde yalnız etiketler bulundu. Açıkça `main --tags` kullanılarak yeniden oluşturulan yerel kopyada ana dal ile dört etiket doğrulandı. `git bundle verify`, ayrı dizinde `git clone --bare` ve `git fsck --full` geçti. Ana dalın Git ağacı eşleşti. Yedekler .gitignore ile hariç tutuldu. Bu kontrol Git geçmişini kapsar, GitHub ayarlarını veya sürüm eklerini kapsamaz.

**Sürücü** — `./scripts/build-driver.ps1` ile x64 2.0.1.0 adayı derlendi. InfVerif, Inf2Cat ve dört CAB üyesinin özet kontrolü geçti. `./scripts/verify-store-setup.ps1 -DriverOnly` imzasız kataloğu ve üyelerini beklendiği gibi reddetti. Eski aygıtta Kod 52 görülüyor. Üretim imzası alınmadı, aygıt kurulmadı, önyükleme ayarı değiştirilmedi.

**Uygulama** — `./.agents/qa.ps1 prepare`, `./scripts/prepare-ort.ps1`, `npm ci --ignore-scripts`, `./.agents/qa.ps1 web` (Chrome, iki koşuda 6/6), `./.agents/qa.ps1 rust` (460 geçti, 59 atlandı) ve `./.agents/qa.ps1 setup` başarılı. DSP öz sınaması geçti. 1.3.11.0 yerel deneme kurulumunun SHA-256 değeri `3E043B6ABA22288F6585C0B9E807A517366C9DEDC61CA9C242E4039EC6E20412` (imzasız), yerel test imzalı kopyanınki `5810B2BBF7AD3E8C4758CC328728CF21992437F82C18C38D91F0F9A45D4047B0` (geçerli). Ortak dist içeriği eski özetleriyle geri kondu. Yeni kurulum yayımlanmadı.

**Sıradaki iş** — Dağıtımdan önce eSpeak NG ve model lisanslarını değerlendirmek, sürücü için kuruluş kaydı, EV sertifikası, Microsoft gönderimi ve normal Windows ses sınamasını tamamlamak.

## 24 Aralık 2026 · 1.3.11 yayın doğrulaması ve temiz arşiv deneyi

**Yayın** — `git push origin main` ve `git fetch origin` sonrasında 5b38cef için yerel ve uzak ağaçlar eşleşti. [Windows QA and release](https://github.com/crzyprty/Volume-Tools/actions/runs/51463444871) başarıyla tamamlandı. [v1.3.11](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.11) etiketi aynı commit'e çözüldü. `curl.exe` ile indirilen 19.657.529 baytlık kurulumun dosya sürümü 1.3.11.0, Authenticode durumu imzasız. `Get-FileHash` ile hesaplanan `88D813AE46A72248062DF1F997AC3386E3C4366E30DFFDEE89C453674B35F58B` değeri SHA256SUMS.txt ve GitHub varlık özetiyle eşleşti.

**Ek test** — Teste özel yeni klasöre 16 doğrulanmış arşiv yerleştirildi. Yavaş ilerleyen ilk hata ayıklama koşusu durduruldu. Kesilen derleme yeniden başlatıldı. `cargo test --config profile.dev.package.libbz2-rs-sys.opt-level=3` ile `prepare_quick_picks` 16 arşivi açıp doğruladı. Değişen test klasöründe Windows eski sistem ONNX sürümünü yükledi ve ilk çıkarım denemesi çöktü. Cargo'nun `--no-run --message-format=json` çıktısıyla bulunan test ikilisinin yanına 1.32.0 ve sherpa DLL dosyaları kondu. Testler Cargo üzerinden yeniden çalıştırıldığında `exercise_offline_models` ve iki `exercise_quick` testi geçti. Yeniden üretilen Piper örneğinde sekiz metin döndü. Yedisi anahtar kelimeyi içerdi, SenseVoice bu kez kaçırdı.

**Kayıt** — `docs/dublaj-1.3.11.md` ve bu günlük güncellendi. Sıradaki ölçümler sabit ses kayıtlarıyla dil başına tanıma başarısı, fiziksel kanal çıkışları ve gecikme.

## 24 Aralık 2026 · 1.3.11 dublaj, kanal maskeleri ve yerel modeller

**Amaç** — Rapordaki dört öncelikli ses hatasını gidermek, yerel menülerde konuşulan dil ile hedef dili seçebilmek ve her hızlı listede on ayrı model paketi sunmak.

**Değişiklikler** — `crates/volume-tools-router/src/{lib,live,spatial,diagnostics}.rs` ile `src/dubbing.rs` hoparlör sırasını ve merkez kanalını aynı maske kurallarıyla ele alıyor. Dört PCM biçiminde dublaj çıkışı ve çok kanallı SpeechMask için regresyon testleri eklendi. `src/main.rs`, `src/languages.rs` ve `src/dubbing/` altında 31 dil, seçim doğrulaması, sekiz yeni tanıyıcı ve sekiz Piper sesi bağlandı. Hızlı çeviri listesinde iki çok dilli model ve sekiz ayrı dil yönü için OPUS paketleri var. Eski seçimler All models altında korunuyor. Cargo ve işçi sürümleri, kilit dosyaları, build.rs, scripts, installer ve licenses güncellendi. README, rapor ve hata listesi [kullanım ve deney notlarıyla](dublaj-1.3.11.md) ilişkilendirildi.

**Hazırlık ve sorunlar** — `git fetch origin` sonrasında taban 56bdfe5 idi. Rust MSVC araç zinciri ve rustfmt kullanıcı için kuruldu. `./.agents/qa.ps1 prepare` ve `./scripts/prepare-ort.ps1` çalıştırıldı. İlk servis derlemesinde dil sabitinin modül yolu düzeltildi. Eski sistem ONNX DLL'siyle yaşanan yükleme hatası için doğrulanan 1.32.0 çalışma zamanı uygulama ve test ikililerinin yanına alındı. İlk paketleme denemesinde alt kabukta çalışmayan özet denetimi certutil ile yenilendi. CMake üreticisi uyuşmayınca geliştirici kabuğunda Ninja ile tekrar denendi. Siwis deneyinde süre eşiği örnekleme hızı ve kanal sayısına göre hesaplandı.

**Doğrulama** — `./.agents/qa.ps1 rust` ile 460 başarılı, 59 isteğe bağlı test atlandı, hata yok. `cargo test --locked --bin volume-tools` ile ayrıca window_fit 3/3, spatial_tests 2/2 geçti. Ayrı model önbelleğinde `exercise_offline_models`, `exercise_quick_speech_and_voices` ve `exercise_quick_translations` testleri tek iş parçacığında `--ignored` ile geçti. Sekiz yeni tanıyıcının her biri örnek anahtar kelimeyi buldu. On ses sinyal üretti ve on çeviri paketi sabit örneği işledi. Qwen3-ASR işçisi ayrıca doğrudan Vulkan GPU üzerinde 16 kHz İngilizce paket örneğine boş olmayan İngilizce yanıt verdi. Kişisel kayıt kullanılmadı.

**Paketleme ve sıradaki iş** — `./.agents/qa.ps1 setup` ve yönlendirici DSP öz sınaması geçti. İki kurulum ile ana uygulama 1.3.11.0. Yerel SHA-256 özetleri standart paket için `FF37D6993213A22D2061413C20E5A816F997C820092569F9A7EB9616283EFCB3`, test paketi için `F940C4720DA303FA92938C19288A9A0F184C31648E767DE05E261499C3186A67`. Standart paket imzasız, yerel test imzası geçerli. Kurulum çalıştırılmadı. Sürücü ve önyükleme ayarlarına dokunulmadı. Gönderimden sonra uzak ağaç, Actions, sürüm etiketi ve dağıtım özeti denetlenecek. Fiziksel çok kanallı dinleme ve uçtan uca gecikme ölçümü açık.

## 23 Aralık 2026 · Dolby Atmos kapsamlı teknik raporu

**Amaç** — Kullanıcının isteği üzerine güncel Volume Tools kodunu Dolby Atmos'ın bed, nesne, metadata, renderer ve codec zinciriyle sıfırdan karşılaştırmak. Kod hatalarını, doğrulanmış sınırları ve uygulanabilir geliştirme sırasını tek bir Markdown belgesinde toplamak.

**Değişen dosyalar** — [Kapsamlı rapor](dolby-atmos-kapsamli-rapor.md) eklendi. [Kısa Atmos karşılaştırmasının](dolby-atmos.md) ve [README](../README.md) içindeki bağlantılar güncellendi. Önceden çalışma alanında bulunan `docs/console.md` ve `docs/hatalar.md` değişiklikleri korunuyor.

**İnceleme** — `git status -sb`, `git fetch origin`, `git log -5 --oneline --decorate` ve `git rev-list --left-right --count HEAD...origin/main` ile `9537b5a` ve uzak dal eşitliği kontrol edildi. `rg` ile DSP, router, dublaj, sürücü ve nesne kodu tarandı. GitHub API ile açık kayıtlar ve [51300207380](https://github.com/crzyprty/Volume-Tools/actions/runs/51300207380) koşusunun `qa` ve `release` işlerinin başarılı olduğu kontrol edildi. Dolby ve Microsoft'un resmi teknik belgeleri karşılaştırma için okundu.

**Test sonucu** — `./.agents/qa.ps1 rust` mevcut kabukta `cargo` PATH içinde olmadığı için başlamadan 1 koduyla durdu. Yeni derleme sonucu iddia edilmedi. Rapor, günlüğe alınmış 1.3.10 sonucundaki 449 başarılı, 57 atlanan ve 0 başarısız Rust testini temel alıyor. Bu iş belge değişikliği olduğu için setup yeniden üretilmedi.

**Bulgular** — Canlı Windows nesne yolu tek dinamik nesne ve sabit dublaj konumu kullanıyor. VTOS ve 7.1.4 scene renderer canlı route'a bağlı değil. Çok kanallı dublajın her kanala kopyalanması, SpeechMask'in çok kanallı yolda atlanması, dil kataloğu ve yapılandırma doğrulama ayrışmaları açık kayıtlarla birlikte belgelendi. Dolby bit akışı çözme veya Atmos metadata'sı okuma bulunmadığı açıkça ayrıldı.

**Sıradaki iş** — Önce imzalı sanal aygıt, dublaj kanal bus'ı, çok kanallı konuşma azaltma ve tek kaynaklı dil doğrulaması. Ardından ortak `AudioScene`, çoklu Windows nesnesi, fiziksel 5.1.2/7.1.4 ölçümü ve lisans incelemesi.

## 23 Aralık 2026 · 1.3.10 dublaj, dinleme profili ve Windows ses ölçümleri

**Yayın doğrulaması** — [Windows testleri ve yayın](https://github.com/crzyprty/Volume-Tools/actions/runs/51300207380) iki işte de başarılı oldu. GitHub API ve git fetch ile [v1.3.10](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.10) etiketinin [2a4c8ac](https://github.com/crzyprty/Volume-Tools/commit/2a4c8acf43d82ef8ce5843338df1db654152e186) kaynağına işaret ettiği doğrulandı. Yerel ve uzak Git ağaçları eşleşti. GitHub’dan indirilen 18.455.315 baytlık yükleyicinin sürümü 1.3.10.0. Get-FileHash ile hesaplanan SHA-256 `41633826845FBB9366DB3CBC58C945D88459B1770046F6F57BA87A7174E3CF02` hem GitHub API hem [SHA256SUMS.txt](https://github.com/crzyprty/Volume-Tools/releases/download/v1.3.10/SHA256SUMS.txt) ile eşleşti. Get-AuthenticodeSignature imza bulunmadığını bildirdi. Yayımlanan paket ve aşağıdaki yerel paketler ayrı derlemelerdir. Kurulum çalıştırılmadı.

**Kapsam** — Başlangıçta git fetch origin main, git status -sb, git log -5 ve dal karşılaştırması ile 09c1be5 doğrulandı. Önceki [yayın çalışması](https://github.com/crzyprty/Volume-Tools/actions/runs/51230063201) başarılıydı. Tahta MCP aramasında ek proje yönergesi çıkmadı. Kullanıcı 1. maddeyi kapsam dışında tuttu. Sürücü, imza, Windows önyükleme ve varsayılan ses aygıtı değişmedi. [Deneyler, sonuçlar ve tekrar adımları](deneyler-1.3.10.md), [hata listesi](hatalar.md), [Atmos karşılaştırması](dolby-atmos.md) ve README güncellendi.

**Dublaj** — src/main.rs, src/dubbing.rs ve dubbing altındaki models, pipeline, translate, tests değişti. Mevcut 10 sağlayıcı modu korundu. Yerel seçimler üç kez on olarak öne alındı. Tüm katalog All models ile erişilebilir. Dil yönü ve ses uyumluluğu denetimi, sabit örnekli Test düğmesi ve istek denemeleri eklendi. prepare_quick_picks paketleri doğruladı. İndirme testi açıkken aynı ikiliyi bağlamak LNK1104 verdi. Bittikten sonra yeniden derlendi. exercise_quick ile 10 tanıma modeli, 10 çeviri paketi ve 10 ses gerçek yerel çıkarım yaptı. all_voice_styles_render Türkçe 10 profili doğruladı. Auto herkese açık sabit örneği çevirdi. Diğer ağ uçlarında yapay yanıt kullanıldı.

**Ses** — src/listening_panel.rs, volume-boss-dsp içinde lib ve binaural_hrir, volume-tools-router içinde listening, live, lib, meter, main, diagnostics, spatial ve spatial_measurement ile diyalog, merkez, HRTF, denge, nesne oynatma, 8/12 kanal maskeleri ve ölçümler eklendi. İlk denemedeki yığın taşması büyük işlemcileri sırayla çalıştırarak giderildi. Windows üzerinde ilk nesne sınamasında PROPVARIANT bırakılırken ödünç alınan bellek serbest bırakıldı. ManuallyDrop ile sahiplik düzeltildi. windows_dynamic_object_stream 5/5 geçti.

**Aygıt ve ABX** — Salt okunur PnP sorgusu ve --probe Kod 52, --spatial-probe 48 kHz stereo ve 128 dinamik nesne yuvası bildirdi. Sessiz giriş reddedildi. .agents/check-system-audio.ps1 ile son çalışmada 60.480 kare ve üç ayrı değişiklik saptandı. --benchmark ile 20.000 bloğun hiçbiri 10 ms’yi aşmadı. Windows ActiveSpatialAudioFormat sorgusu Dolby Atmos for Headphones ile eşleşti. İlk darbe ölçümü 16 bit nicemleme tabanında yüksek artık verdi. Kabul eşiğini değiştirmeden tek örneklik darbeler dönem başına yaklaşık −77 dBFS RMS olacak şekilde ayarlandı. İki yön de testi geçti. .agents/blind_abx.py --self-test, prepare_abx.py --atmos-confirmed ve node .agents/check-abx.cjs başarılı. Çevrimdışı HTML 3 genişlikte ve 12 otomatik turda doğrulandı. Ham ses, türetilmiş filtre dosyaları, ikililer ve model ağırlıkları depoya eklenmedi.

**Testler** — ./.agents/qa.ps1 prepare, ./scripts/prepare-ort.ps1 ve npm ci --ignore-scripts başarılı. ./.agents/qa.ps1 web ile assets/faq.html ve assets/privacy.html Chrome’da 6/6. İlk Rust çalışması geçti. Sonraki uyumluluk testinde OPUS koşulu yanlışlıkla Hy-MT3’e de uygulandı. Yalnız OPUS yön uyuşmazlığı reddedilecek şekilde test düzeltildi. Son ./.agents/qa.ps1 rust ile hedeflerin toplamı 449 başarılı, 57 atlanan, 0 başarısız. cargo test --locked --bin volume-tools ile window_fit 3/3, spatial_tests 2/2 ve ./.agents/spatial-audit.ps1 ile 11/11 geçti.

**Paketler** — Cargo.toml, iki Cargo.lock, ASR çalışanı, build.rs ve installer/VolumeTools.iss 1.3.10 oldu. ./.agents/qa.ps1 setup aracılığıyla scripts/build-setup.cmd, DSP öz sınaması ve iki yerel derleme geçti. Kullanılmayan kod ve bağlayıcı uyarıları var. Paketleme sırasında kilitli olan yükleyici, işlem bittikten sonra Get-AuthenticodeSignature ve Get-FileHash ile yeniden denetlendi. İki dosya da 1.3.10.0.

- VolumeTools-Setup.exe imzasız, SHA-256 13E6D2FE501175C1E382D00A32E84868F141036C85F12C1199345AA5B247307E
- VolumeTools-Setup-Test.exe yerel test imzalı, SHA-256 709646C6E731BEE4AE28CB20CD9D2E34C1F0384D6B3788BC28245D1A25F8D9FA

**Devam** — Gerçek sanal aygıttan fiziksel çıkışa dinleme, 5.1.2 ve 7.1.4 donanımı, fiziksel uçtan uca gecikme, anahtarlı hizmetler ve gerçek dinleyicilerle kör test bekliyor. Kurulum çalıştırılmadı.

## 23 Aralık 2026 · Soundbar karşılaştırması ve sürücü paketinin tekrar kontrolü

Kullanıcının ilettiği [soundbar videosunun](https://www.youtube.com/watch?v=R3-1oXkitWk) Türkçe otomatik altyazısı, oynatıcı bilgileri ve `yt-dlp --skip-download --list-formats` sonuçları incelendi. Doğrudan web önizlemesi videoyu açamadı. YouTube üzerinden erişilen biçimlerde kanal sayısı bildirilen Türkçe AAC ve Opus seçenekleri stereo. Kanal sayısı belirsiz HLS seçenekleri ve farklı oynatıcılar hakkında varsayım yapılmadı. Video ve altyazı depoya eklenmedi. [Karşılaştırmaya](dolby-atmos.md) Dolby ve YouTube kaynaklarıyla iletim, kayıplı ve kayıpsız ses, fiziksel yükseklik ve diyalog deneyi eklendi. Gerçek soundbar ve kulaklık dinlemesi bekliyor.

`git archive` ile [ddfabad](https://github.com/crzyprty/Volume-Tools/commit/ddfabad65a975a340a42dd223f35913a269b4cb4) kaynağından ayrı klasörde WDK adayı tekrar üretildi. Inf2Cat sıfır hata ve uyarı verdi. CAB açıldığında dört dosyanın özetleri doğrulandı. Sürüm denetimi imzasız, eksik ve INF içeriği değiştirilmiş deneme paketlerinin üçünü de reddetti. [#2–#9](https://github.com/crzyprty/Volume-Tools/issues?q=is%3Aissue+is%3Aclosed) kapandı. [#1](https://github.com/crzyprty/Volume-Tools/issues/1) kalan imza ve donanım doğrulamasıyla güncellendi.

**Yayın doğrulaması** — [Windows QA ve yayın çalışması](https://github.com/crzyprty/Volume-Tools/actions/runs/51230063201) iki işte de başarılı oldu. [v1.3.9](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.9) etiketi `ddfabad65a975a340a42dd223f35913a269b4cb4` kaynağını gösteriyor. GitHub’dan indirilen 18.380.264 baytlık yükleyicinin dosya sürümü 1.3.9.0. SHA-256 `F8F9E47206329FE2388D62B63C9B0782CC89676BA55680E0E49BD0968B02C9B1` hem GitHub API hem de [SHA256SUMS.txt](https://github.com/crzyprty/Volume-Tools/releases/download/v1.3.9/SHA256SUMS.txt) ile eşleşti. Yükleyici imzasız. İmzasız sürücü adayı dağıtılmadı. Video değerlendirmesi ve bu kayıt yalnızca belgeleri değiştiriyor.

## 23 Aralık 2026 · 1.3.9 ses düzeltmeleri ve 2.0.1.0 sürücü adayı

**Kapsam** — `git fetch origin`, `git status -sb`, `git log -5` ve dal karşılaştırmasıyla `787b091` tabanı doğrulandı. [Önceki Windows denetimi](https://github.com/crzyprty/Volume-Tools/actions/runs/51138549369) başarılıydı. [Hatalar](hatalar.md) ve [Atmos karşılaştırması](dolby-atmos.md) ilk ölçümleri koruyarak güncellendi. Tahta MCP aramasında projeye ait bir imza yöntemi bulunmadı.

**Sürücü ve imza** — Salt okunur PnP sorgusu eski 2.0.0.1 aygıtında Kod 52 gösterdi. Yerel test kataloğu Authenticode denetiminde geçse de `signtool verify /kp` Microsoft köküne ulaşamadı. Üretim için kullanılabilir bir kod imzalama anahtarı bulunmadı. [OSSign ve Microsoft koşulları ile başvuru taslağı](surucu-imzalama.md) kaydedildi. OSSign başvuruları kontrol tarihinde askıdaydı. Dış başvuru veya ödeme yapılmadı.

- [Derleme](../scripts/build-driver.ps1) Microsoft örneğini sabit sürümden dışarı alıyor. Geçersiz WAVEIN_MUX değişikliği kaldırıldı. [Yama](../driver/sysvad-local.patch) tek hoparlör, yazılımsal WASAPI geri yakalama ve 2/6/8 kanallı PCM sunacak şekilde düzenlendi. Örnek mikrofon, sahte geri yakalama, donanım hızlandırma ve test tonu devre dışı. [Yeni INF](../driver/package/VolumeToolsAudio.inf) proje kimliğini kullanıyor. İlk WDK 26100 denemesinde başlık ve MSBuild uyumsuzluğu, sonraki yama denemesinde CRLF farkı görüldü. Kit kökü ve yama satır sonları düzeltildi.
- Visual Studio 18 x64 ve WDK 10.0.28000.0 ile boş önbellekten `./scripts/build-driver.ps1` başarılı. InfVerif /w ve Inf2Cat denetiminde hata ve uyarı yok. İmzasız CAB açıldı, INF, SYS, CAT, PDB özetleri eşleşti. CAB SHA-256 `0CD8E5E0E31ED167F6AE9DA2AD03E7E50E0A69A99A391EF6D03FC6C73DCC4D72`. Simgeler ve paket yalnızca yerel hedef klasöründe. `./scripts/verify-store-setup.ps1 -DriverOnly` hem eksik paketi hem imzasız adayı beklenildiği gibi reddetti.
- Yönlendirici ve yapılandırıcıda kimlikler ayrıldı. Genel SysVAD eşleşmesi, başka aygıtlara yazabilen kayıt defteri işlemleri ve zorla paket kaldırma kaldırıldı. `src/main.rs` içindeki Amp açıklaması ve 3D harita uyarısı pasif yolu belirtiyor. `volume-tools-router.exe --probe` mevcut aygıtta Kod 52 gösterdi. Yapılandırıcıyı doğrudan test etmek yönetici izni istedi (740). Bunun yerine aynı sürücü modülünü sınayan yetkisiz test hedefi eklendi ve üç test geçti.

**Ses ve arayüz** — DSP kitaplığında merkez kanal panoraması, hoparlör yüksekliği, yüksek hızdaki gecikme, köşe koordinatı saklama ve 7.1.4 nesne işlemleri düzeltildi. `.agents/spatial-audit.ps1` ile 11/11 geçti, aynı dosya Cargo testlerine bağlandı. `assets/faq.html`, `assets/privacy.html` ve `qa/web/help.spec.js` güncellendi. Kaldırılan düğme, hatalı yüksek ses önerileri ve RAW garantisi çıkarıldı.

**Denemeler** — `./.agents/qa.ps1 prepare`, `./scripts/prepare-ort.ps1`, `npm ci --ignore-scripts` ve `./.agents/qa.ps1 web` başarılı. Chrome'da 6/6. İlk tam testte arka plandaki ses işçisinin etkinliği kaçırıldı. `crates/audiophile-engine/src/pipeline/mod.rs` artık raporda tüm bloğu hesaba katıyor. Bekleme sınırlandırıldı ve DSP'ye dönüş de sınandı. Tekil test 10/10. Son `./.agents/qa.ps1 rust` sonucu 433 geçti, 49 atlandı, 0 başarısız. Ek `cargo test --locked --bin volume-tools` çalıştırmalarında `window_fit` 3/3 ve `spatial_tests` 2/2 geçti.

**Yerel paketler** — Ana uygulama ve ASR çalışanı, iki kilit dosyası, Windows kaynakları ve Inno sürümü 1.3.9 oldu. `./.agents/qa.ps1 setup` ile son düzeltme sonrasında yeniden derlendi. Kullanılmayan kod uyarıları var. DSP öz sınaması başarılı. `Get-AuthenticodeSignature` ve `Get-FileHash` ile iki 1.3.9.0 paketi doğrulandı.

- `VolumeTools-Setup.exe` imzasız, SHA-256 `8E1F3D7C80953A096CB23CC02A348F0DCA2FD0F5A6699ACEE575425BABBA9E43`
- `VolumeTools-Setup-Test.exe` yerel test imzalı, SHA-256 `92D3F8750CC7332AD1D933FA8983E2C4AB71D20170FE7267B4AA7E019807DFED`

**Açık işler** — [#1](https://github.com/crzyprty/Volume-Tools/issues/1) için Microsoft imzası, temiz Windows kurulumu ve gerçek cihazda kanal, ses, geçiş ve kaldırma doğrulaması gerekiyor. Yerel sürücü kurulmadı veya kaldırılmadı. Windows güvenliği ve ses ayarları değiştirilmedi. Fiziksel dinleme veya Dolby ile kör kıyaslama yapılmadı.

## 23 Aralık 2026 · 1.3.8 ses incelemesi ve açık hatalar

**Amaç** — Windows'ta Dolby Atmos for Headphones ve ev sineması desteğini Volume Tools'un canlı ses yoluyla karşılaştırmak, tekrarlanan sorunları proje içinde ve kendi GitHub deposunda izlemek. `git status -sb`, `git fetch origin`, `git log -5 --oneline --decorate` ve `git rev-list --left-right --count HEAD...origin/main` ile temiz, eşit `4d875cd` tabanı doğrulandı. Tahta MCP'de proje bağlamı ve ilgili notlar arandı. Microsoft ve Dolby'nin teknik belgeleri, canlı yönlendirici, DSP, sahne, sürücü ve kurulum kaynakları incelendi.

**Teslim** — [Karşılaştırma](dolby-atmos.md), [hata listesi](hatalar.md), [deney kodu](../.agents/spatial-audit.rs) ve [çalıştırıcı](../.agents/spatial-audit.ps1) eklendi. `README.md`, bu günlük ve [komut özeti](console.md) güncellendi. GitHub API ile [#1–#9](https://github.com/crzyprty/Volume-Tools/issues?q=is%3Aissue+sort%3Acreated-asc) açıldı, başlık, gövde, etiket ve açık durumları geri okunarak doğrulandı. Uygulama ve sürücü kodu değiştirilmedi. Yeni sürüm çıkarılmadı.

**Denemeler ve sonuçlar**

- `./.agents/qa.ps1 status`, `./.agents/qa.ps1 prepare` ve `./scripts/prepare-ort.ps1` tamamlandı. CMake ilk kabukta bulunamadı. Ardından `./.agents/qa.ps1 rust` sırasında Whisper derlemesi, bu makinede v143 olmadığı için MSB8020 ile durdu. Başarısız CMake ara klasörü yerel günlük alanına ayrıldı. Visual Studio 18 x64 Developer PowerShell, Ninja ve LLVM ile tekrar çalıştırıldı. Test hedefleri toplamı 416 başarılı, 49 atlanan, 0 başarısız.
- Derlenen test programı `spatial_tests --nocapture --test-threads=1` ile yeniden çalıştırıldı. İki test geçti. Üç menünün her birinde 10 farklı normalize edilmiş sinyal ve kapatma sonrası önceki yan/orta oranına dönüş doğrulandı.
- `./.agents/spatial-audit.ps1` iki olumlu kontrol ve altı başarısız beklenti verdi. [#3–#8 için ölçümler](hatalar.md) kaydedildi. Ayrı `control` filtresi 2/2 geçti. `rustfmt --check --edition 2024 .agents/spatial-audit.rs` başarılı. Aygıt adını eşleştiren işlev ayrıca `rustc` ile yalıtılmış biçimde çalıştırıldı. Dört örnekten yabancı SysVAD adı da kabul edildi. Aygıt ayarlarına dokunulmadı.
- `npm.cmd ci --ignore-scripts` ve `./.agents/qa.ps1 web` ile Chrome'da 360, 1280 ve 1920 pikselde 6/6 geçti. Kaldırılmış oynatma düğmesini ve farklı kazanç anlatımlarını mevcut düzen testleri yakalamıyor.
- Önceki yerel kurulum dosyası yalnızca `target/qa-logs/` altında korundu. `./.agents/qa.ps1 setup` ile `scripts/build-setup.cmd` ve DSP öz sınaması geçti. Derlemede kullanılmayan kod ve LNK4098 uyarıları görüldü. İki dosya da 1.3.8.0. İlk kontrolde özetlerin eşit olacağı varsayımı yanlıştı. Ana paket imzasız, test paketinin yerel test imzası geçerli. `Get-AuthenticodeSignature` ve `Get-FileHash` ile doğrulandı. PE sağlama toplamı, sertifika kaydı, hizalama ve imza dışında içerik eşleşti.
  - `VolumeTools-Setup.exe` SHA-256 `9AD5633B437775879B5955545F3323BE8F0A9B2487D656B0983575CFEAB7D0B2`
  - `VolumeTools-Setup-Test.exe` SHA-256 `E8BCD5F28F5CD5AF16686938A24AC80C935F1512A47986FC8EB7DD2A6152A422`
- Son [Actions çalışması](https://github.com/crzyprty/Volume-Tools/actions/runs/51138549369) başarılı. [Mevcut v1.3.8](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.8) etiketi `21fda49` üzerinde. İndirilen 1.3.8.0 paketinin SHA-256 özeti hem GitHub API hem de yayın özet dosyasıyla yeniden eşleşti. Bu inceleme yalnızca Markdown ve `.agents/` yollarını değiştiriyor. Yayın iş akışı bu yolları dışlıyor.

**Devam** — Önce imzalı yerel çıkış ve aygıt kimliği, ardından manuel pan, yükseklik ve örnekleme hızı ele alınmalı. Kablolu ve Bluetooth dinleme, gerçek sistem gecikmesi, temiz Windows kurulumu ve Dolby ile eşit seviyeli kör karşılaştırma yapılmadı. Deneyler açık sorunları belgeliyor, düzeltmeler henüz uygulanmadı.

## 22 Aralık 2026 · 1.3.8

**Başlangıç** — Güncel Windows 1.3.7 çalışma kopyasından temiz bir GitHub deposuna geçildi. Eski proje kopyaları, geçmiş kurulumlar, model ağırlıkları ve test imzalı sürücüler taşınmadı. [Kaynak aktarımı](https://github.com/crzyprty/Volume-Tools/commit/ec184e8f75caf2a9eaeca58d0cf275ba2b591b76) sonrasında yerel ve uzak Git ağaçları karşılaştırıldı.

**Uygulama** — `src/main.rs` içindeki 3D kutusu yeniden Dubbing ile aynı ölçüde. Dosya oynatma düğmeleri ve üçüncü taraf sanal kablo yönlendirmesi kaldırıldı. Sağ üstteki dişli ve etkileşimli sahne korundu. `src/spatial_tests.rs` sinyal testlerini içeriyor. `crates/volume-tools-router/src/live.rs` sistem efektleri için yalnızca uygulamanın kendi sanal çıkışını seçer. `driver/` altındaki INF ve kaynak yaması gelecekteki sürücü çalışması içindir.

**Kontrol ve düzeltme**

- `git status -sb`, `git ls-remote origin`, `git fetch origin main` ve `git write-tree` ile kaynaklar ve uzak dal karşılaştırıldı. Yerel Git kimlik yardımcısı çalışmadığından yazma işlemleri GitHub bağlantısıyla yapıldı.
- Silero modelini uzak depoya yükleme işlemi otomatik denetimden geçmedi. `scripts/prepare-vad.ps1` sabitlenmiş sürümü indiriyor ve SHA-256 doğruluyor. Temiz kopyada denendi. Eski PowerShell ortamında bulunmayan Get-FileHash yerine .NET doğrulaması kullanıldı.
- `npm ci --ignore-scripts` ve `npm test` ile Playwright, 360 pikselde yardım sayfasında 14 piksel taşma buldu. `assets/faq.html` satır kaydırma ve tablo genişliği düzeltildi. 360, 1280 ve 1920 pikselde iki sayfa için 6 test geçti.
- `cargo test --locked --workspace --no-fail-fast` temiz kopyada indirilebilir Whisper Base dosyasının varlığını varsayan bir test buldu. Silero ve model seçim sırası varsayılan testlere alındı. Gerçek Base kontrolü isteğe bağlı kaldı. Son yerel sonuç 416 başarılı, 49 atlanan, 0 başarısız. Bunlar test hedefi bazında sayılardır.
- `scripts/build-setup.cmd` ile iki yerel setup üretildi. DSP öz sınaması geçti. Dosya sürümleri 1.3.8.0 ve iki yerel paketin SHA-256 değeri aynı. Yerel özet `A7A0351A1E1747AEC4D9B7BA68B90145FE030C7DAA6766D0EF3712019330730A`. GitHub derlemesi için o sürümün kendi SHA256SUMS.txt dosyasını kullanın.
- [Yayın iş akışı](https://github.com/crzyprty/Volume-Tools/actions/workflows/release.yml) Windows üzerinde tarayıcı ve Rust testlerini, sürüm kontrolünü ve setup üretimini çalıştırır. Yayın izni yalnızca main için ayrılmış yayın işindedir.

**Yayın doğrulaması** — [GitHub Actions 51138549369](https://github.com/crzyprty/Volume-Tools/actions/runs/51138549369) başarıyla tamamlandı. [v1.3.8](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.8) etiketi 21fda49bb344e32560f94fd60fc15f30ea56fef8 commit'ini gösteriyor. Güncel sürüm bağlantısından indirilen 18.402.222 baytlık dosyanın sürümü 1.3.8.0. SHA-256 değeri 23221999C443A46D899C3F229C357EB7A784F38B7998FDCAFCB0102E4FA8F261. GitHub API ve SHA256SUMS.txt ile eşleşti. Yerel derleme ve GitHub derlemesi farklı dosyalardır. Dağıtım için Releases kullanın.

**Devam** — Sürücü için [kaynak yönergesini](../driver/README.md) okuyun. Microsoft imzası ve normal Windows'ta yükleme henüz çözülmedi. Kablolu ve Bluetooth çıkışlarda fiziksel dinleme testi bekliyor. Dublajı gerçek uzun konuşmalarda gecikme ve sözcük kaybı bakımından ayrıca ölçün. Setup yayıncı imzası yok. Sürüm numarasını değiştirmeden yeni uygulama sürümü yayımlamayın.
## 24 Aralık 2026 · Ücretsiz sürücü imza başvurusu için ayrı depo hazırlığı

Sürücü kaynakları ana uygulamadan ayrı bir dışa aktarıma hazırlandı. `target/driver-export-6fe4b46` altında yalnızca MS-PL lisanslı sürücü kaynakları, INF, yerel SysVAD yaması, derleme ve doğrulama betikleri ile imza politikası bulunuyor. Bu klasör ana depoya eklenmedi ve kullanıcı belgeleri dışa aktarıma alınmadı.

Temiz dışa aktarım kendi Git geçmişiyle oluşturuldu ve Visual Studio 18 x64 Developer Shell ile `./scripts/build-driver.ps1` çalıştırıldı. InfVerif ve Inf2Cat hatasız tamamlandı, dört CAB üyesinin özeti doğrulandı. Üretilen paket imzasız olduğu için `./scripts/verify-driver.ps1` kataloğun çekirdek imzasını ve INF/SYS üyelik imzalarını beklenildiği gibi reddetti. Son CAB SHA-256 `C2DAF253C0C8E3405041C72031DCA4E92D6FBF2AC29EEA8AB397D6EEBF91D79F`. Sürücü kurulmadı ve test imzalama önyükleme ayarı değiştirilmedi.

Ana depoya imza politikasını açıklayan `driver/CODE_SIGNING_POLICY.md` ve yayın iş akışında manuel yayın kapısı eklendi. `8a31ec6` ve `6fe4b46` uzak `main` dalına gönderildi. SignPath Foundation ücretsiz programı için MS-PL sürücü kodunun ayrı, herkese açık bir GitHub deposu gerekiyor. Başvuru henüz yapılmadı ve Microsoft donanım imzası alınmadı. Bir sonraki adım ayrı sürücü deposunu oluşturup aynı temiz dışa aktarımı yüklemek, ardından SignPath başvurusunu başlatmak.

