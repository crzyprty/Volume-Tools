# Volume Tools 1.3.14 ve Dolby Atmos

**Windows'ta hangi iş için hangisi?** · 26 Aralık 2026 · Teknik karşılaştırma ve geliştirme rehberi

[Karar tablosu](#karar) · [Sesin izlediği yol](#yol) · [Yeni ölçümler](#olcum) · [Tutarlılık sorunları](#tutarlilik) · [Geliştirme sırası](#plan) · [Kör deney](#deney) · [Tekrar ve devir](#devir)

> **Kısa karar**
> Atmos için hazırlanmış bir oyunda veya filmde sesin özgün konumunu korumak istiyorsam Dolby Atmos yolunu seçerim. Stereo bir yayında konuşmayı anlaşılır kılmak, sesi dinleyiciye göre ayarlamak veya Türkçe dublaj eklemek istiyorsam Volume Tools'u seçerim. Aynı kulaklıkta hangisinin daha doğal duyulduğu, daha az yorduğu ve daha düşük gecikme verdiği henüz ölçülmedi.

**Benim önceliğim**, Volume Tools'ta kullanıcının ekranda gördüğü ayarı duyduğu sesle eşleştirebilmesi. İncelemede aynı iki ses tepesinin sırasına göre değişen kazanç önerisini ve 3D yolunda etkisiz kalan bir konuşma filtresini yeniden ürettim. Bu ikisini düzeltmenin, on yeni profil eklemekten daha çok fayda sağlayacağını düşünüyorum.

**Ölçüm** bu incelemede çalıştırılan deneyi, **kod** kaynakta izlenen davranışı, **eski kayıt** önceki sürümde yapılan çalışmayı, **öneri** henüz uygulanmamış tasarımı ifade eder. Dolby tarafında üretici ve platform belgeleri kullanıldı. Dinleyici puanı veya eş donanımda Dolby performans ölçümü yok.

**Kısa sözlük.** VT, Volume Tools'un kısaltması. PCM işlenebilir ses örneklerini, DSP bu örnekler üzerindeki sayısal işlemleri, HRTF sesin geliş yönüne göre iki kulağa ulaşma farklarını modelleyen filtreyi ifade eder. LFE düşük frekans efektleri kanalıdır. RMS bir sinyalin etkin değerini, dBFS örnek seviyesinin dijital tam ölçeğe oranını, dBTP ise örneklerin arasında da oluşabilecek tepeyi anlatır. LUFS programın algılanan yüksekliğini tahmin etmek için kullanılır.

<a id="karar"></a>

## 1. Kullanıcının karar tablosu

| Kullanım | İlk tercih ve gerekçe | Neye dikkat etmeli? |
|---|---|---|
| Atmos destekli oyun, yukarıdan geçen helikopter | **Dolby Atmos**. Oyun ayrı ses ve konum bilgisi veriyorsa oynatıcı bunu çıkışa göre işleyebilir. | Oyunun kendi kulaklık sanallaştırması da varsa tek tek dene. Aynı sese iki uzamsal işlem uygulanması yön ipuçlarını değiştirebilir. |
| Rekabetçi FPS, ayak sesi | **Henüz kazanan yok.** Oyunun kendi kulaklık modu, Atmos, Sonic ve VT'yi ayrı sınamak gerekir. | Ön–arka karışması, tepki gecikmesi ve ses seviyesini ayrı ölç. Ayak sesinin parlaklığı ile yön doğruluğunu ayrı değerlendir. |
| Atmos film, HDMI alıcı veya soundbar | **Uyumlu Dolby zinciri**. İçerikten cihaza özgün uzamsal bilgiyi taşıma avantajı var. | İçerik dili, oynatıcı, bağlantı ve alıcı desteği kontrol edilmeli. Bir aygıtta 12 PCM kanalı görmek Atmos teslimini kanıtlamaz. |
| Stereo müzik, doğal tını | **Önce işlenmemiş stereo.** Ton, kulak dengesi veya sahne için VT'yi aynı yükseklikte karşılaştır. | Vokalin merkezde kalması, bas kaybı ve mono uyumluluğu genişlikten bağımsız puanlansın. |
| Kısık diyalog, yüksek efekt | **VT ile merkez ve konuşma ayarı**. 5.1/7.1'de ayrı merkez kanal avantaj sağlar. | Stereo ortak bileşeninde müzik de bulunabilir. Merkeze alınmış enstrümanlar da değişir. |
| Yabancı dilde yayın veya eğitim | **VT**. Yakalama, konuşma tanıma, çeviri, sentez ve arka plan kontrolü aynı iş akışında. | Konuşmanın gecikmesi, yanlış çeviri ve ilk hece kaybı ayrıca değerlendirilir. Atmos karşılaştırmasının kapsamı ses sunumudur. |
| Çok düşük seviyeli kayıt | **VT**, ölçülen boşluk izin veriyorsa sabit kazanç için. | Gürültü de yükselir. Önceden kırpılmış örnekler geri gelmez. Yeni bir sesin tepe seviyesi önceden bilinmez. |
| İlk kurulum ve farklı cihazlar arasında geçiş | **Uyumlu Atmos sisteminde** Windows'un çıkışa bağlı kurulumu avantaj. VT'nin sistem efektleri çalışan sanal çıkış gerektiriyor. | Bir bilgisayarda eski sürücünün çalışması, temiz kurulumun aynı sonucu vereceğini göstermez. |

Dolby'nin [oyunlarda ses nesneleri ve kanal yatağı açıklaması](https://professional.dolby.com/gaming/gaming-tutorial/game-music-in-dolby-atmos---part-2/), [ev sineması zinciri](https://professional.dolby.com/tv/home/dolby-atmos/) ve Microsoft'un [Windows uzamsal ses rehberi](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound) ilk üç satırın teknik temelidir.

### Artılar ve eksiler

| Ölçüt | Dolby Atmos | Volume Tools 1.3.14 |
|---|---|---|
| Güçlü taraf | Kaynağın verdiği nesneleri ve konumlarını kulaklık, hoparlör veya alıcı düzenine göre sunabilme. | Karışmış sesi yeniden şekillendirme, ayrıntılı dinleme ayarı, etkileşimli harita ve yeni bir dublaj sesi üretme. |
| Sınır | Desteğin ve sonucun içerik, uygulama, etkin çıkış ve donanıma bağlı olması. Sıradan bir stereo kayıtta ayrı kaynak bilgisi baştan eksik olabilir. | Sisteme gelen PCM'den özgün Atmos nesneleri çıkarılamıyor. Yüksek kazanç, yanlış rota ve birbiriyle örtüşen işlemler sonucu değiştirebilir. |
| Kulaklık | [Dolby Atmos for Headphones](https://www.dolby.com/en-gb/gaming/xbox) geleneksel stereo kulaklıklarla kullanılabilir. Deneme, satın alma veya bazı donanımlarla gelen erişim seçenekleri var. | Kafa boyutu, kulak ipuçları, ayrı sol/sağ seviye, merkez ve konum düzenlenebilir. Kişinin kulağında ölçülmüş filtre yok. |
| Ayar ve tanılama | Dolby Access de [özel EQ ayarlarını saklayabiliyor](https://professionalsupport.dolby.com/s/question/0D5QQ00001zzwdH0AQ/to-create-multiple-profiles-on-dolby-access?language=en_US). İç işleyişi bu incelemede ölçülmedi. | Altı bant EQ, kazanç katsayısı, tepe uyarısı, profil ve zamanlama deneyi var. Bazı ekranlar ayarı, tahmini ve etkin durumu karıştırıyor. |
| Erişim ve maliyet | Kulaklık lisansı ile ev sineması donanımı farklı kalemler. Bölgesel fiyat varsayılmadı. | Windows x64. [Kaynak ve lisans koşulları](../README.md) yayımlanıyor. Yerel modeller depolama ve işlem gücü, çevrimiçi hizmetler bağlantı ve sağlayıcı hesabı gerektirebilir. |

**Hangi konuda üstünlük iddia edilebilir?** Özgün ses nesnesinin konumunu taşımada mühendislik avantajı Atmos'ta. Dinleyicinin müdahale edebildiği alanların çeşitliliği ve Türkçe dublaj iş akışı VT'nin güçlü tarafı. Daha geniş kontrol alanı, kullanıcıya daha çok yanlış ayar yapma olanağı da verir. İki ürünü bir genel puanda toplamak bu farkı gizler.

<a id="yol"></a>

## 2. Sesin izlediği yol

### Tek bir örnekle fark

Bir filmde yağmur arkada, konuşma önde, helikopter yukarıda olsun. Yapım bunları ayrı sunuyorsa **nesne**, ses verisiyle birlikte yerini veya hareketini tarif eden bilgiyi taşıyabilir. **Kanal yatağı** ise sabit hoparlör konumlarına gönderilen seslerden oluşur. Atmos işleyicisi mevcut veriyi dinleme düzenine göre dağıtır. Her sesin ayrı bir nesne olarak teslim edilmesi gerekmez. [Dolby'nin üretim zinciri](https://professional.dolby.com/content-creation/Dolby-Atmos-for-content-creators/) bu ayrımı gösteriyor.

VT'ye aynı sahne iki kanala karışmış gelirse helikopterin tek başına yükseklik koordinatı artık girişte yoktur. Haritada tizleri yukarı taşımak yağmuru da etkileyebilir. VT'nin kendi ürettiği **Türkçe konuşma** ise ayrı bir sinyal. Onu başka seslere dokunmadan öne yerleştirmek mümkün. Üründe geliştirilmeye en değer bulduğum uzamsal kullanım bu.

| Yol | Girdi ve işlem | Çıktıda ne söylenebilir? |
|---|---|---|
| Atmos destekli medya | Örneğin Dolby Digital Plus veya TrueHD içinde taşınan uzamsal bilgi, uygun çözücü ve işleyici. Dolby MAT uygun kaynaklarda HDMI aktarımı için de kullanılır. | [Taşıma ve çözme yöntemleri](https://professional.dolby.com/siteassets/tv/home/dolby-atmos/dolby-atmos-for-home-theater.pdf#page=12) farklıdır. Her DD+ veya TrueHD kaydı Atmos içermez. |
| Windows'ta nesne kullanan oyun | Oyun motoru kanalları ve/veya dinamik sesleri Microsoft Spatial Sound'a verir. | Seçili çıkıştaki işleyici konumu yorumlar. [Windows API'si](https://learn.microsoft.com/en-us/windows/win32/coreaudio/render-spatial-sound-using-spatial-audio-objects) birden çok sağlayıcıya açıktır. |
| VT sistem sesi | Sanal çıkış gerektiren rota, uygun sistemde önce kendi sürecini dışlayan geri yakalamayı dener. Alternatif olarak aygıt geri yakalaması kullanılır. Giriş 2, 6 veya 8 kanallı PCM. | EQ, sahne, kanal dönüşümü ve kazanç sonrası fiziksel çıkışa PCM gönderilir. Bu yolda Atmos bit akışı çözme, kodlama ya da özgün nesneleri yeniden yayımlama bulunamadı. [Yakalama ve format](../crates/volume-tools-router/src/live.rs#L423-L574) |
| VT dublaj | İzole geri yakalama → tanıma → çeviri → sentez. Dublaj, sistem efektlerinden ayrı çalışabilir. | Uygun çıkışta öndeki bir Windows nesnesi veya kanal maskesine göre PCM. İlk blok gönderildikten sonraki hatada cümleyi yeniden başlatmama davranışı korunmalı. [Giriş](../src/dubbing/pipeline.rs#L64-L73) · [Oynatma](../src/dubbing.rs#L1883-L1958) |

### Kanal ve nesne sayılarını doğru okumak

- **41 kimlik, 10 seçim ve Off.** [Kulaklık filtreleri](../crates/volume-boss-dsp/src/binaural_hrir.rs#L14-L59) 64 katsayılı dürtü yanıtları kullanıyor. [Görünen liste](../crates/volume-boss-dsp/src/lib.rs#L465-L470) seçilmiş 10 kimlikten oluşuyor. Bazı profiller [sanal hoparlör açılarını da](../crates/volume-boss-dsp/src/binaural_hrir.rs#L435-L448) değiştiriyor. Bir profilin adı veya katsayı sayısı kalite ölçütü olamaz.
- **Haritadaki nokta ile bağımsız ses farklıdır.** [Sahne](../src/stage.rs#L518-L716) konumları genel parametrelere ve dört bant için ağırlıklı değerlere dönüştürüyor. Örneğin iki vokal noktası tek karışımda iki bağımsız şarkıcıyı otomatik ayırmaz. Kulaklık ve çok kanallı hoparlör yolunda aynı kontrolün etkisini ayrı ölçmek gerekir.
- **8 kanal tek başına düzeni söylemez.** 7.1 ve 5.1.2 sekizer kanaldır. VT [Windows kanal maskesini](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/channel-mask) okuyup [tanıdığı düzenleri](../crates/volume-tools-router/src/live.rs#L394-L419) seçiyor. 7.1.4 çıkışı için 12 kanal kullanılabilir. [Height Mix](../crates/volume-tools-router/src/live.rs#L1484-L1514) eldeki sesin bir bölümünü üstlere dağıtıyor, merkez ve LFE'yi bu dağıtıma katmıyor. Fiziksel üst hoparlör doğrulaması açık.
- **200, 128 ve 1 ayrı sayılar.** [VTOS](../crates/volume-boss-dsp/src/vtos.rs#L1-L53) paket başına en çok 200 nesne için tanım içeriyor. [7.1.4 sahne kodu](../crates/volume-boss-dsp/src/object_scene.rs) ayrı bir bileşen. Microsoft'un [22621 sonrası Windows tablosunda](https://learn.microsoft.com/en-us/windows/win32/coreaudio/spatial-sound) Atmos kulaklık için en çok 128, Atmos ev sineması için 20 dinamik nesne listeleniyor. [VT dublaj akışı](../crates/volume-tools-router/src/spatial.rs#L98-L186) bir nesne istiyor, sesi 48 kHz mono hazırlıyor ve konumu önde sabit tutuyor. Hareketli test sesi ayrı. VTOS kapasitesini canlı oyun nesnesi sayısı olarak sunmamak gerekir.

<a id="olcum"></a>

## 3. Bu incelemede ölçülenler

**Taban** — [63bd054](https://github.com/crzyprty/Volume-Tools/tree/63bd0541e16a22fd50349528bbc4d94d9e7b7e97) ile [v1.3.14](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.14) arasında yalnız çalışma günlüğü değişmişti. [Windows QA ve yayın koşusunda](https://github.com/crzyprty/Volume-Tools/actions/runs/51847209890) iki iş de başarılı. Aşağıdaki deneyler bu incelemede ayrıca yapıldı.

### 3.1. Aygıta göre değişen gerçek durum

Önceki [onarım raporunda](onarim-raporu-1.3.14.md) Windows'un sürücüyü [Kod 52](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-unsigned-driver) ile engellediği yazıyor. Yeni kontrolde sanal bağdaştırıcı ve ses çıkışı mevcut, PnP sorun kodları **0**. Görünen bağdaştırıcı sürümü **2.0.0.1**. Yönlendiricinin `--probe` komutu bir rota planı oluşturabildi.

| Aynı Windows oturumunda okunan çıkış | O çıkışta etkin uzamsal biçim | Yorum |
|---|---|---|
| Varsayılan Volume Tools sanal çıkışı | Windows Sonic | Sistemin varsayılanındaki seçim fiziksel çıkışla aynı olmayabilir. |
| Yönlendiricinin önerdiği ve hatırlanan fiziksel çıkış | Kapalı | `--spatial-probe` 48 kHz, stereo, maske `0x3` ve kullanılabilir dinamik nesne olmadığını bildirdi. |
| İkinci fiziksel çıkış | Dolby Atmos for Headphones | Atmos bu çıkışta seçili. Birinci çıkış üzerinden Dolby testi yapılmış sayılamaz. |

**Yöntem.** Etkin ses çıkışları Windows aygıt listesiyle eşleştirildi. Her biri için [SpatialAudioDeviceConfiguration.ActiveSpatialAudioFormat](https://learn.microsoft.com/en-us/uwp/api/windows.media.audio.spatialaudiodeviceconfiguration?view=winrt-26100) okundu. Düz MMDevice kimliğiyle yapılan ilk sorgu yanıltıcı boş sonuç verdi. Aygıt arayüzü kimliğiyle yapılan sorgu ve Windows'un kendi aygıt listesinden bağımsız eşleştirme aynı sonucu verdi. Aygıt kimlikleri rapora alınmadı.

**Yorum.** Bu tablo çift sanallaştırma olasılığını araştırmaya değer kılıyor. Hangi işlemin geri yakalanan sinyale katıldığını yalnız aygıt ayarından çıkaramayız. [Planlayıcı](../crates/volume-tools-router/src/lib.rs#L161-L178) aygıtları seçer. Canlı akışın başladığını, sesin tek kez ulaştığını veya sürücünün başka bir makinede yüklenebileceğini kanıtlamaz. [Kurulum ve imzalama](surucu-imzalama.md) bağımsız doğrulanmalı. Bu incelemede ayar değişikliği, sürücü kurulumu, sistem sesi kaydı ve fiziksel dinleme yapılmadı.

### 3.2. İşlem süresi ve kararlılık

**Ölçüm.** Windows x64, yapı 26300, Ryzen AI 7 350, Rust 1.100.1, optimize derleme. [Zamanlama deneyi](../crates/volume-tools-router/src/diagnostics.rs#L249-L306) 48 kHz stereo, blok başına 480 kare, her ayarda 20 ısınma ve 5.000 ölçüm bloğu kullanıyor. Üç bağımsız çalıştırma, her satırda 15.000 ölçüm. Sütunlar üç çalıştırmadan elde edilen en küçük ve en büyük değerler. p99, blokların yaklaşık %99'unun altında kaldığı süredir.

| Tek başına etkin ayar | Ortanca ms | p95 ms | p99 ms | Tek mantıksal çekirdek | 10 ms üstü |
|---|---:|---:|---:|---:|---:|
| Nötr | 0,0162–0,0209 | 0,0222–0,0228 | 0,0227–0,0309 | %0,156–0,219 | 0 |
| 3D | 0,3066–0,3253 | 0,4191–0,4441 | 0,4393–0,5276 | %3,281–3,500 | 0 |
| EQ | 0,0460–0,0591 | 0,0607–0,0642 | 0,0670–0,0815 | %0,500–0,562 | 0 |
| Amp | 0,0314–0,0394 | 0,0414–0,0460 | 0,0449–0,0548 | %0,344–0,375 | 0 |

3D en pahalı satır. En yüksek p99, 10 ms'lik blok süresinin yaklaşık %5,3'ü. Bu makinedeki sabit stereo deneyi için iyi bir sonuç. Eşzamanlı 3D + EQ + Amp + tanıma, oyun yükü, aygıt kesintisi ve Dolby tarafı ölçülmedi. Dört satırın süreleri toplanarak birleşik performans tahmin edilmemeli.

**Gecikme ayrımı.** İlk sıfırdan farklı örnek dört ayarda da 0,000 ms'de görüldü. Aynı blokta işlenmiş sesin başlaması, kulaklığa sıfır gecikmeyle ulaştığını göstermez. Normal tampon isteği [20 ms, alternatif 80 ms](../crates/volume-tools-router/src/live.rs#L35-L40). [Başlangıç eşiği](../crates/volume-tools-router/src/live.rs#L2115-L2119) 20 veya 40 ms. Aygıtın kabul ettiği tampon, doluluk, kuyruk ve saat farkı da etkili. Bu sayıları toplamak veya tek başına 80 ms yazmak hatalı olur.

**Test kapsamı.** DSP kitaplığı 71, uzamsal deneyler 11, yönlendirici 99 olmak üzere **181 geçti, 0 başarısız, 5 isteğe bağlı aygıt testi atlandı**. Bağımsız uzamsal betikteki 11 aynı deneydir, ikinci kez sayılmadı. ABX aracının öz sınaması geçti. [Önceki sürümün geniş test özeti](onarim-raporu-1.3.14.md) ayrı bir koşuya ait. Bu çalışmada masaüstü arayüzünün tamamı ve yükleyiciler yeniden derlenmedi.

### 3.3. Kazanç ile temiz ses arasındaki fark

**Ölçüm.** [Ekran eğrisi](../src/main.rs#L8409-L8434) ve [canlı kazanç](../crates/volume-tools-router/src/lib.rs#L789-L816) birlikte okunmalı. %100'e kadar çarpan yüzdeyle orantılı. Üstünde hedef dB doğrusal ilerliyor, katsayı yüzde birlik adımlara yuvarlanıyor. Sabit bir konumda RAW, girişteki tepelere göre kendi kendine kısma yapmıyor.

| Kaydırıcı | Gerçek genlik çarpanı | Yuvarlamadan sonraki dB | −20 dBFS tepeye yalnız bu kazanç uygulanırsa |
|---:|---:|---:|---:|
| %100 | 1,00× | 0,00 | −20,00 dBFS |
| %200 | 1,90× | +5,58 | −14,42 dBFS |
| %400 | 6,81× | +16,66 | −3,34 dBFS |
| %600 | 24,48× | +27,78 | +7,78 dBFS |
| %1000 | 316,23× | +50,00 | +30,00 dBFS |

Son sütun kayan noktalı ara sinyal hesabı. Fiziksel ses basıncını ve sonraki aşamada nasıl kırpılacağını vermez. [RAW öz sınaması](../crates/volume-tools-router/src/diagnostics.rs#L101-L150) %1000'de iki kasıtlı aşımın ardından düşük seviyeli örneklere yine 316,23× uygulandığını doğruladı. **OVER uyarısı kazancı otomatik değiştirmiyor.** Amp kapalı olsa da taşma olabilir. WASAPI RAW ise Windows akış biçimiyle ilgili başka bir seçimdir.

**%100'de de taşma mümkün.** Mevcut [7.1 katlama deneyi](../crates/volume-tools-router/src/lib.rs#L1399-L1409) 960 kare boyunca sekiz kanala aynı 0,8 değerini veriyor. [Sol ve sağ toplamı](../crates/volume-boss-dsp/src/binaural_hrir.rs#L1032-L1039) ayrı ayrı `0,8 × (1 + 0,7071 + 0,5 + 0,7071 + 0,5) ≈ 2,73137`. Bu, tam ölçeğin yaklaşık **8,73 dB** üzerinde. İki kanalda 1.920 örnek sınırı aşıyor. Yapay bir stres deneyi. Normal film içeriğindeki sıklığı veya hoparlördeki bozulmayı ölçmüyor.

**Önerim.** RAW davranışını koru. İlk aşımın nerede başladığını, kullanıcı kazancını ve ölçülen tepeyi yan yana göster. Örneğin “Karışımda aşım · Kazanç 0 dB · Son 5 saniye”. Kullanıcının istediği kazancı haber vermeden değiştirme. İleride korumalı bir seçenek düşünülürse kendi adı, gecikmesi ve ayrı kabul testleri olsun.

[Altın Oran rehberindeki](Alt%C4%B1n%20Oran.md) **H = C − R − P** hesabı sabit bir kesit için yararlı. P son sabit kazanç öncesinde ölçülen tepe, C hedef tavan, R ek pay. P = −8 dBTP, C = −2 dBTP ve R = 1 dB seçilirse +5 dB alan kalır. P = −0,7 dBTP olursa 2,3 dB azaltmak gerekir. Bunlar örnek tasarım hedefleri. Uygulama şu anda aşımda `0,89 / tepe` oranına göre elle seçilecek kademeyi öneriyor. [Rota ölçeri](../crates/volume-tools-router/src/meter.rs#L197-L235) ayrı Windows dublaj akışıyla sonraki toplamı göremez. Gelecek ses için temiz çıkış garantisi verilemez.

<a id="tutarlilik"></a>

## 4. Tutarlılık denetimi

### 4.1. Aynı tepeler, farklı kazanç önerisi · P0

**Ölçüm.** Geçerli [beş saniyelik geçmiş](../src/main.rs#L8123-L8154), [tepe ölçeri](../crates/volume-tools-router/src/meter.rs#L145-L179) ve [uyarı metni](../src/main.rs#L265-L275) ayrı bir Rust deneyinde birlikte çalıştırıldı. Uygulama penceresi açılmadı. İki yapay mono kesit, %100 kazanç, aynı ölçüm nesli ve aralarında bir saniye olan iki arayüz okuması kullanıldı.

| Kesit | Girdi | Örnek tepesi | Tahmini örnekler arası tepe | Tek başına öneri |
|---|---|---:|---:|---:|
| A | `[0.85, 0.85, -0.85]` | 0,8500 | 1,228412 | %72 |
| B | `[0.95, 0.60]` | 0,9500 | 1,019849 | %87 |

- **A → B** sırasında son uyarı +0,2 dBTP ve %87 oldu.
- **B → A** sırasında son uyarı +1,8 dBTP ve %72 oldu.
- %87'de A tekrar gelirse beklenen tepe yaklaşık `1,228412 × 0,87 = 1,069`. Daha önce görülen aşım için öneri yetersiz kalıyor. %72 ile yaklaşık 0,884 olur.

**Neden.** Daha yüksek örnek tepeli bir blok, örnekler arası tepesi daha yüksek olan önceki bloğun önüne geçebiliyor. Ayrıca örnek 1,5, kestirilen tepe 2,0 iken metin +3,5 dBFS yazıyor, öneri +6,0 dBTP değerine dayanıyor. [Mevcut test](../src/main.rs#L9122-L9130) bu ikinci davranışı bekliyor.

**Düzeltme ve kabul.** Pencereleri `max(output, true_peak)` ile kıyasla. Seçilen bloğun tanısını yanında tut. Eşitlik kuralını belirle. İki tepeyi farklı birimlerle göster. İki sırada da ilk beş saniye içinde %72 çıkmalı. A süresi dolunca ve yalnız B kalınca %87 beklenmeli. Kazanç veya ölçüm nesli değişince eski uyarı taşınmamalı. Deney kayıtlı kazancı değiştirmemeli.

### 4.2. Stereo konuşma maskesi 3D yolunda etkisini kaybediyor · P0

**Kod ve ölçüm.** Normal stereoda konuşma maskesi iki kanalın ortak bölümünü işler. 3D etkin veya geçiş sürerken [yönlendirici](../crates/volume-tools-router/src/live.rs#L1609-L1631) stereo kareyi `[L,R,0,0,0,0,0,0]` olarak genişletiyor. [Sekiz kanallı yol](../crates/volume-tools-router/src/lib.rs#L692-L703) maskeyi bundan sonra çağırıyor. [Filtre](../crates/volume-tools-router/src/lib.rs#L274-L301) çok kanallı girişte yalnız merkezdeki üçüncü değeri okuyor. Bu örnekte o kanal sessiz.

Ayrı Rust deneyinde her koşul için yeni `RouterDsp` açıldı. 48 kHz'de 1 kHz sinüs, tepe 0,1, 30 × 480 kare, canlı kazanç %100. Yalnız `set_mask_percent(0)` ve `set_mask_percent(100)` karşılaştırıldı. Son blokta aynı satırdaki iki çıkış arasındaki en yüksek mutlak fark ölçüldü. Buradaki 0, doğrudan filtre komutudur. Arayüzdeki Duck Auto farklı çalışır.

| Yol | Maske 0 RMS | Maske 100 RMS | En büyük örnek farkı |
|---|---:|---:|---:|
| Gerçek stereo, L = R, 3D kapalı | 0,070711 | 0,010617 | 0,089740 |
| L = R, sekiz kanala sıfırlarla genişletilmiş, 3D açık | 0,049174 | 0,049174 | **0,000000** |
| Yalnız gerçek merkez kanalı, 3D açık | 0,075221 | 0,011586 | 0,107211 |

Sonuç tek başına konuşma filtresine ait. **Genel arka plan kısması çalışmaya devam edebilir.** Dublaj bekçisi [iki etkiyi birden](../crates/volume-tools-router/src/lib.rs#L542-L552) istiyor. Deney, kodun ürettiği sekiz kanallı ara biçimi doğrudan DSP'ye verdi. Windows'tan gerçek bir dublaj kaydı alınmadı.

**Düzeltme ve kabul.** Özgün giriş düzenini koru. İki kanalın ortak bileşenini genişletmeden önce bir kez işle. Gerçek 5.1/7.1'de merkezi kullan. Sırf merkez sessiz diye gerçek çok kanallı kaydı stereo sayma. [Paket düzeyindeki düzeneğe](../crates/volume-tools-router/src/diagnostics.rs#L53-L96) senaryo ekle. Eş fazlı L/R'de maskenin etkisi hem 3D açık hem kapalıyken ölçülebilmeli. Ters fazlı L/R'de, LFE'de ve yan kanallarda yalnız maskeden kaynaklanan fark en çok `1e-6` olmalı. Genel kısma bu testte sabit tutulmalı. Açma ve kapama geçişinde filtre iki kez çalışmamalı.

### 4.3. Arayüzde duyulan etkiyi doğru anlatmak

Aşağıdaki maddeler **kod incelemesi**. Canlı arayüzde gözlemlenmiş kullanıcı şikâyeti olarak sayılmamalı.

| Durum | Bugünkü ayrışma | Önerilen davranış ve sınama |
|---|---|---|
| 3D açık, oda kapalı | [Profil](../src/main.rs#L5253-L5257) etkinlik için iki bayrağı da istiyor. [Panel](../src/listening_panel.rs#L69-L75) “3D route inactive” yazabiliyor. [DSP](../crates/volume-tools-router/src/live.rs#L1586-L1591) kişisel ayarı ana 3D bayrağıyla uyguluyor. | “3D etkin · Oda kapalı”. Eş L/R ve merkez −6 dB ile etkiyi doğrula. Bağlantı kesilince “Rota bekleniyor” göster. |
| Profil Off | [Off](../src/stage.rs#L1128-L1146) temel profili seçiyor. Ana 3D açık kalabiliyor. | “Temel · Elle yerleşim” adını dene. “Tüm 3D kapalı” yalnız ana anahtar için kullanılsın. |
| 3D kapatıp tekrar açma | [Tekrar açma](../src/main.rs#L3763-L3779) [oda, hareket ve kulaklık profilini](../src/main.rs#L2442-L2455) sıfırlıyor. Elle konumlar korunuyor. Önceki ayarla hızlı kıyas zorlaşıyor. | Profili bozmayan “Geçici devre dışı bırak” ekle. A → kapalı → A sonrasında aynı kayıt, aynı ayarlar ve aynı başlangıç durumunda aynı çıkış bekle. |
| Width ve RT60 | [Telemetri kartı](../src/main.rs#L5168-L5206) profil genişliğini ve hesaplanan yankı süresi tahminini yazıyor. Balanced profil 1,25× iken %100 genişlikte [DSP hedefi](../crates/volume-boss-dsp/src/lib.rs#L482-L488) 1,90×. [Oda kapalıyken](../crates/volume-boss-dsp/src/lib.rs#L3803-L3827) yankı payı sıfır olabiliyor. | “Profil 1,25× · Hedef 1,90×” veya yalnız hedef. Oda kapalıysa RT60 için çizgi. Fiziksel oda ölçümü izlenimi verme. |
| 2 giriş → 8 çıkış | [Amp kartı](../src/main.rs#L286-L309) kanal sayısından “3D Surround” çıkarabiliyor. Düz 7.1'e [stereo kopyalama](../crates/volume-tools-router/src/live.rs#L1458-L1481) yalnız ön çifti doldurur. [İşlem seçimi](../crates/volume-boss-dsp/src/lib.rs#L4363-L4374) girişe de bağlı. | “2 → 7.1 PCM · Ön çift” yaz. Tek kanallık darbelerle çıkan konumları doğrula. 5.1.2'yi ayrı sınamak için aynı kanal sayısında maske değiştir. |
| Amp açık | [Restoration etiketi](../src/main.rs#L322-L335) anahtara bağlı. [Doğrudan çok kanallı yolda](../crates/volume-tools-router/src/lib.rs#L482-L492) stereo restorasyon çalışmıyor. [8 → 2 sonrasında](../crates/volume-tools-router/src/lib.rs#L714-L742) çalışabiliyor. | 6 → 6 ve 8 → 8 için çalışan ton işlemini, 8 → 2 için gerçekten etkin restorasyonu göster. |
| Studio Save | [Save](../src/main.rs#L4887-L4902) varken [kaydırıcı değişikliği](../src/main.rs#L5113-L5126) de kalıcı yazıyor. [Listening ayarı](../src/listening_panel.rs#L192-L196) otomatik kaydoluyor. | Mevcut davranış korunacaksa “Değişiklikler otomatik kaydedilir” yaz. Save'in ek olarak ne sakladığını belirt. Geri dönüp açınca sonuç açıklamayla aynı olsun. |
| Check effects | [Sabit deneyler](../crates/volume-tools-router/src/diagnostics.rs#L25-L52) aynı PCM'de [göreli RMS farkını](../crates/volume-tools-router/src/diagnostics.rs#L165-L208) ölçüyor. | “Standart efekt testi” adını kullan. Ayrı “Bu profili karşılaştır” işleminde anlık ayarları sabitle. Farkı kalite yüzdesi diye gösterme. |

### 4.4. Dublajda tutarlılık

**Duck Auto** şu an [100 kuvvetine](../src/dubbing.rs#L681-L690) karşılık geliyor. Bu, asıl sesin tamamen susacağı anlamına gelmiyor. Çalışan rotada [zemin hedefi −12 dB](../crates/volume-tools-router/src/master.rs#L19-L22) ve ayrıca konuşma maskesi var. Rota yoksa [uygun etkin Windows oturumları](../src/dubbing/ducking.rs#L15-L98) önceki seviye değerinin %10'una indirilebiliyor. Kullanıcının elle yaptığı değişikliği koruma davranışı iyi. Windows oturum yüzdesi, kalibre edilmiş akustik dB ölçümü sayılamaz.

**Öneri.** “Kapalı”, “Otomatik” ve “Elle” ayrı seçim olsun. Hangi uygulamaların etkileneceği gösterilsin. Rota değişirse kullanıcı hangi yöntemle kısıldığını görsün. İki uygulama açıkken Auto, %50, iptal ve cümle ortasında elle seviye değiştirme ayrı ayrı denensin.

**Dil değişimi.** [Model kaydında](../src/main.rs#L575-L590) uyumsuzluk engelleniyor. [Ana karttan hedefi değiştirmek](../src/main.rs#L3600-L3622) yeni dili hemen yazabiliyor. [Çalışma sırasında kontrol](../src/dubbing/pipeline.rs#L192-L205) uyumsuz işi durduruyor. Örneğin OPUS TR → EN seçiliyken hedefi Türkçe yapmak sorunu sonraki cümleye erteler. [Aynı dil çözümlemesini](../src/dubbing/models.rs#L378-L416) kayıt öncesinde iki ekranda da çağır. Geçerli seçimi koru veya uyumlu modeli birlikte öner. Kaynak model tarafından sabitleniyorsa “Otomatik · Model TR kullanıyor” göster.

<a id="plan"></a>

## 5. Geliştirme planı ve yapay zekâ için iş kartları

**Ürün yönü.** Volume Tools'un en ayırt edici deneyimi, kullanıcının yabancı dilde bir yayında Türkçe konuşmayı öne alması, asıl sesi istediği kadar koruması ve yaptığı değişikliği aynı kaynakta anında karşılaştırması olabilir. İlk teslimi bu senaryoya göre tasarlardım. Aşağıdaki sıralama öneridir. Hiçbir düzeltme bu raporla uygulanmış sayılmaz.

| Sıra | İş ve başlangıç dosyası | Bittiğini gösteren sonuç |
|---|---|---|
| P0 · 1 | **Tepe geçmişi** · `src/main.rs`, `meter.rs`. Önce §4.1 örneğini hatayı yakalayan test olarak ekle. | A/B ve B/A aynı %72 önerisini veriyor. Süre, kazanç ve nesil sınırlarında eski değer temizleniyor. RAW örnekleri değişmiyor. |
| P0 · 2 | **Stereo konuşma maskesi** · `live.rs`, yönlendirici `lib.rs`, `diagnostics.rs`. Hangi noktada kaç kanallı giriş olduğunu koru. | §4.2 testleri hem DSP hem gerçek paket fonksiyonunda geçiyor. Genel Duck açıkken ek kısma iki kere uygulanmıyor. |
| P0 · 3 | **Çıkış kimliği ve işlem durumu** · `outputs.rs`, `spatial.rs`, `live.rs`, `src/main.rs`. İstek, açılan akış ve ölçümü ayır. | Çıkış değişiminde eski maskeyi ve sağlayıcıyı temizle. Sekiz kanalın iki düzenini ayır. Başarısız çok kanallı açılışta gerçek stereo ve nedeni görünsün. |
| P0 · paralel | **Dağıtım doğrulaması** · [sürücü rehberi](surucu-imzalama.md), [sürücü tanısı](../crates/volume-tools-router/src/driver.rs). | Normal Windows güvenlik ayarlarıyla temiz kurulum, yeniden başlatma, sesin tek kez ulaşması, kaldırma ve fiziksel aygıta dönüş doğrulanmış olmalı. Hazır olmayan kurulumda bekleyen kontrol etkin görünmemeli. |
| P1 · 4 | **Profil ve arayüz** · `src/main.rs`, `src/stage.rs`, `src/listening_panel.rs`. Önce oda bayrağını ayır, sonra A/B ve kayıt davranışı. | §4.3 durum tablosu geçiyor. Aynı profil geri çağrılabiliyor. RT60 tahmini ve gerçek ölçüm ayrılmış. |
| P1 · 5 | **Dublaj** · `src/dubbing/{models,pipeline,ducking}.rs`, `src/dubbing.rs`. Aynı doğrulamayı ana karta taşı. | Geçersiz dil tercihi kalıcı yazılmıyor. İki oturum, iptal, aygıt değişimi ve kullanıcının elle yaptığı değişiklikler sınanıyor. |
| P1 · 6 | **Yükseklik geçişi ve kesinti** · `live.rs::remap_heights`, `diagnostics.rs`. | 48 ve 96 kHz'de %0 → %100 → %0 sırasında paket uzunluğundan bağımsız geçiş. Merkez ve LFE korunuyor. Sert kapatma beklentisi ayrıca geçiyor. |
| P2 · 7 | **Kulaklık uyarlaması** · `binaural_hrir.rs`, `listening.rs`. Kör deneyden sonra az sayıda farklı profil dene. | Profil seçimi yeni bir klipte tekrar ölçülüyor. Yön ve ton sonuçlarıyla birlikte p99 maliyeti ve CPU farkı raporlanıyor. |
| P2 · 8 | **Uygulamanın kendi nesneleri** · `spatial.rs`, `object_scene.rs`. İlk aday öndeki dublajın konum denetimi. | Sıfır nesne kapasitesinde PCM'e tek geçiş, açılış sonrası hatada cümle tekrarı yok. Sonra iki bağımsız uygulama sesi denenebilir. |

**Dosya yolları.** Tablodaki `live.rs`, `outputs.rs`, `spatial.rs`, `diagnostics.rs`, `meter.rs` ve `listening.rs` dosyaları [yönlendirici dizininde](../crates/volume-tools-router/src/lib.rs). `binaural_hrir.rs` ve `object_scene.rs` ise [DSP kitaplığında](../crates/volume-boss-dsp/src/lib.rs).

### Bir sonraki sürümde önerdiğim görünüm

Kullanıcı tek bakışta “Neyi seçtim, şimdi ne çalışıyor, ölçer ne görüyor?” sorularını yanıtlayabilmeli. Aşağıdaki tablo önerilen ekran metinlerini gösteriyor.

| Alan | Örnek gösterim | Kural |
|---|---|---|
| Giriş | Diğer uygulamalar · 2 kanal · 48 kHz | Kendi sürecini dışlayan yakalama ile aygıt yakalamasını ayır. |
| Etkin çıkış | Kulaklık · Stereo · Paylaşımlı WASAPI | Açılmış istemciden oku. Henüz açılmadıysa “Bekliyor” göster. |
| Uzamsal işlem | VT kulaklık açık · Oda kapalı · Windows kapalı | Sanal ve fiziksel biçim ayrı okunsun. Sorgu başarısızsa “Bilinmiyor” yaz. |
| İstenen ve uygulanan | %200 · 1,90× · +5,58 dB hedef | Rampa sürüyorsa veya rota kapalıysa hedefi ölçüm gibi sunma. |
| Tepe | Örnek −1,4 dBFS · Tahmini tepe +1,8 dBTP · Son 5 sn | Ölçüm noktası “VT çıkışı” olarak yazılsın. Ayrı konuşma akışı hesaba dahil edilmediyse açıkça belirt. |
| Dublaj | Merkez PCM · Otomatik kısma · Türkçe | Yalnız istenen modu göstermek yerine nesne akışı gerçekten açıldı mı, PCM'e neden dönüldü, bildir. |

Birden fazla uzamsal işlem ihtimalinde önerilen metin **“Sanal çıkışta Windows Sonic, Volume Tools'ta kulaklık efekti seçili. Yönü karşılaştırmak için birini geçici kapatın.”** Uygulama, kullanıcının Windows ayarını kendiliğinden değiştirmemeli. İşleme sırası doğrulanmadıysa çifte işlem kesinleşmiş gibi yazmamalı.

**Ses motoru için uygulama notu.** Aygıt ve biçim sorgularını kontrol iş parçacığında yap. Ses iş parçacığına küçük, tutarlı bir durum kopyası gönder. Her rota değişimine bir nesil numarası ver. Eski aygıttan gecikmiş bir ölçüm yeni karta yazılmasın. [Bugünkü kanal sayısı aktarımı](../crates/volume-tools-router/src/live.rs#L922-L940) genişletilirken paylaşılan bellek sürümü ve geriye dönük uyumluluk kontrol edilmeli.

**Yükseklik örneği.** [Mevcut dağıtıcı](../crates/volume-tools-router/src/live.rs#L1486-L1514) her pakette tek açı kullanıyor. 7.1 → 7.1.4 testinde sabit 0,25 ön sol örneği, %0'dan %100'e geçildiğinde bir paket sınırında ön soldan üst ön sola taşınabilir. Bu, sayısal sıçrama riski. İşitilmiş bir tık kaydı yok. Kaydırıcı için 10–20 ms açı geçişi dene. Yalıtılmış kanal çiftinde iki genliğin kareleri toplamını koru. [3D kapatıldığında üst kanalların hemen susması](../crates/volume-tools-router/src/diagnostics.rs#L349-L375) mevcut ayrı koşuldur.

### Eski belgelerden hangi işleri taşımamalı?

| Önceki bilgi | 1.3.14 için karar |
|---|---|
| Eski tam karşılaştırmanın 1.0.5 ölçümleri, 1.3.3 kodu ve 10 üzerinden puanları | Tarihsel ipuçları. Güncel kalite, gecikme veya sıralama olarak aktarma. 7.1 stres örneği ayrıca yeniden doğrulandı. |
| Altın Oran rehberinin 1.3.10'a kadar olan önerileri | Taşmanın ilk oluştuğu aşamayı bulma yöntemi kullanılabilir. Örnek tavan, koruma ve profil değerlerini kurulu ürünün varsayılanı sayma. |
| [1.3.10 teknik raporu](dolby-atmos-kapsamli-rapor.md) ve [1.3.11 değişiklikleri](dublaj-1.3.11.md) | İlk rapordaki her hata hâlâ açık kabul edilmemeli. Sonraki sürümlerde kanal seçimi ve dil desteği değişti. |
| [#10](https://github.com/crzyprty/Volume-Tools/issues/10), [#11](https://github.com/crzyprty/Volume-Tools/issues/11) | Kaynakta artık [merkez veya ön çift seçimi](../crates/volume-tools-router/src/lib.rs#L77-L93) ve çok kanallı maske var. Testlerde sessiz kalması gereken kanallar sınanıyor. §4.2'deki stereo genişletme vakası farklı. |
| [#12](https://github.com/crzyprty/Volume-Tools/issues/12), [#13](https://github.com/crzyprty/Volume-Tools/issues/13), [#14](https://github.com/crzyprty/Volume-Tools/issues/14) | [Çekçe ve Fince listede](../src/languages.rs#L42-L43). [Duck ve Speed açıklamaları](../assets/faq.html#L429-L432) güncellenmiş. Ana karttaki geç doğrulama için §4.4 geçerli. |
| [1.3.14 onarım raporu](onarim-raporu-1.3.14.md) | Amp ve doğrusal kazanç için güncel başlangıç. Kod 52 o kontrolün sonucu. Güncel aygıta yeniden bakılmalı. |

GitHub'da bir kaydın açık olması eski belirtinin aynı biçimde sürdüğünü kanıtlamaz. Kayıtları kapatmadan önce ilgili sürüm, yeniden üretim ve mümkünse gerçek cihaz sonucu eklenmeli. Bu incelemede kayıt durumları değiştirilmedi.

<a id="deney"></a>

## 6. Hangisinin daha iyi duyulduğunu nasıl ölçeriz?

### Önceki Dolby deneyi ne anlatıyor?

[1.3.10 deneyinde](deneyler-1.3.10.md) Atmos for Headphones etkinliği doğrulanmış Windows çıkışına önde ±30° konumlarına 24'er darbe gönderilmiş. Yön başına 512 örneklik, 48 kHz'de yaklaşık 10,67 ms'lik yanıt çıkarılmış. [Windows'un geri yakalanan çıkışı](../crates/volume-tools-router/src/spatial_measurement.rs#L32-L57) ile [VT'nin oda etkisi kapalı referans filtresi](../crates/volume-tools-router/src/spatial_measurement.rs#L145-L162) kıyaslanmış.

| Yakın ve uzak kulak enerjisi arasındaki fark | Birinci yön | İkinci yön |
|---|---:|---:|
| O ölçümdeki Windows çıkışı | 10,01 dB | 9,99 dB |
| VT Balanced Studio referansı | 6,03 dB | 6,03 dB |

**Çıkarım.** İki filtre bu yönlerde farklı kulaklar arası seviye ipuçları üretiyor. Daha büyük fark, daha doğru konum algısı veya daha iyi ses anlamına gelmez. Bir tarafta Windows çıkışının tamamı, diğerinde bir filtre var. Arka, üst, hareketli kaynaklar, uzun yankı ve insan tercihi bu ölçümden öğrenilemez. Eski sonucu bugünkü farklı fiziksel çıkışa taşımak da doğru olmaz.

### Üç ayrı deney öneriyorum

| Deney | Koşullar | Ana ölçüt |
|---|---|---|
| A · Aynı stereo içerik | Aynı PCM kesiti, aynı çıkış. İşlemsiz stereo, VT tek başına, Atmos for Headphones tek başına, Windows Sonic tek başına. Her modda gerçekten hangi işlemin etkin olduğu kaydedilir. | Kör tercih, konuşma kelime doğruluğu, ton, 30 dakika sonunda yorgunluk. |
| B · Aynı yönler | Kontrollü mono kaynakları ön, yan, arka ve üstte oynat. Aynı koordinat verilemiyorsa yalnız ortak yönleri eşleştir. Ayrıca özgün Atmos içeriğini tüm zinciriyle ayrı bir senaryo olarak değerlendir. | Mutlak açı hatası, ön–arka karışma oranı, üst–alt doğru yanıt oranı, hareket sürekliliği. |
| C · Kullanıcı görevi | Aynı sahnede özgün konuşma, VT merkez ayarı, VT Türkçe dublaj. Sessiz ve efektli bölümler ayrı. | Anlaşılan kelime yüzdesi, çeviri anlam hatası, kayıp/tekrar, ilk hece gecikmesi ve kullanıcı tercihi. |

**Deney disiplini**

1. Aynı kulaklık, DAC, çıkış, Windows sürümü, örnekleme hızı, içerik sürümü ve dil kullan. Uygulama sürümünü, modları, EQ'yu, ek ses işlemlerini ve seçili biçimi kaydet. Kapalı, açık tasarımlı kulaklık ve kulak içi modeli ayrı gruplandır.
2. Bir koşulda tek uzamsal işlemci kullan. Hangi işlemin devrede olduğu doğrulanamıyorsa “belirsiz” işaretle. Önceden işlenmiş karşılaştırma kaydını dinlerken tekrar efekt uygulama. Korunan içeriğin kaydına gerek yok. Kendi test sinyalini veya kullanımına izin verilen kesitleri seç.
3. Tüm koşulları aynı zaman aralığında, çıkışta ölç. [ITU-R BS.1770](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I) tabanlı ölçerle program yüksekliğini ve gerçek tepeyi denetle. Başlangıç deney hedefi olarak ±0,5 LU ve taşmasız çıkış kullan. İkisi de sağlanana kadar yüksek olanı azalt. Bu tolerans proje önerisidir.
4. [ABX aracı](../.agents/blind_abx.py#L34-L84) aynı uzunlukta dosyalarda RMS farkını 0,1 dB ile sınırlar. RMS eşlemesi LUFS kontrolünün yerini tutmaz. Dış dosyaların başlangıçlarını ayrıca hizala. Kulaklar arasındaki gecikmeyi bozma. [Hazırlık aracının](../.agents/prepare_abx.py#L54-L71) `--atmos-confirmed` seçeneği yalnız etiketi değiştirir.
5. Sıralamayı rastgeleleştir. A ve B'yi duyduktan sonra X'in hangisine eş olduğunu sor. Ardından tercih ve “fark yok” seçeneği sun. Önceden belirlenmiş tek bir 12 turluk bağımsız deneyde rastgele tahminle en az 10 doğru olasılığı `79 / 4096 ≈ %1,93`. Bu, ayırt etme sonucudur. Tercih sorusu ayrıdır. Çoklu karşılaştırmaları önceden planla.
6. İlk pilotta örneğin 12 dinleyici ve iki oturumla başla. Katılımcı başına sonucu, dağılımı ve belirsizliği ver. Aynı dinleyicinin turlarını bağımsız dinleyiciler gibi sayma. Profil ayarını bir klipte seçip ayrı bir klipte değerlendir. [ITU-R BS.1116](https://www.itu.int/rec/R-REC-BS.1116-3-201502-I) kontrollü öznel testler için ek kaynaktır. Bu pilot standart uyumluluğu iddiası taşımaz.
7. Gecikme için aynı zaman tabanında çalışan harici ölçümle giriş işaretinden fiziksel çıkışa kadar en az 100 tekrar al. İşlemsiz yolu da ölç. Başlangıç ve kararlı akışı ayır. p50, p95, p99, tıklama, kesinti, kuyruk ve CPU'yu boşta ve oyun yükünde raporla. Dublajda kaynak cümlesinin bitişi ile ilk Türkçe hece arasındaki süreyi ayrıca yaz.

**Sürüm kararı için öneri.** Yeni bir HRTF profilini ancak profil ayarında kullanılmamış kliplerde ön–arka hatasını düşürüyor, konuşma anlaşılabilirliğini bozmuyor ve kesinti yaratmıyorsa varsayılan yap. Dinleyicilerin bir kısmında fayda sağlıyor ama herkeste aynı sonucu vermiyorsa isteğe bağlı tut. Gecikme için karşılıklı ölçüm gelmeden “Atmos'tan hızlı” iddiası kullanma.

<a id="devir"></a>

## 7. Geliştiriciye ve sonraki yapay zekâya devir

İlk küçük değişikliği **§4.1'deki geçmiş hatasıyla** sınırla. Ses örneklerine müdahale etmeden doğrulanabiliyor. Sonraki bağımsız değişiklik §4.2 olsun. Bu iki işi aynı anda değiştirmek, bir hatayı diğerinin etkisiyle gizleyebilir.

### Tekrarlanabilir kontrol

Aşağıdaki komutlar depo kökünde, Rust MSVC araçları ve bağımlılıklar hazırken çalışır. Bu incelemede Cargo önbelleği yeterli olduğu için çevrimdışı kip kullanıldı. Temiz ortamda önce [hazırlık adımlarına](../README.md#reproduce-the-build) bakın.

~~~powershell
git status -sb
git log -1 --oneline
./.agents/spatial-audit.ps1
python -B .agents/blind_abx.py --self-test
cargo test --offline --locked --release -p volume-tools-router -p volume-boss-dsp --no-fail-fast -- --test-threads=1
cargo build --offline --locked --release -p volume-tools-router
./target/release/volume-tools-router.exe --probe
./target/release/volume-tools-router.exe --spatial-probe
./target/release/volume-tools-router.exe --self-test
1..3 | ForEach-Object { ./target/release/volume-tools-router.exe --benchmark }
~~~

Bu komutlar §4'teki iki ek karşı örneği kendiliğinden çalıştırmaz. Onlar kaynak işlevleriyle bellekte ayrıca sınandı. Kalıcı test eklerken aşağıdaki girdileri kullanın.

**Tepe geçmişi için test.** Mevcut `src/main.rs` test modülüne eklenebilir. Aşağıdaki örnek, uygulamadaki işlevler ve derlenmiş yönlendiriciyle ayrı çalıştırıldı. A → B sırasında ikinci okuma beklenen tepeyi koruyamadı. Yalnız deneyde, seçim koşulunu `r.output.max(r.true_peak) > best.output.max(best.true_peak)` olarak değiştirince iki sıra da geçti. Bu dar kapsamlı deney 181 testin dışında. Kalıcı düzeltme için süre, kazanç, eşitlik ve nesil değişimi testleri de gerekiyor.

~~~rust
#[cfg(windows)]
#[test]
fn held_peak_is_independent_of_arrival_order() {
    use volume_tools_router::measure_peak;
    let a = measure_peak(&[0.85, 0.85, -0.85], 1);
    let b = measure_peak(&[0.95, 0.60], 1);
    let t = std::time::Instant::now();
    for pair in [[a, b], [b, a]] {
        let mut history = OverloadHistory::default();
        for (i, mut r) in pair.into_iter().enumerate() {
            r.generation = 1;
            r.gain = 100;
            let now = t + std::time::Duration::from_secs(i as u64);
            let held = history.update(now, 100, r);
            if i == 1 {
                assert!((held.true_peak - a.true_peak).abs() < 1e-6);
                assert_eq!(suggested_volume(100, held.output.max(held.true_peak)), Some(72));
            }
        }
    }
}
~~~

**Maske testi için girdi.** Her denemede yeni işlemci kur. `RouterDsp::new(48000., 100, spatial)` ve `set_live_route_mode(true)` kullan. Her paket için `s[n] = 0.1 × sin(2πn / 48)` üret. §4.2'deki ilk satırda `process_interleaved` ile `[s,s]`, diğerlerinde `process_7_1_to_stereo` ile `[s,s,0,0,0,0,0,0]` ve `[0,0,s,0,0,0,0,0]` çalıştır. Sonra doğrudan `Trial::routed_block` ile özgün stereo girişini sınayarak paketleme katmanını da kapsa. Özgün düzeni bilen katmanda düzeltme yapıldığında gerçek sekiz kanal için beklenen davranışı değiştirme.

### Sonuç kaydı

Her değişiklik için şu altı satır yeterli. Ekran görüntüsü veya tanı kaydına aygıt kimliği, kişisel yol, konuşma metni ve ham ses eklemeyin.

~~~text
Sürüm ve test edilen değişiklik =
Kaynak düzeni, etkin çıkış, kanal maskesi, Windows uzamsal biçimi =
İstenen ayar, uygulanan işlem, ölçüm noktası =
Önceki sonuç, yeni sonuç, birim ve tekrar sayısı =
Başarısız veya atlanan kontroller ve nedeni =
Geri dönüş yöntemi ve bir sonraki doğrulama =
~~~

**Son karar.** Önce doğru çıkışı ve doğru kazanç önerisini görünür kılın. Sonra 3D açıkken konuşma davranışını tutarlı hale getirin. Bu temel üzerinde en güçlü ürün deneyi, kullanıcının aynı sahneyi tek hareketle karşılaştırıp konuşmayı anlayabildiği ve istediğinde özgün sese geri dönebildiği bir dinleme deneyimidir.
