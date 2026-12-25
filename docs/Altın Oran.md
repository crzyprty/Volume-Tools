# Altın Oran | Volume Tools’ta temiz ses yükseltme ve patlama teşhisi

<a id="baslangic"></a>

**Windows x64 · Volume Tools / VTOS · Kullanım, DSP tasarımı ve yapay zekâ için uygulama rehberi**  
**Belge sürümü 1.0 · Yerel inceleme kapsamı 11 Markdown, 1 PDF, 10 PDF sayfası · En yeni belgelenen uygulama sürümü 1.3.10**

> **Kısa cevap**  
> Sessiz bir kaydı güçlendirmek için önce sesin gerçekten geçtiği yolu doğrula. Ton, kanal karışımı ve dublaj sonrasında ne kadar tepe payı kaldığını ölç. Artışın yalnızca bu paya sığan kısmını uygula. Pay negatifse gereken miktarı kıs. Konuşma hâlâ zayıfsa konuşmayla arka plan arasındaki farkı düzelt. Başlangıçta tek bir “tak” duyuyorsan ilk bakacağın yer geçiş ve tampon yönetimidir.

Bu rehberde **altın oran**, sesin yeterince duyulur olduğu ve bundan sonraki yükseltmenin anlaşılabilirliği, doğallığı veya kararlılığı bozacağı ya da ayrılan tepe payını tüketeceği noktadan bir adım önceki ayardır. Kayda, cihaza ve işleme sırasına göre değişir. Matematiksel φ sayısını, sabit bir sürgü yüzdesini veya her içeriğe aynı EQ eğrisini kullanmak için teknik bir gerekçe yok.

