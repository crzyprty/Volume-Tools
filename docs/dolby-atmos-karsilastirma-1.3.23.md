# Volume Tools 1.3.23 ve Dolby Atmos

**Tarafsız karşılaştırma, ses yolu kararlılığı ve sonraki yapay zekâ işleri**\n**Tarih:** 26 Aralık 2026

## Kısa karar

Dolby Atmos, oyun veya film ayrı nesne/kanal bilgisi taşıyorsa bu bilgiyi seçili kulaklık, hoparlör ya da alıcı düzenine göre sunmak için tasarlanmış bir teslim zinciridir. Volume Tools, Windows'a gelen PCM'i yönlendirir, yükseltir, EQ ve 3D işlemlerinden geçirir, konuşmayı öne alabilir ve kendi dublajını ayrı bir akış olarak ekleyebilir. Karışmış bir stereo PCM'den özgün Atmos nesneleri geri çıkarılamaz.

Bu nedenle tek bir “daha iyi” puanı doğru değildir.

| Kullanım | Daha uygun ilk seçenek | Gerekçe | Sınır |
|---|---|---|---|
| Atmos destekli film, oyun ve uyumlu HDMI zinciri | Dolby Atmos | Kaynağın verdiği uzamsal nesne veya yatak bilgisini taşıyabilir. | İçerik, oynatıcı, lisans, Windows uzamsal sağlayıcısı ve alıcı desteği gerekir. |
| Stereo müzikte doğallık | İşlenmemiş stereo veya ölçülü Volume Tools | VT ses seviyesini ve kişisel ayarları yönetebilir. | 3D ve EQ müzik tınısını değiştirebilir. |
| Kısık konuşma ve yüksek efekt | Volume Tools | Merkez, konuşma maskesi, Duck ve sabit Clean koruması ayrı ayarlanabilir. | Stereo ortak bileşeninde müzik de konuşma gibi etkilenebilir. |
| Türkçe canlı dublaj | Volume Tools | Yakalama, tanıma, çeviri, sentez ve arka plan kontrolü aynı iş akışındadır. | Model gecikmesi, yanlış tanıma ve çeviri hataları Atmos karşılaştırmasından ayrıdır. |
| Farklı dahili, USB ve Bluetooth çıkışları | Volume Tools'un paylaşımlı rotası | Aygıtı yeniden keşfeder, biçimi okur ve bağlantı geçişlerinde tamponu korur. | Bluetooth codec'i ve HFP/A2DP profili Windows ile aygıt belirler. |

## 1.3.23'te uygulanan değişiklikler

### Clean çıkış yolu

- Yeni profillerde Clean çıkış varsayılanı açıktır.
- Clean yolu 12 kanala kadar ortak ileri-bakış tepe koruması kullanır. Kazanç, kanallar arasında bağlı kalır. Bas darbeleri bir kanalı düzleştirip diğer kanalları kaydırmaz.
- Koruma yalnızca gerektiğinde kazancı azaltır. Sessiz ve düşük seviyeli PCM gereksiz yere yükseltilmez.
- RAW açıkça seçilebilir. RAW, doğrusal dijital kazançtır ve taşabilir. Uygulama RAW'a geçişi yüzde 100 üzeri isteklerde kilitler.
- Clean ve RAW geçişinde eski kuyruk ile yeni gecikmeli başlangıç arasında kısa bir köprü ve mikro-solukluk kullanılır. Amaç tıklama, tekrar ve eski moddan kalan ses kuyruğunu önlemektir.

### Rota ve aygıt kararlılığı

- Paylaşımlı WASAPI yolu ilk tercihtir. RAW APO yolu yalnızca açık istek veya paylaşımlı açılış başarısız olduğunda kullanılır.
- Capture ve render kuyrukları byte paketleri, saat düzeltmesi ve donanım tamponu ile birlikte izlenir. Paket boşluğu sessizlik olarak doldurulur. Eski kuyruk tamamlanınca yeni rota yeniden ön doldurma yapar.
- 7.1.4 yatak için 12 kanal çalışma alanı vardır. Yükseklik açısı paket içinde yumuşakça ilerler. Merkez ve LFE yeniden eşlemede korunur.
- Stereo kaynağı 7.1 kapsayıcısına genişletildikten sonra konuşma maskesi gerçek stereo çiftini kaybetmeden uygulanır.
- Çıkış görünümü etkin kanal maskesini, fallback durumunu, Windows mix biçimini ve `PKEY_AudioEngine_DeviceFormat` ile okunan aygıt biçimini ayrı gösterir.

