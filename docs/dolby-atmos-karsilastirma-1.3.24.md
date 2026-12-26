# Dolby Atmos ve Volume Tools 1.3.24

**Windows için kullanım kararı, tutarlılık incelemesi ve geliştirici rehberi · 26 Aralık 2026**

[Kullanım kararı](#karar) · [3D ses yolu](#sahne) · [Ölçümler](#olcum) · [Clean ve RAW deneyi](#kazanc) · [Geliştirme işleri](#plan) · [Kör dinleme](#dinleme)

Atmos için hazırlanmış bir film veya oyunda ses tasarımcısının yerleştirdiği sesi takip etmek istiyorsam **Dolby Atmos’u** seçerim. Kısık bir repliği anlamak, stereo kaydı kendi kulaklığıma göre ayarlamak veya yabancı dildeki bir yayını Türkçe dinlemek istiyorsam **Volume Tools’u (VT)** seçerim. Rekabetçi bir oyunda arkadan gelen adımı hangisiyle daha doğru bulacağımız ise açık bir soru. Bu incelemede insanlarla yön bulma veya tercih testi yapılmadı. [Dolby’nin miks ve nesne tanımı](https://professional.dolby.com/content-creation/Dolby-Atmos-for-content-creators/) · [Volume Tools’un ses ve dublaj işlevleri](../README.md)

**Hangi sürümü alıyorum?** İncelenen kaynak `b282b45` üzerinde 1.3.24. Bu commit’in Windows QA işi başarılı. İnceleme gününde GitHub’ın **Latest** olarak sunduğu yükleyici **1.3.14**. Aşağıdaki varsayılan Clean çıkışı ve son sahne düzeltmeleri 1.3.24 kaynağına ait. Masaüstü yükleyicisi sanal ses sürücüsünü kurmuyor. Temiz Windows’ta sistem geneli kazanç, EQ ve 3D isteyen kullanıcı için ilk kontrol, çalışan Volume Tools çıkışı. Dublaj, desteklenen sistemlerde diğer uygulamaların sesini ayrı yoldan alabiliyor. [İncelenen kaynak](https://github.com/crzyprty/Volume-Tools/tree/b282b45374bfb1d67a142a07f91185c6087ed2b1) · [Windows QA](https://github.com/crzyprty/Volume-Tools/actions/runs/51957841877) · [Genel sürüm](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.14) · [Açık sürücü işi](https://github.com/crzyprty/Volume-Tools/issues/1)

<a id="karar"></a>

## Hangi durumda hangisini seçerdim?

Tabloda **PCM**, karıştırılmış veya ayrı kanallar halinde gelen sayısal ses örneklerini ifade ediyor. **Nesne**, ayrı sesi ve onun konum bilgisini birlikte taşıyor. **EQ** frekans dengesini değiştiriyor. Dolby Access de kişisel EQ ayarlarını saklayabiliyor. VT’yi ayıran özellik, bu ayarı sahne, kazanç ve dublajla aynı uygulamada birleştirmesi. [Dolby Access destek yanıtı](https://professionalsupport.dolby.com/s/question/0D5QQ00001zzwdH0AQ/to-create-multiple-profiles-on-dolby-access?language=en_US) · [VT ses kontrolleri](../README.md)

| Dinleme amacı | Dolby Atmos’un artısı ve sınırı | Volume Tools’un artısı ve sınırı | İlk tercihim |
|---|---|---|---|
| Atmos film, HDMI alıcı veya soundbar | Uyumlu içerikte sesin konumu alıcının hoparlör düzenine göre işlenir. Oynatıcı, bağlantı ve alıcının aynı aktarımı desteklemesi gerekir. | 5.1 veya 7.1 PCM’i işleyebilir. Uygun çıkışta üst kanallara pay verebilir. Düzleştirilmiş miksteki özgün nesne koordinatları kaybolmuştur. | Yaratıcının miksini korumak için Atmos. [Dolby ev sineması](https://professional.dolby.com/tv/home/dolby-atmos) · [VT kanal yolu](../crates/volume-tools-router/src/live.rs) |
| Kulaklıkla nesne destekli oyun | Oyun bir sesi ve hareketini ayrı verirse sağlayıcı bunu iki kulağa işler. Geleneksel stereo kulaklık kullanılabilir. Windows’ta Headphones etkinleştirmesi satın alınabilir veya bazı kulaklıklara dahildir. | Ön–arka ipuçları, baş boyutu, kanal dengesi ve dört bantlı sahne değiştirilebilir. Ortak PCM miksi oyundaki tek tek seslerin kimliğini taşımaz. | Özgün konum için önce oyunun desteklediği yol. İsabet ve tepki için kör test. [Windows uzamsal ses](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound) · [Dolby Access](https://www.dolby.com/gaming/) · [VT kulaklık filtresi](../crates/volume-boss-dsp/src/binaural_hrir.rs) |
| Stereo müzik veya önceden kulaklık için işlenmiş oyun sesi | Uzamsal işlemenin katkısı kaynağa ve seçili moda bağlı. İki kanala indirgenmiş kayıttan ilk nesne yerleşimi belirlenemez. | EQ, kazanç ve sahne genişliği dinleyiciye kontrol verir. Genişletme, ortadaki vokalin yerini ve tınısını da değiştirebilir. | İşlemsiz stereoyu referans alırım. Her işlemciyi aynı ses yüksekliğinde tek başına denerim. [Windows ses yolları](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound) · [VT sahne eşlemesi](../src/stage.rs) |
| Kısık konuşma, yüksek efekt | Kaynakta ayrı yerleştirilmiş seslerin konumunu sunabilir. Bir filmin dinamik aralığı veya belirli bir cihazdaki diyalog ayarı ayrıca değerlendirilir. | Ayrık merkez kanalı ve stereoda ortak bileşen üzerinde diyalog ayarı var. Clean yüksek tepelerde kazancı azaltır. Ortaya mikslenmiş enstrüman da konuşma ayarından etkilenebilir. | Replik kaçırıyorsam önce VT Dialogue. Sonucu doğru duyulan kelimelerle değerlendiririm. [Diyalog işlemi](../crates/volume-tools-router/src/listening.rs) · [Clean çıkış](../crates/volume-tools-router/src/master.rs) |
| Canlı Türkçe dublaj | Atmos sağlayıcısı, uygulamanın hazırladığı ayrı sesi konumlandırmak için kullanılabilir. Çeviri bu oynatma katmanının dışında gerçekleşir. | Tanıma, çeviri, seslendirme ve konuşurken fonu kısma aynı akışta. Model, dil ve donanım seçimi ilk hecenin gelişini ve çeviri doğruluğunu etkiler. | VT. İstenirse oluşturduğu ses Windows uzamsal sağlayıcısına verilebilir. [Dublaj oynatımı](../src/dubbing.rs) · [Nesne çıkışı](../crates/volume-tools-router/src/spatial.rs) |
| Dizüstü, USB veya Bluetooth arasında geçiş | Windows uzamsal biçimi çıkışa göre seçer. Kulaklık ve HDMI ev sineması farklı yollardır. | VT aygıt ve Windows karışım biçimini gösterebilir. Bluetooth Classic’te mikrofonun kullanımı stereo A2DP’den mono HFP’ye geçirebilir. | Önce geçişten sonra fiilen seçilen aygıtı ve biçimi kontrol ederim. [Windows uzamsal biçimi](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound) · [Bluetooth Classic](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio) · [VT biçim sorgusu](../crates/volume-tools-router/src/device_format.rs) |

<a id="sahne"></a>

## Ekrandaki “3D” ses yolunda neye karşılık geliyor?

**Özgün nesne.** Bir oyunda helikopter motorunun sesi ve hareket koordinatları ayrı teslim edilirse sağlayıcı sesi dinleyicinin üstünden arkasına taşıyabilir. Oyun, helikopteri ve konuşmayı çoktan aynı iki kanala karıştırdıysa VT bu karışımın dengesini değiştirebilir. Hangi örneğin yalnız helikoptere ait olduğunu veya yapımcının yazdığı yüksekliği o iki kanaldan kesin olarak çıkaramaz. [Dolby nesneleri](https://professional.dolby.com/content-creation/Dolby-Atmos-for-content-creators/) · [Windows’ta sabit kanallar ve dinamik nesneler](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound)

**VT haritası.** Elle düzenlemede “Kick” ile “Bass Guitar” aynı bas bandına katkı verir. Basa yalnız bu iki öğe katkı verirken birini sağa, diğerini aynı uzaklıkta sola yerleştirirsen bas hedefi ortada kalır. Bu, kullanıcıya anlaşılır adlarla miks üzerinde kontrol verir. “Solo” seçen biri ise yalnız o enstrümanı duymayı bekleyebilir. Haritada seçili öğenin etkilediği bandı göstermek bu beklentiyi düzeltir. 1.3.24 kayıtlı konum, mute ve solo durumlarını koruyor. Canlı otomatik konumlar çalışan rotaya bağlı. Kulaklık filtresi 64 katsayılı yön filtresi ve kulaklar arası gecikme modeli kullanıyor. Baş ve kulak ayarları kişiye göre değiştirilebilir. Kişinin kulağında ölçülmüş bir filtre gerektirmiyor. [Sahne ve bant ortalaması](../src/stage.rs) · [Yön filtresi](../crates/volume-boss-dsp/src/binaural_hrir.rs)

**Üst hoparlör ve dublaj.** VT’nin sanal girişi stereo, 5.1 ve 7.1 PCM alır. Fiziksel çıkışın kanal maskesi uygunsa motor 5.1.2 veya 7.1.4 çıkışa yükseklik payı dağıtabilir. 7.1 ile 5.1.2 aynı sayıda kanal içerdiğinden maskeyi görmek önemlidir. VT ayrıca kendi dublajını önde **bir** Windows nesnesi olarak çalabilir. Yürütülen nesne sayısı, aygıtın bildirdiği azami kapasite ve VTOS kütüphanesinin paket başına nesne sınırı üç farklı sayıdır. [Sanal giriş](../driver/README.md) · [Çıkış eşlemesi](../crates/volume-tools-router/src/live.rs) · [Dublaj ve hareketli test nesnesi](../crates/volume-tools-router/src/spatial.rs) · [VTOS biçimi](../crates/volume-boss-dsp/src/vtos.rs)

**Yerel dublajın getirisi ve bedeli.** Kendi bilgisayarında Türkçe dublaj isteyen biri tanıma, çeviri ve seslendirme modelini seçebilir. Bunun bedeli indirme boyutu ve donanım yükü. Çevrimiçi çeviri seçilirse tanınan metin seçilen hizmete gider. 1.3.24’te yerel üç listenin her birinde 20 seçim bulunuyor. Örneğin on Supertonic konuşmacı aynı paketi kullanıyor. Bir sonraki ajan model sayısını artırmadan önce kısa, müzik altındaki ve üst üste binen repliklerde hangi Türkçe zincirin daha az kelime kaçırdığını ölçebilir. [Model seçenekleri](../README.md) · [Veri akışı](../assets/privacy.html) · [Sürüm doğrulama kaydı](journal.md)

**Konuşma ayarını denerken.** Canlı rotada 3D kapalıysa yönlendirici, kayıtlı dinleme ayarlarının yerine varsayılan değerleri geçiriyor. Dialogue ve Center Level ayarlarını değerlendirmek için 3D’yi açık tut, odayı kapat, diğer ayarları sabitle ve yalnız ilgili kaydırıcıyı değiştir. Stereoda sol ve sağın ortak kısmı, 5.1 ve 7.1 girişte merkez kanalı işlenir. Konuşma filtresinin hedeflediği 240–4.200 Hz aralığında enstrümanlar da bulunabilir. [Canlı profil seçimi](../crates/volume-tools-router/src/live.rs) · [Konuşma filtresi](../crates/volume-tools-router/src/listening.rs) · [Panel durumu](../src/listening_panel.rs)

<a id="olcum"></a>

## Güncel sürümde ne doğrulandı?

Yerel kontroller 1.3.24 kaynaklarından derlenen yönlendiriciyle, Windows yapı 26300 ve Ryzen AI 7 350 üzerinde yapıldı. Aşağıdaki sonuçlarda fiziksel aygıt sorgusu, bellekte sentetik sinyal işleme ve geçmiş dinleme hazırlığı farklı kanıtlar sunuyor.

| Kanıt | Sonuç | Hangi soruya cevap verir? |
|---|---|---|
| Bu oturumda salt okunur aygıt sorgusu | İki etkin Windows çıkışı bulundu. Yönlendirici bir sanal–fiziksel rota planladı. Fiziksel uç 16 bit PCM / 48 kHz bildirdi. Windows karışımı 48 kHz, stereo, maske `0x3`. Azami dinamik nesne sayısı 128. | Bu makinede rota planlanabiliyor. Fiziksel uç, Windows’un ses aygıtı arayüzleriyle tekil eşleştirildi. Aynı uçta `ActiveSpatialAudioFormat` ayrıca **Dolby Atmos for Headphones** ile eşleşti. Oyun içeriğinin nesne gönderdiği veya sesin uçtan uca ulaştığı bu sorgudan anlaşılamaz. [VT sorgusu](../crates/volume-tools-router/src/spatial.rs) · [Etkin biçim](https://learn.microsoft.com/en-us/uwp/api/windows.media.audio.spatialaudiodeviceconfiguration.activespatialaudioformat?view=winrt-28000) |
| Bu sürümde sayısal sahne testi | **11/11 geçti.** Modelin yandan gelen ses için hesapladığı kulaklar arası gecikme, 44,1–192 kHz arasındaki altı hızda 655,82 µs. Yükseklik değişimi, sınanan 5.1/7.1 hoparlör ve 7.1→stereo yollarının örneklerini değiştirdi. | Yön parametreleri hesapta etkili, örnekleme hızı değiştirilince bu yöndeki süre korunuyor. Üstten gelen sesi bir insanın ne sıklıkla doğru göstereceği ayrıca ölçülmeli. [Deneyler](../.agents/spatial-audit.rs) |
| Bu sürümde kazanç ve geçiş | `clean_` filtresine uyan **7/7** test geçti. Bunların içinde Clean aç/kapat geçişi, gecikmeden sonra PCM’in korunması ve 12 kanala kadar bağlı kazanç var. RAW öz sınaması 316,23× (+50 dB) ve kasıtlı iki sınır aşımı verdi. | Hedef kazanç, uygulanan koruma ve taşma ayrı gözlemler. Clean düşük seviyede sinyali koruyabilir, yüksek tepede bütün kanalların kazancını birlikte düşürür. RAW’da %1000 hedefinin temiz duyulacağı çıkarılamaz. [Master ve testler](../crates/volume-tools-router/src/master.rs) · [RAW öz sınaması](../crates/volume-tools-router/src/diagnostics.rs) |
| Bu sürümde DSP süresi | 48 kHz stereo, 480 karelik bloklar. Dört koşulun her birinde 20 ısınma ve 5.000 zamanlanan blok. p99 işlemsiz **0,0511 ms**, 3D **0,6702 ms**, EQ **0,0877 ms**, Amp **0,0638 ms**. Tek koşuda **0/20.000** blok 10 ms’yi aştı. | p99 blokların yaklaşık %99’unun tamamlandığı süre. Testin sabit ayarları yeni profilin Clean maliyetini veya bir Bluetooth kulaklığa varış süresini ölçmüyor. Clean gecikme kuyruğu ayrıca 48 kHz’de 60 kare, yani 1,25 ms. Eş koşulda Dolby işlem süresi ölçülmedi. [Zamanlama deneyi](../crates/volume-tools-router/src/diagnostics.rs) · [Clean kuyruğu](../crates/volume-tools-router/src/master.rs) |
| Önceki 1.3.10 deneyi | Öndeki ±30° için yakın/uzak kulak seviye farkı, Atmos seçili Windows çıkışında 10,01 ve 9,99 dB, VT Balanced Studio filtresinde iki yanda 6,03 dB. Yön başına 24 darbe ve 512 örneklik yanıt kullanıldı. | Bu iki yönde VT filtresi kulaklar arasında daha küçük bir seviye farkı üretti. Windows ölçümü o anda etkin diğer çıkış işlemlerini de içerebilir. Büyük farkın konum doğruluğuna veya dinleyici tercihine karşılığı bilinmiyor. Bu incelemede ABX aracının yazılım öz sınaması geçti. İnsan dinleyici skoru yok. [Eski deneyin yöntemi](deneyler-1.3.10.md) · [ABX aracı](../.agents/blind_abx.py) |

<a id="kazanc"></a>

## Aynı ses neden bir ayarda temiz, diğerinde bozuk duyulabilir?

Ses kaydırıcısını %100’de bırakmak bile bütün kaynaklarda aynı tepe payını sağlamıyor. Sekiz kanalı ikiye toplarken aynı anda gelen sesler birbirini güçlendirebilir. Bir de örneklerin tam arasına denk gelen tepeler var. Bu iki etkiyi ayırmak için 1.3.24’ün gerçek yönlendirici kitaplığını beş yapay girişle sınadım. **Clean**, tepeye göre bağlı kazanç kontrolünü, **RAW** ise sabit doğrusal kazancı ifade ediyor. Windows’un WASAPI RAW seçimi ayrı bir ayar. [Kazanç eğrisi ve geçiş koşulu](../src/main.rs) · [Canlı kazanç yolu](../crates/volume-tools-router/src/lib.rs)

**Ölçüm noktası** yönlendiricinin stereo PCM çıkışı. Her hücrede önce örnek tepesini **dBFS**, ardından VT’nin dört fazlı filtresiyle kestirilen gerçek tepeyi **dBTP** olarak verdim. Son iki sütun, mutlak değeri 1’i aşan çıkış örneği sayısı. Her satırda 960 stereo kare, yani 1.920 örnek var. [Tepe ölçeri](../crates/volume-tools-router/src/meter.rs)

| Giriş ve ayar | RAW dBFS / dBTP | Clean dBFS / dBTP | RAW aşım | Clean aşım |
|---|---:|---:|---:|---:|
| 1 kHz, −20 dBFS, %100 | −20,00 / −19,01 | −20,00 / −19,01 | 0 | 0 |
| Aynı sinyal, %200 | −14,42 / −13,44 | −14,42 / −13,44 | 0 | 0 |
| Aynı sinyal, %1000 | +30,00 / +30,99 | −2,60 / −1,62 | 1.840 | 0 |
| Örnekler arası tepe, %100 | −1,94 / +1,15 | −4,71 / −1,62 | 0 | 0 |
| Sekiz eşzamanlı kanal → stereo, %100 | +8,73 / +9,68 | −2,57 / −1,62 | 1.920 | 0 |

- **Gündelik kullanım.** İlk iki satırda 60 karelik Clean gecikmesini hizalayınca iki modun ürettiği PCM örnekleri birebir aynıydı. %1000 isteğinde ise aynı kayıt için Clean tepeyi belirgin biçimde düşürdü. Bu seviyede kullanıcıya hem hedefi hem de kazanç azaltımını göstermek, yalnız yüzdeye bakarak karar verme riskini azaltır. Güncel Amp kartındaki `Target` ve `Signal` satırları bu ayrımı zaten yapıyor. [Amp kartı](../src/main.rs)
- **Ölçer tasarımı.** Dördüncü satırda tek bir sayısal örnek bile taşmadı. Buna rağmen tahmini gerçek tepe 0 dBTP’yi geçti. Ajan, `over == 0` kontrolüyle yetinirse bu örneği kaçırır. Örnek ve gerçek tepeyi beraber denetlemeli. Dedektör ve ölçer ortak filtre katsayıları kullandığı için aynı çıktıları farklı bir yöntemle de kontrol ettim. [Dedektör](../crates/volume-tools-router/src/master.rs) · [Ölçer](../crates/volume-tools-router/src/meter.rs)
- **Film ve oyun.** Son satır, eski raporlardaki +8,73 dBFS örneğini RAW’da yeniden üretti. Her kanal aynı anda +0,8 taşıyınca sol ve sağ toplamı ayrı ayrı 2,73137 oldu. Gerçek filmde bu durumun sıklığı bilinmiyor. Bir kullanıcı %100’de bozulma bildirirse önce kanal toplamını ve seçili çıkış modunu kontrol ederim. [Katlama katsayıları](../crates/volume-boss-dsp/src/binaural_hrir.rs) · [Önceki ölçüm](dolby-atmos-karsilastirma-1.3.14.md)

**Paket tutarlılığı.** Her giriş ve mod için 480 karelik referansı, 1, 127 ve 4.096 kare üst sınırıyla yeniden işledim. 4.096 seçeneğinde kısa kayıt tek parça halinde işlendi. 5 giriş × 2 mod × 3 karşılaştırma = **30/30 birebir eşleşme**. Bu sonuç sabit ayarlardaki kısa sayısal işleme için geçerli. Uzun süreli ses kesintisi, aygıt değişimi ve kulaklıktaki ses basıncı bu deneyin kapsamı dışında.

**Bağımsız hesap kontrolü.** Aynı on stereo çıktıyı VT’nin filtre katsayılarını kullanmadan, NumPy ile örnekler arasına yeni noktalar hesaplayarak tekrar taradım. 7.1 → stereo Clean örneğinde VT’nin tepe tahmini −1,62 dBTP, 32 kat sık örneklenen dalganın tepe değeri ise tam ölçeğe göre **−1,42 dB** çıktı. İki yöntemin bu deneydeki en büyük farkı yaklaşık 0,19 dB. İkisi de beş Clean çıkışının tamamını sınırın altında buldu. RAW’daki örnekler arası taşmayı ikisi de yakaladı. Bu, sayısal bir çapraz kontrol. Cihazın analog çıkışı ve ölçerin standartlara uygunluğu ayrıca sınanmalı.

<details>
<summary>Geliştirici için tekrar yöntemi ve Rust deneyi</summary>

48 kHz, Amp/EQ/3D kapalı, her çalıştırmada yeni `RouterDsp`. %100, %200 ve %1000 için iç kazanç değerleri sırasıyla 100, 190 ve 31.623. Başında ve sonunda yumuşatma bulunmayan 20 ms’lik kesitler kullanıldı. Bu nedenle ölçülen en yüksek değer, sinyalin aniden başladığı veya bittiği sınıra denk gelebilir. Clean kuyruğunu boşaltmak için iki moda da 120 kare sıfır eklendi. Gecikme hizalandıktan sonra her çıkış tek seferde ölçüldü. Eksi işaretli sağ kanal, sağ ve solun farklı seviyeler taşıdığı bir stereo örneği sağlıyor.

Aşağıdaki Rust örneği `volume-tools-router` kitaplığını doğrudan çağırır. Depo kökünden `./.agents/spatial-audit.ps1` çalıştırıldığında deney klasörü oluşur. Kodu yerel `target/spatial-audit/gain-study.rs` dosyasına kaydedip bu bölümün sonundaki PowerShell komutlarıyla çalıştırabilirsin. Kod ses aygıtı açmaz.

```rust
use volume_tools_router::{RouterDsp, LIVE_CLEAN_MODE, measure_peak};

fn render(input: &[f32], channels: usize, gain: u32, clean: bool, packet: usize) -> Vec<f32> {
    let mut dsp = RouterDsp::new(48_000., gain, false);
    dsp.set_live_route_mode(true);
    dsp.set_audiophile_params(if clean { LIVE_CLEAN_MODE << 30 } else { 0 });
    let mut pcm = input.to_vec();
    pcm.resize(pcm.len() + 120 * channels, 0.);
    let mut output = Vec::new();
    let mut stereo = Vec::new();
    for block in pcm.chunks_mut(packet * channels) {
        if channels == 8 {
            assert_eq!(dsp.process_7_1_to_stereo(block, &mut stereo).status, 0);
            output.extend_from_slice(&stereo);
        } else {
            assert_eq!(dsp.process_interleaved(block, 2).status, 0);
            output.extend_from_slice(block);
        }
    }
    assert!(output.iter().all(|x| x.is_finite()));
    let delay = if clean { 60 } else { 0 };
    assert!(output[..delay * 2].iter().all(|&x| x == 0.));
    assert!(output[(delay + input.len() / channels) * 2..].iter().all(|&x| x == 0.));
    output[delay * 2..(delay + input.len() / channels) * 2].to_vec()
}

fn compare() {
    let tone: Vec<f32> = (0..960).flat_map(|i| {
        let x = (std::f64::consts::TAU * i as f64 / 48.).cos() as f32 * 0.1;
        [x, -0.5 * x]
    }).collect();
    let between: Vec<f32> = (0..960).flat_map(|i| {
        [if i % 4 < 2 { 0.8 } else { -0.8 }; 2]
    }).collect();
    let surround = vec![0.8; 960 * 8];
    for (name, input, channels, gain) in [
        ("tone-100", &tone, 2, 100),
        ("tone-200", &tone, 2, 190),
        ("tone-1000", &tone, 2, 31_623),
        ("between", &between, 2, 100),
        ("surround", &surround, 8, 100),
    ] {
        let mut raw = Vec::new();
        for clean in [false, true] {
            let y = render(input, channels, gain, clean, 480);
            for packet in [1, 127, 4096] {
                assert_eq!(y, render(input, channels, gain, clean, packet));
            }
            let m = measure_peak(&y, 2);
            assert_eq!(m.over, y.iter().filter(|x| x.abs() > 1.).count() as u64);
            if !clean { raw = y.clone(); }
            let diff = raw.iter().zip(&y).map(|(a,b)| (a-b).abs()).fold(0f32, f32::max);
            println!("{name} clean={clean} peak={:.6} tp={:.6} over={} diff={diff:.9} dBFS={:.3} dBTP={:.3}",
                     m.output, m.true_peak, m.over, 20. * m.output.log10(), 20. * m.true_peak.log10());
        }
    }
}

fn main() {
    std::thread::Builder::new().stack_size(16 << 20).spawn(compare).unwrap().join().unwrap();
}
```

Bu örnekte Windows x64 ve Rust 1.100.1 kullanıldı. PowerShell betiği bağımlılık klasörlerini bir yanıt dosyasına yazar. Böylece çok sayıdaki klasörün komut satırı sınırına takılması önlenir.

```powershell
cargo build --locked --release -p volume-tools-router
if ($LASTEXITCODE) { throw "Yönlendirici derlenemedi" }
$folders = @(Get-ChildItem -Path 'target/release/build/*/*/out' -Directory)
if (Test-Path -LiteralPath 'target/release/deps') {
    $folders += Get-Item -LiteralPath 'target/release/deps'
}
$paths = $folders | ForEach-Object { "-Ldependency=$($_.FullName)" }
[IO.File]::WriteAllLines('target/spatial-audit/gain-study.rsp', [string[]]$paths, [Text.UTF8Encoding]::new($false))
rustc --edition=2024 -O -Clto=thin -Ccodegen-units=1 '@target/spatial-audit/gain-study.rsp' --extern volume_tools_router=target/release/libvolume_tools_router.rlib -o target/spatial-audit/gain-study.exe target/spatial-audit/gain-study.rs
if ($LASTEXITCODE) { throw "Deney derlenemedi" }
./target/spatial-audit/gain-study.exe
```

**İkinci tepe hesabını tekrarlamak için** yukarıdaki on `y` dizisini sırasıyla `f32` biçiminde, en düşük anlamlı bayt önce gelecek şekilde belleğe aktar. Her diziyi 960 × 2 olarak yorumla. Aşağıdaki hesapta NumPy 2.5.4 ile her kanalı ayrı ayrı işledim ve kesitin öncesiyle sonrasını sessiz kabul ettim. 8×, 16× ve 32× denemelerde filtre yarı genişliği sırasıyla 32, 64 ve 128 giriş örneğiydi. 16× ve 32× sonuçları arasındaki en büyük fark 0,004 dB’nin altındaydı. Bu yöntemin amacı farklı bir filtreyle aynı taşmaları kontrol etmek.

```python
import numpy as np

def peak_db(stereo, factor=32, radius=128):
    pcm = np.asarray(stereo, dtype=np.float64).reshape(960, 2)
    grid = np.arange(-radius * factor, radius * factor + 1) / factor
    kernel = np.sinc(grid) * np.kaiser(len(grid), 8.6)
    kernel *= factor / kernel.sum()
    peak = np.max(np.abs(pcm))
    for channel in pcm.T:
        for phase in range(factor):
            values = np.convolve(channel, kernel[phase::factor], mode="full")
            peak = max(peak, np.max(np.abs(values)))
    return 20 * np.log10(peak)
```

</details>

<a id="plan"></a>

## Tutarlılık için önce neyi değiştirirdim?

Benim ilk yatırımım **kullanıcının hangi sinyali duyduğunu görünür kılmak** olurdu. “7.1 seçtim ama konuşmalar yer değiştirdi” diyen birine bir profil daha sunmadan önce giriş düzenini, gerçekleşen rotayı ve açık işlemleri göstermek daha işe yarar. Aşağıdaki işler öneridir. Her birinin çıktısı ve kabul deneyi ayrı değerlendirilebilir.

| Öncelik ve iş | Nereden başlanır? | Kabul deneyi |
|---|---|---|
| **P0 · İlk kurulumda ne çalışıyor?** İndirilen sürümü ve sanal çıkış durumunu görünür kıl. | README ve Amp kartındaki `BOOST INACTIVE` durumunu, açık sürücü işiyle birlikte ele al. Sürücü adayının Microsoft imzası ve temiz cihaz doğrulaması ayrı teslimler. | Temiz Windows’ta genel yükleyiciyle sürüm ve bekleyen efekt doğru gösterilsin. Çalışan imzalı uç bulunan ayrı sistemde bir referans sinyalinin seçilen fiziksel çıkışa tam bir kez ulaştığı doğrulansın. İki sonucu ayrı kaydet. [Sürücü koşulları](../driver/README.md) · [Amp kartı](../src/main.rs) |
| **P0 · Kanal kaybını ve etkin sağlayıcıyı açıkla.** | Panel gerçekleşen giriş/çıkış sayılarını gösteriyor. Yakalama 8’den 2 kanala düşebilir. Genel `fallback` işareti fiziksel çıkış maskesi üzerinden hesaplanıyor. `Output` nesne kapasitesini sorguluyor. | 8 kanal istek → 2 kanal yakalama → 8 kanal çıkış örneğinde girişteki düşüş kullanıcıya açıklansın. 7.1 ve 5.1.2 maskeleri ayırt edilsin. Aygıt değişince etkin biçim aynı fiziksel uçtan yeniden okunsun. Sorgu başarısızsa “bilinmiyor” gösterilsin. [Yakalama](../crates/volume-tools-router/src/live.rs) · [Çıkış bayrağı](../crates/volume-tools-router/src/outputs.rs) · [Mevcut panel](../src/listening_panel.rs) |
| **P1 · Dublajla birlikte duyulan çıkışı ölç.** | Clean ana PCM rotasını korur. Dublaj ayrı oynatılır ve Windows fonla sesi toplar. Ana rotanın tepe ölçeri bu toplam için garanti vermez. | İzinli bir kaynak replikten üretilen Türkçe sesi ve sabit fonu önce ayrı, sonra birlikte ölç. Nesne yolu açıkken ve kapalıyken aynı fiziksel ucu kullan. Fon azalmasını, birleşik dijital çıkış tepesini, doğru anlaşılan kelimeleri ve kaynak repliğin sonundan ilk Türkçe heceye p50/p95 süreyi ver. Yakaladığın nokta son işlemleri içermiyorsa bunu belirt. [Dublaj](../src/dubbing.rs) · [Ölçer](../crates/volume-tools-router/src/meter.rs) |
| **P1 · Haritadaki kontrolü işitilen değişime bağla.** | Harita öğesinde etkilenen bandı göster. `Check effects` bugün standart ayarları bellekte karşılaştırıyor. Kullanıcının kayıtlı ayarını sınayacak bir A/B seçimi ayrıca değerli. | Kick ve Bass Guitar karşılıklı yerleştirildiğinde bas hedefiyle ekran uyuşsun. Sahneyi kaydedip yeniden açınca konum ve solo korunsun. Aynı PCM ile tek değişkenli, düzeyi eşlenmiş A/B yapılabilsin. Rota kapalıyken ekran sahne düzenlemesini duyulan etki gibi göstermesin. [Sahne](../src/stage.rs) · [Tanılama düğmeleri](../src/listening_panel.rs) |
| **P2 · HRTF ve aygıt profillerini sonuçla seç.** | Ön–arka ve yükseklik testini ayrı tut. Varsayılanı değiştirmeden önce baş boyutu ve kulak ipucu ayarlarını eldeki 64 katsayılı filtreyle karşılaştır. | Aynı kulaklıkta, ayar yaparken kullanılmamış konumlarla kişi başına medyan açısal hata, ön–arka karışma oranı ve tercih kaydedilsin. İyileşme yalnız bazı dinleyicilerdeyse kişisel seçenek olarak sunulsun. USB çıkışa, dahili hoparlöre ve Bluetooth’a geçişte seçili profil ile gerçekleşen biçim yeniden kontrol edilsin. [Filtre](../crates/volume-boss-dsp/src/binaural_hrir.rs) · [Dinleme ayarları](../crates/volume-tools-router/src/listening.rs) |

**İlk küçük geliştirme için iş tarifi.** `live.rs` içindeki `run_live_route_until_switch` işlevinde seçilen yakalama kanal sayısını, ilk istenen sayıyla birlikte taşı. `outputs.rs` içindeki `RouteFormat` ve `Outputs` üzerinden giriş ve çıkışa ayrı durum ver. `src/main.rs` içindeki Amp kartında yalnız kanal sayısı düştüğünde örneğin “Giriş 7.1 → stereo · Çıkış 7.1” göster. Doğal stereo kaynağı yanlışlıkla arıza sayma. Aygıt sorgularını ses iş parçacığının dışında tut. Bu işin başarısını aşağıdaki dört örnekle kontrol et.

| İstenen → açılan yakalama | Fiziksel karışım → açılan çıkış | Beklenen açıklama |
|---|---|---|
| 2 → 2 | 2 → 2 | Doğal stereo. Düşüş uyarısı yok. |
| 8 → 2 | 8 → 8 | Giriş kanalları azaldı. Çıkış 7.1 veya 5.1.2 maskesine göre etiketlenir. |
| 8 → 8 | 8 → 2 | Yalnız çıkış stereoya geçti. |
| 8 → 2 | 8 → 2 | İki aşamadaki düşüş ayrı görünür. Sonraki sağlıklı rotada ikisi de temizlenir. |

Tablodaki giriş sayısı, sanal uçtan istenen kanal düzenini ifade eder. 7.1 kapsayıcıda yalnız iki etkin kanal bulunan bir şarkı da 8 → 8 açılabilir. Tek başına kanal sayısı, içerikte sekiz bağımsız ses bulunduğunu göstermez. [Rota görüşmesi](../crates/volume-tools-router/src/live.rs) · [Aygıt durumu](../crates/volume-tools-router/src/outputs.rs) · [Karttaki kanal gösterimi](../src/main.rs)

<a id="dinleme"></a>

## Dolby ile adil dinleme deneyi

1. **Aynı PCM ile başla.** İzinli konuşma, kısa bir geçiş sesi ve yönü bilinen kanal işaretleri kullan. İşlemsiz çıkış, yalnız VT ve yalnız Dolby Atmos for Headphones koşullarını ayrı kaydet. Aynı kulaklık, fiziksel uç ve kaynak seviyesini kullan. Dolby kolunda sağlayıcının gerçekten etkin olduğunu, her koşulda girişin stereo mu 5.1 mi olduğunu kayda geçir. Önceden binaural işlenmiş kaynakları ayrı tut.
2. **Özgün nesne avantajını ayrıca sına.** Aynı kuru sesleri bilinen ön, arka ve üst koordinatlardan Windows nesnesi olarak gönder. VT’ye aynı sahnenin belgelenmiş PCM karışımını ver. Bu deney, her iki ürüne hangi konum bilgisinin ulaştığını karşılaştırır. VT’nin kendi dublaj nesnesini Atmos’un işlediği koşulu “VT + Atmos” olarak kaydet. Ev sineması kolunda alıcının giriş biçimini ve gerçek hoparlör yerleşimini doğrula. [Windows nesne yolu](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound) · [Dolby ev sineması](https://professional.dolby.com/tv/home/dolby-atmos)
3. **Ses yüksekliği avantajını kaldır.** İşlenmiş kayıtları aynı noktadan al. Sağ ve sola ortak kazanç uygula ki yönü taşıyan kulaklar arası fark korunsun. Mevcut kısa ABX aracı RMS eşler. Uzun programlarda entegre yüksekliği (LUFS) ve gerçek tepeyi (dBTP) ayrıca kaydet. Önerilen karşılaştırma toleransı 0,2 LU. Düzey eşleme kazancını, önceki/sonraki değerleri ve kullanılan ölçeri yaz. Dinleme sırasında kayda ikinci kez uzamsal işlem uygulama. [ABX hazırlığı](../.agents/prepare_abx.py) · [ITU-R BS.1770](https://www.itu.int/rec/R-REC-BS.1770/en)
4. **Dört soruyu ayrı puanla.** Kör, rastgele ABX’te “X, A mı B mi?” sorulur. Ayrı turda tercih ve nedeni sorulur. Yön bulmada bilinen kaynak koordinatına göre hata, diyalogda doğru tekrarlanan kelime oranı ölçülür. Örnek tasarım olarak koşul çifti başına 16 dengeli ve rastgele tur kullan. Kişi, tur ve doğru yanıt sayısını yayımla. Bir kişinin ayırt edebilmesi genel üstünlük kararı verdirmez.
5. **Gecikmeyi zaman hizalamasından önce ölç.** Kablolu/USB için aynı zaman tabanında elektriksel geri dönüş, Bluetooth veya hoparlör için uygun harici akustik ölçüm kullan. Kaynak işaretinden çıkışa p50/p95/p99, kesinti sayısı ve rota değişiminde toparlanma süresini ver. Kablolu, HDMI, Bluetooth Classic A2DP ve HFP satırlarını ayır. Fiziksel donanım yoksa ilgili hücreyi “ölçülmedi” bırak. [Windows Bluetooth profilleri](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio)

### Sonraki ajan için başlangıç kaydı

Depo kökünde aşağıdaki komutlar bu rapordaki sayısal kontrolleri tekrarlar. Benchmark tek makinenin yüküne duyarlıdır. Aygıt sorguları o anki kurulumu okur. Yeni bir sayı eklerken kaynak commit’ini, Windows yapısını, giriş kanallarını ve maskeyi, fiziksel çıkışı, etkin uzamsal biçimi, Clean/RAW durumunu, ölçüm noktasını ve tekrar sayısını yaz. Donanım kimliklerini paylaşmak gerekmez.

```powershell
cargo build --locked --release -p volume-tools-router
./.agents/spatial-audit.ps1
cargo test --locked -p volume-tools-router --lib clean_
cargo test --locked -p volume-tools-router --lib -- --test-threads=2
./target/release/volume-tools-router.exe --self-test
./target/release/volume-tools-router.exe --probe
./target/release/volume-tools-router.exe --spatial-probe
./target/release/volume-tools-router.exe --benchmark
python -B .agents/blind_abx.py --self-test
```

**Sağlayıcı kimliğini tekrar doğrulamak için** `--probe` çıktısındaki fiziksel ucu Windows’un ses çıkışı arayüzleriyle eşleştir. Bu arayüzün kimliğiyle `GetForDeviceId` çağır, dönen `ActiveSpatialAudioFormat` değerini `DolbyAtmosForHeadphones` ile karşılaştır. Çıkış değiştiğinde eşlemeyi yenile. [Aygıt sorgusu](https://learn.microsoft.com/en-us/uwp/api/windows.media.audio.spatialaudiodeviceconfiguration.getfordeviceid?view=winrt-28000) · [Dolby biçim kimliği](https://learn.microsoft.com/en-us/uwp/api/windows.media.audio.spatialaudioformatsubtype.dolbyatmosforheadphones?view=winrt-28000)

**Ekli belgeleri güncellerken.** `VolumeTools_vs_DolbyAtmos_Tam_Rapor.md` içindeki 1.0.5 ölçümleri ve 1.3.3 puanları tarihsel. `eksikler_dolby_atmos.txt` içindeki yükseklik talebinin bir bölümü bugün kodda var, fiziksel üst hoparlör doğrulaması açık. `onarim-raporu-1.3.14.md` içindeki doğrusal kazanç açıklamasına güncel sürüm için Clean/RAW ayrımı eklenmeli. `Altın Oran.md` içindeki seviye hedefleri deney önerisi olarak kullanılabilir. Eklerdeki iş emirlerini güncel ürün özelliği veya doğrulanmış kusur saymak yerine ilgili kod yolunda yeniden sınamak gerekir. [1.3.14 onarım kaydı](onarim-raporu-1.3.14.md) · [1.3.23 değişiklikleri](dolby-atmos-karsilastirma-1.3.23.md) · [1.3.24 günlüğü](journal.md)
