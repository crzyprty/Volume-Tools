# Volume Tools ve Dolby Atmos kapsamlı teknik rapor

> 1.3.14 için [yeni karşılaştırma ve geliştirici rehberine](dolby-atmos-karsilastirma-1.3.14.md) bakın. Aşağıdaki teknik inceleme 1.3.10 dönemini belgeliyor.

> **24 Aralık 2026 güncellemesi** — Aşağıdaki bulgular 1.3.10 sürümünü anlatır. 1.3.11 için çok kanallı dublaj, SpeechMask, kanal maskesi ve model uyumluluğundaki değişiklikler [test notlarında](dublaj-1.3.11.md) yer alıyor. Fiziksel hoparlör ölçümü ve sürücü imzası açık kalıyor.

> Bu rapordaki açık kaynak ifadeleri incelenen MIT sürümüne aittir. Güncel uygulama [PolyForm Shield 1.0.0](../LICENSE) koşullarıyla sunulur. [Lisans kapsamı](lisanslama.md)

**İnceleme tarihi** 23 Aralık 2026
**Kod tabanı** `main` dalı, `9537b5a`
**Son uygulama commit'i** `2a4c8ac`, sürüm `1.3.10`
**Kapsam** Windows x64 masaüstü uygulaması, Rust DSP, WASAPI yönlendiricisi, yerel sürücü adayı, dublaj ve test altyapısı

> Bu belge sıfırdan başlar. Dolby Atmos'ın ne taşıdığını, Volume Tools'un bugün hangi veriyi işlediğini, kodda hangi hataların bulunduğunu ve gerçekçi bir geliştirme sırasını tek yerde toplar. Sayısal sinyal testleri dinleme testi olarak yorumlanmamalıdır.

## 1. Kısa karar

Volume Tools güçlü bir Windows ses işleme ve dublaj prototipi durumunda. 3D sahne, EQ, HRTF benzeri kulaklık işleme, kanal dönüşümü, canlı dublaj, ölçüm araçları ve kendi nesne veri modeli bulunuyor. Buna karşılık uygulama şu anda Dolby Atmos içeriğini çözen, Atmos metadata'sını alan veya Atmos bit akışı üreten bir oynatma zinciri değil.

En büyük teknik fark giriş verisinde bulunuyor.

- Volume Tools çoğunlukla Windows loopback veya sanal çıkıştan alınmış PCM karelerini görüyor.
- Dolby Atmos, yatak kanallarına ek olarak bağımsız ses nesneleri ve bu nesnelerin konumunu taşıyan metadata kullanıyor.
- PCM'e karıştıktan sonra bir helikopteri, diyalog nesnesini veya üstten gelen yağmuru özgün nesne olarak geri çıkarmak mümkün değil.
- Volume Tools'un `VTOS` ve 7.1.4 sahne kodu nesne kavramını modelleyebiliyor. Canlı Windows yolu bu modeli henüz çoklu nesne girişine bağlamıyor.

**Ürün kararı**

1. Önce canlı ses yolundaki kanal, dublaj ve sürücü engelleri düzeltilmeli.
2. Sonra uygulamanın kendi ürettiği ses için çoklu Windows Spatial Audio nesne yolu kurulmalı.
3. Atmos içerik uyumluluğu hedefleniyorsa bit akışı geçişi veya lisanslı bir Dolby kod çözücü ayrı bir ürün kapsamı olarak ele alınmalı.
4. Dolby markasıyla eşdeğerlik iddiası yapılmadan ölçüm, donanım testi ve kör dinleme yayımlanmalı.

## 2. İnceleme tabanı ve kanıt sınırı

### 2.1 Yerel depo durumu