**Buradaki en önemli proje bulgusu** 1.0.5 sürümündeki bir deneyde kazanç nötrken bile sekiz kanalın stereoya toplanmasının **+8,73 dBFS** üretebilmesidir. Başka bir deneyde Amp açık ve kazanç %600 iken, giriş tepesi 0,10’dan 0,04’e düştüğünde taşan örnek sayısı 61.200’den sıfıra inmiş. Bu iki örnekte temiz çıkışı belirleyen unsurlar kanal karışımı ve giriş seviyesidir. [D08, s. 4 ve 9](#d08)

## Hızlı başlangıç

**Bu sayfadaki ayarların statüsü**  
0 dB başlangıç kazancı, +1 dB deneme adımı ve −2 dBTP çıkış hedefi bu rehberin önerileridir. Bunlar 1.3.10 için doğrulanmış fabrika ayarları değildir. Belgelerdeki son test makinesinde sanal sürücü Kod 52 ile engellenmişti. Senin cihazındaki durum ayrıca kontrol edilmeli.

### Hemen kullanmak için

1. **Ani veya rahatsız edici bir ses olduysa oynatmayı durdur.** Donanım sesini iyice kıs. Sorunu bulmak uğruna kulaklık takılıyken aynı patlamayı tekrar üretme. Yüksek kazanç ve çok kanallı taşma denemelerini yalnızca bellekte, fiziksel çıkışa bağlamadan yap.
2. **Bir başlangıç profili kur.** Uygulama kazancı 0 dB yani 1×, EQ düz, ana 3D kapalı, Amp ton işlemesi kapalı, Dub kapalı, yapay zekâ restorasyonu kapalı. Varsa çıkış korumasını açık tut. Uygulamadaki birim kazanç, Windows’u veya amfiyi %100’e açmak anlamına gelmez.
3. **Amp panelinde rotayı kontrol et.** Kod 52, eksik sanal çıkış veya yanlış uç nokta görünüyorsa yükseltmeyi bırak. Bu durumda tanılama testinin başarılı olması, dinlediğin sesin işlendiğini kanıtlamaz.
4. **Aynı içerikten üç bölüm seç.** Biri kısık konuşma, biri bas veya vurmalı geçiş, biri de en yoğun bölüm olsun. Normal akışta karşılaşabileceğin bildirim ve kaynak değişimini de hesaba kat. Mümkünse dosyanın tamamını çevrimdışı ölç.
5. **Başlangıç hedefi olarak son çıkışta −2 dBTP seç.** Bu rehberin önerdiği dijital deneme sınırıdır. Gerçek tepe ölçerin yoksa değeri ölçülmüş gibi yazma. Seviyeyi yükseltmek için yalnız renklere veya Windows yüzdesine bakma.
6. **Önce +1 dB’lik tek adımı hesapla.** Ölçülen pay elveriyorsa alçak dinleme seviyesinde dene. Daha net duyuluyorsa ve yüksek bölüm hâlâ temizse yeniden değerlendir. Limiter her hecede belirgin çalışmaya başlıyorsa, bas geldiğinde konuşma çöküyorsa veya tizlik yoruyorsa son iyi ayara dön.
7. **Profili cihaza bağla.** Kulaklık, dizüstü, USB DAC ve HDMI için kazanç, kanal düzeni ve efekt durumunu ayrı sakla. Yeni aygıt ilk açıldığında önceki yüksek kazancı devralmasın.

> **İşitme için ayrı kural**  
> Dijital tepe tavanı kulaktaki ses basıncını sınırlamaz. Kalıcı çınlama, boğuk duyma veya ağrı olursa testi bırak ve işitme sağlığı uzmanına başvur. Dünya Sağlık Örgütü, ses düzeyi yükseldikçe önerilen maruz kalma süresinin hızla düştüğünü ve çok yüksek tek bir sesin de zarar verebileceğini açıklıyor. [DSÖ’nün güvenli dinleme rehberi](https://www.who.int/news-room/questions-and-answers/item/deafness-and-hearing-loss-safe-listening)

### Belirtiye göre doğrudan ilgili bölüme git

| Duyduğun veya yapmak istediğin şey | İlk adım | Ayrıntı |
|---|---|---|
| Sadece bas vurduğunda ses çatlıyor | Kazanç öncesi ve sonrası tepeyi ayır | [Teşhis](#b03) · [Bas ve EQ](#b07) |
| Sürgüyü oynatınca, açılışta ya da durdururken tıklıyor | Son eski kare ile ilk yeni kareyi karşılaştır | [Geçişler](#b10) |
| Filmde konuşma az, patlama çok yüksek | Merkez kanal gerçekten dolu mu bak | [Profiller](#b09) · [Dublaj](#b12) |
| %100’de bile bozuluyor | Stereoya toplama ve çift çıkış ara | [Kanal hesabı](#b06) |
| Yükseliyor, sonra kendi kendine düşüyor | Limiter azaltımı, Duck ve Windows seviyelerini aynı zaman ekseninde izle | [Dinamik işlem](#b08) |
| 3D, EQ veya Amp açılıyor ama hiçbir şey değişmiyor | Uygulama, sanal giriş ve fiziksel çıkış kimliklerini doğrula | [Sinyal yolu](#b02) |
| Belirli aralıklarla kesiliyor, oyun açınca artıyor | Kuyruk eğimini ve zaman aşımını ölç | [Gerçek zaman](#b11) |
| En yüksek temiz kazancı hesaplamak istiyorum | Karışım sonrası tepeyi bul | [Hesap ve kod](#b05) |
| Bir yapay zekâya bu projeyi düzelttireceğim | Kanıt düzeyini ve kapsamı ver | [İş emri](#b17) |

### Hiç ölçüm yapmadıysan önce bu örneği oku

Bir dizinin konuşmalarını duymak için sesi açıyorsun. Bir kapı çarpınca irkiliyorsun. Şu üç durumu ayır.

- **Kapı sesi yüksek ama temizse** kayıt geniş bir ses aralığına sahip olabilir. Önce konuşma kanalını ve gece profilini dene. Bütün filmi yükseltmek kapıyı da aynı oranda yükseltir.
- **Kapı sesi yırtılıyorsa** önce yükseltmeyi geri al. Aynı sahne uygulama efektleri kapalı ve düşük dinleme düzeyinde de bozuksa kaynak ile donanımı ayrı incele.
- **Kapı çalmadan, yalnız duraklatınca tık geliyorsa** açma ve kapama geçişini incele. Olayı filmin en yüksek yerinde aramak vakit kaybettirir.

Ekranda örneğin gerçek tepe −8 dBTP görünüyorsa ve rutin olarak −3 dBTP’yi aşmamayı seçtiysen arada 5 dB vardır. +2 dB istiyorsan 5 dB’nin hepsini kullanman gerekmez. Ölçer yalnızca “%” gösteriyorsa bu çıkarmayı yapamazsın. Düz profil ve düşük dinleme seviyesiyle başla.

### Sayfayı okurken işine yarayacak küçük sözlük

| Terim | Günlük karşılığı |
|---|---|
| Kazanç, gain | Sinyalin genliğini değiştiren çarpan |
| Tepe, peak | İncelenen bölümdeki en yüksek mutlak değer |
| Pay, headroom | Seçili sınıra ulaşmadan önce kalan alan |
| Kırpılma, clipping | Bir aşamanın taşıyamadığı tepelerin kesilmesi |
| Gerçek tepe, true peak | Örnek noktalarının arasını da hesaba katan tepe tahmini |
| EQ, ekolayzır | Bas, orta veya tiz gibi bölgeleri ayrı değiştiren filtreler |
| Kompresör | Güçlü ve zayıf kısımlar arasındaki farkı yöneten işlem |
| Limiter, sınırlayıcı | Özellikle en yüksek tepeler için kazancı azaltan işlem |
| Bypass | Seçili işlemi atlayarak karşılaştırma yapma |
| Rota, uç nokta | Sesin geçtiği bağlantı ve Windows’un ses gönderip aldığı aygıt |
| Tampon, FIFO | Sesi düzenli verebilmek için sırayla bekleyen kısa veri parçaları |
| Downmix | Örneğin sekiz kanalı iki çıkışta birleştirme |
| HRTF | Baş ve kulakların farklı yönlerden gelen sesi nasıl değiştirdiğini temsil eden filtre |
| SRC | Bir örnekleme hızındaki sesi başka bir örnekleme hızına dönüştürme |
| VAD, ASR, TTS | Konuşma varlığını saptama, konuşmayı yazıya çevirme ve yazıyı seslendirme |
| p95, p99 | Ölçümlerin yaklaşık %95’inin veya %99’unun altında kaldığı değerler |
| ABX | X’in A mı B mi olduğunu bilmeden ses farkını seçme testi |

Teknik kısımları ilk okumada atlayabilirsin. Doğrudan [başlangıç profillerini](#b09) kullan veya [yapay zekâya verilecek metne](#b17) geç.

### İçindekiler

| Temel | Uygulama | Doğrulama |
|---|---|---|
| [01 · Belgelerin söylediği](#b01) | [07 · EQ, bas ve ses rengi](#b07) | [13 · Stereo, 3D ve Atmos](#b13) |
| [02 · Gerçek ses yolu](#b02) | [08 · Dinamikler ve limiter](#b08) | [14 · Restorasyon ve yapay zekâ](#b14) |
| [03 · Patlama teşhisi](#b03) | [09 · Dinleme profilleri](#b09) | [15 · Ölçüm ve dinleme](#b15) |
| [04 · Desibel ve sürgü](#b04) | [10 · Tıkırtısız geçiş](#b10) | [16 · Testler ve teslim ölçütleri](#b16) |
| [05 · Kazanç bütçesi](#b05) | [11 · Rust, tampon ve zaman](#b11) | [17 · Yapay zekâ iş emri](#b17) |
| [06 · Kanal karışımı](#b06) | [12 · Diyalog ve dublaj](#b12) | [18 · Kaynak ve hesap dizini](#b18) |

<a id="b01"></a>

## 01 · Hangi bilgiye ne kadar güvenebiliriz?

Klasör, zaman içinde değişmiş bir Windows ses uygulamasının raporlarını, hatalarını, deneylerini ve ürün fikirlerini bir araya getiriyor. Bir fikrin birkaç dosyada tekrarlanması aynı sonucun bağımsız deneylerle doğrulandığını göstermez. Özellikle uzun karşılaştırma raporu, 1.0.5 PDF’sindeki verileri yeniden kullanıyor.

Bu rehberi okuyan insan ve yapay zekâ şu ayrımı korumalı.

| İşaret | Anlamı | Örnek |
|---|---|---|
| **KAYIT** | Yerel belgede sürüm ve koşullarıyla bildirilmiş gözlem | 1.3.10’da bir makinede 48 kHz, stereo ve 128 dinamik yuva raporlanması |
| **HESAP** | Verilen sayılardan veya formülden bu rehber için yeniden türetilmiş değer | 0,8 × 3,4142 ≈ 2,7314 |
| **ÖNERİ** | Mühendislik başlangıcı, deney profili veya kabul kuralı | −2 dBTP deneme tavanı, 20 ms kazanç rampası |
| **AÇIK** | Güncel kod, donanım, insan dinlemesi ya da yeni kayıt gerektiren konu | Belirli bir kulaklıktaki tek patlamanın gerçek nedeni |

**İnceleme sınırı.** Bu çalışma klasördeki 12 belgenin incelemesine, teknik başvuru kaynaklarına ve ayrı matematik kontrollerine dayanır. Klasörde uygulamanın çalıştırılabilir Rust deposu, patlama anının ham ses kaydı, o ana ait ayrıntılı telemetri veya kalibre edilmiş fiziksel ölçüm bulunmuyor. Eski bir videodan söz eden rapor videonun kendisini içermiyor. Bu çalışma sırasında uygulama derlenmedi, sistem sesi yakalanmadı, sürücü kurulmadı, yüksek ses çalınmadı. Bundan sonraki uygulama bölümleri aksi belirtilmedikçe **öneri** niteliğindedir.

### 1.1 · Sürüm çizgisi

| Dönem | Dosyalardan çıkan bilgi | Rehberdeki kullanımı |
|---|---|---|
| 1.0.3–1.0.5 | Eski dublaj süreleri, 1.0.4 Amp bas taşması, 1.0.5 ton düzeltmesi, %600 ve 7.1→2 stres testleri | Sayısal karşı örnekler ve gerileme testleri. [D08](#d08) |
| 1.3.3 | Eski sürgü eşlemesi, korumasız ve korumalı uygulama çıkışı, 0,83 örnek tavanı, 1 ms ileri bakış bildirilmiş | Güncel kodda tekrar aranacak davranışlar. [D11, 206–250](#d11) |
| 1.3.8 | Projenin kendi sanal çıkışına yönelme, dosya oynatma ve üçüncü taraf kablo düğmelerinin kaldırılması, ilk uzamsal hatalar | Eski menü kılavuzlarını doğrudan kullanma. [D06, 88–105](#d06) |
| 1.3.9 | #2–#9 için düzeltme kayıtları, uzamsal deneylerde 11/11, yeni sürücü adayı | Önceki pan, yükseklik ve gecikme hatalarını gerileme testi olarak koru. [D05, 46–61](#d05) |
| 1.3.10 | Dinleme profili, tek dublaj nesnesi, kanal maskeleri, 3D/EQ/Amp ölçümü, dublaj dil ve kanal sorunları | Bu klasördeki en yakın uygulama tabanı. [D02](#d02) · [D05](#d05) |
| 23–24 Aralık 2026 | Geniş karşılaştırma, çalışma günlüğü ve Rust ana kılavuzu | Mimari kararların ve açık sınırların kaynağı. [D03](#d03) · [D06](#d06) · [D09](#d09) |
| v3.0 metni ve VTOS vizyonu | +50 dB, otomatik restorasyon, 200 nesne, GPU arayüzü ve geniş ürün planı | Tasarım fikirleri ile örnek kodun davranışını ayrı değerlendir. [D10](#d10) · [D12](#d12) |

### 1.2 · En son kayıtta gerçekten ne var?

- Günlük, `v1.3.10` etiketini `2a4c8ac` kaynağına bağlıyor. Ayrı teknik rapor `9537b5a` ağacını inceliyor. Son komut satırında `56bdfe548808+local` geçiyor. Bunları aynı çalışma ağacı diye birleştirme.
- Günlükte ilgili tam Rust koşusu için 449 başarılı, 57 atlanan ve 0 başarısız test yazıyor. Ayrı uzamsal denetim 11/11, tarayıcı sayfaları 6/6. Bu sayıları toplama, aynı işlevler birden fazla grupta sınanmış olabilir.
- Daha sonra bir rapor çalışmasında `cargo` bulunamadığı için komut 1 ile durmuş. Komut günlüğünde başka bir yerel çalışmanın çıkış kodu 0. Her ikisi de doğru olabilir. Tek başına çıkış kodu, hangi testlerin koştuğunu ve sesin nasıl duyulduğunu açıklamaz. [D01, 30–35](#d01) · [D06, 5–38](#d06)
- **#1 açık.** Belgelenen makinede eski sürücü Kod 52 veriyor. 1.3.10’un fiziksel sistem sesi yolunda her efektin kulaklığa temiz ulaştığı gösterilememiş.
- **#10 ve #11 açık.** Çok kanalda dublaj beklenmeyen hoparlörlere yayılabiliyor. Özgün konuşmayı seçici azaltma 5.1 girişten çok kanallı çıkışta atlanabiliyor.
- **#12–#14 açık.** Dil kataloğu, test ile canlı kullanım arasındaki yön seçimi ve Duck/Speed açıklamaları ayrışıyor. Bir dublajın başlamaması veya iki sesin üst üste kalması kazanç arızası sanılabilir. [D05, 5–37](#d05)

### 1.3 · Çelişki gördüğünde izleyeceğin sıra

Önce iddiayı tek cümleye indir. “Amp açıkken ses güvenli” yerine “şu sürümde, şu girişte, şu kanalda, son PCM dönüştürücüsünden sonra ölçülen en yüksek dBTP şu değeri aşmıyor” yaz. Sonra test edilen işlevi, dalı ve donanımı eşleştir. Aynı sürümün tekrarlanabilir ölçümü eski yorumdan daha değerlidir. Yeni tarihli bir taslak, ölçümü tek başına geçersiz kılamaz.

İki rapor uyuşmuyorsa sayıları ortalamak yerine koşulları yan yana yaz. Örneğin iki ayrı 1.3.10 denemesinde 60.480 ve 60.960 kare var. Bunların biri yanlış olmak zorunda değil. Ölçüm süresi ve giriş kesiti farklı olabilir. Kesin nedeni kayıttan çıkaramıyorsan **bilinmiyor** yaz.

<a id="b02"></a>

## 02 · Sıfırdan ses yolu kurmak

### 2.1 · Bir örnekten hoparlöre

Mikrofon veya bir dosya saniyede belirli sayıda değer üretir. Bir kanalın belirli andaki değerine **örnek**, bütün kanalların aynı andaki değerlerine **kare** denir. 48.000 Hz stereoda bir saniye 48.000 kare ve 96.000 ayrı örnektir. On milisaniye ise 480 kare, yani kanal başına 480 ve toplam 960 tekil örnektir. Birim karışırsa tampon yanlış hızda dolar, ses birkaç saniyede bir sekebilir.

**PCM**, bu sayısal değerlerin düzenidir. **DSP**, bunlara yapılan matematik işlemleridir. **DAC**, sayısal veriyi analog işarete dönüştürür. Fiziksel amfi, sürücü birimi, kulaklık hassasiyeti ve oda en son duyduğun sesi etkiler. Bir dosyanın dijital tepesinden kulaktaki ses basıncını tek başına çıkaramazsın.

Önerilen PCM yolu aşağıdaki gibidir. Her köşeli etiket ayrı ölçüm noktasıdır. Bunlar kodda hâlihazırda var kabul edilmemeli.

```text
Kaynak uygulama → doğrulanmış sanal giriş veya uygulamanın yönettiği PCM
  [M0] Biçim, kanal maskesi, zaman, ham seviye
      → PCM çözme ve geçerlilik denetimi
      → gerekiyorsa örnekleme hızı dönüşümü
  [M1] Temel referans
      → isteğe bağlı temizlik, EQ, ton, dinamikler
  [M2] Ton sonrası
      → kanal eşleme, downmix veya bir uzamsal işleyici
  [M3] Yerleşim sonrası
      → özgün ses azaltımı + aynı zaman çizgisindeki dublaj
  [M4] Son birleşik sinyal, kullanıcı kazancından önce
      → kullanıcının tek kazanç aşaması
  [M5] Koruma öncesi
      → kanalları birlikte kontrol eden sınırlayıcı
  [M6] Koruma sonrası
      → son biçim ve gerekirse nicemleme
  [M7] Uygulamanın teslim ettiği yeniden okunmuş PCM
      → Windows karışımı, aygıt işlemesi, DAC, amfi, hoparlör veya kulaklık
  [M8] Bağımsız elektriksel veya akustik ölçüm
```

Diyalog filtresi gerçek merkez kanala ihtiyaç duyuyorsa onu kanal karışımından **önce** çalıştır. Dublajı ayrı Windows nesnesi olarak veriyorsan nesne aynı M4’e hiç girmeyebilir. Bu durumda ikinci dalı ayrıca çiz. Son ortak nokta uygulama dışındaysa yalnız uygulamanın PCM kolu için tavan sözü ver.

### 2.2 · Loopback neden kafa karıştırıyor?

WASAPI geri yakalama, oynatma uç noktasındaki akıştan bir kopya elde etmeyi sağlar. Kopyayı filtreleyip aynı yere geri çalmak özgün sesi kendiliğinden susturmaz. İki ses birlikte çalabilir. Çıkış tekrar girişte yakalanırsa geri besleme de oluşabilir. [Microsoft’un loopback açıklaması](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording)

| Yol | Ne olur? | Nasıl doğrulanır? |
|---|---|---|
| Uygulama kendi PCM’ini işler | O uygulamanın içeriği üzerinde denetim vardır | Aynı dosya, aynı kare aralığı, tek işlenmiş çıkış |
| Sistem sesinden ölçüm kopyası | Ölçüm alınır, orijinal oynatma sürer | Tanılama kapanınca dinlenen çıkış ve sistem ayarı değişmez |
| Sanal giriş → router → fiziksel çıkış | Sistem etkisi için hedeflenen yol | Kaynak gerçekten sanala gidiyor, router farklı fiziksel uç noktaya tek kopya veriyor |
| Belirli işlemi yakalama | Seçilen akış kopyalanır | Asıl sesin ayrıca duyulup duyulmadığı ve kendi TTS sesinin geri dönmediği sınanır |
| Windows nesne sesi | Uygulama kendi nesnesini platforma gönderir | Nesne sayısı, ilk kabul edilen kare, varsa PCM’e dönüş ve gerçek son karışım ayrı izlenir |

**Çift ses için sayısal ipucu.** Aynı sinyal eşit düzeyde ve tam aynı anda iki kere çalarsa genliği ikiye çıkar, artış +6,02 dB olur. İkinci kopya 1 ms gecikirse ideal eşit genlikte 500, 1.500, 2.500 Hz gibi sıklıklarda boşluklar oluşur. Formül `f = (2k+1)/(2τ)`, burada `τ` saniye cinsinden gecikmedir. Kullanıcı bunu “ses kovadan geliyor”, “ince metalik oldu” ya da “vokal kayboldu” diye anlatabilir. Böyle bir durumda tiz eklemek sorunun nedenini gizler.

### 2.3 · Klasördeki sürücü gerçeği

Eski `2.0.0.1` aygıtı için test imzası ve Kod 52 kaydı var. Microsoft bu kodu gerekli sürücünün sayısal imzasının Windows tarafından doğrulanamamasıyla ilişkilendiriyor. Yeni `2.0.1.0` adayı WDK paket denetimlerinden geçmiş, imzasız kalmış ve belgelenen dağıtımla yüklenmemiş. EXE’nin sürümü, dosya özeti, uygulamanın yayıncı imzası ve çekirdek sürücüsünün kabulü dört ayrı kontroldür. [D07, 5–21](#d07) · [D06, 40–66](#d06) · [Microsoft Kod 52](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-unsigned-driver)

**Bu durumla karşılaşırsan** uygulamanın desteklediği normal dinleme yoluna dön. İşleme etiketini “etkin” olarak gösterme. DSP çalışmalarını bellekte yürüt. İmzalı paketle temiz kurulum ve gerçek cihaz doğrulaması yapılana kadar sistem geneli için onay verme. Başlangıç güvenliğini, sürücü doğrulamasını veya cihazın kendi korumasını kapatma.

Kod tarafında bir aygıtı sadece görünen adında `SysVAD` geçtiği için seçme. #2 düzeltmesinin koruduğu donanım, hizmet ve sağlayıcı kimliğini doğrula. Çıkış kaybolunca başka bir kişinin kullandığı aygıta veya dahili hoparlöre yüksek seviyede otomatik geçme.

### 2.4 · Kullanıcı arayüzünden kanıt toplama

1. Sürümü ve seçilen uygulama çıkışını not al. Windows karıştırıcısında uygulamaya özel aygıt seçimi varsa genel varsayılandan farklı olabilir.
2. Amp panelinde sanal aygıtın durumunu ve gerçekten açık fiziksel çıkışı kaydet. Aynı isimli iki aygıtı ayırmak için oturum içinde sabit tutulan anonim bir kimlik kullan.
3. `3D Custom Studio → Check effects` ile yapılmış bir denemenin neyi kapsadığını oku. Bu özellik iki saniyeye kadar yakalanan kopyayı ayrı kuyrukta, sabit tanılama ayarlarıyla nötr ve işlenmiş olarak sınar. Sessizlik ve eksik çıktı geçerli sonuç vermez.
4. Gerçek zamanlı üretim yolunda aynı ayar neslinin ses bloklarına ulaşıp ulaşmadığını denetle. Ana 3D anahtarını kapatıp aç. Yalnızca oda, hareket ve profil seçimlerinin kapanması gerçek bypass sağlamayabilir.
5. Düşük seviyeli denetimli karşılaştırmada bir kez tek bir bandı azalt. Aygıt çıkışının uygun ölçüm noktasında değişiklik yoksa yeni artış denemek yerine rotaya dön. Test bitince ayarı geri al.

**KAYIT [D02, 27–33](#d02) ve [D05, 32–37](#d05)**

| Ayrı deneme | Kare | 3D bağıl fark | EQ bağıl fark | Korumalı Amp bağıl fark |
|---|---:|---:|---:|---:|
| Deney dosyası | 60.480 | 0,9227 | 0,7234 | 0,5625 |
| Hata incelemesi | 60.960 | 0,9229 | 0,7234 | 0,5625 |

Kullanılan sayı `RMS(y−x) / RMS(x)`. Referans `x`, işlenmiş sinyal `y`. Aynı uzunluk ve hizalama şarttır. Referans sessizse oran tanımsızdır. Örneğin `y = 1,5625x` olduğunda oran 0,5625 çıkar. `y = 0,4375x` için de aynı oranı bulursun. İlk durumda ses yükselir, ikinci durumda kısılır. Bu sayıdan “%56,25 daha kaliteli” sonucu çıkmaz. Hatta aynı genlikte işaret ters çevrilse `y = −x` olur ve oran 2’ye çıkar. Duyulan sesin tek başına daha yüksek olduğunu bile bu ölçüyle ispatlayamazsın.

<a id="b03"></a>

## 03 · “Ses patlıyor” şikâyetini ölçülebilir bir olaya çevir

**İlk soru ne zaman olduğu.** Belirti her seferinde aynı film karesinde mi, sürgü değiştiğinde mi, ilk sözcükte mi, birkaç dakika çaldıktan sonra mı? Zaman bilgisi çoğu kez bir EQ grafiğinden daha yararlı olur.

### 3.1 · Belirti, ayırıcı deney ve olası çözüm

| Belirti | En hızlı ayırıcı deney | Aranacak kanıt | İlk düzeltme |
|---|---|---|---|
| Her yüksek hecede sert, kumlu ses | Aynı bölümü çevrimdışı 6 dB daha az girişle işle | İlk sınır aşımı M0–M7 arasında nerede başlıyor? | İlk bozan aşamadan önce pay aç |
| Çok kısık çalarken de hep aynı anda çatırdıyor | İşlenmemiş kaynağı ikinci bir güvenilir oynatma yolunda karşılaştır | Kaynağın kendisinde düzleşmiş tepe, bozuk paket veya kurgu kesimi | Daha iyi kaynak seç, sınırlı onarımı ayrı kopyada değerlendir |
| Yalnız başlat, durdur veya ara geçişinde tek tık | Geçişte art arda gelen son ve ilk örnekleri tut | Seviye sıçraması, DC farkı, sıfırlanmış filtre, eski kare | Kısa rampa ve doğru başlatma sırası |
| Sürgü hareketinde art arda çıtırtı | Sabit ton yerine hesaplanan kazanç dizisini incele | Blok sınırında basamaklar, aynı tuşa iki olay | Kare bazlı yumuşatma ve olay tekilleştirme |
| Yoğun sahnede basla birlikte vokal azalıyor | Anlık limiter azaltımı ve düşük bant enerjisini karşılaştır | Her bas vuruşuyla eşleşen uzun azaltım | Bas artışını ve toplam kazancı azalt, gerekirse ayrı dinamik bant dene |
| Ses bir kez yükselip yavaşça geri çekiliyor | Koruma, Duck, Windows oturumu ve aygıtı aynı anda izle | Hangi seviye önce değişti? | Yalnız etkisi gözlenen katmanı düzelt |
| 3D açıldığında merkez zayıflıyor | Ana 3D kapalı karşılaştır, mono toplamı, sol ve sağı ayrı incele | Faz tersliği, çift HRTF, ikinci yol veya aşırı Side | Bir uzamsal yol, doğal genişlik, seviye eşleme |
| TTS ilk harfi patlatıyor | TTS ham başlangıcını ve karışıma giriş karesini karşılaştır | Başta DC, kırpılmış ünsüz, geç Duck veya iki kopya | Zamanla, kısa giriş uygulayıp sözcüğü kesmediğini ölç |
| Her birkaç dakikada bir kısa boşluk | FIFO doluluğunu ve kare numarasını çiz | Düzenli eğim, ardından taşma veya boşalma | Saat sapmasını ölç ve dönüşüm oranını kontrollü düzelt |
| Fareyi sürüklerken veya oyun açınca takılıyor | UI gizli ve görünür durumda aynı yükü çalıştır | Gecikmiş işçi, kilit, bellek tahsisi, GPU beklemesi | Kritik yolu ayır, en yavaş blokları incele |
| Bluetooth mikrofonu açılınca telefon gibi oluyor | Aynı kulaklıkta mikrofon açık ve kapalı biçimi karşılaştır | Bluetooth Classic profil ve kanal değişimi | Uygunsa ayrı mikrofon, çıkış rolü ve yeniden açma denetimi |
| Yalnız fiziksel hoparlörde bas zırlıyor | Düşük seviyede, M7 temizken farklı çıkışla karşılaştır | Kasa rezonansı, mekanik sınır, cihaz işlemesi veya analog kat | Sesi azalt, bası kısmayı dene, zorlamayı durdur |
| Uygulama kapanınca da USB açılışında tak sesi var | Uygulama oturumu yokken olayı ve uç nokta durumunu eşleştir | Güç yönetimi, sürücü, fiziksel bağlantı veya analog açılış | Donanım yolunu ayrı değerlendir, yazılımın erişemediği aşamayı belirt |

### 3.2 · İlk hatalı noktayı bulma algoritması

```text
Olay zamanını ve kaynak kare aralığını işaretle.
Aynı olayı karşılaştırmak için her aşamanın gecikmesini hesaba kat.
Eğer kaynakta bozulma varsa önce kaynağa dön.
Eğer sessiz veya eksik veri geldiyse kazanç hesabını durdur.
Her noktada sonluluk, süreklilik, örnek tepesi ve varsa gerçek tepeyi ölç.
İlk beklenmedik değişikliği bul ve yalnız o aşamayı etkisizleştir.
Aynı girişle yeniden işle, önceki ve sonraki durumu karşılaştır.
Bir belirti düzelip diğeri kaldıysa iki ayrı hata kaydı aç.
Dijital zincir temiz görünüyorsa çıkıştan sonraki katmanları ayrı araştır.
```

**İki ayrı işaret tut.** `first_over_range`, kayan noktalı sinyalin ilk kez `abs(x) > 1` koşulunu sağladığı yeri gösterir. `first_irreversible_change`, ilk kesilme, doygunluk, veri kaybı veya beklenmeyen biçim dönüşümünün kanıtlandığı yerdir. Birincisi ikincisinden önce gelebilir. Yalnızca 1’i aşma sayacına bakarak fiziksel kırpılma oldu deme.

### 3.3 · Altı örnek teşhis

**A · %100’de oyun patlaması.** Girişte sekiz ayrı kanalın tepesi 0,8. Kullanıcı kazancı 1×. Kanallar aynı yönde toplandığı sahnede sol çıkış 2,73’e yaklaşıyor. M2 temiz, M3 aşırı. Çözümün başlangıcı matris, LFE politikası ve karışım payıdır. Yalnız sürgünün üst sınırını düşürmek bu özel durumu çözmez.

**B · Yeni şarkının ilk anı patlıyor.** Önceki kayıt çok sessiz olduğu için otomatik kazanç yüksek. Araya sessizlik giriyor ve kontrolcü bunu daha fazla yükseltme isteği sanıyor. Yeni kaynak ilk yüksek heceyle geliyor. Sessizlikte artışı dondur. Yeni kaynak neslinde eski pozitif kazancı geçersiz say. İlk gerçek örnek gelmeden korumayı hazır et. Kullanıcıya duyurulan kaynak değişimi ile aynı akıştaki doğal susuşu ayır.

**C · Tepe ölçeri yeşil ama ses pütürlü.** Önceki bir aşama sesi kırpmış, daha sonra ses 12 dB kısılmış olabilir. En son ölçümde tepe −12 dBFS görünürken biçim bozuk kalır. Kaynaktan başlayarak örnekleri ve harmonik artışını karşılaştır. İkinci bir olasılık örnekler arası tepedir. Bağımsız dBTP kontrolü yap.

**D · Cihaz değişince tek patlama.** Bluetooth’tan dahili hoparlöre geçerken tamponda bekleyen kareler yeni düzende yorumlanıyor olabilir. Eski rota nesline ait paketleri reddet. Yeni maskeyi, örnek hızını ve ilk geçerli zaman damgasını bekle. Yeni akışı düşük seviyeden aç. Mekanik açılış sesi uygulamanın teslim ettiği PCM’de yoksa bunu ayrı raporla.

**E · Bas gidince ortam tekrar yükseliyor.** Sınırlayıcı bas vuruşlarında örneğin 8 dB azaltıp yavaşça çözülüyor. Konuşma ve zil sesi de aynı kazancı takip ediyor. Sadece bırakma süresini kısaltmak bas dalgasının kendi içinde dalgalanma yaratabilir. Önce giriş kazancını 3 dB azaltarak tekrar ölç. Sonra bas bandının gereksiz yükseltilip yükseltilmediğine bak.

**F · Çeviri gelince konuşma iki katına çıkıyor.** PCM ve nesne yolları üst üste başlamış veya özgün dil yeterince kısılmamış olabilir. Dublaj oturum kimliğini, ilk kabul edilen kareyi ve açık çıkış sayısını kontrol et. Aynı cümle iki kez çalıyorsa Duck derinliğini artırmak yalnızca arka planı gereksiz kısar.

### 3.4 · Olay kaydının asgari içeriği

```text
Olay kimliği / cihaz takma adı / uygulama sürümü / ayar nesli
İçerik kesiti / başlangıç karesi / örnek hızı / giriş ve çıkış maskesi
Belirti / tetikleyici / kaç denemenin kaçında tekrarlandı
M0–M7 tepe ve taşma durumu / GR / Duck / oturum ve aygıt düzeyi
Underrun, overrun, süreksizlik ve geç model paketi sayaçlarının değişimi
Değiştirilen tek parametre / önceki sonuç / sonraki sonuç
Kanıtlanmış ilk bozulma / alternatif açıklama / henüz ölçülemeyen nokta
```

Kayıt için varsayılan olarak bu sayılar yeterlidir. Ham konuşmayı, çevrilen metni, çevrimiçi hesap anahtarını veya kalıcı cihaz kimliğini kaydetme.

<a id="b04"></a>

## 04 · Desibel, yüzde ve duyulan yükseklik

### 4.1 · Önce birimleri ayır

| Kavram | Sorusu | Örnek |
|---|---|---|
| Doğrusal genlik | Örneği kaçla çarpıyorum? | 0,25 × 2 = 0,50 |
| dB kazanç | İki genliğin oranı nedir? | İki kat genlik ≈ +6,02 dB |
| dBFS örnek tepesi | En büyük sayısal örnek tam ölçeğe ne kadar yakın? | 0,50 → −6,02 dBFS |
| dBTP | Örnekler arasında oluşabilecek tepe ne kadar yüksek? | Örnek tepesi −1,4 dBFS iken ölçer −0,6 dBTP gösterebilir |
| RMS | Seçtiğim zaman aralığındaki etkin genlik ne? | 0,50 tepeli tam periyot sinüsünde yaklaşık 0,354 |
| LUFS | Frekans ağırlığı ve zaman hesaba katılınca program ne kadar yüksek? | Aynı kesitin −22’den −19 LUFS’a çıkması yaklaşık +3 LU fark |
| LU | İki yüksekliğin arasındaki fark ne? | −20 ve −17 LUFS arasında 3 LU |
| LRA | Programın makro düzeydeki yükseklik değişimi nasıl? | Tek bir ani tepenin boyutunu anlatmaz |
| GR | İşlemci o anda kaç dB azalttı? | Bu belgede 4 dB GR, kazancın 4 dB azaltılmasıdır |
| dB SPL | Dinleyicinin konumundaki fiziksel ses basıncı ne? | Uygun kalibrasyon ve fiziksel ölçüm ister |

Örnek tepesinin 0 dBFS olması normalleştirilmiş mutlak genliğin 1 olmasıdır. İçeride kayan nokta 1,4 taşıyabilir. Daha sonra 0,5 ile çarpılırsa 0,7’ye dönebilir. Arada bir katman 1,4’ü 1’e kesmişse aynı işlem sonunda 0,5 kalır. Kaybedilen şekli sonradan basitçe küçülterek geri getiremezsin.

### 4.2 · Dört temel eşitlik

```text
g = 10^(G_dB / 20)
G_dB = 20 × log10(g)                       g > 0
P_dBFS = 20 × log10(max(abs(x)))           normalleştirilmiş PCM
P_yeni = P_eski + G_dB                     sabit doğrusal kazançta
```

Tam sessizlikte logaritma için gerçek sonuç −∞ kabul edilir. Girişin sessiz olduğu doğrulanmışsa ekranda “sessiz” göster. Ölçülmemiş veriye sıfır yazmak, onu tam ölçekle karıştırabilir. Sessizlikle ölçüm yokluğunu da ayır.

| Kazanç | Genlik çarpanı | Tepe başlangıçta −20 dBFS ise |
|---:|---:|---:|
| −12 dB | 0,2512× | −32 dBFS |
| −6 dB | 0,5012× | −26 dBFS |
| −3 dB | 0,7079× | −23 dBFS |
| 0 dB | 1,0000× | −20 dBFS |
| +1 dB | 1,1220× | −19 dBFS |
| +3 dB | 1,4125× | −17 dBFS |
| +6 dB | 1,9953× | −14 dBFS |
| +10 dB | 3,1623× | −10 dBFS |
| +20 dB | 10,0000× | 0 dBFS |
| +30 dB | 31,6228× | +10 dBFS |
| +50 dB | 316,2278× | +30 dBFS |
| +100 dB | 100.000× | +80 dBFS |

Son büyük değerler matematiksel stres örnekleridir. Fiziksel oynatma adımı içermez. Aynı elektriksel yük varsayımıyla tanımlanan güç oranının dB hesabında `10 × log10` kullanılır. Dijital genlik kazancını bir hoparlörün verebileceği watt’a çevirmek için bu tablodan fazlası gerekir.

### 4.3 · Eski Volume Tools sürgüsünü doğru okumak

**KAYIT** [D08, s. 3](#d08) ve [D11, 206–232](#d11). Eski eşlemenin açıklaması aşağıdaki gibidir. `p`, o sürümde ekranda görülen değerdir.

```text
p = 0                     → sessiz
0 < p ≤ 100               → g = p / 100
100 < p ≤ 1000            → ideal G = (p − 100) / 18 dB
eski motora iletilen oran → g = round(100 × 10^(G/20)) / 100
```

| Eski gösterge | İdeal dB | Yuvarlanmış g | −20 dBFS girişle hesaplanan örnek tepesi |
|---:|---:|---:|---:|
| %100 | 0 | 1,00× | −20,000 dBFS |
| %118 | +1,00 | 1,12× | −19,016 dBFS |
| %154 | +3,00 | 1,41× | −17,016 dBFS |
| %200 | +5,56 | 1,90× | −14,425 dBFS |
| %208 | +6,00 | 2,00× | −13,979 dBFS |
| %400 | +16,67 | 6,81× | −3,337 dBFS |
| %600 | +27,78 | 24,48× | +7,776 dBFS |
| %800 | +38,89 | 87,99× | +18,889 dBFS |
| %1000 | +50,00 | 316,23× | +30,000 dBFS |

PDF grafiğinde %200 satırının yaklaşık −14,44 olması ideal dB hesabından gelir. Bu tablodaki −14,425, motora yuvarlanmış 1,90 çarpanını kullanır. Küçük farkı test yazarken hesaba kat. Genel bir uygulamada doğrusal %1000 genlik 10× ve +20 dB eder. Bu eski ürün eşlemesi kendi ölçeğini kullanır.

### 4.4 · 1.3.10’daki kritik ayrım

**KAYIT** [D05, 104–108](#d05). Arayüzün üst noktasında yaklaşık +50 dB ara kazanç bilgisi var. Canlı rotadaki genişletilmiş eğride korumadan önceki hedef +100 dB’ye kadar çıkabiliyor. Son aşama sınırlama uyguluyor. Bu, normal içerikte temiz artış ölçümü sağlamaz.

**HESAP** [D02, 31](#d02). Tanılama girdisi `125/100 = 1,25`. Bildirilen genişletilmiş sonuç `1,5625 = 1,25²`. Bu örnekte +3,8764 dB. Aynı sayıyı 1.3.3 sürgüsüne `p = 125` diye girersen ideal +1,3889 dB, yuvarlanmış oran 1,17 çıkar. **125 sayısının nereden geldiğini bilmeden kazanç dönüştürme.** Tek örnekten yeni eğrinin tüm bölümlerini, eşikleri veya her modda karesinin alındığını çıkarma.

Yapay zekâ gerçek kodu aldığında en az şu dört noktayı bir girişten diğerine takip etmeli.

| İncelenecek yer | Doğrulanacak bilgi |
|---|---|
| `src/main.rs`, belgede 8261–8288 | Görünür yüzde, sınır, yuvarlama ve motora giden ara değer |
| `crates/volume-tools-router/src/lib.rs`, 22–30 | İkinci dönüşümün matematiği ve hangi aralıkta etkin olduğu |
| `crates/volume-tools-router/src/live.rs`, 1434–1441 | Canlı, tanılama ve çevrimdışı yollar arasındaki fark |
| `crates/volume-tools-router/src/master.rs`, 198–210 | Uygulanan kazanç, sınır, rampa, kanal bağı ve nihai çıkış |

Satır aralıkları yerel belgede anılan sürüme aittir. Güncel dosyada isim ve çağrı zinciriyle kontrol et. Kullanıcı arayüzüne `istek dB`, `gerçek çarpan`, `korumanın azalttığı dB` ve `son çıkış tepesi` ayrı alanlar olarak dönsün.

### 4.5 · “RAW” kelimesinin iki anlamı

1. **Uygulama içi doğrudan kazanç modu.** Eski karşılaştırmada `BOOST_OUTPUT_MODE_RAW` koruma zincirinden farklı. 1.3.3 için anlatılan davranışı yeni kurulumda varsayma.
2. **Windows ses işleme modu.** WASAPI üzerinden aygıttan istenen işleme niteliği. Paylaşımlı veya özel erişim de ayrı bir eksendir. Proje kaydında önce olağan paylaşımlı açılış deneniyor, RAW ayrıca istenebiliyor. [D05, 107](#d05) · [Microsoft ses işleme modları](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/audio-signal-processing-modes)

Kayıtta `app_protection`, `wasapi_share_mode`, `raw_requested`, `raw_obtained` ve `spatial_active` ayrı tutulursa “Amp açık ama RAW mı?” sorusu ölçülebilir hâle gelir.

<a id="b05"></a>

## 05 · Altın oran hesabı ve çalıştırılabilir hesaplayıcı

### 5.1 · Son karışımdan sonra ne kadar yer var?

Önce tüm sabit işlemler ve dublaj karışımı tamamlanmış olsun. Kullanıcı kazancını 0 dB’ye getir. Henüz bir limiterın eğip büktüğü çıkıştan boşluk hesabı çıkarma. M4’teki en yüksek gerçek tepeyi ölç.

```text
P = M4’teki en yüksek gerçek tepe, dBTP
C = son çıkış için seçilen tavan, dBTP
R = ayrıca ayrılan işletim payı, dB
U = kullanıcının istediği değişiklik, dB
H = C − R − P
G = min(U, H)
```

**H pozitifse** bu kesitte o kadar yukarı hareket alanı var. **H sıfırsa** artış yok. **H negatifse** sınırı sağlamak için azaltmak gerekiyor. `max(0, H)` ile negatif değeri silersen uygulanması gereken azaltmayı da silmiş olursun.

Bu hesap yalnızca ölçülmüş içeriğin aynı ayarlarla ve sabit doğrusal son kazançla tekrar işlendiği durum için geçerlidir. Kapalı döngü otomatik kazanç, değişen EQ, yeni gelen TTS veya sonradan eklenen bir SRC tepeyi değiştirebilir. Son PCM’i yeniden ölç. Canlı içerikte yarının en yüksek örneğini bugünkü ölçümden bilemezsin.

**ÖNERİ** Denemeye `C = −2 dBTP` ve `R = 1 dB` ile başla. Böylece rutin sabit kazanç planı −3 dBTP’ye kadar çıkar. Son sınırlayıcı için ayrıca 1 dB çalışma alanı kalır. −2 dBTP burada ürün denemesi için seçildi. EBU yayın bağlamının kendi program ve tepe ölçütleri var. [EBU R 128](https://tech.ebu.ch/publications/r128) · [EBU üretim kılavuzu](https://tech.ebu.ch/files/live/sites/tech/files/shared/tech/tech3343v4_0.pdf#page=43)

| M4 ölçümü | İstenen U | H | Hesaplanan G | Tahmini tepe | Karar |
|---:|---:|---:|---:|---:|---|
| −22 dBTP | +4 dB | +19 dB | +4 dB | −18 dBTP | İstenen kadar yeter |
| −12 dBTP | +6 dB | +9 dB | +6 dB | −6 dBTP | 3 dB ek pay kalır |
| −8 dBTP | +9 dB | +5 dB | +5 dB | −3 dBTP | Kalan 4 dB istek karşılanmaz |
| −4,2 dBTP | +3 dB | +1,2 dB | +1,2 dB | −3 dBTP | 1 dB kademede +1 seç |
| −3 dBTP | +3 dB | 0 dB | 0 dB | −3 dBTP | Ton veya diyalog dengesiyle ilerle |
| −0,7 dBTP | +6 dB | −2,3 dB | −2,3 dB | −3 dBTP | 1 dB kademede −3 seç |
| +2 dBTP | +4 dB | −5 dB | −5 dB | −3 dBTP | Daha önce kırpılmış mı ayrıca kontrol et |

**İnce ayrıntı.** Kademeli bir arayüzde sınıra uymak için kullanılabilir değeri aşağı yuvarla. −2,3 dB için −2 dB yetersiz kalır. Eski yüzdeli arayüzde en yakın sayıyı aramak yerine gerçek motor çarpanını hesapla, bütçeyi aşmayan en yüksek geçerli kademeyi bul.

### 5.2 · Konuşma hâlâ azsa ne olacak?

Bir bölüm −27 LUFS, tepe −4 dBTP olsun. Kullanıcı −20 LUFS istiyor. Sırf yüksekliği eşlemek yaklaşık +7 dB ister. Tavan ve payla gelen sınır yalnız +1 dB. O hâlde iki makul seçenek vardır.

- **Doğallığı koru.** +1 dB uygula, yaklaşık −26 LUFS sonucunu bildir. Alçak kısımları olduğu gibi bırak.
- **Diyaloğu öncele.** Gerçek bir konuşma kanalı varsa diğer içerikle dengesini değiştir. Gerekiyorsa belirgin tepeleri yumuşak bir kompresörle azalt. Yeni M4 değerini yeniden ölçüp hesabı baştan yap. Konuşmanın yükseldiğini sözcük testiyle, dinamik kaybını tepe ve kısa dönem ölçümüyle kontrol et.

Sadece “hedefi yakalamak için +7 ekle, aşanı limiter ezsin” yöntemi her yüksek bölümde tonu ve vurguyu değiştirir. Ekranda “istenen +7, doğrusal pay +1, kalan 6 dB dinamik değişim gerektiriyor” yazmak daha anlaşılırdır.

### 5.3 · Doğrudan kullanılabilir sayısal araç

Aşağıdaki Python 3 kodu yalnızca girilen sayılar üzerinde hesap yapar. Dosya açmaz, aygıt değiştirmez ve ses üretmez. Gerçek tepe ölçümü yapma görevi bu kodun dışındadır. Ondalık işareti olarak nokta kullan. Giriş, dBFS örnek tepesi veya RMS yerine **M4 dBTP** olmalıdır.

```python
from decimal import Decimal, ROUND_FLOOR
from math import isfinite

def sayi(x):
    if isinstance(x, bool) or not isinstance(x, (int, float)):
        raise ValueError("Sonlu bir sayi gerekiyor")
    if not isfinite(x):
        raise ValueError("Gecersiz olcum")
    return Decimal(str(x))

def kazanc_plani(tepe_dbtp, istek_db, *, tavan_dbtp=-2.0,
                 pay_db=1.0, adim_db=0.1, olcum_gecerli=True):
    if olcum_gecerli is not True or tepe_dbtp is None:
        return {"durum": "OLCUM_YOK", "uygula_db": None}
    p, u, c, r, s = map(sayi, (tepe_dbtp, istek_db, tavan_dbtp,
                                pay_db, adim_db))
    if c > 0 or r < 0 or s <= 0:
        raise ValueError("Tavan, pay veya adim gecersiz")
    h = c - r - p
    g = (min(h, u) / s).to_integral_value(rounding=ROUND_FLOOR) * s
    return {
        "durum": "HESAP",
        "pay_siniri_db": float(h),
        "uygula_db": float(g),
        "ongoru_dbtp": float(p + g),
        "karsilanmayan_db": float(u - g)
    }

assert kazanc_plani(-12, 6)["uygula_db"] == 6
assert kazanc_plani(-8, 9)["uygula_db"] == 5
assert kazanc_plani(-0.7, 6)["uygula_db"] == -2.3
assert kazanc_plani(-0.7, 6, adim_db=1)["uygula_db"] == -3
assert kazanc_plani(-3, 4)["uygula_db"] == 0
assert kazanc_plani(-10, -4)["uygula_db"] == -4
assert kazanc_plani(None, 4)["uygula_db"] is None
print(kazanc_plani(-4.2, 3, adim_db=1))
```

Bu örneğin yanıtı `pay_siniri_db = 1.2`, `uygula_db = 1.0`, `ongoru_dbtp = −3.2` ve `karsilanmayan_db = 2.0` olur. Kodun çıktısı otomatik oynatma komutu olarak kullanılmamalı. Cihaz sınırı, azami kullanıcı isteği, sessizlik kapısı, yükselme hızı ve rota doğrulaması ayrıca ele alınmalı. Uygulamanın azaltma aralığı yetmiyorsa istenen çıkışı reddet ve nedeni göster.

### 5.4 · Kazanç iki yerde birden uygulanıyor mu?

Dört düğmenin her birinde aynı “azıcık yükseltme” yapılabilir. Oynatıcı +3, sistem eklentisi +2, uygulama +4 ve son makyaj kazancı +3 dB ise aynı doğrusal hat toplam +12 dB, yaklaşık 3,98× olur. Tepe −8 dBFS başlamışsa +4 dBFS’ye gelir. Her bir kontrol tek başına makul görünebilir.

Bunun tersine farklı frekanslardaki iki EQ düğmesinin değerlerini doğrudan toplayamazsın. Aynı frekanstaki kaskat tepkileri toplamak gerekir. Paralel iki sinyalde ise önce genlikleri, fazları ve gecikmeleriyle birlikte karıştır. Sonra ölç. [EQ hesabına geç](#b07)

### 5.5 · Sessiz kayıt ve gürültü zemini

Bir konuşmanın RMS’i −42 dBFS, boşluklardaki gürültü −68 dBFS ise fark 26 dB’dir. +12 dB sabit kazanç ikisini −30 ve −56 dBFS’ye taşır. Aradaki fark hâlâ 26 dB. Tıslama daha belirgin hâle gelebilir. Önce gürültünün kaynağını belirle. Mikrofon kaydında uygun giriş seviyesi ve ortam düzenlemesi, sonradan yüksek kazanç eklemekten daha iyi sonuç verebilir.

**+50 dB ne zaman matematiksel olarak sığar?** Sabit son kazanç ve −3 dBTP planı için M4 en fazla −53 dBTP olmalı. Dosyanın bir saniyelik sessiz girişinden bu sonucu çıkaramazsın. PDF’de −60 dBFS örnek tepeli tek sinüste +50 dB sonrasında −10 dBFS kaydedilmiştir. Aynı deney −20 dBFS girişte +30 dBFS veriyor. Bunlar yalnızca belirtilen örnek tepesi ve yol için geçerlidir.

<a id="b06"></a>

## 06 · %100’de taşma, 7.1 karışımı ve gerçek bas yönetimi

### 6.1 · Sekiz kanal hangi hoparlörler?

Windows’ta `WAVEFORMATEXTENSIBLE.dwChannelMask` hangi hoparlör konumlarının yer aldığını belirtir. Kanallar işaretli bitlerin küçükten büyüğe sırasını izler. `FL/FR` ön sol ve sağ, `FC` merkez, `LFE` düşük frekans efekt kanalı, `BL/BR` arka, `SL/SR` yan, `TFL/TFR` üst ön, `TBL/TBR` üst arkadır. [Microsoft kanal maskesi tanımı](https://learn.microsoft.com/en-us/windows/win32/api/mmreg/ns-mmreg-waveformatextensible)

| Örnek düzen | Maske | Sıralı konumlar |
|---|---|---|
| Stereo | `0x3` | FL, FR |
| 5.1 arka | `0x3F` | FL, FR, FC, LFE, BL, BR |
| 5.1 yan | `0x60F` | FL, FR, FC, LFE, SL, SR |
| 7.1 | `0x63F` | FL, FR, FC, LFE, BL, BR, SL, SR |
| 5.1.2 arka taban, üst ön | `0x503F` | FL, FR, FC, LFE, BL, BR, TFL, TFR |
| 5.1.2 yan taban, üst ön | `0x560F` | FL, FR, FC, LFE, SL, SR, TFL, TFR |
| 5.1.2 arka taban, üst arka | `0x2803F` | FL, FR, FC, LFE, BL, BR, TBL, TBR |
| 5.1.2 yan taban, üst arka | `0x2860F` | FL, FR, FC, LFE, SL, SR, TBL, TBR |
| 7.1.4 | `0x2D63F` | FL, FR, FC, LFE, BL, BR, SL, SR, TFL, TFR, TBL, TBR |

Bunlar seçilmiş örneklerdir. Her olası Windows yerleşimini kapsamaz. [D02, 49–53](#d02) ile maske bitlerinin birlikte okunmasından türetildi. Sekiz kanalın son ikisini otomatik olarak “yan” sayarsan 5.1.2’de yüksekliği yanlış beslersin. Geçerli bit sayısını ve beklenen konumları kontrol et. Sıfır veya bilinmeyen maskede sistemin sunduğu ek yerleşim bilgisini ara. Bilgi yoksa tanımlı stereoyu yeniden müzakere et. Yeni biçim kabul edilmeden var olan tamponu stereo gibi okuma.

### 6.2 · PDF’deki matrisi yeniden kurmak

**KAYIT** [D08, s. 4](#d08). Burada yalnızca eski deneyin eşdeğerini kuruyoruz. Katsayılar tam hassasiyette `a = 1/√2` kabul edilince raporun dört basamaklı tepe değerlerine ulaşılıyor. LFE’nin 0,5 payla eklenmesi bu eski deneyin özelliğidir.

```text
Sol = FL + a·FC + 0,5·LFE + 0,5·BL + a·SL
Sağ = FR + a·FC + 0,5·LFE + 0,5·BR + a·SR
```

| Aynı fazdaki giriş | Bir tarafta hesap | Tepe | dBFS | 96.000 çıkış örneğinde sınır üstü |
|---|---|---:|---:|---:|
| FL ve FR ayrı ayrı 0,8 | 0,8 | 0,8000 | −1,94 | 0 |
| FL, FR ve FC ayrı ayrı 0,6 | 0,6 × (1 + a) | 1,0243 | +0,21 | 12.000 |
| Sekiz kanalın her biri 0,8 | 0,8 × (2 + √2) | 2,7314 | +8,73 | 76.000 |

Bir taraftaki satırda mutlak katsayı toplamı 3,41421356. Tam ölçekli, aynı yönde toplanan girişlerin **örnek tepesi** için teorik artış `20 log10(3,41421356) = 10,6658 dB`. Böyle bir matrisin tek başına örnek mutlak değerini 1’de tutacak sabit katsayısı en fazla `1 / 3,4142 ≈ 0,2929` olur. −3 dBFS örnek hedefi için bu matriste yaklaşık −13,67 dB pay gerekir.

Bu en kötü durum, yalnız ön stereo kanalların beslendiği normal kaydı sürekli 13,67 dB kısmayı haklı çıkarmaz. Kaynağın gerçek düzenine göre matris seç. Yalnız stereoyu ayrı yoldan geçir. Çok kanalda önceden hesaplanan pay ile ölçülen sınırlayıcı etkisini birlikte izle. Anlık etkin kanal sayısına göre her karede katsayı değiştirmek de pompalama yaratabilir.

### 6.3 · Yazılımda herhangi bir matrisin üst sınırı

```text
y_i[n] = Σ_j A_ij × x_j[n]
P_j = max_n abs(x_j[n])
abs(y_i[n]) ≤ Σ_j abs(A_ij) × P_j
B = max_i Σ_j abs(A_ij) × P_j
```

Bu sınır sabit, belleksiz, doğrusal bir kanal matrisi içindir. `B = 0` ise matris çıkışı sessizdir. Matrise bağlı olmayan girişler yine de ses taşıyabilir. Kazancı sonsuza açma. Negatif katsayılarda işaretleri doğrudan toplama. Girişin ters fazlı olması pozitif katkıya dönüşebilir. Gecikmeli FIR, HRTF, yankı veya frekans bağımlı filtrede yalnız bu anlık katsayı tablosu yeterli değildir. Darbe yanıtı ve gerçek başlangıç geçişlerini de test et.

**Korelasyona dikkat.** Eşit genlikte tam uyumlu iki kopya tek kanalda +6,02 dB tepe oluşturabilir. Eşit RMS’li, ilişkisiz iki sinyalde beklenen RMS artışı yaklaşık +3,01 dB’dir. Bunlar farklı varsayımlar. 200 birim kazançlı nesne bir çıkışta kusursuz hizalanırsa matematiksel tepe artışı +46,02 dB’ye ulaşabilir. İlişkisiz eşit güç varsayımının +23,01 dB RMS sonucu tepe tavanı olarak kullanılamaz.

### 6.4 · LFE ile müziğin basını ayır

FL ve FR içindeki kontrbas, bas gitar veya davul bilgisi zaten ana kanallardadır. LFE ayrı bir efekt kanalıdır. Bir alıcının küçük hoparlörlere gitmemesi gereken bası subwoofer’a yönlendirmesi ise başka bir işlemdir.

- Kaynakta LFE var mı, oynatıcı onu zaten katmış mı, alıcı bas yönetimi yapıyor mu belirle.
- Aynı bas bilgisini ana kanallara ve subwoofer’a birden yüksek seviyede eklemeden önce kutup, gecikme ve kesişim bölgesini değerlendir.
- Dublajı veya merkezdeki konuşmayı doğrudan LFE’ye kopyalama. Alıcı kendi bas yönetimini ayrıca uygulayabilir. Kanal yazıcısındaki sıfır beklentisini bu işlemden önce doğrula.
- İki fiziksel subwoofer aynı mono sinyali paylaşabilir. Yedi ana kanala ek iki bağımsız düşük frekans akışı isteniyorsa dokuz bağımsız ses gerekir. `8 kanal = 7.2 bağımsız kanal` iddiasını bağlantı şeması olmadan kabul etme. [D12, 23–39](#d12)

### 6.5 · Düşük frekansın zamanı

20 Hz’de bir periyot 50 ms, 50 Hz’de 20 ms, 100 Hz’de 10 ms sürer. 10 ms’lik işlem bloğunda 20 Hz dalganın yalnızca beşte birini görürsün. Her blokta RMS veya limiter durumunu sıfırlarsan, basın hangi fazında olduğuna göre farklı kararlar verirsin. Bu nedenle durum blokları aşmalı. Farklı boyutlarda parçalanan aynı dosyanın sonuçlarını karşılaştır.

<a id="b07"></a>

## 07 · EQ, bas, netlik ve bozulmanın ses rengi

### 7.1 · Bas patlamasının dört kaynağı

| Kaynak | Tipik duyum | Deneme | Karar |
|---|---|---|---|
| Sayısal taşma | Vuruşla birlikte sert, taneli kenar | M2, M3 ve M5 tepelerini sırayla izle | Aşırı aşamadan önce kazanç azalt |
| Limiter pompalaması | Bas gelirken diğer sesler içeri çekilir | GR ile vokal seviyesinin zamansal bağını karşılaştır | Önce giriş ve bas yükünü azalt |
| Küçük hoparlör veya oda | Belirli notada kutu titreşiyor, yer değişince değişiyor | Düşük seviyede başka konum veya aygıtla karşılaştır | Sorunlu bandı ölçülü azalt, üretilemeyen derin bası zorlama |
| Mikrofon üflemesi veya patlayan P/B | Tek hecede büyük düşük frekans darbesi | Konuşmanın başlangıcını ve alt bant enerjisini incele | Kayıtta pop filtresi ve açı, mevcut kayıtta kısa bölgesel düzeltme |

Mikrofon üflemesi ile filmdeki kasıtlı patlama efektini aynı işlemle yok etmeye çalışma. Kayıtta bir hece sorunluysa bütün dosyanın basını kesmek gereksiz incelme yaratabilir. Küçük bir bölgede alçak frekans otomasyonu veya onarım, tüm programı değiştirmenin önüne geçer.

### 7.2 · Altı bantla dinleyerek düzeltme

[D11, 297–306](#d11) ve [D12, 73](#d12) altı merkez frekans veriyor. Aşağıdaki adımlar deneme önerisidir. İlgili sürüm bu frekansları veya adım büyüklüklerini sunmuyorsa gerçek arayüzü izle. İlk denemede bütün sürgüleri birden değiştirme.

| Bant | Dinlenecek bölge | İlk küçük deney | Durdurma işareti |
|---|---|---|---|
| 60 Hz | Derin uğultu ve basın en altı | Küçük kasada vuruş zırlıyorsa −1 veya −2 dB | Basın gövdesi kayboluyor, sorun değişmiyor |
| 150 Hz | Tokluk, sıcaklık, basın uzaması | Bas konuşmayı örtüyorsa −1 dB | Erkek konuşma veya vurmalı çok inceliyor |
| 400 Hz | Kutu hissi, alt orta gövde | Kapalı hissediliyorsa −1 dB | Ses boş veya uzak geliyor |
| 1 kHz | Sesin orta gövdesi ve burunluluk | Yalnız bu bölgede baskı varsa −1 dB | Kelime gövdesi zayıflıyor |
| 3 kHz | Ünsüzler, atak ve öne çıkma | Önce 400 Hz denemesini değerlendir, gerekirse +1 dB veya sertse −1 dB | “T”, “K” ve vurmalı sertleşiyor |
| 10 kHz | Hava, parıltı, hışırtı | Hışırtıda −1 dB, gerçekten kapalıysa pay açıp +1 dB dene | Tıslama veya kodlama artığı artıyor |

Her değişiklikte yükselmiş versiyonu karşılaştırma için geri kıs. Yeni ayarın etkisini özellikle düşük dinleme seviyesinde, aynı sözcükte veya vuruşta değerlendir. Tiz açmak ilk saniyede ayrıntı hissi verebilir. Birkaç dakika sonra rahatsız ediyorsa bu da kalite kaybıdır.

### 7.3 · Eski Amp deneyi neden öğretici?

**KAYIT** [D08, s. 5 ve 9](#d08). İki ön kanalda eş sinüs, 48 kHz, 100 adet 10 ms paket. Başlangıçtaki 100 ms dışarıda. Kalan 0,9 saniye × 48.000 × 2 = 86.400 örnek.

| Giriş ve eski ayar | Amp | Çıkış tepesi | Tam ölçek üstü örnek |
|---|---|---:|---:|
| 90 Hz, 0,9 tepe, %100 | 1.0.4 açık | +1,50 dBFS | 31.428 |
| 90 Hz, 0,9 tepe, %100 | 1.0.5 açık | −0,92 dBFS | 0 |
| 1 kHz, 0,1 tepe, %600 | 1.0.5 kapalı | +7,78 dBFS | 61.200 |
| 1 kHz, 0,1 tepe, %600 | 1.0.5 açık | +7,00 dBFS | 61.200 |
| 1 kHz, 0,04 tepe, %600 | 1.0.5 açık | −0,96 dBFS | 0 |

**Neden iki satırdaki aşım sayısı aynı?** 48 kHz’de 1 kHz için bir periyotta 48 örnek bulunur. 0,1 × 24,48 = 2,448 tepeli, sıfır fazlı ideal sinüsün 48 örneğinin 34’ü mutlak 1’i aşar. `34 / 48 × 86.400 = 61.200`. Küçük bir seviye değişimi aynı sayıda örneği sınırın üstünde bırakabilir. Bu yüzden hem aşımın **sayısını** hem **büyüklüğünü** raporla. Filtre fazı ve gerçek başlatma koşulları ulaşılan sayıyı değiştirebilir.

Eski Amp ton etkisi 90 Hz’de yaklaşık 0 dB, 1 kHz’de −0,76 dB, 3.450 Hz’de −4,11 dB, 10 kHz’de −3,91 dB kaydedilmiş. Görece daha dolgun bas duymanın nedeni üstlerin azalması olabilir. Bir ton filtresinin eski bas hatasını düzeltmesi, yüksek son kazancın tüm kaynakları taşıyacağı anlamına gelmez.

Aynı PDF’de 6,53 saniyelik bir videonun mono kopyasında yaklaşık −13,1 dBFS tepe bildirilmiş. Ekran kopyasında hangi aşamanın kısıldığı ve Amp durumu kesinleştirilemiyor. Kontrollü sinüs sonuçlarını o konuşmanın doğrudan ölçümü gibi sunma.

### 7.4 · v3.0 taslağındaki filtrelerin bağımsız hesabı

**HESAP** [D10, 265–323 ve 351–398](#d10). Taslakta yazılı biquad katsayılarını kullanarak frekans tepkisini hesapladım. Varsayımlar 48 kHz örnekleme, 1–20.000 Hz arası 1 Hz ızgara, aynı sol ve sağ giriş, ek harmonik miktarı 0. Bu hesapta M/S genişletme, doğrusal olmayan son eğri, zarf ve genel kazanç devre dışı bırakıldı. Yalnız beş doğrusal filtrenin çarpımı değerlendirildi.

| Filtre | Merkez veya köşe | Q | Nominal ayar |
|---|---:|---:|---:|
| Yüksek geçiren | 45 Hz | 0,707 | Alt frekansları süzer |
| Parametrik | 260 Hz | 1,5 | −6,5 dB |
| Parametrik | 1.100 Hz | 2,2 | −3,5 dB |
| Parametrik | 2.800 Hz | 1,1 | +6,0 dB |
| Parametrik | 10.000 Hz | 0,8 | +7,5 dB |

Her frekansta `z = exp(−j·2πf/Fs)` al. Her filtre için `H = (b0 + b1·z + b2·z²) / (a0 + a1·z + a2·z²)` hesapla. Beş karmaşık yanıtı çarp, sonucun büyüklüğünü `20 log10` ile dB’ye çevir. Katsayı yapısını [W3C Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/) ile karşılaştırabilirsin.

| Frekans | Birleşik cevap | Dinleme açısından olası sonuç |
|---:|---:|---|
| 20 Hz | −14,27 dB | Derin bas belirgin azalır |
| 45 Hz | −3,11 dB | Alt uçta kayıp başlar |
| 60 Hz | −1,38 dB | Bir miktar bas azalır |
| 260 Hz | −6,50 dB | Alt orta gövde incelir |
| 1.100 Hz | −2,64 dB | Komşu bantlar nominal kesimi değiştirir |
| 2.800 Hz | +6,59 dB | Konuşmanın sivri tarafı belirginleşebilir |
| 5.000 Hz | +4,47 dB | İki yüksek bandın arası da yükselir |
| **9.880 Hz** | **+7,83 dB** | Bu frekans ızgarasındaki en büyük birleşik artış |
| 10.000 Hz | +7,82 dB | Tiz payı yüksek |
| 16.000 Hz | +2,54 dB | Üst bant hâlâ etkilenir |

Örneğin uzun ve kararlı, 9.880 Hz civarında −6 dBFS tepeye sahip teorik giriş, bu doğrusal aşamanın sonunda yaklaşık +1,83 dBFS’ye ulaşabilir. Bu hesabı kulaklıkta deneme. 44,1 kHz için aynı hesapta en yüksek sonuç yaklaşık 9.895 Hz’de +7,81 dB’dir. Örnekleme değişince filtreyi yeniden tasarla.

Bu sonuç sabit sinüs kazancıdır. Rastgele bir parçanın örnek veya gerçek tepesini garanti etmez. Farklı frekansların fazı, filtrelerin başlangıç tepkisi ve sonradan eklenen işlemler önemlidir. +6 ile +7,5’i doğrudan toplayıp “mutlaka +13,5 dB” demek de tek başına en büyük düğmeyi baz almak da hatalı olur.

### 7.5 · Eski örnek kodda gözden kaçan dört ayrıntı

1. `exciter_amount = 0` olsa bile `exciter_air` filtresi çıkışa uygulanıyor. “Harmonik kapalı” seçimiyle tiz filtresinin de kapanmasını istiyorsan ikisini ayrı kontrol et. Nötr mod için tam bypass testi yaz.
2. `tanh(2,5x) − x` küçük genliklerde yaklaşık `1,5x`’tir. Bu dal temel frekansı da değiştirir. Üretilen yan bileşenlerin katlanma bozulmasını ölç.
3. `w = 1,45`, yan bileşene yaklaşık +3,23 dB uygular. Ters fazlı kaynakta bu artışın tamamı duyulabilir. Genişlik varsayılanını 1,00 tut.
4. Örnekteki iki kanallı işleyici, metinde vaat edilen çok bantlı dinamik işlem, LUFS analizi ve 4× gerçek tepe sınırlamasının tümünü uygulamıyor. Bu taslak bağımsız bir deney olarak ele alınmalı. [D10, 123–132 ve 328–431](#d10)

### 7.6 · Temiz bir EQ modülünün kabulü

Her kanalın ve her bandın ayrı filtre geçmişi olsun. Frekans, Q, kazanç ve örnekleme değerlerini sonluluk açısından denetle. `0 < f < Fs/2` koşulunu sağlamayan bandı yeniden tasarla veya devre dışı bırak. Örneğin 16 kHz örnekleme hızında 10 kHz’lik merkez kullanılamaz.

Sabit frekansta +1 dB değişim ile filtre türü değiştirmeyi aynı davranışla uygulamak zorunda değilsin. Yeni filtreyi ses iş parçacığının dışında hazırla. Büyük değişimlerde iki işleyicinin gecikmesini eşleştirip kısa çapraz geçiş yap. Aniden sıfırlanmış filtre geçmişi klik üretebilir. Tüm bantlar sıfır ve renk modülleri kapalıyken temel referansla farkı ölç. Özellikle filtrelerin kapalı olduğu arayüz durumuyla işlenen sinyalin gerçekten eşleştiğini kanıtla.

<a id="b08"></a>

## 08 · Daha duyulur ses için dinamik işlem

### 8.1 · Hangi araç hangi sorunu çözer?

| İşlem | Ne yapar? | Başlıca yan etkisi |
|---|---|---|
| Sabit kazanç | Bütün örnekleri aynı sayıyla çarpar | Gürültü de yükselir, tepe payı azalır |
| Tepe normalizasyonu | Bir dosyanın en yüksek noktasına göre sabit oran seçer | Aynı tepedeki iki içerik çok farklı duyulabilir |
| LUFS normalizasyonu | Programın ölçülen yüksekliğine göre oran seçer | Tepe sınırı hedefi engelleyebilir |
| Aşağı yönlü kompresör | Eşiği aşan güçlü bölümlerin artışını azaltır | Vurgular zayıflayabilir |
| Yukarı yönlü kompresör | Düşük seviyeli bölümleri orantılı yükseltir | Nefes, oda ve gürültü de öne gelir |
| Duck | Öncelikli ses duyulurken diğer kaynağı azaltır | Geç başlar veya erken biterse sözcükler örtüşür |
| Limiter | Çok yüksek tepelerde kazancı hızla azaltır | Sürekli zorlanırsa hareket, renk ve dinamik kaybı yaratır |
| Soft clip | Dalga biçimini doğrusal olmayan eğriyle yuvarlar | Harmonik ve olası katlanma bozulması ekler |
| Sabit kırpma | Sınırı geçen örneği keser | Bilgi kaybı ve keskin bozulma |

### 8.2 · Kompresörü sıfırdan ayarlamak

Eşik `T`, giriş seviyesi `L`, oran `r` olsun. İdeal sert dizli, kararlı durumda `L ≤ T` ise çıkış değişmez. `L > T` ise `Y = T + (L − T)/r`. Azaltma `L − Y` olur. Örneğin eşik −24 dB, giriş −12 dB ve oran 2:1 ise çıkış −18 dB, azaltma 6 dB’dir. Bu hesap makyaj kazancından öncedir. Dedektörün hangi büyüklüğü kullandığı mutlaka belirtilmeli.

- **Eşik** hangi seviyeden itibaren müdahale edeceğini belirler. Sabit bir eşiği her kayda kopyalama. Önce cümlenin olağan ve vurgulu kısımlarındaki dedektör değerlerine bak.
- **Oran** eşiğin üzerinde kalan farkın ne kadarının korunacağını belirler. Hafif konuşma denemesinde 1,5:1 veya 2:1 ile başla.
- **Diz genişliği** eşik çevresindeki geçişi yumuşatır. Örneğin 4–6 dB yumuşak diz, eşiğe yaklaşan hecelerde ani değişimi azaltabilir.
- **Atak** azaltmanın ne hızda devreye gireceğidir. Çok hızlı olursa vurgu kaybolabilir, çok yavaş olursa başlangıç tepesini geçirebilir.
- **Bırakma** azaltmanın çözülme süresidir. Hızlı çözülme dalgalanma, uzun çözülme bir sonraki kelimede gereksiz kısılma yaratabilir.
- **Makyaj kazancı** işlemden sonra bağımsız bir artıştır. Otomatik başlatma. Önce yeni tepe ve yüksekliği ölç, sonra bütçeden ekle.

**ÖNERİ · Konuşma başlangıcı.** Doğrulanmış bir konuşma kolunda RMS tabanlı yaklaşık 20 ms dedektör, 2:1 oran, 5 dB diz, 15 ms atak ve 150 ms bırakma dene. Eşiği güçlü hecelerde yaklaşık 2–4 dB azaltım göreceğin şekilde ayarla. Normal konuşmada sürekli 6–8 dB azaltım varsa geri çekil. Sıkıştırmanın iyi olup olmadığını aynı ses yüksekliğinde anlaşılmış sözcüklerle değerlendir. Bu işlevler her Volume Tools sürümünde kullanıcıya açılmış olmayabilir.

### 8.3 · Limiterın doğru yeri

Hedef, bütün ana PCM sesleri birleştikten ve pozitif kazanç uygulandıktan sonra son ortak noktada sınırlamadır. Limiterın ardından +3 dB EQ veya ikinci bir TTS akışı eklenirse önceki tavan artık toplamı kontrollü tutmaz. Yeniden örnekleme, codec dönüşümü ve bazı cihaz işlemleri yeni tepeler doğurabilir. M7’yi ayrı ölç. Kodlama varsa çözülmüş sonucu da denetle.

**Önerilen ilk laboratuvar profili**

| Parametre | Başlangıç | Kabul için kontrol |
|---|---|---|
| Planlanan rutin tepe | −3 dBTP | M4 ve istenen kazanç hesabı |
| Son çıkış deneme tavanı | −2 dBTP | Ayrı ölçerle son biçimde doğrulama |
| Algılama | 48 kHz referansında en az 4× ara örneklemeli tahmin denemesi | Ölçeri standart test sinyalleriyle karşılaştır |
| İleri bakış | 3 ms, 48 kHz’de 144 kare | Algılayıcının filtre gecikmesiyle birlikte zaman hizasını doğrula |
| Bırakma | İlk denemede 100 ms | 60, 100 ve 180 ms sonuçlarını bas ve konuşmada karşılaştır |
| Kanal bağı | Stereo için ortak azaltım | Sadece solda tepe varken merkez hareketi ve iki kanalın oranı |
| Renk | Soft clip ve exciter kapalı | Sınır altında etkisiz kalma ve gecikme eşleşmesi |

**Ölçer ve sınırlayıcı farklı görevler yapar.** Ölçer tepeyi tahmin eder. Sınırlayıcı tepe çıkışa ulaşmadan önce kazancı değiştirir. Bir tepeyi ekranda görmek o tepenin engellendiği anlamına gelmez. [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I) gerçek tepe ölçüm yöntemini tarif eder. Bir tüketici uygulaması için tek bir zorunlu limiter tasarımı belirlemez.

### 8.4 · İleri bakışın uygulama mantığı

1. Son birleşik sinyali önceden ayrılmış gecikme hattına yaz. Ayrı algılama kolunda ara örnekleri üret. Filtre geçmişini blok sınırları boyunca koru.
2. Etkilenecek her özgün kareyi algılayıcının zaman eksenine bağla. Yeniden örnekleme filtresinin grup gecikmesini hesaba kat. Algılayıcı tepeyi bulduğunda ilgili kare daha çıkmamış olmalı.
3. Bağlı kanalların en yüksek tahmini mutlak tepesini kullan. Gerekli anlık azaltımı basitçe `a_req = max(0, 20·log10(p) − C_i)` dB olarak düşün. `p` pozitif doğrusal tepe, `C_i` iç kontrol tavanıdır. `p = 0` için yeni azaltım isteği yoktur.
4. Gelecekteki tepeye kadar yeterli azaltıma ulaşan bir zarf planla. Daha sert bir tepe geldiğinde eski bırakma eğrisi sınıra engel olmasın. Planlanan azaltım `a_env` ile gereken `a_req` değerlerini aynı kare ekseninde karşılaştır. Tepe anında `a_env ≥ a_req` olmalı.
5. Gecikmiş sinyali `10^(−a_env/20)` ile çarp. Kanal bağı gerekliyse her kanala aynı kazancı uygula. Sesi sağa sola oynatan bağımsız azaltımdan kaçın.
6. Son biçim ve örnekleme hızında bağımsız gerçek tepe doğrulaması yap. Kazanç eğrisinin kendisi dalga şeklini değiştirir. Testte aşım kalırsa iç tavanı düşür, zaman hizasını ve tahmin filtresini düzelt.
7. Başlangıçtaki gecikme hattını tanımlı sessizlikle doldur. Durdururken kalan geçerli kareleri işleyip çıkışa ver. Son darbeyi veya ilk heceyi yutma. İptal ve cihaz kaybında eski nesli güvenle boşalt.

Tavan uygunluğunu doğrulamak için yalnız sınırlayıcının kendi ölçerini kullanmak ortak hataları gizleyebilir. Tasarım 4× ise ayrıca doğrulanmış bir referans ölçerle, gerekirse daha yüksek çözünürlükte çapraz kontrol et. Sadece örnekleri tekrarlamak ara örnek tepesini hesaplamaz.

### 8.5 · İlk örneği kaçıran zarfa sayısal örnek

**HESAP** [D10, 359–429](#d10). Eski örnekte 0,5 ms atak, 48 kHz ve sıfırdan başlayan zarf var. İlk tepeyi 2,0 kabul edelim.

```text
α = exp(−1 / (0,0005 × 48000)) = exp(−1/24)
e[0] = α × 0 + (1 − α) × 2 ≈ 0,08162
eşik = 0,966
e[0] < eşik, dolayısıyla zarfın uyguladığı ilk kazanç = 1
```

Zarf ilk tepeyi kaçırır. Arkasındaki atan eğrisi örneği ayrıca değiştirir. Bu eğriye 1 girerse `0,966 × (2/π) × atan(π/2) ≈ 0,61736` çıkar. Bu değer yaklaşık −4,19 dBFS’dir. Şeklin önemli ölçüde değiştiğini gösterir. Sabit 0,966 sayısı kendi başına yaklaşık −0,30 dBFS örnek genliğine karşılık gelir. Buradan ölçülmüş −0,30 dBTP sonucu çıkarılamaz.

Benzer şekilde eski `0,83` örnek tavanı yaklaşık −1,62 dBFS’dir. [D11, 234–250](#d11) içindeki 1 ms ileri bakışla ilgili kayıt değerli bir inceleme ipucudur. Güncel son çıkışta aynı algoritmanın ve aynı tepe sonucunun sürdüğünü kanıtlamaz.

### 8.6 · Kazanç azaltımı ne zaman fazla?

Önerilen inceleme ekranı son 30 saniye için tepe GR, 95. yüzdelik GR, 1 dB’den fazla azaltım uygulanan süre oranı ve en uzun kesintisiz müdahaleyi gösterir. Sessizlik dilimlerini ayrı işaretle. Tek bir 4 dB darbe, 20 saniye boyunca her hecede 4 dB azaltımla aynı duyulmaz.

Doğal profil için önce nadir müdahale ararım. Örneğin etkin karelerin %10’undan fazlasında 1 dB üstü GR veya art arda birkaç sözcükte 3 dB üstü GR görülmesi inceleme gerekçesi olabilir. Bunlar tasarım uyarılarıdır. Gece profilinde istenen kompresör azaltımı ile son güvenlik sınırlayıcısının azaltımını ayrı göster. Aksi hâlde iyi çalışan konuşma kompresörünü aşırı yük sanabilirsin.

<a id="b09"></a>

## 09 · Pratik başlangıç profilleri

Aşağıdaki ayarlar bu rehberin deneme önerileridir. Hepsinde önce fiziksel sesi düşük tut, rotayı doğrula ve yalnız bir ayarı değiştir. Bir işlev arayüzde yoksa ilgili satırı geliştirme hedefi olarak oku. Yüzde önerisi, cihaz kalibrasyonu veya kişiye özel işitme ayarı verilmemiştir.

### 9.1 · Tek bir profille başlamak isteyenler için

| Ayar | İlk değer | Ne zaman değiştirilmeli? |
|---|---|---|
| Uygulama kazancı | 0 dB, 1× | M4 tepe payı ölçüldükten sonra 1 dB adımlarla |
| EQ | 0 / 0 / 0 / 0 / 0 dB | Yalnız tekrar eden bir ton sorunu belirlenirse |
| Amp tonu, exciter, restorasyon | Kapalı | Tek tek seviye eşlenmiş karşılaştırmada fayda varsa |
| Ana 3D, oda, hareket | Kapalı | Konum deneyi yapılacaksa tek işlemci açılır |
| Stereo genişliği | 1,00 | Mono denetimi ve merkez sağlam kalırsa |
| Merkez ve kulak trimleri | 0 dB | Bağımsız merkez veya elle denge gerekirse |
| Speaker height mix | 0 | Gerçek çıkış maskesi ve hoparlör sırası doğrulanırsa |
| Otomatik yükseltme | Kapalı | Sessizlik, kaynak değişimi ve gecikme testleri geçerse |
| Koruma | Doğrulanmış korumalı yol | Koruma yoksa yüksek kazanç uygulanmaz |
| Çıkış hızı | Aygıtla anlaşılan geçerli biçim | Gerçek SRC gereksinimi veya uyumluluk sorunu varsa |

### 9.2 · Senaryoya göre küçük değişiklikler

| Profil | İlk değişiklik | İkinci karar | Başarı işareti |
|---|---|---|---|
| Doğal müzik | Düz EQ ve 1,00 genişlik | Kayıt sessizse ölçülen bütçeden +1 dB | Vurmalı kenarı, vokal merkezi ve boşluklar korunur |
| Düşük seviyeli eski kayıt | Önce dip gürültüsünü dinle | Pay uygunsa +1 veya +2 dB, sonra yeniden ölç | Ayrıntı artarken tıslama dikkati çekmiyor |
| Film, gerçek merkez | FC’de konuşma varsa +1 dB merkez dene | Ana çıkışı eşle, gerekirse hafif kompresyon | Daha çok kelime anlaşılıyor, efektler baskınlaşmıyor |
| Film, stereo | Ana kaynakta 400 Hz −1 dB dene | Gerekirse geri alıp 3 kHz +1 dB’yi ayrı dene | Ortadaki müzik incelmeden konuşma belirgin |
| Gece | Toplam dinleme düzeyini düşür | Konuşma ve güçlü sahne farkı için hafif kompresyon | Sahne değişiminde ses düğmesine daha az ihtiyaç |
| Rekabetçi oyun | Oda ve hareket kapalı, tek uzamsal işleyici | Baş yönü ve adım doğruluğunu karşılaştır | Daha az ön/arka hatası ve kabul edilebilir gecikme |
| Dizüstü hoparlör | Zırlama varsa 60 Hz −2 dB | Gerekiyorsa ayrıca 150 Hz −1 dB | Daha az kasa titreşimi, vokal gövdesi yerinde |
| Kulak içi kulaklık | Denge ve oturuşu kontrol et | Sertlik varsa önce 3 kHz −1 dB | Ünsüz ayrımı korunurken rahatsızlık azalır |
| Bluetooth görüşme | Mikrofon açılmadan ve açıldıktan sonra biçimi kaydet | Profil değişiminde çıkışı yeniden değerlendir | Kanal ve ses rengi değişiminin nedeni belirli |
| Canlı dublaj | Özgün sesi TTS sırasında yaklaşık 3 dB azaltmayı dene | Gerekirse 6 dB’ye yaklaş, aralarda geri dön | Çeviri duyulur, müzik ve efektler gereksiz çökmüyor |

### 9.3 · Üç örnek oturum

**Müzik · Kayıt zaten yüksek.** M4 −1,1 dBTP, EQ düz, Amp tonu açık. Kullanıcı daha parlak ve +3 dB istiyor. Rutin −3 dBTP hedefine göre −1,9 dB gerekli. Öncelikle planlanan seviyeye geri gel. Parlaklık için varsa gereksiz koyu Amp tonunu kapatıp yeniden ölç. Yeni M4 farklı çıkarsa hesabı yenile. Tizi ve master kazancı beraber açma.

**Film · Fısıltı ile patlama arasında büyük fark var.** Gerçek 5.1’de merkezi yalnız dinleyerek konuşmanın orada olduğunu doğrula. Merkez +1 dB, gerekirse arka plan −1 dB ile kısa deneme yap. Tüm sahnenin tepesini tekrar ölç. Konuşmanın yalnız FL/FR’de olduğu 5.1 taşıyıcıda boş merkezi yükseltmek işe yaramaz. [Konuşma deneyi](#b12)

**Kısık podcast · Geniş tepe payı var.** M4 −13 dBTP, istek +4 dB. Bütçe +10 dB olsa da +4 yeterlidir. Yeni tahmin −9 dBTP. Ses hâlâ kısık geliyorsa oynatıcı ve oturumdaki olası önceki azaltımı incele. Boşluğu doldurmak için otomatik olarak +10’a gitme.

### 9.4 · Bir ayarı gerçekten daha iyi yapan karar

Önce kesinti, yanlış kanal, yeniden başlama ve son tepe aşımı gibi davranışları ele. Kalan iki adayın algılanan seviyesini eşle. Konuşmada kaç kelime kaçtığını, müzikte vuruş ve merkez doğallığını, oyunda doğru yön sayısını kaydet. Aynı sonucu veriyorlarsa daha az işlem yapan, küçük gecikmeli ve kolay geri alınabilen ayarı seç. Bu, rehberin “altın oran” kararının günlük uygulamasıdır.

<a id="b10"></a>

## 10 · Açılış, kapanış ve sürgü patlamalarını önlemek

### 10.1 · Neden tepe aşmadan tık duyulur?

Son eski örnek +0,35 ve ilk yeni örnek −0,30 ise fark −0,65 olur. İki değer de tam ölçeğin altında kalır. Dalga bu geçişte doğal devamlılığını kaybediyorsa geniş frekanslara yayılan kısa bir ses duyulabilir. Benzer fark gerçek bir yüksek frekanslı kayıtta doğal olarak da olabilir. Bu yüzden ardışık iki örneğin farkı tek başına tık kanıtı sayılmaz.

Teşhiste aynı içeriğin kesintisiz referansını kullan. Gerçek çıktıyla referansı gecikmeye göre hizala. Geçişin 20 ms öncesi ve sonrasındaki farkı, geçiş olmayan eşdeğer pencereyle karşılaştır. Bu pencere 48 kHz’de her yönde 960 karedir. Referans yoksa kapanma olayı, son örnek ve birinci farkın çevredeki dağılımla ilişkisini raporla.

### 10.2 · Önerilen geçiş süreleri

| Olay | Başlangıç aralığı | 48 kHz karşılığı | Özel koşul |
|---|---:|---:|---|
| Normal kazanç değişimi | 10–30 ms | 480–1.440 kare | Yeni komutu o anki gerçek kazançtan başlat |
| Sessizden açma ve planlı duruş | 5–15 ms | 240–720 kare | İlk ünsüzü veya son kuyruğu kesme |
| Büyük EQ veya HRTF değişimi | 20–50 ms | 960–2.400 kare | Eski ve yeni yolları zaman bakımından hizala |
| Yeniden bağlanma | 30–100 ms | 1.440–4.800 kare | Önce biçim ve cihaz geçerli olsun |
| Duck girişi | 10–30 ms | 480–1.440 kare | Mümkünse TTS başlamadan planla |
| Duck çıkışı | 150–350 ms | 7.200–16.800 kare | Kısa hece aralarında gereksiz açılıp kapanma olmasın |

Süreler **öneri**. Geçmiş rapordaki bir saniyelik korumalı geçişi mevcut her mod için sabit kabul etme. Uzun rampa yüksek kazancı kendiliğinden güvenilir yapmaz. Hatalı örneği veya tehlikeli aşımı önlemek için acil kesme gerektiğinde düzgün geçiş ikinci önceliktir.

### 10.3 · Kare bazında yükseltme ve azaltma

```text
N = max(2, round(Fs × süre_ms / 1000))
u = k / (N − 1)                             k = 0 ... N−1
w = 0,5 − 0,5 × cos(π × u)
g[k] = g_başlangıç + (g_hedef − g_başlangıç) × w
çıkış[k, kanal] = g[k] × giriş[k, kanal]
```

Bu yarım kosinüs geçişinin baş ve son eğimi sıfıra yaklaşır. İlk karede eski, son karede yeni değer alınır. Sessizden açılışta doğrusal genliği 0’dan başlatabilirsin. İki pozitif kazanç arasında dB alanında yumuşatmayı da ayrı dinleme deneyi olarak incele. `log10(0)` kullanma.

**Sık görülen dört yazılım hatası**

- 20 ms rampayı 10 ms’lik her bloğun başında yeniden başlatmak. Rampa kalıcı olarak hedefine varamaz.
- Her kanalda sayaç artırmak. Stereo geçiş yarı sürede biter, çok kanalda daha da hızlanır. Sayaç her **karede** bir kez ilerlemeli.
- Yeni hedef geldiğinde eski hedefi başlangıç almak. Sürgü ters döndüğünde gerçek uygulanan anlık değerden devam et.
- Sadece görsel sürgüyü yumuşatmak. DSP’ye giden çarpan basamaklı kalırsa klik sürebilir.

### 10.4 · İki yol arasında geçiş

Eski ve yeni çıkış aynı kaydın yüksek ölçüde ilişkili kopyalarıysa önce gecikmelerini eşleştir. `y = (1−w)·eski + w·yeni` biçimi özdeş sinyallerde toplamı aynı tutar. İlişkisiz materyalde eşit güç yöntemi değerlendirilebilir. Özdeş iki kopyayı eşit güç yöntemiyle ortada toplamak `√2` çarpanı, yaklaşık +3,01 dB üretebilir. Başka bir deyişle çapraz geçişin kendisi de yeni tepe kaynağı olabilir.

Geçiş sırasında iki paralel DSP hattı geçici olarak daha çok işlemci ister. Önceden en kötü süreyi ölç. Uzun gecikmeli yapay zekâ yoluyla kuru sinyali hizalamadan karıştırırsan tık yerine tarak filtre ve yankı duyabilirsin. Gecikme farkı çözülemiyorsa açık bir sessize alma ve yeniden başlatma politikası kullan.

### 10.5 · Olay sırası

```text
KAPALI → HAZIRLIK → ÖN DOLUM → YUMUŞAK AÇILIŞ → ÇALIŞIYOR
ÇALIŞIYOR → PLANLI KAPANIŞ → KUYRUK SONU → KAPALI
ÇALIŞIYOR → AYGIT KAYBI → SESSİZ → YENİ ROTA → HAZIRLIK
ÇALIŞIYOR → GEÇERSİZ VERİ → KORUMA → DURUMU YENİLE → ÖN DOLUM
```

**Başlangıçta** aygıt kimliği, gerçek hız, kanal maskesi, kapasite, kontrol sürümü ve sınırlayıcı gecikmesi doğrulanır. Kuyrukta henüz yazılmamış alanlar sessiz olmalıdır. İlk gerçek kareyi ölçerden saklama.

**Aramada** yeni zaman çizgisi oluştur. Eski yankı, TTS ve model paketlerini aynı nesle taşıma. Kullanıcının bilerek bıraktığı sessizliği “eksik kayıt” diye doldurma. Normal bir müzik geçişinde istenen yankı kuyruğu ile ileri sarınca geride bırakılması gereken eski konuşmayı farklı yönet.

**Kapanışta** yeni giriş alımını durdur, geçerli son kareleri koru, planlanan azaltmayı uygula, ardından çıkışı bırak. Aygıt zaten kaybolmuşsa fiziksel olarak fade verebilmiş gibi raporlama. Başka bir cihaza eski yüksek seviyeyi göndermeden yeni oturum aç.

**Geçersiz veride** NaN veya sonsuz değerleri filtre durumuna yazmadan reddet. Çok kanallı karışımda yarım yazılmış bir kare bırakma. Geçerli girişli dosyada tek hatalı örneğin sonraki saniyeleri zehirlemediğini test et. Hata sayacı ve ilk kare konumu saklansın.

### 10.6 · DC, sessizlik ve kesintiyi ayır

DC ofset, dalganın sıfır çevresinden kaymasıdır. İçerikte sürekli +0,02 ofset varsa sesi bir anda sıfıra kesmek kenar oluşturabilir. Yeterince uzun pencerede ortalama al, çok düşük frekanslı geçici sesleri DC sanma. Gerçekten gerekli olduğunda her kanal için düşük kesimli DC filtresi dene. Tüm müziğe 45 Hz kesim uygulamak DC problemini çözmenin tek yolu değildir.

Windows paketinde `SILENT` varsa mantıksal sıfır işle, geçersiz tampon içeriğini okuma. `DATA_DISCONTINUITY` olayı için boşluğu ve süreksizliği işaretle. `TIMESTAMP_ERROR` bulunan verileri saat eğimi ölçümünden çıkar. Bu üç durumu tek bir “ses yok” göstergesine indirgeme. [Microsoft WASAPI tampon bayrakları](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/ne-audioclient-_audclnt_bufferflags)

<a id="b11"></a>

## 11 · Rust motorunda takılma, tampon ve saat farkı

### 11.1 · En küçük doğru mimari

[Rust ana kılavuzu, D09, 277–382](#d09) ve [VTOS takılma varsayımları, D12, 77–104](#d12) birlikte değerlendirildiğinde önerilen görev ayrımı şöyledir.

| Görev | Kritik yolda yapabilir | Ayrı işte kalmalı |
|---|---|---|
| Yakalama | Hazır paketi doğrular, zaman ve format bilgisini ekler | Aygıt tarama, yeniden bağlanma, dosyaya döküm |
| DSP | Önceden ayrılmış tamponda sınırlı sayıda filtre ve karışım çalıştırır | Model yükleme, ağ, sınırsız bekleme, büyük analiz |
| Oynatma | Hazır kareleri sunar, eksik alanı tanımlı biçimde tamamlar | Grafik çizimi, kayıt defteri, disk günlüğü |
| Analiz | Ana akıştan sınırlı kopya alır | FFT, uzun LUFS özeti, raporlama, grafik |
| Model işçileri | Sonucu kimlikli ve zamanlı kuyruğa verir | VAD, ASR, çeviri, TTS ve restorasyon ana ses döngüsünün dışında |
| Denetleyici | Blok sınırında doğrulanmış ayar setini yayımlar | Profil yükleme, cihaz seçim politikası, kurtarma |

Kritik bölümde büyüyen `Vec`, `String` biçimlendirme, bekleyen `Mutex`, dosya, ağ, günlük, model çalıştırma ve panik yolu aransın. `Vec` türünün varlığı tek başına çalışma anında tahsis kanıtı değildir. Hazır kapasiteyi ve onu aşabilecek her dalı incele. Son `Arc` referansını ses iş parçacığında bırakmak pahalı bir nesnenin serbest kalmasını tetikleyebilir. Büyük eski filtre ve modellerin yok edilmesini ayrı işçiye devret.

Kullanıcı arayüzünün her alanı ayrı atomik sayı olsa bile değişen alanların tamamı aynı profile ait olmayabilir. Ayarları tutarlı bir set olarak hazırla. Blok başında tek bir `generation` seç. Kazanç rampasını ayrıca kare bazında yürüt. Grafik yenilemesi yavaşlasa da ses sürsün. Arka plan uygulamaları ve masaüstü efektleri bu teslim süresine bağlanmasın.

### 11.2 · Kare, süre ve bellek hesabı

```text
kare_sayısı  = örnek_hızı × süre_saniye
skaler_örnek = kare_sayısı × kanal_sayısı
PCM_bayt     = kare_sayısı × nBlockAlign
kuyruk_ms    = 1000 × hazır_çıkış_karesi / gerçek_çıkış_hızı
```

| Hız | 10 ms kare | Stereo f32 bayt | 8 kanal f32 bayt | 12 kanal f32 bayt |
|---:|---:|---:|---:|---:|
| 44,1 kHz | 441 | 3.528 | 14.112 | 21.168 |
| 48 kHz | 480 | 3.840 | 15.360 | 23.040 |
| 96 kHz | 960 | 7.680 | 30.720 | 46.080 |
| 192 kHz | 1.920 | 15.360 | 61.440 | 92.160 |

Paketli 24 bit PCM ile 32 bit kapta 24 geçerli bit aynı bellek adımına sahip olmayabilir. Dönüştürmeden önce `nBlockAlign`, geçerli bit, işaret uzatma, örnek türü ve tampon uzunluğunu doğrula. Hatalı uzunluğun sağlam önceki karışım üzerine kısmi yazılmasına izin verme. Son aşamada daha düşük tamsayı çözünürlüğüne gerçekten iniliyorsa bir kez uygun dither değerlendir. Ara basamakların her birine gürültü ekleme.

**Özel örnek.** 48 kHz’de 3 ms = 144 kare. 44,1 kHz’de 3 ms = 132,3 kare. İleri bakışa en az 3 ms gerekiyorsa 133 kare seç ve gerçek gecikmeyi 133/44.100 saniye olarak raporla. Sürekli paketleme zamanında kesirleri her döngüde atma. Kümülatif kare sayacı veya kesirli birikim kullan.

### 11.3 · Üç ayrı tampon sorunu

**Yetersiz veri — underrun.** Oynatma 480 kare bekliyor, 312 hazır. 168 eksik kareyi say. Geçerli kısmı işle. Uygunsa kalan son geçerli örneklerde kısa azaltma yap, eksik bölümü sessizlikle doldur. Başka zamana ait 168 kareyi tekrar etme. Veri döndüğünde geçişi yumuşat.

**Aşırı veri — overrun.** Üretici tüketiciden hızlı. Canlı konuşma için gecikmiş veri değerini yitirebilir, kayıt için aynı veriyi kaybetmek kabul edilemez olabilir. Canlı akışta zaman sınırını aşan tam paketleri tüketici tarafında güvenli bir politikayla düşür, kaç kare atıldığını kaydet. Tek üreticili tek tüketicili kuyrukta üreticinin izinsiz biçimde okuma işaretçisini değiştirmesine izin verme.

**Düzensiz veri — jitter.** Ortalama hız doğru olsa da paketler kümeler hâlinde gelir. En yavaş teslim aralıklarını ve kuyruk tabanını kaydet. Ön dolumu artırmak bazı kısa gecikmeleri örtebilir. Aynı hesap yükünde kuyruk sürekli tek yöne gidiyorsa daha büyük tampon çoğunlukla sorunu yalnız erteler.

### 11.4 · Nominal hız farkı ve saat kayması

48 kHz girişten 192 kHz çıkışa gitmek 4× nominal örnekleme dönüşümüdür. Gerekli filtreleme ve gecikme hesabı vardır. Giriş ve çıkış ikisi de 48 kHz görünürken iki ayrı donanım saatinin küçük hız farkı ise uzun sürede kuyruğu kaydırır.

**HESAP.** 50 ppm fark, milyonda 50 oranıdır. 48.000 × 50 / 1.000.000 = 2,4 kare/saniye. 240 karelik kullanılabilir tampon payı varsa yaklaşık 100 saniyede tükenebilir. Kullanıcı “her bir buçuk dakikada bir çok kısa atlıyor” diyorsa bu varsayımı test et. Tek bir ölçümle kök neden ilan etme.

**Uygulama önerisi**

1. Giriş ve çıkışın ayrı konumlarını aynı zaman tabanına taşı. Donanım konumunu kendi frekansıyla dönüştür. WASAPI’nin verdiği QPC konumu 100 ns birimine çevrilmiş olabilir. Ham `QueryPerformanceCounter` tikleriyle doğrudan çıkarma yapma. [GetBuffer](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudiocaptureclient-getbuffer) · [GetPosition](https://learn.microsoft.com/en-us/windows/win32/api/audioclient/nf-audioclient-iaudioclock-getposition)
2. Geçersiz zaman damgalarını, uyku dönüşünü ve aygıt değişimi dönemlerini eğim hesabından çıkar. Saniyeler boyunca tampon eğilimini ölç.
3. Kuyruk hedefin üstünde büyüyorsa çıkış karesi başına tüketilen giriş karesini çok az artır. Ters oran tanımı kullanıyorsan işareti de tersine çevir. Birim testinde yapay +50 ve −50 ppm senaryolarını uygula.
4. Düzeltmeyi yavaş değiştir, sınırla ve integratörün hata altında büyümeye devam etmesini önle. Nominal 44,1→48 kHz dönüşümünü küçük ppm denetleyicisine bırakma.
5. Büyük kesintide normal düzeltimi zorlamak yerine durum yenile, kontrollü ön dolum yap ve yeni zaman referansı kur. Uyarı ve yeniden başlama sayılarını sakla.

### 11.5 · Yapay zekâ gecikince müzik neden bozulmamalı?

Örneğin ses döngüsü 480 kare, model 1.536 kare istiyor. Üç paket 1.440 eder, 96 eksiktir. Dördüncü paketle toplam 1.920 olur. Model 1.536 alır, 384 kuyrukta kalır. Fazla 384 kareyi atmak veya her üç pakette 96 kare sıfır eklemek periyodik bozulma yaratır. Model örtüşmeli pencereler kullanıyorsa ayrıca pencere uzunluğu ve ilerleme sayısını ayır.

Her işçiye ayrı sınırlandırılmış kuyruk veya açıkça tanımlı çok tüketicili tasarım ver. Görsel analiz geride kalırsa eski görsel veriyi at. Ana sesi onun için bekletme. Restorasyonun kuru yedeğini aynı gecikmede tut. Sonuç belirlenen sunum karesine yetişmezse o pencereyi zaman uyumlu kuru yoldan geçir. Eski sonucu daha sonra yeni cümle üzerine bindirme.

### 11.6 · Klasördeki hız ölçümlerinin doğru yorumu

**KAYIT** [D02, 55–75](#d02). Her ayar öncesi 20 ısınma bloğu ve ardından 5.000 adet 10 ms’lik stereo blok işlenmiş. CPU bir mantıksal çekirdeğe göre verilmiş.

| Durum | Ortanca ms | p95 ms | p99 ms | Tek çekirdek | 10 ms üstü |
|---|---:|---:|---:|---:|---:|
| Nötr | 0,0522 | 0,0567 | 0,0647 | %0,500 | 0 |
| 3D | 0,4370 | 0,4875 | 0,5416 | %4,125 | 0 |
| EQ | 0,0866 | 0,0930 | 0,1083 | %0,781 | 0 |
| Amp | 0,0496 | 0,0522 | 0,0637 | %0,469 | 0 |

**Ayrı tekrar** [D05, 36](#d05) 3D için p95 0,4749 ms ve %3,875 bildiriyor. İki ölçümü tek bir oturum gibi birleştirme. 3D p99 0,5416 ms, 10 ms blok süresinin %5,416’sıdır. Bu, tüm bilgisayar CPU kullanımı değildir. Mevcut sonuçlar birleşik 3D + EQ + Dub + GPU yükünü de tek başına ölçmüyor.

Dört durumda ilk DSP tepkisi 1,250 ms görülmüş. 48 kHz’de bu 60 karedir. 1,250 ms’yi p95 blok hesabına körlemesine ekleyip kulaklık gecikmesi diye sunma. Bazı gecikmeler örtüşür, bazıları ölçülmemiştir. Eski 20/80 ms tampon istekleri ve 65 ms kuyruk hedefi de ayrı sürümlerdeki tasarım sayılarıdır. [D04, 68](#d04) · [D08, s. 7](#d08)

### 11.7 · Sürekli takılma için ölçülecek beş grafik

1. **Hazır kare ve hedef doluluk.** Test süresince testere dişi oluşuyor mu, eğim hangi yönde?
2. **Ses iş parçacığı çalışma ve bekleme süreleri.** p50, p95, p99, en kötü süre ve kaç teslimin kaçtığı birlikte görünmeli.
3. **Kaynak ve çıkış kare indeksleri.** Boşluk var mı, aynı kare tekrar mı gönderilmiş?
4. **Model kuyruğunun yaşı.** Geç paket anında ses kuyruğu da mı düşüyor?
5. **Arayüz, disk ve aygıt olayları.** Anlık takılmanın hemen öncesinde profil yükleme, büyük tahsis veya aygıt biçimi değişmiş mi?

Önce tek bir olayın zamanını grafiklerle eşleştir. `timeBeginPeriod(1)` çağrısı, öncelik artırma veya bir blok daha ekleme ancak sorunun kaynağıyla ilişki kurulduğunda değerlendirilmeli. Düzensiz bir kilidi daha yüksek öncelikte beklemek onu ortadan kaldırmaz.

<a id="b12"></a>

## 12 · Film, konuşma netliği ve canlı dublaj

### 12.1 · Önce hangi sesi değiştirdiğini belirle

| Denetim | Hedefi | Yanlış yorumlandığında |
|---|---|---|
| Dialogue clarity | 240–4.200 Hz bölgesindeki konuşma ipuçlarını vurgular | Stereoda ortadaki enstrümanları da etkileyebilir |
| Center level | Ayrık merkezin seviyesini değiştirir | Boş merkezde vokal ortaya çıkmaz |
| SpeechMask | Dublaj sırasında özgün konuşma bileşenini seçici azaltmaya çalışır | Başka kanallardan gelen özgün dil duyulmaya devam edebilir |
| Duck | Özgün program sesini azaltır | Dublajın kendi ses düzeyinin arttığını sanabilirsin |
| TTS kazancı | Üretilen konuşmanın kendi düzeyi | Ana program ile toplam tepesi ayrıca ölçülmeli |
| Speed | Oynatma süresi ve kuyruk ilişkisini değiştirir | Dudak eşleşmesini tek başına garanti edemez |

**KAYIT** 1.3.10’da `Listening profile` ayarları çalışan 3D yoluna bağlı. Merkez −12 ile +6 dB, iki kulak trimi ayrı ayrı −12 ile 0 dB. Stereoda ortak kısım, 5.1 ve 7.1’de ayrık merkez işleniyor. Ana 3D kapalıyken bu profile ait ayarın etkisiz olması arıza olmayabilir. [D02, 35–41](#d02)

### 12.2 · 5.1 taşıyıcıda gerçekten konuşma var mı?

**KAYIT** [D05, 17–29](#d05). 48 kHz, 12.000 kare yani 250 ms, 1 kHz sinüs, 0,1 tepe. Netlik %100, merkez 0 dB. SpeechMask 0,90 ayrı bir kopyada sınanmış. Sayılar giriş ve çıkış arasındaki en büyük mutlak örnek farkıdır.

| Girdi | Netlik farkı | SpeechMask farkı |
|---|---:|---:|
| Stereo, ön çift | 0,099684 | 0,089741 |
| 5.1, ön çift | 0 | 0 |
| 5.1, merkez | 0,099684 | 0 |
| 7.1, ön çift | 0 | 0,044871 |
| 7.1, merkez | 0,099684 | 0,064614 |

5.1’de merkez doluyken netlik işleminde fark var, SpeechMask farkı sıfır. Bu kritik satır, genel ses kısmanın varlığından bağımsız bir hata deneyi sunuyor. 5.1→stereo yolu önce sekiz kanala genişletildiği için aynı bulguyu bu kola genelleme. Merkez boşken netliğin sıfır fark vermesi, ayrık merkezi hedefleyen bir tasarımda beklenebilir.

Üretimde “merkez varsa mutlaka orada konuşma vardır” varsayımıyla çalışma. Aynı kanalda müzik, efekt veya sessizlik bulunabilir. Kullanıcıya ayrı bir “stereo ortak bileşen” denemesi sunulacaksa seçimin merkez müziğini de etkileyebileceğini belirt. Kendiliğinden değişen bir algoritma için kanallar arası geçişte kararsız seçim ve seviye sıçramasını ölç.

### 12.3 · #10 için açık çıkış sözleşmesi

Kayıtta Windows nesne yolu kapalı veya ilk blok öncesinde başarısız olduğunda mono dublaj örneği her kanala kopyalanmış. 0,25 değerli tek kare, dört örnek biçiminde 6/6, 8/8 ve 12/12 kanalı doldurmuş. **Önerilen düzeltme** ortak bir konuşma karışım hattı, yani `DialogueBus` kullanmak.

```text
Mono çıktı             → konuşma bir kez mono kanala
Gerçek ve kullanılabilir FC → konuşma yalnız FC’ye
FC yok, FL ve FR var   → aynı konuşma belirlenmiş katsayıyla ön çifte
LFE, arka, yan ve üst  → doğrudan eklenen dublaj katkısı sıfır
Maske tanınmıyor       → kontrollü stereo isteği veya açık hata
```

Stereo için ilk deneyde her tarafa `1/√2` katsayısı uygulanırsa 0,25 giriş iki kez yaklaşık 0,176777 olur. Elektriksel kanal enerjileri toplamı korunur. İki hoparlörün odada toplanması ve kulaklık algısı ayrıca değerlendirilir. Gerçek FC varsa 0,25 doğrudan merkezde kalır.

**Örnek beklenen katkılar**

```text
0x3       [0,176777  0,176777]
0x60F     [0  0  0,25  0  0  0]
0x63F     [0  0  0,25  0  0  0  0  0]
0x560F    [0  0  0,25  0  0  0  0  0]
0x2D63F   [0  0  0,25  0  0  0  0  0  0  0  0  0]
```

Sıfır koşulu yalnızca **yeni eklenen dublaj katkısına** aittir. Filmdeki mevcut çevre kanallarını, efektleri ve bası silme. Testi önce boş yatakta, sonra her kanalda farklı bir referans varken uygula. Duck ve limiter kapalı, sabit doğrusal testte `dub_açık − dub_kapalı` farkına bak. Sonra gerçek korumalı koşulu ayrıca dene. İkinci koşulda bağlı limiter diğer kanalların seviyesini değiştirebilir.

### 12.4 · #11 için karşı örnek ve kapanış

1. Aynı süre ve düzenle 5.1→5.1 yolunu aç. Ayrı testlerde yalnız FC, yalnız ön çift, yalnız LFE ve yalnız çevre kanallarını besle.
2. Genel Duck değerini sabitle. SpeechMask etkisini bağımsız ölç. “Sinyal değişti” ölçütü tek başına yetmez. Hedef konuşma bileşeninin gerçekten azaldığını etkin seviye ve beklenen yöndeki farkla göster.
3. FC dışındaki korunan kanallara aynı zaman aralığında ikinci bir işaret koy. İstenmeyen değişiklikleri kanal kanal kontrol et.
4. 5.1→stereo, 7.1→stereo ve 7.1→7.1 için aynı testi ayrı ayrı yürüt. Boş merkez davranışını kullanıcı seçimine göre açıkça tanımla.
5. Sinüs deneyi sonrasında gerçek konuşmalı, kullanım hakkı bulunan örneklerle sözcük anlama ve özgün dil sızıntısını değerlendir. Bir sinüs konuşma algısı ölçemez.

### 12.5 · Dublaj ile ana sesin birlikte taşması

Ana program bir anda 0,70, TTS aynı anda aynı kanala 0,45 katkı yapsın. Toplam 1,15 yani yaklaşık +1,21 dBFS. İki kaynak da kendi başına tam ölçeğin altında. Özgün akışa 6 dB Duck uygulanırsa yaklaşık `0,70 × 0,5012 + 0,45 = 0,8008` olur. Bu yaklaşık −1,93 dBFS örnek tepesidir. Önerilen −2 dBTP son tavanına uyduğu hâlâ gösterilemez.

**Önerilen sıra**

TTS başlangıcını zamanla, gerekliyse özgün konuşmayı azalt, Duck eğrisini başlat, dublajı doğru kanala ekle, toplamı ölç ve tek ortak korumadan geçir. Nesne ve normal PCM Windows’ta ayrı ayrı birleşiyorsa her dalda pay ayır. Son birleşimi gözleyemiyorsan “toplam dBTP bilinmiyor” göster.

### 12.6 · İlk heceyi ve son sözcüğü koru

```text
Kaynak zaman damgası → konuşma algılama → metin tanıma → çeviri
→ ses sentezi → hız ve süre planı → oynatma kuyruğu → ilk duyulan kare
```

- Üretilen konuşmayı `utterance_id`, `route_generation`, `start_pts`, `next_frame` ve `accepted_frames` ile izle. Kuyruğa teslim, işletim sisteminin kabulü ve gerçekten duyulma ayrı aşamalardır.
- Nesne yolu ilk bloktan önce açılamazsa PCM kolu bir kez devreye girebilir. İlk blok kabul edildiyse baştan tekrar çalma. Kesin kalan konum biliniyorsa oradan kontrollü devam et. Bilinmiyorsa tekrarı önleyip kaybı bildir.
- Cümle geç kalmışsa sınırsız hızlandırma yerine önceden seçilmiş gecikme sınırını kullan. Süresi geçmiş cümleyi atlama kararı, kaçırılan kelime ve geri dönüş açıkça kaydedilsin.
- TTS üretilemezse özgün sesi kısık bırakma. İptalde ve sessizlikte Duck’ın birim kazanca döndüğünü test et. Aynı konuşma tekrar ASR girişine girmesin.
- [D05, 15](#d05) manuel hızın 0,75–2,00×, otomatik kuyruk düzeltmesinin en fazla 1,28× ve dublaj kazancının 1,0 olduğunu bildiriyor. Bu iki hızı birbirine çarpıp uygulanan hızı tahmin etme. Etkin değeri gerçek koddan oku.

### 12.7 · Türkçe için önemli seçimler

[D02, 5–25](#d02) kayıtlarına göre hızlı yerel listede Türkçeye çeviri için M2M100 veya Hy-MT3 değerlendirilebilir. `OPUS TR→EN` ters yöndedir. On konuşmacı profili aynı ses motorunu kullanır. Türkçe kısa sentezlerin çalışması uzun filmde tüm telaffuzların doğru olduğunu göstermez.

**#12–#13** için paket, kaynak dil, hedef dil, ses profili ve sağlayıcı aynı doğrulayıcıdan geçsin. EN→CS ve EN→FI katalog ile menü arasında denetlensin. EN→DE paketi seçiliyken hedef Türkçeye dönerse Test düğmesi, Save ve canlı akış aynı gerekçeyle uyumsuzluğu göstermeli. **#14** için araç ipucunda Duck’ın özgün sesi azalttığını, Speed’in oynatma hızını değiştirdiğini yaz.

Kısa testlerde yerel çalışmış bir yolun her çevrimiçi hizmette denendiğini ileri sürme. Ağ testi metin gönderebilir ve ücret oluşturabilir. Denemede kişisel konuşma yerine izinli, sabit örnek kullan. Türkçe İ/ı, ş, ğ, birleşik Unicode, sayı, özel ad, tarih ve olumsuzluk cümlelerini ayrı kontrol et.

<a id="b13"></a>

## 13 · Stereo, kulaklık, 3D ve Atmos

### 13.1 · Genişlik neden bazen ayrıntı gibi duyulur?

```text
Mid  = (L + R) / 2
Side = (L − R) / 2
L' = Mid + w × Side
R' = Mid − w × Side
```

`w = 1` kimlik dönüşümüdür. `L = R` ise Side sıfırdır. `L = −R` ise bütün bilgi Side’dadır. Böyle bir kaydı monoya topladığında içerik kaybolabilir. Genişletme basit bir vokal ayırıcı değildir. Her aynı fazlı merkez öğe Mid’e girer.

İdeal ve tam simetrik M/S genişletmesinde `(L′+R′)/2 = Mid` kalır. Yalnız genişlik değiştirdin diye bu özel doğrusal işlemde mono toplamın değişmesini bekleme. Fark bulunuyorsa sonraki limiter, gecikme, eşleşmeyen filtreler, doygunluk veya kanal hatasını araştır. Gerçek hoparlörlerde çapraz duyum da sonucu etkiler.

[D04, 57–68](#d04) 1.3.8 deneyinde merkez içeriğin yan/orta oranının `0 → 0,49136 → 0`, stereo örneğin `0,34297 → 0,51654 → 0,34297` olduğunu kaydediyor. Bu, ilgili 3D işlemenin bu sinyallerde yan bileşeni değiştirdiğini gösterir. Ortaya çıkan sahnenin daha doğru olduğu sonucunu ayrıca sınamak gerekir.

### 13.2 · Kulaklıkta ince ayar sırası

1. Kulağa oturuşu, sol/sağ yönü ve fiziksel dengeyi düzelt. Tek bir merkez konuşma örneğiyle başla.
2. Ana uzamsal işlemciyi seç. Oyun kendi kulaklık HRTF’sini veriyorsa ikinci işlemciyi kapatıp ilk karşılaştırmayı yap. Aynı sesi iki sanal odadan geçirme.
3. Denge için baskın tarafı küçük adımlarla azalt. Belgelenen trim aralığı −12…0 dB. Yeni veya belirgin tek taraflı işitme farkını yazılımla gizleyip test düzeyini yükseltme.
4. `Head size` için kayıtta ±%20, `Ear cues` için ±%30 ayar var. Sıfırdan başla. Bir seferde tek parametreyi küçük adımlarla değiştir. Ön/arka, sol/sağ ve yükseklik yanıtlarını kaydet. Bunlar ölçülmüş kişisel HRTF oluşturmaz.
5. Oda ve hareket en son. Yön testinde önce sabit kaynak kullan. En geniş his veren profilin en az hata yapan profil olup olmadığını ayrıca kontrol et.

**Teknik ayrıntı.** ITD iki kulak arasındaki zaman farkı, ILD seviye farkıdır. 655,82 µs, 48 kHz’de yaklaşık 31,48 örnek, 192 kHz’de 125,92 örnek eder. Eski 60 örnek sınırı 192 kHz’de yalnız 312,5 µs taşır. [D05, 52–60](#d05) düzeltme kaydında 512 örneklik halka tampon ve altı hızda süre doğrulaması var. Filtre kuyruğu, kesirli gecikme ve en uzun desteklenen süreyi birlikte boyutlandır.

### 13.3 · Atmos, VTOS ve Windows nesne sayıları

| Kayıt | Anlattığı kapasite | Kanıt sınırı |
|---|---|---|
| VTOS 200 yuva | Projenin kendi PCM24 sahne biçimindeki kapasite | Her oyundan 200 ayrı nesne alındığını göstermez |
| Windows 128 dinamik yuva | Belirli cihaz ve biçimde sorgulanmış kullanılabilir üst kapasite | Aynı anda 128 nesne çalındığı anlamına gelmez |
| Dublaj için bir nesne | Uygulamanın ürettiği mono konuşma sabit öne gönderilmiş | Oyun veya filmdeki bağımsız nesne metaverisini çözmez |
| 7.1.4 sahne kodu | Kütüphane içinde bir işleyici | Canlı ses yolunun her kullanımında çağrıldığı gösterilmemiş |
| 5.1.2 ve 7.1.4 çıkış hazırlığı | Mevcut PCM’den yükseklik türeten yazılım yolu | Fiziksel üst hoparlörlerin doğru çaldığı açık kalmış |

Kaynaklar [D03, 98–155](#d03), [D04, 49–55](#d04), [D02, 43–53](#d02) ve [Microsoft Spatial Sound](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound).

Sıradan stereo PCM’yi haritada hareket ettirirken aynı frekans aralığındaki müzik ve efektler de taşınabilir. Özgün helikopter, yağmur ve diyalog nesneleri karışık sinyalden kendiliğinden ayrı hâle gelmez. Soundbar kontrolünde üç bilgiyi ayrı doğrula. Seçilen parça ne taşıyor, oynatıcı hangi biçimi gönderiyor ve alıcı hangi giriş biçimini gördüğünü bildiriyor? Bir menüde “Atmos” yazması bu zinciri tamamlamaz. [D04, 19–36](#d04)

### 13.4 · Klasördeki karşılaştırma gerçekte neyi ölçüyor?

**KAYIT** [D02, 77–96](#d02). Etkin Dolby Atmos for Headphones biçimi görülen Windows çıkışında önde ±30° iki konum seçilmiş. Her yönde 24 darbeden 512 örneklik kısa yanıt çıkarılmış. Artık enerji iki yönde %1,05 ve %1,17. Belgede %1,5 üzeri veya yönsüz yanıt reddediliyor.

| Yakın ve uzak kulak enerji farkı | Birinci yön | İkinci yön |
|---|---:|---:|
| O anki Windows çıkışı | 10,01 dB | 9,99 dB |
| Volume Tools Balanced Studio | 6,03 dB | 6,03 dB |

Bu sayıların büyük olması tek başına doğru konum, kaliteli ton veya tercih anlamına gelmez. Windows zincirinde başka işlemler de etkili olabilir. RMS farkı 0,1 dB altına getirilmiş. Bu da algılanan yüksekliğin her dinleyicide eşit olduğunu ispatlamaz. Dört saniyelik örneğin tarayıcıda otomatik sınanması insan dinleme sonucu sağlamaz.

<a id="b14"></a>

## 14 · Kayıplı ses, bozuk kayıt ve yapay zekâ restorasyonu

### 14.1 · Önce bozulmanın türünü tanı

| Bulgu | Yanlış müdahale | Daha iyi ilk adım |
|---|---|---|
| Tepe düzleşmiş | Daha fazla limiter | Orijinali ara, varsa daha iyi kaynağa dön, tahmini declip’i ayrı kopyada incele |
| Sessiz yerlerde tıslama | Her şeyi +20 dB yapmak | Sinyal ve gürültü aralığını ölç, hafif azaltımı konuşma sonlarında dinle |
| Kısa çapak veya eksik örnek | Tüm programa ağır EQ | Olay konumunu işaretle, kısa onarımı referansla karşılaştır |
| Yüksekler metalik ve dağınık | Kuvvetli exciter | Önce kaynak ve çift kodlamayı araştır, renk işlemlerini kapat |
| Üst frekanslar sınırlı | Otomatik “MP3 bulundu” kararı | Kaynak türünü ve örnek hızını dosya bilgisinden doğrula |
| Vokal uzakta | Körlemesine daha çok yüksek frekans | Faz, kanal düzeni, merkez, müzik seviyesi ve mesafeyi kontrol et |

### 14.2 · Spektrum okuyarak yapılabilecekler

[D10, 74–97](#d10) 4.096 örneklik Hann penceresi ve bir üst frekans tahmini öneriyor. 48 kHz’de bu yaklaşık 85,33 ms analiz penceresi ve 11,72 Hz frekans kutusu aralığıdır. Bu aralık, iki yakın tonun her koşulda ayrı algılanacağını garanti etmez. Pencere seçimi ve sızıntı sonucu etkiler.

Ölçümü birden çok etkin pencerede yap. Sessizlik, yalnız bas içeren kesit veya doğası gereği dar bantlı bir konuşma kesiti sahte kesim verebilir. `20 log10(|X|)` genlik spektrumudur. Güç ortalaması isteniyorsa uygun pencere ve bant normalizasyonundan sonra doğrusal güçleri toplayıp `10 log10` ile dönüştür. Genişliği farklı bantları toplam güç mü, ortalama spektral yoğunluk mu karşılaştırdığına göre etiketle.

Bir kesim noktası dosyanın hangi hizmetten geldiğini, kodlayıcısını veya bit hızını benzersiz belirleyemez. Bilinmeyen içerik için çıkış “üst bant enerjisi düşük, güven sınırlı” olabilir. Bu bulgu tek başına otomatik sert EQ başlatmamalı.

### 14.3 · Restorasyon için deney düzeni

1. Kullanım hakkı bulunan temiz kaynak ve onun karşılaştırılabilir bozulmuş kopyasını ayır. Aynı kişiyi veya aynı parçayı hem ayar seçimine hem nihai değerlendirmeye koyma.
2. Üç çıktı oluşturulacak biçimde tasarla. İşlenmemiş bozuk kaynak, hafif DSP ve isteğe bağlı model. Referans varsa erişilebilir tut.
3. Örnekleme hızını, ilk geçerli kareyi, gecikmeyi ve seviyeyi eşleştir. Üst frekans enerjisi artışını kalite puanı gibi raporlama.
4. Konuşmada “s”, “ş”, “ç”, “t” ve nefeslere bak. Müzikte kuyruklar, oda, vurmalı başlangıcı ve stereo merkez bozuluyor mu dinle. Yeni uğultu, çift ses veya yapay parıltı oluşuyorsa profili geri çek.
5. Yalnız istenen bantta düzeltme amaçlanıyorsa korunacak alt banttaki farkı ayrıca ölç. Kötü durumda modelin etkisini azalt veya gecikmesi eşlenmiş kuru yolu seç.

Kayıplı kodlamada atılan örneklerin tam değerleri her zaman geri bulunamaz. Sonucu FLAC’a yazmak daha sonraki kayıplı kodlamaları önleyebilir. Geçmişte kaybolmuş bilgiyi geri getirmez. “Tahmini üst bant” ve “işlenmemiş kaynak” kullanıcının ayırt edebileceği seçimler olmalı.

### 14.4 · RTF ve gecikme ayrımı

`RTF = işlem süresi / işlenen ses süresi`. 1 saniyelik veri 30 ms’de işlenirse RTF 0,03’tür. Modelin bu işi yapmadan önce bir saniyelik bağlam beklemesi gerekiyorsa ilk sonucu yalnız 30 ms’de duyamazsın. İlk açılış, giriş toplama, işlemciye veya GPU’ya aktarma, sonuç kuyrukları ve oynatma ayrıca ölçülür.

[D12, 43–49](#d12) içindeki 0,03 RTF ve yaklaşık 200 MB bellek ifadeleri için cihaz, model, pencere, modül birleşimi ve ölçüm günlüğü istenmeli. İlk çalışma ile ısınmış çalışma ayrı raporlanmalı. Paylaşılan GPU aynı anda arayüz ve model çalıştırıyorsa en kötü gecikme de ölçülmeli. Kullanıcıya “model yetişmediği için bu aralıkta normal DSP kullanıldı” bilgisi verilebilir.

<a id="b15"></a>

## 15 · Ses kalitesini ölçmek ve dürüst karşılaştırmak

### 15.1 · Ölçüm paneli

| Gösterge | Hesap veya yöntem | Yanlış çıkarımı önleyen ayrıntı |
|---|---|---|
| Örnek tepesi | Kanal başına `max(abs(x))` | Ölçüm penceresini ve aşamayı yaz |
| Gerçek tepe | Doğrulanmış yeniden örneklemeli ölçer | En yüksek kanal, hız ve ölçer sürümü kaydedilsin |
| Taşan örnek oranı | `abs(x) > 1` sayısı / incelenen skaler örnek | Tam sınırdaki örnekleri ve gerçek kırpma sayısını ayrı tut |
| Taşan kare oranı | En az bir kanalı taşan kare / toplam kare | Kanal sayısı değişince örnek sayısıyla karıştırma |
| RMS | `sqrt(Σx²/N)` | Kanal, süre, DC’nin dahil olup olmadığı ve referans belirtilsin |
| Crest factor | `20 log10(tepe / RMS)` | Tepe ve RMS aynı kesite ait olsun, sessizlikte hesaplama |
| LUFS-M | Son 400 ms | Kısa bir vurgunun yakın etkisi |
| LUFS-S | Son 3 saniye | Cümle ve sahne kararı |
| LUFS-I | Başlangıçtan sona kapılı program ölçümü | Kesit veya tam program sınırını yaz |
| LRA | Program yükseklik dağılımı | Çok kısa örnekten bütün film sonucu çıkarma |
| GR | Uygulanan azaltımın büyüklüğü | Kompresör, Duck, limiter ve otomatik seviye ayrı |
| Geçiş hatası | Hizalanmış referans ile olay penceresi farkı | İçeriğin doğal atağını hata sayma |
| Sızıntı | Sessiz olması beklenen hedefteki dublaj bileşeni | Karışımda zaten olan programı çıkar veya ayrı kol ölç |

[EBU Tech 3341](https://tech.ebu.ch/docs/tech/tech3341.pdf) momentary, short-term ve integrated ölçümleri tanımlar. [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I) program yüksekliği için K ağırlıklandırma, kanal ağırlıkları ve kapılama yöntemini açıklar. Uygulamada doğrulanmış bir ölçer seç. 400 ms bloklar ve %75 örtüşme, bütünleşik ölçümün yalnız bir parçasıdır. Basit RMS’ye LUFS adı verme. LFE’nin program yüksekliği hesabındaki rolüyle tepe denetimini ayır. Fiziksel kanala gidecek LFE için de tepe izle.

**Yayın standardı ve dinleme profili.** [EBU R 128](https://tech.ebu.ch/publications/r128) ortalama program için −23 LUFS önerir. Bu rehberde bütün filmleri, oyunları ve müzikleri bu değere veya eski taslaktaki −9 LUFS’a zorlayan bir kural yok. Kaynak hedefi, içerik biçimi ve kişisel dinleme seviyesi ayrı kararlardır.

### 15.2 · Gerçek tepeyi gözünde canlandır

Örnek noktalarının hepsi sınırın altında kalsa bile aralarındaki sürekli dalga daha yükseğe çıkabilir. Hesap örneği olarak örnekleme hızının dörtte birindeki ideal bir sinüsü 45° başlangıç fazıyla düşün. Tepe genliği 1,20 ise örnek noktalarının mutlak büyüklüğü yaklaşık `1,20/√2 = 0,8485` olur.

- Örnek noktaları yaklaşık −1,43 dBFS görünür.
- İdeal sürekli dalga tepesi tam ölçeğin yaklaşık 1,58 dB üzerindedir.
- Gerçek ölçerin sayısı filtreye ve sınırlı kayıt kenarlarına bağlıdır. Bu, ölçer sonucu uydurma gerekçesi vermez. Örnekleme fazının etkisini gösteren matematik örneğidir.

### 15.3 · Başlangıç, kararlı bölüm ve bitiş ayrı ölçülmeli

PDF’nin sabit durum karşılaştırmasında ilk 100 ms çıkarılmış. Kararlı filtre davranışını kıyaslamak için makul bir tercih. Patlama şikâyetinde aynı veriyi dışlamak en önemli olayı kaçırabilir.

| Pencere | İzlenecek nokta |
|---|---|
| İlk geçerli kareden önce | Ön dolumun tanımlı sessizliği ve eski verinin yokluğu |
| İlk 0–10 ms | İlk örnek, kazanç rampası, ilk limiter tepkisi |
| 10–100 ms | Filtre oturması, HRTF kuyruğu, ilk hece |
| 100 ms sonrası | Kararlı tepe, RMS, ton yanıtı ve sürekli azaltım |
| Son 100 ms ve kuyruk | Sıfıra dönüş, kalan yankı, çift bitiş veya kesilen son sözcük |

Sürgü değişince eski ölçüm geçmişi yeni ayar için uyarı vermesin. Her blokla `generation` ve gerçek kare aralığını taşı. Yeni neslin ilk darbesini kullanıcı arayüzü henüz yenilenmemiş olsa bile sakla. Son beş saniye geçmişini ayar nesliyle süz. [D08, s. 8](#d08) · [D11, 493–498](#d11)

### 15.4 · Aynı dosyayı karşılaştırmanın dört yöntemi

**Null testi.** Giriş ile çıkışı tam gecikmeye göre hizala ve çıkar. Gerçek bit düzeyinde aktarım iddiası varsa örnek türü, hız, sıra ve içerik aynı olmalı. Dither, SRC veya etkin DSP varken sıfır fark bekleme. Kayan noktalı nötr yolda bir mühendislik toleransı belirle. Örneğin değişmeyen biçimde en büyük mutlak hata 10⁻⁶ altında hedeflenebilir. Matematiksel eşdeğerlik ile bire bir bayt eşitliğini ayrı raporla.

**Frekans yanıtı.** Tek tek kanallarda filtre açık ve kapalı durumu ölç. Düşük seviyede kararlı kazanç, faz ve grup gecikmesine bak. Sonra daha yüksek girişte doğrusal olmayan işlemi ayrı değerlendir. Sınırlayıcı çalışırken alınan cevabı sabit EQ grafiği sanma.

**Bozulma.** Giriş frekansı ve seviyesi bilinen bir ölçümde temel bileşen ile harmonikleri ayır. THD, ölçülen harmonik RMS değerlerinin kareleri toplamının karekökünün temel RMS’ye oranıdır. THD+N hesabına tanımlanan banttaki gürültü de girer. Analiz penceresini, bant genişliğini, örnek hızını ve hangi harmonikleri dahil ettiğini yaz. Giriş kaynağı zaten bozuksa boş geçiş ölçümüyle kıyasla. İki tonlu sayısal testte beklenmedik toplam ve fark bileşenlerini de araştır.

**Zaman.** Aynı referans noktasına bağlı giriş ve fiziksel çıkışı uygun ortak saatle kaydet. Uygun bir işaretin gecikmesini her tekrarda belirle. Sessiz aralık, hatalı eşleşme ve kanal farkını ayır. Medyan, p95 ve en kötü değeri yaz. Elektriksel ölçüm, mikrofonla akustik ölçüm ve Windows loopback ölçümü aynı kapsamı vermez.

### 15.5 · Daha yüksek olanı otomatik seçmemek için ABX

1. A ve B aynı içerikten ve aynı kare aralığından gelsin. Kesintisiz başlangıç, aynı örnekleme hızı, bilinen gecikme ve aynı fiziksel çıkış kullan.
2. Daha yüksek sürümü azaltarak seviye farkını öneri olarak 0,5 LU içinde tut. Çok kısa geçişlerde RMS ve tepeyi de kaydet. Kanal içi gecikmeleri tek tek sıfırlayıp uzamsal ipuçlarını yok etme.
3. Cihazda ek EQ ve uzamsal işlem sabit kalsın. Render edilmiş uzamsal dosyaya yeniden HRTF uygulama.
4. X her turda rastgele A veya B olsun. Dinleyici önce kimlik tahmini yapsın. Tercih, doğallık, yön ve anlaşılabilirlik sonra, ayrı sorularla alınsın.
5. Örneğin baştan belirlenmiş 12 bağımsız iki seçenekli turda salt şansla 10 veya daha fazla doğru olasılığı `(66 + 12 + 1)/4096 = %1,93`. 9 veya daha fazlası yaklaşık %7,30. Bunlar tek, önceden tanımlanmış karşılaştırmanın tek yönlü binom hesabıdır. Tekrarlı denemeleri veya seçilmiş en iyi oturumu aynı şekilde yorumlama.
6. 10/12 doğru, dinleyicinin farkı seçebildiğine işaret edebilir. Hangi sürümün daha kaliteli olduğunu veya herkesin o sürümü seçeceğini söylemez. Anlaşılır sözcük sayısını ve yön hatasını ayrıca değerlendir.

**Dinleme formu**

| Kesit | A/B seviye farkı | X tahmini | Tercih | Kaçan sözcük | Ön/arka hatası | Bas ve vokal dengesi | Yoruculuk |
|---|---:|---|---|---:|---:|---|---|
| Kısık konuşma | — | — | — | — | — | — | — |
| Yoğun sahne | — | — | — | — | — | — | — |
| Sabit yön | — | — | — | — | — | — | — |
| Başlat ve durdur | — | — | — | — | — | — | — |

<a id="b16"></a>

## 16 · Geliştirici test matrisi ve bitirme ölçütleri

Buradaki testler önerilen doğrulama planıdır. Tablodaki bir beklenen değer “çalıştırıldı ve geçti” anlamına gelmez. Yüksek genlikli tüm sayısal stres örnekleri yalnız bellek çıkışıyla çalıştırılmalı.

### 16.1 · Önce fiziksel çıkışı olmayan deneyler

| Kimlik | Girdi veya olay | Beklenen ölçülebilir sonuç |
|---|---|---|
| G01 | Birim kazanç, düz EQ, aynı biçim | Tanımlı gecikme sonrası referans eşleşir |
| G02 | Sessiz kaynak, ardından ilk güçlü kare | Sessizlikte otomatik kazanç büyümez, ilk kare kaybolmaz |
| G03 | Eski %400 hesabı, giriş 0,1 | Eski doğrudan modelde 0,681 ve yaklaşık −3,337 dBFS |
| G04 | Eski %600 hesabı, giriş 0,1 | Korumasız benzetimde 2,448 tepe, ilk taşma doğru yerde |
| G05 | Eski %1000, −60 ve −20 dBFS | Eski referans sırasıyla yaklaşık −10 ve +30 dBFS, çıkış cihaza gönderilmez |
| G06 | 125/100 tanılama oranı | İlgili genişletilmiş test kolunda 1,5625×, nötr doğrusal referansa göre fark oranı 0,5625 |
| G07 | Negatif pay, kullanıcı artış istiyor | Azaltma kararı korunur, sıfıra zorlanmaz |
| G08 | Yüzde altı ve üstü, klavye tekrarı | Dönüşüm monoton, olay başına izin verilen tek değişim |
| M01 | Eski matris, yalnız FL ve FR 0,8 | 0,8 tepe, aşım yok |
| M02 | Eski matris, FL/FR/FC 0,6 | 1,0243 tepe, ilk aşım matris |
| M03 | Eski matris, sekiz kanal 0,8 | 2,7314 ve yaklaşık +8,73 dBFS |
| M04 | Sekiz kanal, `0x63F` ve `0x560F` | Son iki kanal rolleri doğru, yanlış yükseklik yok |
| M05 | Kanal sayısı ve maske uyumsuz | Açık biçim hatası veya doğrulanmış yeniden anlaşma |
| M06 | Eski matris ile yeni matris farkı | Sürüm bilgisiyle gerekçelendirilmiş fark, eski hatayı zorunlu ürün davranışı yapma |
| P01 | İlk karede anlık tepe, sonra sessizlik | Koruma ilk darbeyi yakalar, yeni nesil ölçeri saklar |
| P02 | Örnekler arası tepe senaryosu | Son biçimde bağımsız dBTP sonucu, örnek tepesi ayrı |
| P03 | Yalnız sol kanalda tepe | Bağlı limiterın azaltımı tutarlı, merkez gereksiz kaymaz |
| P04 | Sürekli bas ve ardından darbe | Tepeden önce ve sonra seviye karşılaştırılır, takılı kalan azaltım yok |
| P05 | 1, 7, 64, 127, 480 ve değişken karelik paketler | Aynı kesintisiz akış, tanımlı toleransta aynı çıktı ve süre |
| P06 | NaN, sonsuz, yarım kare, geçersiz nesne | Geçersiz veri yayılmaz, karışım kısmen bozulmaz |
| P07 | 3D ve EQ aç/kapat, sürgü ters yön | Atlama ve çifte kazanç yok, hedef zamanında tamamlanır |
| P08 | İlk ve son karede işaret | Ön dolum ve kuyruk boşaltımı sonrasında iki işaret de beklenen yerde |
| D01 | 0,25 mono TTS, çok kanallı çıkış | Yalnız FC veya tanımlı ön çift, diğer doğrudan katkılar sıfır |
| D02 | 5.1 merkez konuşması, Duck sabit | SpeechMask hedefi azaltır, korunan kanallar korunur |
| D03 | Nesne yolu ilk bloktan önce ve sonra hata | İlk durumda tek PCM kopyası, ikinci durumda başa sarma yok |
| D04 | TTS bitemiyor veya iptal ediliyor | Özgün ses geri dönüyor, kalıcı kısılma yok |
| D05 | Hedef dil değişiyor | Test, Save ve canlı işlem aynı yapılandırmayı kabul veya reddediyor |
| Q01 | Yapay model gecikmesi ve kayıp paket | Ana ses beklemiyor, geç kalan paket yeni zamana karışmıyor |
| Q02 | ±50 ppm ve farklı blok uzunluğu | Doluluk sınırlı, dönemsel zorunlu atlama yok |
| Q03 | Tahsis sayacı ve uzun süreli yük | Kritik bölgede beklenmedik tahsis ve engelleyici bekleme yok |
| Q04 | Görsel tüketici durduruluyor | Grafik düşebilir, ana ses kesilmez |
| Q05 | VTOS kısa veri, bozuk boyut, geçersiz sıra | Yazmadan önce ret, mevcut geçerli karışım sağlam |

**Kesin ölçütleri baştan tanımla.** Tasarlanan korumalı profil için son PCM’de bağımsız doğrulanmış ölçerin gösterdiği maksimum değer seçilen tavanı geçmemeli. Karşılaştırmayı ekranın tek ondalığa yuvarlanmış sayısıyla yapma. Ölçerin belirsizliği varsa iç tavanı buna göre daha düşük seç. Örnek tepe, gerçek tepe, sert kesilmiş örnek, müdahale süresi ve dinleme kalitesini birlikte raporla. Tavanı tutturmak için bütün sinyali sessize alan bir çözüm geçemez.

### 16.2 · Sonra gerçek cihaz ve sistem

| Koşul | Deney | Kabul |
|---|---|---|
| Temiz Windows | Desteklenen, doğru imzalı kurulum ve kaldırma | Kod 52 yok, seçili aygıt doğru, önceki kullanıcı tercihi korunuyor |
| Dahili ve USB | Her uygun aygıtta 20 planlı bağla/çıkar döngüsü | Yanlış çıkışa ses yok, kalıcı sessizlik yok, eski yüksek seviye taşınmıyor |
| Bluetooth Classic | Mikrofon kapalı, açık ve tekrar kapalı | Profil, gerçek biçim, kesinti ve geri dönüş raporlu |
| HDMI ve çok kanallı çıkış | Her gerçek konumu ayrı doğrula | Sıra ve yerleşim doğru, dublaj LFE’ye doğrudan sızmıyor |
| Uyku, uyanma, varsayılan cihaz değişimi | Eski paket beklerken yeni rota | Eski nesilden kalan kare yeni çıkışta oynatılmıyor |
| Ses tuşu | Eşik çevresinde bas, bırak ve basılı tut | Bir olaydan iki bağımsız artış çıkmıyor |
| Uzun yük | Boşta, nötr, 3D, 3D+EQ, Dub ve birleşik yük ayrı | Her koşulun süresi, işlemci, p99, en kötü blok, kesinti ve kuyruk ölçülü |

Bluetooth Classic’te mikrofon kullanımı A2DP’den HFP’ye geçişe yol açabilir. Windows sürümüne göre aygıt gösterimi değişebilir. Bu açıklamayı tüm Bluetooth LE cihazlarına genelleme. [Microsoft Bluetooth Classic Audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio)

**Önerilen kapsam** önce 10 dakikalık karşılaştırılabilir oturumlar, sonra riskli koşullarda en az 60 dakikalık sürekli ölçüm. Cihazın gerçek süre sınırını kullan. 10 ms blokta başarılı sonuç 2 ms dönemli cihazın testini karşılamaz. Kullanıcıya yük vermemek için uzun sayısal testleri sessiz yürüt. Dinleme kısmını kısa, rahat seviyeli ve aralıklı tut.

### 16.3 · Kaynak depo varsa komut sırası

Bu klasör yalnız doküman içeriyor. Komutlar ilgili Rust çalışma alanında, projenin güncel talimatları ve testlerin yan etkileri kontrol edildikten sonra kullanılacak başvuru örnekleridir. Burada yürütüldükleri iddia edilmiyor.

```powershell
git status --short --branch
git rev-parse HEAD
cargo --version
rustc --version
cargo fmt --all -- --check
cargo test --locked -p volume-boss-dsp --test spatial_regressions
cargo test --workspace --locked --no-fail-fast
```

[D05, 81–89](#d05) `./.agents/spatial-audit.ps1` için fiziksel çıkış açmayan bir yol tarif ediyor. [D02, 67–75](#d02) router için `--probe`, `--spatial-probe` ve `--benchmark` yollarını listeliyor. Güncel kaynakta mevcut olduklarını ve yan etkilerini kontrol et. Aygıt açan, ses yakalayan veya çalan, dış modele veri gönderen ya da paket indiren testleri sessiz birim testlerinden ayrı tut. `--ignored` ile atlanan bütün testleri topluca çalıştırma.

### 16.4 · Kayda yazılacak nihai sonuç

```text
Değişikliğin amacı ve sınırı
Kaynak sürümü ve çalışma ağacı
İşletim sistemi, aygıt grubu, biçimler ve rota
Sorunu yeniden üreten tek deney
Önce ve sonra, aynı kare aralığı ve aynı dedektör
Uygulanan düzeltme ve geri dönüş seçeneği
Başarılı / başarısız / atlanan / engelli testler
Gerçek cihaz sonucu ve bunun kapsamı
Henüz doğrulanmamış kalan risk
```

Bir test için yalnızca “geçti” yazma. Örneğin “M03 eski referansta +8,73 dBFS üretir, yeni korumalı uygulamanın M7 gerçek tepesi ölçülmedi” cümlesi hangi işin kaldığını net biçimde anlatır.

<a id="b17"></a>

## 17 · Yapay zekâ için kopyalanabilir iş emri

Bu bölüm, rehberi bir kodlama asistanına verdiğinde kullanabileceğin görev tanımıdır. Mevcut ürünün kanıtlanmış özellikleriyle tasarım hedefleri ayrı kalır. İlk komutu bağımsız kullanmak istersen aşağıdaki bloğu ve erişilebilen belgeleri birlikte ver.

### 17.1 · Ana görev

```text
Volume Tools / VTOS projesini Windows x64 üzerinde inceleyen bir Rust ve ses
işleme mühendisi olarak çalış. Amaç, işlenen sesin anlaşılır ve doğal kalması,
ilk hecede veya çıkış değişiminde ani patlama oluşmaması ve kullanıcının
istediği artışın ölçülen tepe payı içinde uygulanmasıdır.

1. Elinde belge mi, kaynak depo mu, ham kayıt mı ve gerçek cihaz erişimi mi
   olduğunu belirt. Sürüm, commit, çalışma ağacı ve yürütülen testleri ayır.
   Depo yoksa kod değişikliği veya yeni ürün testi yapıldığını ileri sürme.
2. Kaynağın girişinden son fiziksel çıkışa giden yolu çiz. Loopback kopyası,
   ana PCM, Windows nesnesi, TTS ve özgün çıkışın kaç kez duyulduğunu belirle.
   Kod 52 veya geçersiz rota varsa fiziksel doğrulamayı engelli işaretle.
   Bellekteki bağımsız testlere devam et.
3. Belirtiyi kırpılma, örnekler arası tepe, geçiş tıkırtısı, tampon hatası,
   pompalama, çift ses, kaynak bozulması veya cihaz sorunu olarak sınıflandır.
   Kanıt yoksa olasılık ve ayırıcı deneyi yaz. Birden fazla neden olabilir.
4. Tek bir hatayı tekrar üret. Önce başarısız bir test veya gözlenebilir ölçüt
   oluştur. İlk hatalı aşamayı işaretle. İlgisiz modülleri yeniden yazma.
5. Yüzde ve gerçek kazanç eşlemesini UI, kontrol paketi, router ve son DSP
   boyunca izle. Eski %600 tablosunu güncel eğriye uygulama. Kullanıcı isteği,
   ara çarpan, koruma öncesi değer ve fiilen uygulanan kazancı ayrı raporla.
6. Düz EQ, 1x kazanç ve etkisiz renk modülleriyle nötr referans kur. Koruma
   durumunu açıkça göster. Tepe payını tüm birleşik PCM işlemlerinden sonra
   ölç. Eksik ölçümde otomatik pozitif kazanç verme. Sessizliği büyütme.
7. Kanal maskesini doğrula. #10 için dublajı yalnız uygun merkeze veya ön çifte
   ekle. #11 için 5.1 konuşma azaltımını Duck'tan bağımsız sınayarak düzelt.
   Nesneden PCM'e geçerken aynı cümleyi iki kez oynatma.
8. Ayarlar blok başında tutarlı gelsin. Kazanç geçişi kare bazında ilerlesin.
   Ses iş parçacığı kilit, tahsis, ağ, dosya ve model sonucunu beklemesin.
   İlk ve son darbeyi, cihaz değişimini ve zaman aşımını test et.
9. Son ortak PCM noktasında bağlı gerçek tepe sınırlamasını sınayarak uygula.
   Rutin çalışma için -3 dBTP, son tavan için -2 dBTP önerisini ölçümle
   değerlendir. Bunlar ürün deney hedefleridir. Donanım sesini artırma.
   Bağımsız son ölçüm yoksa uyumluluk iddiasında bulunma.
10. Önceki/sonraki ölçümleri aynı girişle karşılaştır. Gürültü, dinamik kaybı,
    anlaşılabilirlik, kanal sızıntısı ve gecikme farkını belirt. Yalnızca daha
    yüksek olanı daha iyi sayma.
11. Kullanıcının diğer değişikliklerini koru. Sistem güvenliğini gevşetme.
    Yüksek seviye stres örneklerini fiziksel çıkışa gönderme. Kişisel sesleri
    dış hizmete kendiliğinden iletme.
12. Sonucu Türkçe ver. Bulgu, kanıt, değişen dosyalar, testler, engeller ve
    geri alma adımlarını açıkla. Kaynakta doğrulamadığın fonksiyon adını veya
    test sonucunu uydurma.
```

### 17.2 · Uygulamaya aktarılabilir örnek ayar sözleşmesi

Bu JSON, öneri değerlerinin makine tarafından okunabilir tarifidir. Mevcut Volume Tools ayarlar dosyası biçimi olduğu varsayılmamalı. Özellikle `unknown` ve `null` değerlerini “çalışıyor” veya “0 dB” diye dönüştürme.

```json
{
  "schema_version": 1,
  "purpose": "proposed_reference_profile",
  "product_version_in_docs": "1.3.10",
  "verified_runtime_version": null,
  "route": {
    "state": "unknown",
    "single_audible_path_verified": false,
    "channel_mask": null,
    "sample_rate_hz": null,
    "reset_positive_gain_on_device_change": true
  },
  "gain": {
    "requested_db": 0.0,
    "auto_raise": false,
    "require_valid_post_mix_meter_for_raise": true,
    "step_db": 1.0,
    "ramp_ms": 20.0,
    "final_ceiling_dbtp": -2.0,
    "reserve_db": 1.0
  },
  "tone": {
    "eq_hz": [60, 150, 400, 1000, 3000, 10000],
    "eq_db": [0, 0, 0, 0, 0, 0],
    "width": 1.0,
    "amp_tone_enabled": false,
    "exciter_enabled": false,
    "ai_restore_enabled": false
  },
  "protection": {
    "requested": true,
    "verified": false,
    "link_stereo_channels": true,
    "lookahead_ms": 3.0,
    "release_ms": 100.0,
    "detector_factor_at_48000_hz": 4,
    "final_true_peak_verified": false
  },
  "spatial": {
    "processor": "off",
    "speaker_height_mix": 0.0
  },
  "dub": {
    "enabled": false,
    "pcm_policy": "center_else_front_pair",
    "allow_direct_lfe_send": false,
    "allow_direct_surround_send": false,
    "allow_direct_height_send": false,
    "replay_after_first_block": false
  },
  "privacy": {
    "save_raw_audio": false,
    "send_to_network": false
  }
}
```

**Doğrulama kuralı.** `requested = true` kullanıcının veya tasarımın tercihidir. `verified = true` ancak ilgili yol aktif ve doğrulama kanıtı mevcutsa atanır. Pozitif otomatik yükseltme için geçerli rota, etkin sinyal, güvenilir tepe ölçümü, kullanıcı seçimi ve çalışan koruma birlikte aranır. Eksik koşulda geçerli normal oynatma yolunu koru. Yüksek bir önceki ayarı körlemesine sürdürme.

### 17.3 · Örnek teşhis kaydı

Bu kayıt bir **hesap senaryosudur**. Gerçek bir koşu veya algılanmış cihaz sonucu içermez. Uygulama üretimde alanları gerçek gözlemlerle doldurmalıdır.

```json
{
  "case_id": "PLAN-008",
  "evidence": "illustrative_calculation",
  "symptom": "quiet_dialogue_with_high_transients",
  "runtime_commit": null,
  "route_verified": false,
  "input_assumptions": {
    "post_mix_true_peak_dbtp": -8.0,
    "requested_gain_db": 9.0,
    "ceiling_dbtp": -2.0,
    "reserve_db": 1.0
  },
  "calculation": {
    "linear_gain_budget_db": 5.0,
    "proposed_gain_db": 5.0,
    "predicted_true_peak_dbtp": -3.0,
    "unfulfilled_request_db": 4.0
  },
  "observed": {
    "applied_gain_db": null,
    "final_true_peak_dbtp": null,
    "hard_clip_count": null,
    "max_limiter_reduction_db": null,
    "underrun_count": null,
    "hardware_latency_p95_ms": null
  },
  "test_status": "not_run",
  "decision": "do_not_apply_until_route_and_measurements_are_verified"
}
```

### 17.4 · Kodda hangi dosyadan başlanmalı?

Yerel raporlardaki yolları çalışma haritası olarak kullan. Yeni sürümde dosya adları ve sorumluluklar değişmiş olabilir.

| Belirti | İlk bakılacak yer | İlk yazılacak test |
|---|---|---|
| Sürgü patlaması | `src/main.rs` ve router `lib.rs` | Eşik çevresinde tek olay, gerçek çarpan ve ters yönlü rampa |
| Koruma ilk darbeyi kaçırıyor | `crates/volume-tools-router/src/master.rs` | İlk ve son örnek darbesi, gecikme, gerçek tepe |
| Sistem sesi etkilenmiyor | Router `driver.rs`, `live.rs`, `diagnostics.rs` | Yabancı aygıt reddi ve tanılama ile canlı yol ayrımı |
| Ölçer eski uyarı gösteriyor | Router `meter.rs`, UI geçmişi | İlk blok ve ayar nesli eşleşmesi |
| Dublaj tüm kanallarda | `src/dubbing.rs`, `write_frames_to_buffer` | D01, maskeye göre katkı vektörü |
| Özgün dil susmuyor | Router `lib.rs`, `SpeechMask` ve `listening.rs` | D02, merkez ve ön çift ayrı |
| TTS geç geliyor | `src/dubbing/pipeline.rs` ve `spatial.rs` | D03–D04, kabul edilen kare, iptal ve kalan süre |
| Dil değişince hata | `src/dubbing/local_catalog.rs`, `src/languages.rs` | D05, tüm yönlerde tek doğrulayıcı |
| 3D’de konum hatası | `volume-boss-dsp/src/binaural_hrir.rs` ve `src/stage.rs` | İki yön, farklı hızlar, gecikme kuyruğu |
| Nesne karışımı bozuluyor | `object_scene.rs` ve `vtos.rs` | Geçersiz son nesneden sonra mevcut yatak sağlam |
| Model takılıyor | `crates/audiophile-engine/src/pipeline/mod.rs` | Geç sonuç, bütün blokta işçi durumu, kuru yola dönüş |

### 17.5 · Yapılacak işlerin sırası

**Öncelik 0 — kullanıcıyı etkileyen durumlar**

- [ ] Yanlış cihaz, çift çıkış, ani seviye sıçraması ve geçersiz örnekler engellendi.
- [ ] İlk ve son darbe kaybolmadan korunuyor. Görünür koruma durumu gerçek işlemi izliyor.
- [ ] #10 ve #11 bağımsız örneklerle sınandı. Dublaj bir kez ve doğru yerde.
- [ ] #1 için fiziksel sistem yolu doğrulanamadığında kullanıcıya açık durum gösteriliyor.

**Öncelik 1 — kalite ve kararlılık**

- [ ] Gerçek kazanç, dBTP, aşım yeri, GR, kuyruk ve geri dönüş ayrı izleniyor.
- [ ] Kaynak, çıkış ve profil değişimleri test edildi. Saat sapması ve model gecikmesi ana akışı kesmiyor.
- [ ] Dublaj dili, ses profili, menüler ve ipuçları aynı davranışı anlatıyor.
- [ ] Müzik, film ve konuşma profilleri seviye eşlenmiş olarak karşılaştırıldı.

**Öncelik 2 — ileri özellikler**

- [ ] Gerçek 5.1.2 veya 7.1.4 düzeni, yükseklik ve yön doğruluğu ölçüldü.
- [ ] Çoklu nesne, kişisel HRTF ve yapay zekâ restorasyonu ayrı kazanım ve maliyet verileriyle değerlendirildi.
- [ ] Daha geniş arayüz, ağ ve masaüstü özelliklerinin ses iş parçacığını bekletmediği gösterildi.

Kutular planı temsil eder. Güncel kanıtı olmayan bir maddeyi sırf eski raporda önerilmiş diye işaretleme.

<a id="b18"></a>

## 18 · Klasördeki 12 belgenin kaynak ve hesap dizini

Aşağıdaki dosya adları kaynak klasöründe görüldükleri biçimde bırakıldı. Satır aralıkları inceleme anındaki Markdown kopyalarına, sayfalar PDF’nin basılı sayfa numaralarına karşılık gelir. Başka bir projeye taşındığında da okunabilmesi için belgenin iç bağlantıları bu dizine gider.

<a id="d01"></a>

### D01 · `console.md`

35 satır. Özellikle 25–35. QA komutları, sürüm ağacı, `+local` işareti, eski başarısızlıklar, tekrarlanan koşular ve çıkış kodları. Test sayısı veya ses kalitesi çıkarmak için tek başına kullanılmadı.

<a id="d02"></a>

### D02 · `deneyler-1.3.10.md`

96 satır. 5–25 yerel dublaj ve hızlı seçimler. 27–33 Check effects. 35–53 dinleme profili, Windows nesnesi ve hoparlör düzenleri. 55–75 DSP süreleri. 77–96 ABX yöntemi ve kapsamı. Kullanım adımlarının ana kaynağı.

<a id="d03"></a>

### D03 · `dolby-atmos-kapsamli-rapor.md`

581 satır. 28–55 inceleme tabanı. 98–159 bileşenler ve ses yolları. 161–357 kod bulguları, dublaj ve yerleşim hataları. 358–413 sahne ve işleyici önerileri. 474–544 testler ve öncelikler. Canlı dal ile kütüphane yeteneği ayrımında kullanıldı.

<a id="d04"></a>

### D04 · `dolby-atmos.md`

85 satır. 7–17 sürümler ve kullanım ayrımı. 19–36 soundbar ve kaynak iletimi. 38–68 eski 1.3.8 matrisi, VTOS, yan/orta ölçümleri. 70–85 test sırası. Eski tablonun tarihsel olduğu korundu.

<a id="d05"></a>

### D05 · `hatalar.md`

108 satır. 5–37 açık #10–#14, konuşma deneyi ve tekrar ölçümleri. 39–61 önceki düzeltmeler. 63–102 eski davranışlar ve tekrar araçları. 104–108 kazanç ve RAW denetimi. Yeni davranış ile hedeflenen düzeltmenin ayrımında öncelikli kaynak.

<a id="d06"></a>

### D06 · `journal.md`

105 satır. 5–38 teknik inceleme ve 1.3.10 günlüğü. 40–67 sürücü adayı ve 1.3.9. 69–105 önceki testler ve kapsam değişiklikleri. Derleme, yayımlanan paket, cihaz ve yapılan testlerin birbirine karışmasını önler.

<a id="d07"></a>

### D07 · `surucu-imzalama.md`

28 satır. 5–15 test imzası ve sürücü adayı. 17–28 başvuru kapsamı ve açık donanım doğrulaması. Belgedeki başvuru taslağı onay veya yürütülmüş işlem sayılmadı.

<a id="d08"></a>

### D08 · `Volume-Tools-1.0.5-Dolby-Atmos-Raporu.pdf`

10 sayfa. Sayfa 1–2 karar ve yöntem sınırı. Sayfa 3 kazanç eşlemesi. Sayfa 4 çok kanallı karışım. Sayfa 5 ton ve profil farkları. Sayfa 6 yükselip düşme ve cihaz teşhisi. Sayfa 7 kuyruk ve dublaj süreleri. Sayfa 8 ilk tepe ve test planı. Sayfa 9 Amp ile %600 deneyleri. Sayfa 10 deney ve derleme kapsamı. Yüksek kazanç tabloları eski çevrimdışı kanıttır.

<a id="d09"></a>

### D09 · `Volume-Tools-Rust-Teknik-Ana-Kilavuz.md`

929 satır. 6–42 statü. 145–276 rota, biçim ve sahne modeli. 277–385 Rust ve zamanlama. 386–497 DSP ve restorasyon. 498–646 uzam, dublaj ve kalite. 647–732 sürücü ve arayüz. 733–853 uygulama planı ve doğrulanmamış öneriler. Mimari çerçeve ve ölçüm ayrımında kullanıldı.

<a id="d10"></a>

### D10 · `volume_tools_nihai_birle_tirilmi_odyofil_ses_dublaj_ve_dinamik_ui_master_rehberi.md`

527 satır. 74–132 analiz ve yüksek kazanç tasarımı. 136–160 dublaj ve arayüz. 240–431 filtre katsayıları ve örnek stereo motor. 436–527 sistem örnekleri ve öneriler. Biquad tepkisi, ilk tepe ve atan eğrisi bağımsız hesaplandı. Otomatik yüksek kazanç veya eski kodu silme talimatı uygulanmadı.

<a id="d11"></a>

### D11 · `VolumeTools_vs_DolbyAtmos_Tam_Rapor.md`

718 satır. 32–49 yöntem. 206–315 1.3.3 kazanç, sınırlama, matris, Amp ve EQ. 441–545 tarihsel deneyler ve riskler. 566–646 önerilerin denetimi ve kör karşılaştırma. 1.0.5’ten aktarılan ölçümler ikinci bağımsız kanıt sayılmadı.

<a id="d12"></a>

### D12 · `VTOS-Sistem-Mimarisi-ve-AI-Denetim-Raporu.md`

104 satır. 7–39 ürün ve kazanç hedefleri. 43–73 model ve arayüz vizyonu. 77–104 anlık takılma, tampon, zamanlama ve denetim fikirleri. 200 nesne, çift subwoofer, fiziksel güç, 192 kHz, RTF ve bellek ifadeleri ayrı doğrulama sorularına dönüştürüldü.

### Bu rehberde hangi hesaplar yeniden kontrol edildi?

| İşlem | Sonuç ve sınır |
|---|---|
| Sürgü ve dB | Eski eğride yuvarlanmış çarpanlar ve −20 dBFS giriş sonuçları |
| Matris | 1,0243 ve 2,7314 örnek tepeleri, teorik 10,6658 dB satır payı |
| Örnek aşım sayısı | İdeal sıfır fazlı 1 kHz sayısal örnekte 34/48 üzerinden 61.200 |
| Ton zinciri | 48 ve 44,1 kHz için beş filtrenin karmaşık frekans cevabı |
| Dinamikler | İlk zarf örneği, atan cevabı, M/S katsayısı ve örnek tavanları |
| Yerleşim | Windows maskelerinde işaretli konum sayıları ve sıraları |
| Kazanç hesaplayıcısı | 660 tepe değeri × 3 adım × 6 kullanıcı isteği = 11.880 sayısal kontrol, ayrıca geçersiz veri örnekleri |
| Kör karşılaştırma | Sabit 12 bağımsız tur için binom olasılıkları |

Bu hesaplar matematik denetimidir. Fiziksel ses kalitesini, güncel ürünün tüm kod yollarını veya bir insanın tercihini ölçmez.

---

## Son karar kartı

**Sesi yükseltmeden önce** doğru cihazı, tek çıkışı ve işlenmemiş referansı doğrula.  
**Sesi yükseltirken** M4’te ölç, kazanç payını hesapla, bir adım değiştir ve M7’yi tekrar ölç.  
**Patlama duyarsan** ilk bozuk kareyi ve ilk bozan aşamayı ara. Bas, geçiş, tampon, kaynak ve donanım için aynı çözümü kullanma.  
**Kaliteyi değerlendirirken** yüksekliği eşle, konuşmayı ve vurguları dinle, gecikmeyi ve kaybı kaydet.  
**Ayarı saklarken** cihaz, rota, sürüm ve son iyi değeri birlikte yaz. Ölçülmeyen bilgiyi açık bırak.

[Başa ve hızlı başlangıca dön](#baslangic)
