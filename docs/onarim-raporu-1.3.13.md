# Volume Tools 1.3.13 onarım raporu

## İstek

Sesin patlaması ve cırklaşması giderilecek, kazanç değeri yükseldiğinde gerçekten yükselecek, Speech / Translate / Voice listeleri yalnızca birbirinden farklı on seçenek içerecek ve kurulum paketi güncellenecekti. Son yönlendirmede normal ses yolunda limiter kullanılmaması, yüksek sesin doğrusal kazanç olarak uygulanması istendi.

## Bulunan sorunlar

- `Master` lookahead katmanı normal canlı rotada da çalışıyordu. Bu katman bass dalgalarında seviye pompalaması ve geçici seviye düşüşü oluşturabiliyordu.
- Kazanç değişimi paket uzunluğuna bağlı kalabiliyordu. Büyük WASAPI paketlerinde aynı ayar farklı rampaya dönüşebiliyordu.
- WASAPI kesintileri ve yeniden başlatmalarında geçiş rampası gerçek çıkış gecikmesiyle her zaman hizalanmıyordu.
- Pasif rota durumunda istenen kazanç ile gerçek Windows cihaz seviyesi birbirine karışabiliyordu.
- Volume kapatma ve medya tuşları fiziksel endpoint seviyesini değiştirebiliyordu.
- Dublaj çıkışındaki ayrı sert sınırlamalar ünsüzlerde düzleşme ve yapay cırklaşma oluşturabiliyordu.
- Çevrimdışı konuşma tanıma, VAD için yükseltilmiş sinyali çözücüye de taşıyabiliyordu. Bu durum kaynak sesin sınırlarında hataya yol açıyordu.
- Model menülerinde tekrarlar ve eski `All models` akışı bulunuyordu.
- Kurulum yeniden oluşturulurken yerel `whisper-rs-sys` CMake önbelleğinde Ninja ile Visual Studio üreticileri çakıştı. Kaynak kodu değiştirmeden Cargo `target` önbelleği temizlenerek çözüldü.

## Yapılan düzeltmeler

### Ses yolu

- Normal canlı rota `RAW` çıkış moduna alındı.
- `Master` lookahead, envelope, duck ve seviye bağımlı limiter normal RAW ses yolundan çıkarıldı.
- Kazanç doğrusal uygulanıyor. Kullanıcının istediği `1000%` seviyesi gerçek dijital kazanç hedefi olarak kalıyor.
- RAW yolda çıkış gecikmesi sıfır raporlanıyor. Geçiş köprüleri artık olmayan bir limiter gecikmesini hesaba katmıyor.
- Kazanç rampası audio clock üzerinde tutuluyor ve paket boyutundan bağımsız ilerliyor.
- Bass crest takibi tek çevrim içinde kazanç pompalamasını önleyecek şekilde düzeltildi.
- WASAPI kesintilerinde sıfır geçiş, fade, yeniden prime ve saat rezervi birlikte ele alındı.
- NaN ve sonsuz örnekler sessiz örneğe çevriliyor. Dijital taşma limiter ile gizlenmiyor, ölçümde `clipped_samples` olarak raporlanıyor.

### Kazanç ve cihaz güvenliği

- Pasif endpoint üzerindeyken 100% üzeri istek görünür `BOOST INACTIVE` durumunda tutuluyor.
- Volume kapatılırken gerçek Windows ses seviyesi ve mute durumu zorla değiştirilmiyor.
- Medya tuşları Volume ve Engine etkinliğine göre çalışıyor.
- Endpoint değişiminde bekleyen kazanç isteği korunuyor.

### Dublaj ve modeller

- Speech, Translate ve Voice menülerinde tam on farklı yerel seçim bırakıldı.
- Eski kayıtlı seçimler yeni listede bulunmasa bile etiket ve açıklama ile korunuyor.
- Seçilen modeller ve on liste paketi birlikte senkronlanıyor.
- Dublaj çıkışında ortak dinamik ölçekleme, anti-pop bitişi ve kontrollü headroom kullanılıyor.
- Offline tanımada VAD seviyesi ile çözücüye verilen kaynak PCM ayrıldı. Sınır bağlamı eklendi.
- `All models` genişletmesi kaldırıldı.

## Doğrulama

- Rust uygulama ve yardımcı testleri geçti.
- Router testleri geçti.
- Web QA `6/6` geçti.
- Yerel model denemelerinde on ses sentezi, on konuşma tanıma ve on çeviri seçimi çalıştırıldı.
- Kurulum QA'sı uzak GitHub Actions üzerinde başarıyla tamamlandı.
- Sürüm `1.3.13` olarak güncellendi.

## Bilinen sınırlar

- Windows ses sürücüsü bu makinede `Code 52` ile engelli. Bu nedenle gerçek hoparlör veya kulaklıkla fiziksel dinleme ölçümü yapılamadı.
- `1000%` dijital kazanç hedefidir. Gerçek `dB SPL` değeri hoparlör veya kulaklık hassasiyeti ve mikrofon kalibrasyonu olmadan garanti edilemez.
- Normal arayüz yolu limiter kullanmaz. Eski korumalı motor modu iç API uyumluluğu için tutuldu, varsayılan akış tarafından seçilmiyor.
- Public GitHub Release/tag oluşturulmadı. Kaynak commit'i uzak `main` dalına gönderildi.