- `git fetch origin` sonrası yerel `main` ile `origin/main` aynı durumda.
- Uzak dalın başı `9537b5a` ve son yayın `v1.3.10`.
- Çalışma alanında rapordan önce gelen `docs/console.md` ve `docs/hatalar.md` değişiklikleri korundu.
- GitHub Actions son uygulama koşusu [51300207380](https://github.com/crzyprty/Volume-Tools/actions/runs/51300207380) `qa` ve `release` işlerinde başarılı.
- Uzak depoda açık kayıtlar #1 ve #10–#14. #2–#9 kapatılmış durumda.

### 2.2 Test kanıtı

`docs/journal.md` içindeki 1.3.10 kaydında son Rust çalışması 449 başarılı, 57 atlanan ve 0 başarısız test olarak raporlanıyor. Windows nesne sınaması, DSP öz sınaması, web kontrolleri ve kurulum dosyası doğrulaması da kayda alınmış.

Bu inceleme sırasında `./.agents/qa.ps1 rust` tekrar çalıştırılmak istendi. Mevcut kabukta `cargo` PATH içinde bulunmadığı için komut başlamadan 1 koduyla durdu. Bu nedenle bu rapor için yeni bir derleme sonucu üretilmedi ve önceki doğrulanmış günlük sonuçları temel alındı.

### 2.3 Yapılmayan kontroller

Aşağıdakiler bu raporda yapılmış gibi gösterilmemelidir.

- Temiz Windows kurulumunda imzalı sürücü kurulumu
- Gerçek 5.1.2 veya 7.1.4 hoparlörlerle fiziksel çıkış ölçümü
- Aynı içerikle Dolby Atmos ve Volume Tools arasında insan dinleyici kör testi
- HDMI üzerinden Dolby MAT, Dolby Digital Plus veya Dolby TrueHD bit akışı testi
- Kişiye özel kulak ölçümü ve SOFA veri setiyle HRTF doğrulaması
- Uzun süreli Bluetooth gecikme ve kopma testi

## 3. Dolby Atmos'ı sıfırdan anlamak

### 3.1 Kanal tabanlı ses

Klasik stereo, 5.1 ve 7.1 sistemlerinde miks, sesleri sabit kanallara dağıtır. 5.1 içinde tipik sıra ön sol, ön sağ, merkez, LFE, surround sol ve surround sağdır. Kaynak daha sonra başka bir hoparlör düzenine giderse dönüştürme kanal kurallarına bağlı olur.

Bu modelde sesin “helikopter nesnesi” olarak ayrı kimliği yoktur. Helikopter hangi kanallara karıştırıldıysa alıcı yalnızca o kanalları görür.

### 3.2 Atmos yatak ve nesne

Dolby Atmos iki veri türünü birlikte kullanır.

- **Bed** sabit yerleşimli çok kanallı tabandır. Ev sineması üretiminde 7.1.2 yatak sık kullanılan düzendir.
- **Object** tek bir ses kaynağı ve ona bağlı konum, hareket, boyut ve seviye bilgisidir. Nesne zaman içinde taşınabilir.

Dolby, ev içeriğinde aynı anda 128 bağımsız nesneye kadar destek verdiğini ve metadata'nın alıcıya nesnelerin yerini bildirdiğini açıklar. [Dolby'nin ev teknolojisi özeti](https://professional.dolby.com/tv/home/dolby-atmos/) bu modeli ve 128 nesne sınırını anlatır. [Dolby'nin oyun geliştirici sayfası](https://professional.dolby.com/gaming/gaming-getting-started/dolby-atmos-for-developers/) nesne tabanlı işleme ve farklı cihaz düzenlerine uyarlamayı açıklar.

### 3.3 Renderer ne yapar

Atmos renderer, içerik metadata'sını dinleyicinin gerçek hoparlör düzeniyle birleştirir. Aynı nesne 5.1.2, 7.1.4, soundbar veya kulaklıkta farklı hoparlör kazançlarına ve HRTF işleme yollarına dönüşür. Bu işlem sesin tek bir sabit kanal önceden seçilmesine dayanmaz.

### 3.4 Dağıtım ve codec

Atmos metadata'sı PCM kanallarından ayrı bir kavramdır. Dolby Atmos teslimi Dolby Digital Plus, Dolby TrueHD ve başka lisanslı taşıma zincirleri üzerinden yapılabilir. Dolby'nin renderer kılavuzu TrueHD yolunu kayıpsız nesne teslimi, Dolby Digital Plus yolunu ise geriye uyumlu temel karışım ve yan metadata olarak açıklar. [Dolby Atmos Renderer kılavuzu](https://professional.dolby.com/siteassets/content-creation/dolby-atmos/dolby_atmos_renderer_guide.pdf)

Dolayısıyla şu ifadeler farklıdır.

| İfade | Anlamı |
| --- | --- |
| Stereo veya 7.1 PCM | Kanalların örnekleri vardır, özgün nesne metadata'sı olmayabilir |
| Atmos metadata | Nesne konumu ve hareket talimatları vardır |
| Atmos bit akışı | Codec, metadata ve ses verisi taşıma biçimi vardır |
| Atmos renderer | Metadata'yı hoparlör veya kulaklık çıkışına dönüştürür |
| Sanal 3D efekt | Uygulama PCM'i bir algoritmayla yeniden karıştırır |

Volume Tools'un mevcut DSP'si son satıra yakındır. Bu, Atmos codec çözücüsü veya Atmos bit akışı desteği anlamına gelmez.

### 3.5 Windows Spatial Audio ile ilişki

Windows Spatial Audio API, uygulamaların sabit ve dinamik uzamsal nesneler açmasına izin verir. Microsoft örneği `ISpatialAudioClient` ile format desteği sorgulamayı, dinamik nesne yuvası almayı, her blokta buffer doldurmayı ve konum güncellemeyi gösterir. [Microsoft Spatial Audio nesne örneği](https://learn.microsoft.com/en-us/windows/win32/coreaudio/render-spatial-sound-using-spatial-audio-objects)

`ISpatialAudioObject` dinamik nesnenin zaman içinde taşınabildiğini belirtir. Bu API Windows'un nesne renderer'ıdır ve Dolby Atmos metadata kod çözücüsü değildir. [Microsoft ISpatialAudioObject](https://learn.microsoft.com/en-us/windows/win32/api/spatialaudioclient/nn-spatialaudioclient-ispatialaudioobject)

## 4. Volume Tools bugün nasıl çalışıyor

### 4.1 Genel veri akışı

```text
Uygulamalar ve oyunlar
        │
        ▼
Windows PCM endpoint veya process loopback
        │
        ▼
volume-tools-router
  format anlaşması, kuyruk, gap düzeltme, ölçüm
        │
        ▼
RouterDsp ve volume-boss-dsp
  EQ, boost, HRTF, stage, kanal dönüşümü
        │
        ├── PCM fiziksel endpoint
        ├── Windows Spatial Audio tek nesne denemesi
        └── dublaj WASAPI çıkışı
```

Bu akışta girişte Atmos nesne metadata'sı okunmuyor. Bir film veya oyun Windows'a önceden karışmış PCM veriyorsa router bu PCM'i alır.

### 4.2 Ana bileşenler

| Bileşen | Konum | Görev |
| --- | --- | --- |
| Masaüstü UI | `src/main.rs`, `src/stage.rs`, `src/listening_panel.rs` | Ayarlar, 3D harita, dinleme profilleri, dublaj arayüzü |
| DSP | `crates/volume-boss-dsp/src/lib.rs` | EQ, 3D, HRTF benzeri filtreler, kanal ve sahne işleme |
| HRTF | `crates/volume-boss-dsp/src/binaural_hrir.rs` | Woodworth ITD, 64 tap FIR, oda yansımaları ve profil parametreleri |
| Sahne renderer | `crates/volume-boss-dsp/src/object_scene.rs` | Mono nesneyi 7.1.4 yatağa dağıtma |
| VTOS | `crates/volume-boss-dsp/src/vtos.rs` | Projeye özgü PCM24 ve nesne metadata blok biçimi |
| WASAPI router | `crates/volume-tools-router/src/live.rs` | Loopback yakalama, format anlaşması, fiziksel çıkış |
| Windows nesne yolu | `crates/volume-tools-router/src/spatial.rs` | Uygulamanın kendi mono sesini dinamik nesne olarak çalma |
| Dublaj | `src/dubbing.rs`, `src/dubbing/*` | Tanıma, çeviri, TTS ve WASAPI oynatma |
| Sürücü adayı | `driver/*` | Volume Tools sanal çıkışı için SysVAD tabanlı aday |

### 4.3 Mevcut yeteneklerin gerçek sınırı

- DSP içinde 7.1.4 yatak ve 200 nesne kapasiteli VTOS veri modeli var.
- `object_scene.rs` bağımsız mono nesneyi 7.1.4 yatağa ağırlıklarla dağıtıyor.
- Canlı Windows yolu `process_capture_bytes` ile PCM bloklarını işliyor.
- `spatial.rs` Windows nesne yolunda `MaxDynamicObjectCount` değerini sorguluyor, fakat aktivasyon parametresinde bir nesne istiyor ve dublajı tek mono akış olarak gönderiyor.
- `spatial.rs` içindeki dublaj konumu `[0, 0, -1]` olarak sabit. Bu, dublaj sesini tek bir aşağı/ön nesne olarak çalma denemesidir.
- `mono_at` çok kanallı girişin kanallarını ortalayıp tek mono örneğe indiriyor. Bu işleme bir Atmos nesnesinin özgün kanalını yeniden kurmaz.

## 5. Dolby Atmos karşılaştırması

| Alan | Volume Tools 1.3.10 | Dolby Atmos ekosistemi | Sonuç |
| --- | --- | --- | --- |
| Giriş | Windows loopback ve PCM | Bed, nesne PCM'i ve metadata | Volume Tools metadata kaybından sonra çalışıyor |
| Nesne sayısı | VTOS'ta 200, canlı Windows yolunda tek nesne denemesi | İçerik ve renderer zincirinde 128'e kadar | Paket kapasitesi canlı bağlantı kanıtı değildir |
| Konum | UI stage, DSP pan, tek dublaj konumu | Metadata ile nesne başına konum ve hareket | Volume Tools konumu kendisi üretir |
| Yükseklik | 5.1.2 ve 7.1.4 PCM türetme, HRTF profil parametresi | Renderer gerçek düzeni kullanır | Fiziksel üst hoparlör doğrulaması eksik |
| Kulaklık | Prosedürel HRTF benzeri filtre ve profil | Dolby binaural renderer ve cihaz lisansı | Aynı algoritma veya kalite iddiası yapılamaz |
| Codec | PCM, WAV, FLAC ve dahili VTOS | Dolby Digital Plus, TrueHD, MAT ve lisanslı zincirler | Atmos bit akışı çözme yok |
| Donanım çıkışı | WASAPI fiziksel endpoint | Dolby uyumlu AVR, soundbar veya Windows spatial endpoint | Sürücü ve cihaz yeteneği belirleyici |
| Dublaj | Tanıma, çeviri ve TTS | Dolby Atmos'ın temel işlevi değil | Volume Tools'un ayrı ürün avantajı |
| Açık kaynak | Kaynak ve testler erişilebilir | Dolby codec ve renderer bileşenleri lisanslı | Birlikte kullanım için lisans sınırı incelenmeli |
| Kurulum | Sürücü adayı imzasız, temiz kurulumda Code 52 kaydı var | Dolby Access ve üretici sürücüleri | Sistem genelinde efekt çalışması engellenebilir |

## 6. Kod hataları ve eksikler

Aşağıdaki sınıflandırmada yüksek öncelik sesin yanlış çıkması veya özelliğin çalışmaması anlamına gelir. Orta öncelik kullanıcı beklentisini, ölçümü veya bakım maliyetini etkiler.

### 6.1 Yüksek öncelik

#### H1 Sanal çıkış ve imza engeli

**Belirti**  Temiz Windows kurulumunda sistem genelindeki efekt zinciri için gerekli Volume Tools sanal çıkışı bulunmuyor veya Windows Kod 52 ile engelliyor.

**Kod ve kanıt**  `driver/README.md`, `docs/surucu-imzalama.md` ve GitHub [#1](https://github.com/crzyprty/Volume-Tools/issues/1). Uygulama fiziksel veya process loopback ile bazı yolları deneyebiliyor, fakat bu yol sanal çıkışın yerini tutmuyor.

**Etkisi**  Kullanıcı uygulamanın 3D haritasını değiştiriyor, fakat sistem sesinin kulaklığa veya hoparlöre gerçekten bu DSP'den geçtiği kanıtlanamıyor.

**Kapanış ölçütü**

- Temiz ve güncel Windows x64 üzerinde imzalı sürücü kurulumu
- Aygıt Yöneticisi'nde hatasız aygıt
- Varsayılan çıkış değişimi ve geri alma
- 2, 6 ve 8 kanal test tonu
- Kaldırma sonrası eski varsayılan aygıtın geri dönmesi
- Kod 52 ve imza hatasının UI'da doğru açıklanması

#### H2 Dublajın çok kanallı çıkışta tüm kanallara kopyalanması

`src/dubbing.rs` içindeki `write_frames_to_buffer` her karedeki tek dublaj örneğini `dev_ch` kadar tekrar ediyor. Bu davranış stereo için merkezlenmiş bir ses gibi çalışabilir, fakat çok kanallı çıkışta LFE, üst ve surround kanallarına da aynı dublaj gönderilir.

**Etkisi**

- Diyalog LFE'ye taşınabilir.
- Üst kanallarda istenmeyen konuşma oluşabilir.
- 5.1.2 ve 7.1.4 sahnesinde konuşma yatağa yayılır.

**Öneri**

- Dublaj için açık bir `DialogueBus` tanımlayın.
- Stereo çıkışta eşit L/R veya merkez pan seçin.
- 5.1 ve 7.1 çıkışta yalnız merkez, merkez yoksa ön çift kullanın.
- LFE, height ve surround kanallarını varsayılan olarak sıfır tutun.
- Nesne yolu açıksa dublajı tek mono dinamik nesneye gönderin.
- Kanal maskesine dayalı birim testleri 2, 6, 8 ve 12 kanal için ekleyin.

Bu kayıt uzak depoda [#10](https://github.com/crzyprty/Volume-Tools/issues/10) olarak açık.

#### H3 Konuşma azaltma filtresinin çok kanallı yolda atlanması

`crates/volume-tools-router/src/live.rs` içinde 5.1 ve 7.1 girişler için DSP ve kanal dönüşümü uygulanıyor. `SpeechMask` ile özgün konuşmayı azaltan yolun çok kanallı fiziksel çıkışa aynı şekilde bağlanmadığı ölçümle gösterildi.

**Etkisi**  Dublaj sesi yükselse bile özgün merkez konuşma yeterince azalmıyor. Sonuç iki dilin üst üste binmesi olabilir.

**Öneri**

- Kanal maskesinden merkez kanalını kesin olarak seçin.
- Merkez yoksa ön çift için seçilebilir stereo konuşma modu kullanın.
- `SpeechMask` işlemini `DialogueBus` ile aynı ara veri yapısında çalıştırın.
- Müzik ve efektlerde yanlış bastırmayı ölçün.
- Konuşma anlaşılırlığı için kelime doğruluk oranı veya ABX yerine ayrı konuşma skoru raporlayın.

Bu kayıt uzak depoda [#11](https://github.com/crzyprty/Volume-Tools/issues/11) olarak açık.

#### H4 Windows nesne yolu tek nesne ile sınırlı

`crates/volume-tools-router/src/spatial.rs` aktivasyon parametresinde `MinDynamicObjectCount: 1` ve `MaxDynamicObjectCount: 1` kullanıyor. `play_voice` tek mono kaynak üretip sabit konumla çalıyor. `probe` sistemin daha yüksek bir nesne sınırı bildirmesine rağmen bu sınır kullanılmıyor.

**Etkisi**  Kodda 128 veya 200 nesne görülmesi, canlı Windows yolunun bu sayıda nesneyi desteklediği izlenimini verebilir. Gerçekte uygulama dublaj için tek nesne açıyor.

**Öneri**

- `AudioScene` içinde sabit kimlikli nesne listesi oluşturun.
- Her nesne için PCM kuyruğu, seviye, konum, boyut ve yaşam süresi tutun.
- `BeginUpdatingAudioObjects` sonucundaki boş yuva sayısına göre önceliklendirme yapın.
- Nesne yuvası azalınca sessiz veya düşük öncelikli nesneyi serbest bırakın.
- `SetEndOfStream` ve nesne yeniden kullanımını test edin.
- UI'da desteklenen, talep edilen ve etkin nesne sayılarını ayrı gösterin.

#### H5 VTOS, sahne renderer'ı ve canlı route arasında veri sözleşmesi yok

`crates/volume-boss-dsp/src/vtos.rs` 200 nesne ve metadata taşıyan bir dosya/blok biçimi tanımlıyor. `object_scene.rs` 7.1.4 bed oluşturuyor. Buna rağmen `process_capture_bytes` bu nesne bloklarını okumuyor. Canlı route doğrudan interleaved PCM işliyor.

**Etkisi**  Proje içindeki nesne kodu test kapsamını büyütüyor, fakat kullanıcı sesindeki nesnelerle ilişkilendirilmiyor. Bu durum ürün belgelerinde kapasite ile gerçek çıkışın karıştırılmasına yol açıyor.

**Öneri**

- VTOS'u açıkça proje içi deney biçimi olarak etiketleyin.
- Canlı route için `AudioScene` giriş adaptörü yazın.
- Bed ve object verisini aynı zaman damgası ve örnek sayısıyla taşıyın.
- PCM fallback ile object path arasında seviye eşlemesi yapın.
- VTOS'u Dolby bit akışı veya ADM BWF olarak adlandırmayın.

#### H6 Atmos içeriği için bit akışı ve metadata kod çözücüsü yok

Depoda Dolby Digital Plus, Dolby TrueHD, Dolby MAT veya Atmos metadata akışını çözen bir bileşen bulunmadı. `rodio`, `hound`, WASAPI ve dahili VTOS kullanımı PCM işleme sağlar. `VTOS` projeye özgü bir biçimdir.

**Etkisi**  Atmos içeren bir film veya oyunun Windows'a karışmış PCM çıkışından nesne konumlarını geri kazanmak mümkün değil.

**Öneri**

- İlk ürün hedefini bit akışı çözmek yerine `Atmos-compatible application object renderer` olarak tanımlayın.
- Atmos dosyası oynatılacaksa lisanslı Dolby bileşeni veya lisansı uygun bir harici oynatıcıyla bitstream passthrough tasarlayın.
- FFmpeg veya başka bir codec bağımlılığı seçilecekse patent, dağıtım ve lisans incelemesi yapılmadan ürün içine alınmamalı.
- Desteklenen giriş biçimlerini UI ve README'de açık listeleyin.

### 6.2 Orta öncelik

#### M1 HRTF verisi ölçülmüş kişisel HRIR değil

`binaural_hrir.rs` Woodworth küre modeli, parametrik pinna/head-shadow filtreleri, 64 tap FIR ve oda yansımaları kullanıyor. Kullanıcıya baş boyutu ve kulak ipuçları ayarlanabiliyor, fakat kişiye ait mikrofon ölçümü veya SOFA HRIR yükleme yolu yok.

**Etkisi**  Bir profilin anatomik ad taşıması kişiye özel doğruluk garantisi oluşturmaz. Ön/arka ve üst/alt karışması farklı kulaklarda değişebilir.

**Öneri**

- MIT KEMAR gibi lisansı uygun referans SOFA profilleri ekleyin.
- Kullanıcıdan ölçüm alma veya SOFA içe aktarma seçeneği tasarlayın.
- HRIR yön tablolarında interpolasyon ve filtre geçişlerini ölçün.
- Profil adlarını ölçüm kaynağı ile birlikte gösterin.

#### M2 Hoparlör yüksekliği PCM'den türetiliyor

`remap_heights` mevcut bed sinyalini üst kanallara paylaştırıyor. Bu işlem height kanalının özgün Atmos nesnesi olduğu anlamına gelmez. Gerçek 5.1.2 veya 7.1.4 hoparlör sırası ve fiziksel akustik henüz doğrulanmadı.

**Öneri**

- Her kanal maskesini gerçek WAVEFORMATEXTENSIBLE maskesiyle kaydedin.
- 5.1.2, 7.1.4 ve stereo fallback için ayrı kanal sinyali testleri yazın.
- Ses kartı çıkışını ortak saatle geri kaydedip çapraz kanal sızıntısını ölçün.
- Height etkisini hoparlör yerleşimi ve oda bilgisiyle ayrı raporlayın.

#### M3 Kanal maskesi, kanal sayısı ve UI düzeni tek kaynaktan gelmiyor

`channel_mask_for_channels`, `render_layout`, `remap_output` ve `remap_heights` farklı seviyelerde kanal sırası bilgisi taşıyor. Bu kodlar mevcut testlerle kısmen doğrulanıyor, ancak tüm Windows maskeleri ve 12 kanallı düzenler için tek bir tür güvence vermiyor.

**Öneri**

- `SpeakerLayout` enum ve `ChannelIndex` tanımlayın.
- Maskeden layout çıkarma işini tek bir modüle taşıyın.
- Her layout için beklenen sıra, mask ve downmix matrisi tablo olarak saklansın.
- Bilinmeyen maskede güvenli stereo fallback ve görünür uyarı kullanın.

#### M4 Dublaj katalogları ile hedef dil tablosu ayrışıyor

`src/dubbing/local_catalog.rs` içinde bulunan OPUS EN→CS ve EN→FI seçenekleri `src/languages.rs` hedef listesinde yok. Bu nedenle All models ekranında seçilebilen bazı paketler kaydedilemeyebilir.

Bu kayıt [#12](https://github.com/crzyprty/Volume-Tools/issues/12) olarak açık.

**Kapanış ölçütü**

- Katalog, hedef dil tablosu ve kayıt doğrulaması tek kaynaktan üretilsin.
- Menüde görünen her paket için geçerli hedef dili ve ses stilini bulundurun.
- Eksik model indirme bağlantısı testte hata olarak gösterilsin.

#### M5 Kaydetme, Test ve canlı çeviri aynı dil doğrulamasını kullanmıyor

Dili kaydeden UI yolu ile Test düğmesi farklı model veya dil çifti seçebiliyor. Bir model kaydedildikten sonra hedef dil değişirse canlı çeviri ile test sonucu ayrışabiliyor.

Bu kayıt [#13](https://github.com/crzyprty/Volume-Tools/issues/13) olarak açık.

**Öneri**

- `TranslationConfig` için tek `validate()` fonksiyonu kullanın.
- Kaydetme, Test ve canlı çalışma öncesinde aynı doğrulamayı çağırın.
- Geçersiz kombinasyonu seçime izin vermeden veya açık hata ile gösterin.
- Test'in gerçekten kayıtlı yönü ve paketi kullandığını loglayın.

#### M6 UI ipuçları gerçek DSP ayarlarıyla uyuşmuyor

Duck ve Speed açıklamaları, mevcut slider aralıkları ve otomatik hız davranışıyla tam eşleşmiyor. Bu kayıt [#14](https://github.com/crzyprty/Volume-Tools/issues/14) olarak açık.

**Öneri**

- İpucu metinlerini gerçek kazanç, hız ve kuyruk davranışından üretin.
- Dublaj kazancını ve özgün ses ducking oranını ayrı gösterin.
- Otomatik hızın hangi koşullarda 1.28 kata kadar çıktığını açıklayın.
- UI metni için davranış testleri ekleyin.

### 6.3 Ürün ve kalite riskleri

#### Q1 İmzasız dağıtım

Yerel paketlerden ana kurulumun imzasız olduğu günlükte kayda alınmış. Test imzası üretim imzası değildir. Sürücü imzası ayrıca çözülmemiştir.

**Etkisi**  Windows SmartScreen, kernel driver policy ve kullanıcı güveni bakımından yayın engeli oluşur.

**Plan**

- Uygulama sertifikası ve sürücü sertifikası süreçlerini ayırın.
- CI'da imza varlığı, sertifika zinciri, zaman damgası ve SHA-256 kontrol edin.
- İmzasız yerel test paketlerini Releases'e koymayın.

#### Q2 Ürün adı ile teknik özellik karışabilir

DSP menüsünde `Atmos` adında bir profil veya geniş oda davranışı bulunması Dolby Atmos uyumluluğu anlamına gelmez. UI ve README'de bu adın bir ses profili olduğu açıkça yazılmalı.

#### Q3 “Sıfır distorsiyon” gibi doğrulanmamış ifadeler

DSP yorumlarında sıfır distorsiyon ve sıfır yankı gibi kesin ifadeler var. Bu ifadeler ölçüm protokolü, THD+N, frekans cevabı veya gecikme sınırı olmadan teknik garanti olarak kullanılmamalı.

## 7. Önerilen hedef mimari

### 7.1 Ortak ses sahnesi

```rust
struct AudioScene {
    timestamp_frames: u64,
    sample_rate: u32,
    bed: Option<BedBlock>,
    objects: Vec<AudioObjectBlock>,
}

struct AudioObjectBlock {
    id: u32,
    samples_mono: Vec<f32>,
    position: Position,
    size: f32,
    gain: f32,
    priority: u8,
    end_of_stream: bool,
}
```

Bu veri yapısı Dolby formatı olduğunu iddia etmez. Uygulamanın kendi bed ve nesne renderer'ını canlı PCM, dublaj ve test koduyla aynı sözleşmede birleştirir.

### 7.2 Renderer katmanı

1. `PcmRenderer` bilinmeyen veya metadata'sız giriş için güvenli mevcut yolu çalıştırır.
2. `ObjectBedRenderer` uygulamanın kendi `AudioScene` verisini 7.1.4 veya stereo HRTF çıkışına dönüştürür.
3. `WindowsSpatialRenderer` desteklenen Windows endpoint'inde nesneleri `ISpatialAudioObject` yuvalarına bağlar.
4. `BitstreamPassthrough` lisanslı bir oynatıcıdan gelen Dolby bit akışını değiştirmeden HDMI/AVR'ye aktarır.
5. `LicensedDolbyDecoder` ancak yasal ve teknik onaydan sonra eklenebilecek ayrı bir bileşendir.

### 7.3 Nesne yaşam döngüsü

- Uygulama nesneye kalıcı ID verir.
- Her audio tick'te konum, seviye ve buffer güncellenir.
- Boş Windows yuvası yoksa öncelik kuyruğu uygulanır.
- Düşük öncelikli nesne sona erdirilir veya bed'e düşürülür.
- Nesne bitişi `SetEndOfStream` ile bildirilir.
- Windows yolu başarısız olursa aynı `AudioScene` PCM fallback renderer'a gönderilir.
- Fallback iki kez dublaj üretmemeli ve geçişte kısa fade kullanmalıdır.

### 7.4 Kanal düzeni sözleşmesi

| Layout | Kanal sırası | Kullanım |
| --- | --- | --- |
| Mono | FC | Konuşma fallback |
| Stereo | FL, FR | Kulaklık ve basit çıkış |
| 5.1 | FL, FR, FC, LFE, SL, SR | Temel surround |
| 7.1 | FL, FR, FC, LFE, BL, BR, SL, SR | Geniş bed |
| 5.1.2 | 5.1 + TFL, TFR | Üst ön kanal deneyi |
| 7.1.4 | 7.1 + TFL, TFR, TBL, TBR | Sahne renderer ve fiziksel doğrulama |

Kanal maskesi, kanal sırasının tek kaynağı olmalı. Sadece kanal sayısına göre yükseklik varsayılmamalı.

## 8. Geliştirme yol haritası

### Faz 0 · doğruluk ve güvenlik

**Hedef** Mevcut özellikleri yanlış ses üretmeden güvenilir hale getirmek.

1. #10 için dublaj `DialogueBus` ve kanal maskesi yönlendirmesi.
2. #11 için çok kanallı `SpeechMask` bağlantısı.
3. #12 ve #13 için katalog ve dil doğrulamasını birleştirmek.
4. #14 için UI açıklamalarını gerçek ayarlarla eşleştirmek.
5. `SpeakerLayout` türü ve kanal haritası testleri.
6. HRTF ve Atmos adlandırmasını teknik sınırlarla açıklamak.

**Çıkış koşulu** 2, 6, 8 ve 12 kanal testlerinde LFE ve height diyalog sızıntısı yok, geçerli dil seçenekleri kaydedilebiliyor, tüm regresyon testleri geçiyor.

### Faz 1 · canlı nesne renderer

**Hedef** Uygulamanın kendi seslerini çoklu nesne olarak yönetmek.

1. `AudioScene` sözleşmesini eklemek.
2. Dublaj, object test ve sahne noktalarını nesne kimlikleriyle üretmek.
3. Windows nesne sayısını sorgulayıp gerçek kapasiteyi kullanmak.
4. Her nesneyi mono PCM ve metadata ile güncellemek.
5. Yuva yokluğu, yeniden bağlanma ve fallback testleri.
6. Stereo kulaklık ve 7.1.4 bed renderer'ını aynı sahneyle sınamak.

**Çıkış koşulu** En az 8 sentetik nesne farklı konumlarda hareket ediyor, enerji sıçraması olmuyor, nesne yolu kapalıyken aynı sahne PCM fallback ile kesintisiz çalıyor.

### Faz 2 · HRTF ve fiziksel hoparlör ölçümü

**Hedef** Sayısal DSP testini gerçek çıkış kanıtıyla tamamlamak.

1. Lisansı uygun SOFA profillerini yüklemek.
2. Kişisel profil kalibrasyonu veya ölçüm içe aktarma.
3. 5.1.2 ve 7.1.4 gerçek kanal sırası testi.
4. Ortak saatli giriş ve fiziksel çıkış kaydı.
5. Düşük, orta ve yüksek gecikme modları için p50 ve p95 ölçümü.

**Çıkış koşulu** Her profil için frekans cevabı, kanal ayrımı, gecikme ve clipping ölçümü yayımlanır.

### Faz 3 · Atmos içerik entegrasyonu

**Hedef** Kapsamı doğru adlandırılmış içerik uyumluluğu.

1. Öncelikle Dolby Atmos bitstream passthrough tasarlayın.
2. Oynatıcı, AVR ve HDMI yeteneklerini sorgulayın.
3. Bit akışını PCM'e açıp yeniden paketlemek yerine lisanslı decoder seçeneğini değerlendirin.
4. Dolby Digital Plus, TrueHD, MAT ve ADM BWF için destek tablosu oluşturun.
5. Patent, lisans, dağıtım ve marka kurallarını hukuk incelemesinden geçirin.

**Çıkış koşulu** Her desteklenen biçim, decoder veya passthrough yolu ve desteklenmeyen biçim kullanıcıya açıkça bildirilir.

### Faz 4 · yayın kalitesi

1. Microsoft imzalı sürücü ve uygulama sertifikası.
2. Temiz Windows kurulumunda otomatik geri alma.
3. CI'da sürüm, imza, checksum ve installer manifest denetimi.
4. Telemetri olmadan yerel hata raporu ve yeniden üretme paketi.
5. Belgelerde ölçülmüş sonuç ile varsayımı ayırma.

## 9. Test planı

### 9.1 Birim testleri

- Kanal maskesi ve layout dönüşümü
- Mono, stereo, 5.1, 7.1, 5.1.2 ve 7.1.4 kanal konumu
- LFE'ye dublaj sızıntısı olmaması
- Merkez kanal konuşma azaltması
- NaN, sonsuz değer, eksik blok ve sıfır uzunluk
- Nesne metadata sınırları ve konum normalizasyonu
- VTOS CRC, frame sayısı, negatif PCM24 ve trailing data
- Nesne yuvası dolu, boş ve yeniden kullanım senaryoları

### 9.2 Özellik testleri

- UI'da seçilen profilin DSP'ye ulaştığı
- Dublajın seçilen dil ve model ile çalıştığı
- Test düğmesinin kaydedilmiş yapılandırmayı kullandığı
- Route kapanınca fiziksel varsayılanın geri geldiği
- Fiziksel cihaz değişince yeniden anlaşma yapıldığı

### 9.3 Windows entegrasyon testleri

- Temiz Windows 10 ve Windows 11
- İmzalı ve imzasız sürücü ayrımı
- Stereo kulaklık, USB ses kartı, HDMI AVR ve soundbar
- 44.1, 48, 96 ve 192 kHz
- 16, 24 ve 32 bit PCM
- Windows Sonic, Dolby Atmos for Headphones ve kapalı uzamsal ses
- Bluetooth A2DP ve gecikmeli cihaz

### 9.4 Dinleme ve ABX

Her koşulda ses seviyesi eşitlenmeli, rastgele sıra kullanılmalı ve uzamsal işlemeler aynı anda açılmamalı.

| Ölçüm | Sonuç |
| --- | --- |
| Yön doğruluğu | Azimut ve yükseklik hata dağılımı |
| Ön/arka ayrımı | Karışan deneme oranı |
| Konuşma | Sözcük anlaşılırlığı ve tercih ayrı puanlanır |
| Doğallık | Ayırt edilebilirlik ve tercih ayrı raporlanır |
| Gecikme | Girişten fiziksel çıkışa p50 ve p95 |
| Kesilme | Saat başına drop, gap ve toparlanma süresi |
| Performans | CPU, DSP blok süresi, bellek ve sıcaklık |

## 10. Öncelik tablosu

| Öncelik | İş | Dosya veya kayıt | Kabul ölçütü |
| --- | --- | --- | --- |
| P0 | İmzalı sanal çıkış | `driver/*`, [#1](https://github.com/crzyprty/Volume-Tools/issues/1) | Temiz kurulumda Kod 52 yok |
| P0 | Çok kanallı dublaj yönlendirmesi | `src/dubbing.rs`, [#10](https://github.com/crzyprty/Volume-Tools/issues/10) | LFE ve height sessiz |
| P0 | SpeechMask bağlantısı | `crates/volume-tools-router/src/live.rs`, [#11](https://github.com/crzyprty/Volume-Tools/issues/11) | Merkez konuşma ölçülebilir azalır |
| P0 | Dil ve model sözleşmesi | `src/languages.rs`, `src/dubbing/local_catalog.rs`, [#12](https://github.com/crzyprty/Volume-Tools/issues/12), [#13](https://github.com/crzyprty/Volume-Tools/issues/13) | Menüdeki her seçenek kaydedilir ve aynı test edilir |
| P1 | UI açıklamalarını düzeltme | [#14](https://github.com/crzyprty/Volume-Tools/issues/14) | Slider davranışı ile metin eşleşir |
| P1 | Ortak AudioScene | `crates/volume-boss-dsp/*`, `crates/volume-tools-router/*` | Bed ve nesne aynı sözleşmede |
| P1 | Çoklu Windows nesnesi | `crates/volume-tools-router/src/spatial.rs` | En az 8 nesne hareket testi |
| P1 | Kanal layout türü | `live.rs`, `object_scene.rs` | Maskeye dayalı güvenli eşleme |
| P2 | HRIR kalibrasyonu | `binaural_hrir.rs` | SOFA veya ölçüm profili |
| P2 | Fiziksel 5.1.2 ve 7.1.4 testi | Windows cihaz laboratuvarı | Uçtan uca kayıt |
| P3 | Atmos passthrough veya decoder | Yeni codec sınırı | Lisans ve biçim matrisi |

## 11. Ne yapılmamalı

- PCM kanal sayısını Atmos kanıtı olarak sunmayın.
- UI'daki `Atmos` profil adını Dolby uyumluluk sertifikası gibi kullanmayın.
- VTOS nesne sayısını Windows canlı yolunun etkin kapasitesi olarak göstermeyin.
- Sentetik sinyal testini insan dinleme sonucu diye yayımlamayın.
- İmzasız sürücüyü normal kullanıcı kurulumuna üretim sürümü diye dağıtmayın.
- Codec lisansını ve patent durumunu incelemeden Dolby bit akışı çözme iddiası eklemeyin.

## 12. Sonuç

Volume Tools'un güçlü tarafı, açık kaynaklı bir Rust uygulaması içinde ses yönlendirme, DSP, dublaj ve sahne kontrolünü aynı projede birleştirmesi. Dolby Atmos ile gerçek teknik fark, ses kalitesinden önce giriş modelinde bulunuyor. Atmos nesne metadata'sı ve renderer zinciri içerik tarafından sağlanıyor. Volume Tools ise çoğunlukla son PCM karışımını alıp kendi işleme zincirini uyguluyor.

En hızlı ve güvenli ilerleme sırası şu olmalı.

1. Sanal aygıt ve imza sorununu kapatın.
2. Dublajı doğru kanal bus'ına taşıyın ve konuşma azaltmayı çok kanallı yola bağlayın.
3. Dil kataloglarını tek sözleşmeye indirin.
4. Ortak `AudioScene` ile uygulamanın kendi çoklu nesne yolunu kurun.
5. Gerçek cihaz ve dinleyici ölçümleri ekleyin.
6. Atmos bit akışı kapsamını ancak lisans ve codec kararı kesinleşince ayrı bir entegrasyon olarak yayınlayın.

Bu sırayla ürün hem mevcut PCM kullanıcılarına güvenilir fayda verir hem de gelecekteki nesne tabanlı renderer için temiz bir temel kazanır.

## 13. Kaynaklar

### Depo kaynakları

- [Mevcut Dolby karşılaştırması](dolby-atmos.md)
- [Hata listesi](hatalar.md)
- [1.3.10 deneyleri](deneyler-1.3.10.md)
- [Çalışma günlüğü](journal.md)
- [`volume-tools-router` canlı yol](../crates/volume-tools-router/src/live.rs)
- [Windows nesne yolu](../crates/volume-tools-router/src/spatial.rs)
- [Dublaj WASAPI çıkışı](../src/dubbing.rs)
- [HRTF implementasyonu](../crates/volume-boss-dsp/src/binaural_hrir.rs)
- [VTOS veri biçimi](../crates/volume-boss-dsp/src/vtos.rs)
- [7.1.4 sahne renderer'ı](../crates/volume-boss-dsp/src/object_scene.rs)

### Dolby ve Microsoft kaynakları

- [Dolby Atmos for the Home](https://professional.dolby.com/tv/home/dolby-atmos/)
- [Dolby Atmos for Developers](https://professional.dolby.com/gaming/gaming-getting-started/dolby-atmos-for-developers/)
- [Dolby Atmos for Content Creators](https://professional.dolby.com/content-creation/Dolby-Atmos-for-content-creators/)
- [Dolby Atmos Renderer Guide](https://professional.dolby.com/siteassets/content-creation/dolby-atmos/dolby_atmos_renderer_guide.pdf)
- [Microsoft Render Spatial Sound Using Spatial Audio Objects](https://learn.microsoft.com/en-us/windows/win32/coreaudio/render-spatial-sound-using-spatial-audio-objects)
- [Microsoft ISpatialAudioObject](https://learn.microsoft.com/en-us/windows/win32/api/spatialaudioclient/nn-spatialaudioclient-ispatialaudioobject)
