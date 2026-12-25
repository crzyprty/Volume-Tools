# Volume Tools 1.3.14 onarım raporu

Bu sürüm [1.3.11’den sonraki değişiklikleri](https://github.com/crzyprty/Volume-Tools/compare/v1.3.11...v1.3.14) bir araya getirir. [Windows x64 kurulumunu indir](https://github.com/crzyprty/Volume-Tools/releases/download/v1.3.14/VolumeTools-Setup.exe) · [SHA-256 dosyası](https://github.com/crzyprty/Volume-Tools/releases/download/v1.3.14/SHA256SUMS.txt)

## Sesi yükseltirken

Sadece ses yüksekliğini değiştirmek için **Amp**, **EQ** ve **3D** kapalıyken başlayın. Temiz kurulumda Amp kapalıdır. Önceden kaydettiğiniz Amp tercihi korunur. Eski sürümlerde kaydedilen %100 üzeri ses isteği ilk geçişte %100'e çekilir. Sessiz ve daha düşük değerler korunur. Sonrasında yeni tercihiniz kaydedilir.

| Kaydırıcı | Dijital genlik çarpanı | Yaklaşık kazanç |
| --- | ---: | ---: |
| %0 | 0 | Sessiz |
| %100 | 1 | 0 dB |
| %200 | 1,90 | +5,6 dB |
| %400 | 6,81 | +16,7 dB |
| %1000 | 316,23 | +50,0 dB |

%100'ün üzerinde kaydırıcı desibel adımlarıyla ilerler. Her sabit ayarda ses örnekleri aynı katsayıyla çarpılır. **Canlı çıkışta limiter veya tepelere göre otomatik ses kısma yoktur.** Bu nedenle giriş yüksekse ses kırpılabilir. Örneğin −20 dBFS tepeye +50 dB eklemek, dijital sınırı 30 dB aşar. Cihaz sesini düşük tutun ve **OVER** görünürse kazancı elle azaltın. Bu değerler kulaklıktaki ses basıncını ölçmez.

**BOOST INACTIVE** görünüyorsa sanal çıkış çalışmıyordur. Ekranda gösterilen yüksek değer yalnızca istektir. Bu bilgisayarda Windows, Volume Tools sürücüsünün imzasını **Kod 52** ile engelledi. Kurulum sürücü yüklemez ve Windows imza ayarlarını değiştirmez. Sistemin tamamına kazanç, EQ ve 3D uygulanması çalışan bir Volume Tools çıkışı gerektirir.

## Bulunan hatalar ve düzeltmeler

| Sorun | Yapılan değişiklik |
| --- | --- |
| Amp paneli %1000 için +100 dB ve etkin tepe koruması gösteriyordu. | Panel gerçek katsayıyı ve +50,0 dB değerini gösteriyor. Amp seçimi artık eski limiter ayarını geri yazmıyor. |
| Ses değişiminin süresi ses paketinin boyutuna bağlıydı. | Geçişler işlenen örnek sayısına göre ilerliyor. 48 kHz'de %100'den %1000'e çıkış yaklaşık 55 ms sürüyor. |
| Paket kesintilerinde ve yeniden bağlanırken ani seviye farkı oluşabiliyordu. | Kesintilerde yumuşak geçiş, sessiz paket takibi ve yeniden bağlantıda doğrudan kazanç uygulanıyor. |
| Tepe ölçümü ile kullanıcının seçtiği ses karışıyordu. | Örneklerdeki ve örnekler arasındaki taşmalar için uyarı ve elle seçilebilecek bir seviye gösteriliyor. |
| Volume kapatılırken fiziksel cihazın sesi değişebiliyordu. | Cihaz sesi ve sessiz durumu korunuyor. Sanal çıkış yoksa Windows seviyesi ayrıca gösteriliyor. |
| Dublajdaki sert kesimler ve ses algılama için yükseltilen giriş tanımayı etkiliyordu. | Dublaj satırlarının bitişi yumuşatıldı. Algılama ve tanıma girişleri ayrıldı. Duck yalnızca dublaj sırasında verilen komutla arka planı azaltıyor. |
| Kurulumdaki eski öz sınama normal ses yolunu kapsamıyordu. | Öz sınama gerçek canlı paket işleme kodunu bellekte çalıştırıyor. Yardımcı programın Windows sürüm bilgisi de denetleniyor. |

## Dublaj listeleri

**Provider** listesinde ve **Local** altındaki her listede on farklı seçenek var. Eski kayıtlı modeller değiştirilene kadar kullanılabiliyor. Gereksiz “All models” seçimi kaldırıldı.

| Provider | Speech | Translate | Voice |
| --- | --- | --- | --- |
| Auto (online) | Whisper Small | M2M100 | Supertonic |
| Local | Qwen | Hy-MT3 | Windows |
| AI Studio | Omnilingual | OPUS TR → EN | DFKI |
| DeepL | SenseVoice | OPUS EN → DE | Fahrettin |
| Microsoft | Moonshine | OPUS EN → CS | Fettah |
| OpenAI | Parakeet | OPUS EN → ES | Lessac |
| Groq | FastConformer | OPUS EN → FI | Thorsten |
| Mistral | Zipformer | OPUS EN → FR | Siwis |
| DeepSeek | Dolphin | OPUS EN → RU | Davefx |
| Custom | Citrinet | OPUS EN → IT | Irina |

Sütunlar bağımsız listelerdir. Modelin desteklediği dil çiftini seçin. İngilizceden Türkçeye örnek bir seçim Moonshine, M2M100 ve Fahrettin'dir.

Ses motoru [sherpa-onnx 2.0.4](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4) sürümüne geçti. Piper sesleri için **Update** açıkken model eşitlemesi [yaklaşık 62 MB'lık bir aracı](https://github.com/rhasspy/piper-phonemize/releases/tag/2023.11.14-4) ayrıca indirir. Geçişten sonra gerekirse seçimi **Save** ile tekrar kaydedin. Metin yerel işlemde sesbirimlerine çevrilir. Program çalıştırılmadan önce dosyalarının SHA-256 değerleri kontrol edilir. Fransızca Siwis için dil kodu düzeltildi.

## Denetim sonuçları

- Rust çalışma alanında 490 test geçti, 61 isteğe bağlı test atlandı. Pencere için üç, uzamsal ses için iki ve yönlendirme için dört odaklı kontrol ayrıca geçti.
- Chrome'da yardım ve gizlilik sayfaları 360, 1280 ve 1920 piksel genişlikte altı kontrolden geçti.
- Yerel modellerle ayrıca on ses üretildi, on konuşma tanıma ve on çeviri seçeneği sınandı. Sekiz Piper sesi için dil ve sesbirimi dönüşümü doğrulandı. Çevrimiçi hizmetlerin tamamı canlı isteklerle sınanmadı.
- Bellekte +50,00 dB kazançta kasıtlı iki taşma sayıldı. Sonraki sessiz örneklerde kazanç değişmedi. 44,1, 48 ve 96 kHz'de farklı paket boyutları aynı geçişi verdi.
- Fiziksel hoparlör, kulaklık ve temiz bilgisayarda kurulum sınanmadı. Genel kurulum dosyası yayıncı imzası taşımıyor. Yerel test imzalı dosya GitHub dağıtımına dahil edilmiyor.

[Komut günlüğü](console.md) · [Ayrıntılı çalışma günlüğü](journal.md) · [Sürücü durumu](surucu-imzalama.md)