### RAM ve kod düzeni

- Master koruyucunun kanal başına gecikme geçmişi `f64` yerine `f32` tutulur. 7.1.4 çalışma alanı 12 kanal için sabitlenmiştir. 8 kanallı restorasyon filtreleri gereksiz 12 kanal erişiminden ayrılmıştır.
- Ses iş parçacığında aygıt özellikleri tekrar sorgulanmaz. Format okuma aygıt keşfi sırasında önbelleğe alınır.
- Tepe geçmişi çıktı tepesini ve true-peak değerini nesil sınırı içinde birleştirir. Eski rota ölçümü yeni karta taşınmaz.

## 24-bit ve 48 kHz gerçeği

Arayüzde “24-bit PCM · 48 kHz” yalnız Windows'un seçili ortak aygıt biçimi gerçekten bunu bildirirse görünür. Uygulamanın DSP'si güvenli hesaplama için 32-bit float PCM ile çalışır. Windows `GetMixFormat` çıktısı aygıtın fiziksel çözünürlüğüyle aynı olmak zorunda değildir. Bu ayrım Microsoft'un [`IAudioClient::GetMixFormat`](https://learn.microsoft.com/windows/desktop/api/audioclient/nf-audioclient-iaudioclient-getmixformat) ve [`PKEY_AudioEngine_DeviceFormat`](https://learn.microsoft.com/en-us/windows/win32/coreaudio/pkey-audioengine-deviceformat) belgelerinde açıklanır.

