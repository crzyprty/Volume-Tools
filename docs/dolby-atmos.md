# Volume Tools ve Dolby Atmos

**23 Aralık 2026 · Windows x64 · 1.3.8 karşılaştırması ve 1.3.9 düzeltmeleri**

**1.3.9 güncellemesi.** Merkez kanalı panı, hoparlörlerde yükseklik ve yüksek hızlarda kulaklar arası süre düzeltildi. [11 sinyal deneyi](hatalar.md) geçti. [Yeni sürücü](../driver/README.md) derleniyor, ancak Microsoft imzası ve gerçek oynatma doğrulaması bekleniyor. Bu değişiklikler Dolby Atmos akışı çözme veya oyunun bağımsız ses nesnelerine erişim sağlamıyor. Aşağıdaki tablo ve ilk ölçümler 1.3.8'i belgeliyor.

İncelenen [kaynak ağacı](https://github.com/crzyprty/Volume-Tools/tree/4d875cd70629c304756bf27750b3082f2b45a125) ile [v1.3.8](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.8) arasındaki değişiklikler belgeler ve bakım araçlarıyla sınırlı. [Hata listesi ve deneyler](hatalar.md) ayrı izleniyor.

## Hangi iş için hangisi?

- **Atmos destekli oyun veya film** için Windows'ta Dolby Atmos daha uygun. İçeriğin sağladığı bağımsız ses konumlarını ve yükseklik bilgisini desteklenen çıkışa taşıyabiliyor. Volume Tools'un mevcut Windows yolu kanal olarak karıştırılmış sesi alıyor. [Microsoft Spatial Sound](https://learn.microsoft.com/en-us/windows/win32/CoreAudio/spatial-sound) ve [Dolby'nin oyun geliştiricisi kılavuzu](https://professional.dolby.com/gaming/gaming-getting-started/dolby-atmos-for-developers/) bu ayrımı açıklıyor.
- **Stereo müziği elle biçimlendirmek, sahne üzerinde frekans gruplarını taşımak, EQ ve dublajı birlikte kullanmak** için Volume Tools daha fazla doğrudan kontrol sunuyor. Bunun sistem sesinde duyulması için çalışan Volume Tools sanal çıkışı gerekiyor. [Kurulum bu sürücüyü sağlamıyor](https://github.com/crzyprty/Volume-Tools/issues/1). Canlı dublaj, desteklenen Windows sistemlerinde ayrı bir yakalama yolunu kullanabiliyor.
- **Aynı stereo kayıtta doğallık, adım yönü veya gecikme** bakımından kazanan belirlenmedi. Volume Tools üzerinde kod ve sayısal sinyal incelemesi yapıldı. Dolby tarafında üretici ve Windows belgeleri incelendi. Karşılıklı donanım ölçümü ya da kör dinleme yapılmadı.

## Özellikler ve sınırlar

| Başlık | Volume Tools 1.3.8 | Windows'ta Dolby Atmos | Karar verirken |
| --- | --- | --- | --- |
| Giriş | [WASAPI yönlendiricisi](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L407-L450) 2, 6 veya 8 kanallı PCM seçiyor. Çok kanallı açılış başarısız olursa stereo deneyebiliyor. | [Windows uzamsal ses API'si](https://learn.microsoft.com/en-us/windows/win32/CoreAudio/spatial-sound) sabit hoparlör kanalları ile konumu zaman içinde değişen ses nesnelerini kabul ediyor. | Kaynak yalnızca stereo veriyorsa bağımsız nesne koordinatları bu iki kanalın içinde ayrı veri olarak bulunmaz. |
| Kulaklık | [64 katsayılı filtreler, baş gölgesi, iki kulak arasındaki zaman farkı ve oda yansımaları](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/binaural_hrir.rs#L479-L642) ile stereo üretiyor. 5.1 önce 7.1 düzenine genişletiliyor. | [Dolby Atmos for Headphones](https://professional.dolby.com/gaming/gaming-getting-started/dolby-atmos-for-developers/) standart stereo kulaklıklarla kullanılabiliyor. | İkisi de kulaklığa iki kanal verir. Farkı girişteki konum bilgisi, işleme ve dinleyiciye uyum belirler. |
| Hoparlör ve yükseklik | [Canlı çıkış](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L397-L405) 1, 2, 6 veya 8 kanal. Diğer düzenlerde stereo talep ediliyor. Haritadaki Z ayarı 6 ve 8 kanallı deneyde etkisiz kaldı. | [Atmos ev sineması](https://professional.dolby.com/siteassets/tv/home/dolby-atmos/dolby-atmos-for-home-theater.pdf) uyumlu alıcı ve hoparlör düzenine göre ses dağıtıyor. Windows ayrıca HDMI üzerinden Atmos çıkışını destekliyor. | Fiziksel tavan hoparlörü hedefleniyorsa mevcut Volume Tools rotası yetersiz. |
| Harita ve nesneler | [Harita](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/src/stage.rs#L561-L760) aynı gruptaki noktaları ortalıyor. [Manuel işlem](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/lib.rs#L1506-L1567) dört grubu frekans ve kanal kazançlarına dönüştürüyor. | [İçerik üreticisi](https://professional.dolby.com/gaming/gaming-getting-started/dolby-atmos-for-developers/) nesnenin sesini ve konumunu ayrı sağlayabiliyor. | İki vokal aynı frekanslarda karışmışsa haritadaki iki etiket o şarkıcıları birbirinden ayırmaz. |
| Kullanıcı ayarları | [Altı bant EQ](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/lib.rs#L21-L26), profil, oda, hareket, manuel harita ve [çıkış koruması](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/master.rs#L6-L10) birlikte kullanılabiliyor. | [Dolby Access](https://www.dolby.com/experience/headphones/) ses ayarları ve deneme sunuyor. [Dolby destek ekibi](https://professionalsupport.dolby.com/s/question/0D5QQ00001zzwdH0AQ/to-create-multiple-profiles-on-dolby-access?language=en_US) üç özel EQ yuvası tarif ediyor. | Volume Tools'un belirgin avantajı harita ve işleme zinciri üzerinde ayrıntılı kontrol. İki üründe de EQ mevcut. |
| Kurulum ve kapsam | [Kaynak ve testler](../LICENSE) erişilebilir. [Sürücü](../driver/README.md) için normal Windows doğrulaması bekleniyor. [Dublaj](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/src/dubbing.rs) çeviri ve seslendirme yapabiliyor. | [Windows ayarlarından](https://support.microsoft.com/en-us/windows/hardware/drivers/how-to-turn-on-spatial-sound-in-windows) uzamsal biçim seçiliyor. Dolby Access ve uygun etkinleştirme gerekiyor. | Dublaj ve ses düzeyi yönetimi ayrı kullanım avantajları. Bunlar konum doğruluğunu kanıtlamaz. |

### Kodda 200 nesne görülmesi ne anlama geliyor?

[VTOS](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/vtos.rs#L1-L57) projeye ait 48 kHz PCM24 biçimi. Bir blokta en çok 256 kare ve 200 nesne yuvası var. 7.2 veya 7.1.2 düzeni kullanabiliyor. [Kendi kulaklık işleyicisi](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/vtos.rs#L300-L419) nesneleri 16 sanal yöne dağıtıyor. Ayrıca [ayrı bir 7.1.4 sahne karıştırıcısı](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/object_scene.rs#L72-L152) bulunuyor.

Bunlar test edilen kitaplık yetenekleri. [Canlı ses işleme yolu](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L1385-L1505) bunları çağırmıyor. Bu yolda Dolby bit akışını çözen, oyunun özgün nesne verisini alan veya HDMI üzerinden Atmos kodlayan bir bağlantı bulunmadı. Bir profilin adında Dolby geçmesi de uyumluluk kanıtı sayılmaz.

[Microsoft'un Windows 22621 için Mayıs güncellemesinden itibaren verdiği tabloda](https://learn.microsoft.com/en-us/windows/win32/CoreAudio/spatial-sound) kulaklık için en çok 128, HDMI ev sineması için 20 dinamik nesne belirtiliyor. Eski Windows sürümlerinin sınırları farklı. Bunlar platformun gerçek zamanlı kaynak sınırları. VTOS'un paket kapasitesini bu sayılara bölüp performans ya da kalite sonucu çıkarmak yanıltıcı olur.

## İlk ölçümler · 1.3.8

[Mevcut sinyal testleri](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/src/spatial_tests.rs) 48 kHz'de, kulaklık için 7.1 → stereo yolunda çalıştırıldı. Profil, oda ve hareket seçenekleri ayrı ayrı değiştirildi. Çıkışların seviyeleri normalize edildi.

| Deney | Gözlem | Yorum |
| --- | --- | --- |
| Profil, oda, hareket | Her menüde 10 ayrı çıktı. Aynı menü içindeki en küçük normalize farklar sırasıyla 0,04227, 0,11026 ve 0,01507. | Menü değişimleri dalga biçimini değiştiriyor. Farkın büyüklüğü kalite puanı vermez. |
| Merkezdeki aynı sinyal, 3D kapalı → açık → kapalı | Yan/orta etkin değer oranı 0 → 0,49136 → 0. | Genişlik ekleniyor ve bu deneyde eski duruma dönülüyor. |
| Stereo sinyal, aynı geçiş | Yan/orta oranı 0,34297 → 0,51654 → 0,34297. | Algılanan genişlik ve konum doğruluğu ayrı ölçülmeli. |
| [Ek deneyler](hatalar.md) | İki kontrol geçti, altı beklenen davranış sağlanmadı. | Özellikle merkez kanalı varken manuel pan, hoparlörlerde Z ve yüksek hızlarda kulaklar arası gecikme ele alınmalı. |

Yan/orta değeri, sol ve sağ kanal farkının etkin değerinin toplam sinyalin etkin değerine oranıdır. Üç alt menü kapalıyken ana 3D anahtarı açıksa temel işleme sürebilir. İşlenmemiş karşılaştırma için ana 3D anahtarını kapatın. [Yönlendiricideki 20 ve 80 ms](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L34-L36) arabellek istekleridir. Girişten kulağa ölçülmüş gecikme olarak yorumlanamaz.

## 1.3.9 sonrasında doğrulama sırası

1. **İmzalı çıkışı doğrulayın.** Normal Windows'ta temiz kurulum, gerçek kanalların sırası, uygulamaya dönen ses ve aygıt değişimi için [sürücü planını](../driver/README.md) uygulayın. Kod 52 veya eksik sürücü durumunda Amp panelinde neden görünür.
2. **Haritayı dinleme testine alın.** Sayısal testler değişikliği gösteriyor. Kullanıcıların yönü doğru algılayıp algılamadığını ve Z filtresinin gerçek hoparlörlerdeki etkisini ayrı ölçün.
3. **Nesne desteğini ayrı sınayın.** Uygulamanın kendi oluşturduğu ses nesneleriyle, Windows'un desteklediği aygıtlarda [ISpatialAudioClient](https://learn.microsoft.com/en-us/windows/win32/CoreAudio/spatial-sound) üzerinden küçük bir prototip deneyin. Önce kullanılabilir nesne sayısını sorgulayın ve destek yoksa mevcut PCM yolunu koruyun. Bu prototip başka bir oyunun karıştırılmış sesinden özgün nesneleri geri getirmez.
4. **Dinleme sonuçlarını ayrı yayımlayın.** Aynı kulaklık, aynı fiziksel çıkış ve aynı ses düzeyiyle ham stereo, yalnız Volume Tools ve yalnız Atmos koşullarını rastgele sırada karşılaştırın. İki uzamsal işlemeyi aynı anda açmayın. Atmos bilgisi taşıyan içeriği ortak stereo testinden ayrı raporlayın.

### Adil karşılaştırma için ölçüm planı

| Soru | Önerilen yöntem | Kaydedilecek sonuç |
| --- | --- | --- |
| Yön doğru mu? | Bilinen konumlardan kısa sesler çalın. Dinleyici ayar adını görmeden yön seçsin. Aynı konumları tekrar edin. | Medyan açı hatası, ön/arka karışma oranı, yukarı/aşağı isabeti, deneme sayısı |
| Müzik ve diyalog doğal mı? | Aynı kayıtları eşit algılanan ses düzeyinde karşılaştırın. Önce işleme farkının ayırt edilip edilmediğini, ardından tercihi sorun. | Ayırt etme sonucu, tercih ve konuşma anlaşılabilirliği ayrı ayrı |
| Gecikme veya kesilme var mı? | Kablolu ve Bluetooth çıkışları ayrı ölçün. Aynı giriş darbesiyle fiziksel çıkışı ortak saatle kaydedin. Uzun akışta aygıt değiştirin. | Ortanca ve 95. yüzdelik gecikme, kesilme sayısı, işlemci kullanımı, toparlanma süresi |

Bu plandaki fiziksel deneyler henüz yapılmadı. Kurulum dosyasının üretilmesi veya sayısal filtre testlerinin geçmesi bu ölçümlerin yerine geçmez.