24-bit veya 48 kHz zorla seçilmedi. Bir aygıt bu biçimi desteklemiyorsa zorlamak açılış hatası, yeniden örnekleme, Bluetooth kesintisi veya sürücüye özgü bozulma üretebilir. Bluetooth Classic'te A2DP müzik yolu ile HFP konuşma yolu farklıdır. Microsoft, HFP etkin olduğunda 8 veya 16 kHz'e geçilebildiğini ve başka bir 48 kHz akışın yeniden örneklenebileceğini belirtiyor. Bunu uygulama tek başına değiştiremez. Ayrıntı için [Bluetooth Classic Audio](https://learn.microsoft.com/windows-hardware/drivers/bluetooth/bluetooth-classic-audio) belgesine bakılmalı.

Dolayısıyla bu sürümün doğrulanabilir vaadi şudur: uygulama seçili aygıtın Windows biçimini doğru raporlar, dahili işlemede 32-bit float kullanır, desteklenen aygıtta 24-bit/48 kHz seçimini bozmaz ve desteklenmeyen biçimi zorlayarak kesinti üretmez.

## Dolby ile tutarlılık karşılaştırması

| Ölçüt | Dolby Atmos | Volume Tools 1.3.23 | Güven düzeyi |
|---|---|---|---|
| Özgün ses nesneleri | Uyumlu içerikte korunabilir ve çıkış düzenine yerleştirilebilir. | Karışmış PCM'den geri getirilemez. Uygulamanın kendi dublaj nesnesi ayrıdır. | Kaynak ve platform belgeleri |
| Kulaklık uzamsallaştırma | Dolby sağlayıcısı ve lisanslı içerik/ayarlar. | Kişisel HRTF, merkez, genişlik, hareket, oda ve yükseklik ayarları. | Kod ve sayısal test |
| Yüksek ses güvenliği | Dolby zincirinin etkinliği içerik ve sağlayıcıya bağlıdır. | Clean bağlı lookahead koruması, RAW doğrusal yol. | Birim ve rota testleri |
| Kanal geçişi | Sağlayıcı ve Windows uzamsal yolu yönetir. | 2, 6, 8 ve 12 kanal PCM eşlemeleri, fallback görünümü. | Birim testleri, fiziksel aygıt testi sınırlı |
| 24-bit/48 kHz | Uyumlu cihaz ve zincir destekliyorsa. | Aygıtın Windows ortak biçimini okur ve gösterir. DSP ara yolu float'tur. | Windows format sorgusu |
| Bluetooth | Codec/profil aygıt ve Windows tarafından seçilir. | A2DP/HFP ses profilini zorlamaz, geçişi yeniden keşfeder. | Microsoft Bluetooth belgeleri + kod |
| Gecikme | Zincire ve sağlayıcıya göre değişir. | Clean yaklaşık ileri-bakış gecikmesi ekler, RAW eklemez. | Kod ve test, uçtan uca ölçüm yok |
| Duyulan kalite | Kaynak, lisans, cihaz ve sağlayıcı birlikte belirler. | Yüksek kazanç ve kişisel DSP ayarlarıyla değişir. | Dinleyici ABX'i yapılmadı |

Bu tablo bir ses kalitesi sıralaması değildir. Aynı kulaklık ve aynı içerikte uçtan uca ABX, gecikme, CPU, kesinti ve kelime anlaşılırlığı ölçülmeden “Atmos'tan iyi” veya “Atmos'tan kötü” sonucu çıkarılmamalıdır.

## Doğrulama

- `cargo test --locked --workspace --no-fail-fast` tamamlandı. Çalıştırılan testlerde başarısızlık yok.
- Router hedefli testler: 108 geçti, 5 yok sayıldı.
- Yeni koruma, format, packet-edge, yükseklik geçişi, 12 kanal ve Clean/RAW geçiş testleri geçti.
- `git diff --check` içerik hatası bildirmedi. Çalışma alanında önceki Mixkit duvar kâğıdı değişikliği korunuyor.
- Fiziksel Bluetooth codec ölçümü, gerçek 24-bit DAC doğrulaması ve kulaklıkta öznel ABX bu çalışmada yapılmadı.
- Kurulum paketi için son adım `.agents/qa.ps1 setup` ve `scripts\\build-setup.cmd` çalıştırılarak `../dist/VolumeTools-Setup.exe` ile `../dist/VolumeTools-Setup-Test.exe` dosyalarının doğrulanmasıdır.

## Sonraki yapay zekâ için yol haritası

1. Aynı PCM kesitini işlemsiz stereo, Volume Tools Clean, Volume Tools RAW, Dolby Atmos for Headphones ve Windows Sonic koşullarında rastgele sırayla karşılaştır.
2. Her koşulda etkin sağlayıcıyı, Windows çıkış biçimini, `mix_rate`, `mix_bits`, `device_format`, latency frames, p95/p99 CPU ve kesinti sayısını kaydet.
3. Dahili hoparlör, USB DAC, kablolu kulaklık ve Bluetooth A2DP için ayrı sonuç tablosu üret. Bluetooth HFP konuşma modunu müzik kalitesiyle aynı kümeye koyma.
4. 48 kHz 24-bit PCM dosyasını Windows ses ayarı 24-bit/48 kHz iken ve 16-bit/44.1 kHz iken dinle. Dosyanın kaynak tepesini, uygulama çıkış true-peak'ini ve cihazın bildirilen biçimini ayrı raporla.
5. Clean korumasının bas dalgasını, merkez konuşmasını ve stereo genişliğini değiştirmesini ölç. RAW'da taşma uyarısı ile duyulan kırpılmayı ayrı yaz.
6. Gerçek aygıt testlerinde sürücü adı, codec, Windows sürümü ve ses ayarı kaydedilmeden genel sonuç verme.

## Sınırlar

Volume Tools bir Dolby kod çözücüsü, Atmos bit akışı taşıyıcısı, Bluetooth codec seçicisi veya fiziksel DAC kalibratörü değildir. 24-bit/48 kHz gösterimi, aygıtın Windows ayarı ve sürücüsünün raporudur. Clean koruması taşmayı ve keskin geçişleri azaltır, hoparlörün fiziksel sınırını veya kulak sağlığı riskini ortadan kaldırmaz. Yüksek sesle denemeye düşük fiziksel ses seviyesinden başlayın.
