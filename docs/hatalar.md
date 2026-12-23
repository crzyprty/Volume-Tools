# Volume Tools hata ve eksik listesi

23 Aralık 2026 · [Yeniden incelenen kaynak](https://github.com/crzyprty/Volume-Tools/tree/v1.3.10) · [Güncel GitHub kayıtları](https://github.com/crzyprty/Volume-Tools/issues) · [Dolby Atmos karşılaştırması](dolby-atmos.md)

## 1.3.11 düzeltmeleri

| Kayıt | Kod ve test durumu |
| --- | --- |
| #10 | PCM dublajı maskenin belirttiği ön merkeze, merkez yoksa ön çifte gider. Dört örnek biçiminde kanal baytları sınandı. |
| #11 | 5.1 ve 7.1 canlı DSP testinde merkez azalırken diğer kanallar korundu. 12 kanallı filtre ayrıca sentetik örnekle sınandı. |
| #12 | Çekçe ve Fince eklendi. Test 27 OPUS yönünün kaynak ve hedef menüsünde bulunduğunu denetliyor. |
| #13 | Save, Test ve canlı işleme ortak dil denetimi kullanıyor. Yerel panel, seçim uyuşmazlığını gösteriyor. |

[Model seçimleri, sınırlamalar ve testler](dublaj-1.3.11.md). Bu kayıtlar yazılım düzeyindedir. Gerçek hoparlör doğrulaması, #1 ve #14 bekliyor. GitHub kayıtlarının durumu ayrıca izlenir.

## 1.3.10 incelemesi sırasında açık olan kayıtlar

**Öncelik sırası** — Önce çok kanallı dublaj çıkışı ve konuşma filtresi, sonra model ile dil denetimleri, ardından arayüz açıklamaları. Bu inceleme uygulamayı değiştirmedi. [#1](https://github.com/crzyprty/Volume-Tools/issues/1) ayrı izleniyor. Windows yine Kod 52, bir etkin stereo aygıt, 48 kHz ve 128 dinamik nesne yuvası bildirdi.

| Öncelik ve kayıt | Kullanıcıya etkisi | Kanıt ve kapanış ölçütü |
| --- | --- | --- |
| Yüksek · [#10](https://github.com/crzyprty/Volume-Tools/issues/10) | Windows nesne sesi kapalıysa veya ilk bloktan önce açılamazsa dublaj arka, yükseklik ve LFE dahil tüm PCM kanallarına kopyalanıyor. | [Çıkış yazıcısı](../src/dubbing.rs#L1647-L1709) için 0,25 değerinde tek kare, dört örnek biçiminde 6/6, 8/8 ve 12/12 eş kanal üretti. Kanal maskesine göre yalnız merkez veya ön çift beslenmeli. |
| Yüksek · [#11](https://github.com/crzyprty/Volume-Tools/issues/11) | 5.1 girişten çok kanallı hoparlöre giderken özgün konuşmayı seçerek kısan filtre atlanıyor. Genel ses azalması ayrı çalışıyor. | [SpeechMask](../crates/volume-tools-router/src/lib.rs#L199-L238) için aşağıdaki deney 6 kanalda sıfır fark verdi. Çevre kanalları ve LFE korunarak merkezde konuşma azaltılmalı. 5.1→stereo yolu önce 8 kanala genişletiliyor ve bu bulgunun dışında. |
| Yüksek · [#12](https://github.com/crzyprty/Volume-Tools/issues/12) | All models listesinde İngilizce→Çekçe ve İngilizce→Fince paketleri seçilebiliyor ama kaydedilemiyor. | [27 OPUS yönü](../src/dubbing/local_catalog.rs#L38-L68) ve [29 hedef seçeneği](../src/languages.rs#L4-L43) karşılaştırıldı. Bu iki hedef menüde yok. Görünen her paket için geçerli bir dil ve ses birleşimi bulunmalı. |
| Yüksek · [#13](https://github.com/crzyprty/Volume-Tools/issues/13) | Model kaydedildikten sonra hedef değişince yapılandırma geçersiz kalabiliyor. Test başka bir yönde çeviri yapabiliyor. | [Test ve Save](../src/dubbing.rs#L374-L401) ile [dil değişimi](../src/main.rs#L7675-L7713) farklı denetimler kullanıyor. Örneğin EN→DE paketi açıkken hedef Türkçe yapılırsa canlı çeviri yönü reddeder. Test ise EN→DE kullanır. Uyumsuzluk dil seçilirken gösterilmeli. |
| Orta · [#14](https://github.com/crzyprty/Volume-Tools/issues/14) | Duck özgün sesi kısıyor. İpucu ve SSS dublaj sesini yükselttiğini söylüyor. Speed ipucu dudak senkronu vaat ediyor. | [Kaydırıcı](../src/main.rs#L5896-L5915) elle 0,75–2,00 kat hız seçtiriyor. [Otomatik hız](../src/dubbing/pipeline.rs#L329-L335) kuyruk gecikmesine göre en fazla 1,28 kata çıkıyor. Dublaj kazancı 1,0. İpuçları ve SSS bu davranışla eşleştirilmeli. |

### Konuşma deneyi

48 kHz'te 12.000 kare, 1 kHz sinüs ve 0,1 tepe seviyesi kullanıldı. Sinyal ya ön sol ve sağa eşit verildi ya da yalnız merkezde tutuldu. [Dialogue](../crates/volume-tools-router/src/listening.rs#L95-L125) yüzde 100 netlik ve 0 dB merkezle, SpeechMask ayrı bir kopyada 0,90 hedefiyle çalıştı. Değerler giriş ve çıkış arasındaki en büyük mutlak örnek farkı. Donanım çıkışı ve konuşma anlaşılırlığı bu deneyin dışında.

| Giriş | Diyalog netliği | Dublaj sırasında özgün konuşmayı azaltma |
| --- | ---: | ---: |
| Stereo, ön çift | 0,099684 | 0,089741 |
| 5.1, yalnız ön çift | 0 | 0 |
| 5.1, yalnız merkez | 0,099684 | 0 |
| 7.1, yalnız ön çift | 0 | 0,044871 |
| 7.1, yalnız merkez | 0,099684 | 0,064614 |

**Diyalog sınırı** — 5.1 veya 7.1 içinde yalnızca ön çifti kullanan stereo içerikte merkez boşsa netlik ayarı etkisiz. Bağımsız merkez kazancının yalnız merkezi etkilemesi amaçlanıyor. Netlik için ayrıca seçilebilir bir stereo konuşma modu değerlendirilebilir. Ortaya yerleştirilmiş müzik de bu işlemden etkilenebilir.

### Çalışanlar ve tamamlanmayanlar

- **Dublaj** — On tanıma modeli, on çeviri paketi ve on ses kısa örneklerde tekrar çalıştı. Türkçe hedefinde hızlı çeviri listesinden M2M100 ve Hy-MT3 kullanılabiliyor. On sabit Supertonic 3 profili menüdeki 29 hedef seçeneğinden 20’sini destekliyor. [Sabit profiller](../src/dubbing/models.rs#L141-L155) genel Auto/Female/Male seçimine göre değişmiyor. Önceki canlı sağlayıcı denemeleri Auto ve Local ile sınırlı. Yedi anahtarlı servis ve özel sunucuda yalnızca yapay yanıt sınandı.
- **Sistem sesi** — Check effects, yakalanmış 60.960 karede [sabit deneme ayarlarıyla](../crates/volume-tools-router/src/diagnostics.rs#L22-L44) 3D, EQ ve Amp için sırasıyla 0,9229, 0,7234 ve 0,5625 bağıl RMS farkı verdi. Seçili kullanıcı ayarlarının kulaklığa ulaştığı gösterilemedi.
- **Kulaklık ve nesneler** — Baş ve kulak parametreleri ile sağ/sol denge elle ayarlanıyor. Kişiye ait ölçüm veya kulaklık modeline özel frekans düzeltmesi yok. [Windows akışı](../crates/volume-tools-router/src/spatial.rs) bir dinamik nesne kullanıyor. Dublaj sabit önde, deneme sesi hareketli. [Harita](../src/stage.rs#L689-L759) canlı karışımda dört grubu yönetiyor. Özgün oyun veya film nesneleri ve Atmos kod çözümü sağlanmıyor.
- **Hoparlör ve gecikme** — 5.1.2 ve 7.1.4 çıkışlarındaki üst kanallar mevcut PCM’den türetiliyor. Fiziksel hoparlör sırası ve uçtan uca gecikme ölçülmedi. 20.000 blokta 10 ms aşımı yok. 3D için tek mantıksal çekirdek kullanımı %3,875, p95 süre 0,4749 ms, ilk DSP tepkisi 1,250 ms.
- **Dolby karşılaştırması** — [ABX](deneyler-1.3.10.md) ön iki yönden türetilmiş dört saniyelik örneği kullanıyor. Arka, üst ve hareketli kaynaklar, uzun diyaloglar, iki ürünün aynı koşullarda CPU ve gecikme ölçümü ile insan dinleyici puanı bekliyor.

## 1.3.10 sonuçları

- OPUS için yön denetimi eklendi. Desteklenmeyen sesin sessizce Windows sesine dönmesi kaldırıldı. Dil uyumsuzluğu artık görünür.
- İlk tanılama denemesinde aynı anda dört işlemci oluşturmak yığın taşmasına yol açtı. Deneme sıralı çalışıyor. Sessiz veya eksik veri başarı sayılmıyor.
- Windows nesne akışının ilk aygıt testinde geçici etkinleştirme verisi yanlış serbest bırakılıyordu. Ödünç alınan verinin ömrü düzeltildi. Aynı aygıtta beş ardışık deneme geçti.
- [Aygıt ve ölçüm raporu](deneyler-1.3.10.md) güncellendi. Sürücü ve #1 değişmeden kaldı. Gerçek sistem çıkışı, fiziksel yüksek kanallar, anahtar isteyen hizmetler ve insan dinleme sonuçları ayrıca doğrulanmalı.

## 1.3.9 sonuçları

**#1 açık.** Önceki 2.0.0.1 aygıtı Windows tarafından Kod 52 ile engelleniyor. Yeni 2.0.1.0 sürücüsünün WDK derlemesi ve paket denetimleri geçti. Microsoft imzası ve çalışan bir aygıtla doğrulama bekleniyor. [İmza seçenekleri ve başvuru taslağı](surucu-imzalama.md) ile [sürücü test planı](../driver/README.md) ayrı izleniyor. Kurulum sürücü yüklemiyor.

| Kayıt | Düzeltme | Doğrulama |
| --- | --- | --- |
| #2 | [Aygıt kimliği](../crates/volume-tools-router/src/driver.rs) donanım, hizmet ve sağlayıcıyla belirleniyor. Elle seçilmiş bir kimlik de aynı denetimden geçiyor. Yapılandırıcı yalnızca yeni kimliği yönetiyor. | Yabancı sağlayıcı, yanlış hizmet, görünen ad ve eksik bilgiler reddedildi. Gerçek aygıt sorgusu Kod 52 verdi. |
| #3 | Merkezdeki konuşma kanalı elle seçilen sağ/sol konumunu izliyor. | En büyük mutlak fark 0 → 0,06176017. Tam sol ve sağa yönlendirme ile LFE bağımsızlığı ayrıca sınandı. |
| #4 | Manuel Z, hoparlör yolunda yükseklik filtresine ulaşıyor. | Hem 6→6 hem 8→8 farkı 0 → 0,05338570. Bu, fiziksel tavan kanalı oluşturmaz. |
| #5 | Gecikme ve filtre kuyruğu için 512 örneklik halka tampon kullanılıyor. | 44,1–192 kHz arasındaki altı hızda 655,82 µs. 384 kHz'de her iki yönün kesirli gecikme ve darbe kuyruğu doğrulandı. |
| #6 | Dört sol ön köşe için ayrılmış kod `0x0000000f`. Eski sıfır değeri hâlâ boş sahne. | Dört köşenin her birinde 16 doluluk birleşimi başarıyla geri açıldı. |
| #7 | Tam alttaki nokta, yedi yatay hoparlöre dağıtılıyor. | 0,25 giriş enerjisi için 0,24999999 çıkış. LFE ve tavan kanalları sessiz. |
| #8 | Tüm nesnelerin boyutu ve tampon uzunlukları karışıma yazılmadan denetleniyor. | NaN ve sonsuz boyutlar reddedildi. Son nesne geçersiz olsa bile çıkış korundu. |
| #9 | [SSS](../assets/faq.html) ve [gizlilik](../assets/privacy.html) sayfaları sürücü, Amp, 3D ve WASAPI davranışlarını açıklıyor. | 360, 1280 ve 1920 pikselde altı Playwright içerik ve düzen testi geçti. |

**Testte bulunan ek hata.** [Ses motoru](../crates/audiophile-engine/src/pipeline/mod.rs) arka plandaki işlemin durumunu yalnızca bloğun son örneğinden alıyordu. Rapor artık bütün bloğu kapsıyor. Çalışan iş parçacığı ve saf DSP'ye dönüş on tekrarda doğrulandı.

## İlk incelemenin bulguları ve kapanış ölçütleri · 1.3.8

Aşağıdaki tablo düzeltmelerden önceki davranışları anlatıyor. Kaynak bağlantıları ilk incelemeye sabitlendi.

| Kayıt | Öncelik | Etki ve kanıt | Kapanış ölçütü |
| --- | --- | --- | --- |
| [#1 · Sürücü dağıtımı](https://github.com/crzyprty/Volume-Tools/issues/1) | İlk kurulum | [Kurulum](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/installer/VolumeTools.iss) yerel sanal çıkışı kurmuyor. Çalışan çıkış yoksa [otomatik rota](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L2204-L2231) başlayamıyor. | Normal Windows'ta imzalı yerel sürücüyle temiz kurulum, aygıt değişimi ve kaldırma sınansın. Rota yoksa ekran bunu açıkça bildirsin. |
| [#2 · Yanlış sanal çıkış](https://github.com/crzyprty/Volume-Tools/issues/2) | Yüksek | [Eşleştirici](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L988-L993) adında `sysvad` geçen başka bir aygıtı da kabul ediyor. [Arama](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L1076-L1093) ilk eşleşmede duruyor. [INF](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/driver/package/ComponentizedAudioSample.inf#L573-L578) örnek aygıt adını kullanıyor. | Projeye özgü kimlik doğrulansın. Yabancı SysVAD ilk sırada veya tek başına olduğunda yanlış çıkış seçilmesin. |
| [#3 · Manuel pan](https://github.com/crzyprty/Volume-Tools/issues/3) | Yüksek | [7.1 → stereo yolunda](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/lib.rs#L3994-L4004) merkez kanalı varken vokalin sağ ve sol konumları aynı çıktıyı verdi. | Kullanılabilir görünen ayar istenen yönde etkili olsun. Ayrık kanalların korunması tercih ediliyorsa kısıt arayüzde gösterilsin. |
| [#4 · Harita yüksekliği](https://github.com/crzyprty/Volume-Tools/issues/4) | Yüksek | [Hoparlör işlemi](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/lib.rs#L1876-L1921) elle ayarlanan Z bilgisini kullanmıyor. 6→6 ve 8→8 sonuçları iki yükseklikte de aynı. | Desteklenen yolda Z işlensin veya denetim gerekçesiyle kapatılsın. LFE ve kanal sırası korunsun. |
| [#5 · Kulaklar arası süre](https://github.com/crzyprty/Volume-Tools/issues/5) | Orta | [60 örnek sınırı](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/binaural_hrir.rs#L625-L644) aynı yönün zaman farkını 192 kHz'de yaklaşık %52 kısaltıyor. | [Halka tampon ve filtre kuyruğu](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/binaural_hrir.rs#L699-L721) birlikte boyutlandırılsın. İki yönde de süre farkı 1 µs altında kalsın. |
| [#6 · Boş paket çakışması](https://github.com/crzyprty/Volume-Tools/issues/6) | Düşük | [Dört bant da sol ön köşeye](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/lib.rs#L758-L814) geldiğinde dolu koordinatlar boş okunuyor. | Eski boş durum korunsun. Dört köşe, tümü dolu ve kısmen boş paketler geri açıldığında doğru okunsun. |
| [#7 · Alttaki nesne](https://github.com/crzyprty/Volume-Tools/issues/7) | Kitaplık | [7.1.4 karıştırıcısında](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/object_scene.rs#L73-L119) tam aşağı yönlü nokta kaynağı başarı sonucuyla kayboluyor. | Desteklenmeyen yön açıkça reddedilsin veya yatay düzleme dağıtılsın. LFE'ye sinyal eklenmesin. |
| [#8 · Geçersiz boyut](https://github.com/crzyprty/Volume-Tools/issues/8) | Kitaplık | [Doğrudan nesne eklenirken](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/object_scene.rs#L81-L116) geçersiz boyut 11 kanalı bozuyor. | Yazmadan önce boyut doğrulansın. Hata durumunda mevcut karışım korunsun. Kabul edilen verinin çıktıları sonlu kalsın. |
| [#9 · Yardım metinleri](https://github.com/crzyprty/Volume-Tools/issues/9) | Yüksek | [SSS](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/assets/faq.html#L393-L412) ve [gizlilik sayfası](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/assets/privacy.html#L354-L367) kaldırılan `Play audio file` düğmesine yönlendiriyor. Amp, kazanç ve RAW açıklamaları tutarsız. | İki sayfa aynı davranışı anlatsın. Kaldırılmış düğme ve doğrulanmamış çıkış garantileri için içerik testi eklensin. |

**Kapsam sınırları.** #1 için temiz makine kurulumu yapılmadı. #2'de seçim işlevi kaynaktan ayrı derlenerek dört örnek adla sınandı. `Speakers (Volume Tools)` ve `Speakers (Other SysVAD)` kabul edildi. `Speakers (Realtek)` ve `CABLE Input (VB-Audio Virtual Cable)` reddedildi. Fiziksel bir aygıt değiştirilmedi. #7 ve #8 genel nesne kitaplığında görüldü. Bu işlev mevcut [canlı rota](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-tools-router/src/live.rs#L1443-L1504) tarafından çağrılmıyor. [VTOS girişi](https://github.com/crzyprty/Volume-Tools/blob/4d875cd70629c304756bf27750b3082f2b45a125/crates/volume-boss-dsp/src/vtos.rs#L13-L20) kendi metaveri doğrulamasını yapıyor.

## Deneyleri tekrarlama

Windows x64 Developer PowerShell, Rust MSVC ve depo kökü yeterli. [Çalıştırıcı](../.agents/spatial-audit.ps1) güncel DSP kaynağını ve [on bir Rust testini](../.agents/spatial-audit.rs) doğrudan derler. Üretilen dosyalar `target/spatial-audit/` içinde kalır. Ses çalmaz, aygıt açmaz, sürücü kurmaz. Aynı testler ayrıca `cargo test --locked -p volume-boss-dsp --test spatial_regressions` ile ve tüm çalışma alanının testleri içinde çalışır.

```powershell
./.agents/spatial-audit.ps1
```

**1.3.9 için sonuç 11/11.** İlk sekiz testin 1.3.8 ölçümleri aşağıda. O sürümde iki kontrol geçti, altı beklenti karşılanmadı. Tek deney için `./.agents/spatial-audit.ps1 manual_pan_with_discrete_center` çalıştırılabilir.

| İlgili kayıt | Test adı | İlk ölçüm |
| --- | --- | --- |
| #3 kontrol | `front_pair_pan_control` | Ön sol ve sağ etkin, vokal X −0,8 → +0,8. En büyük mutlak örnek farkı 0,12334529. |
| #3 | `manual_pan_with_discrete_center` | Aynı ön çifte 830 Hz merkez eklendi. Sağ ve sol konum arasındaki fark 0. |
| #4 kontrol | `headphone_z_control` | Vokal ve genel Z −1 → +1, 8→2 çıkış farkı 0,02251710. |
| #4 | `speaker_z_affects_both_layouts` | Aynı Z değişiminde 6→6 ve 8→8 farkı 0. |
| #5 | `itd_time_is_independent_of_rate` | Balanced Studio, −90° yatay ve 0° düşey. 44,1 / 48 / 88,2 kHz için 655,82 µs. 96 / 176,4 / 192 kHz için 625,00 / 340,14 / 312,50 µs. |
| #6 | `stage_corner_survives_packing` | Dört grubun her birinde (−1, −1) → `0x00000000` → dört `None`. |
| #7 | `downward_point_does_not_silently_disappear` | Konum (0, 0, −1), boyut 0, kazanç 1, örnek 0,5. Giriş enerjisi 0,25, çıkış enerjisi 0. |
| #8 | `nonfinite_size_does_not_damage_bed` | Başlangıçta her kanalda 0,125. `size = NaN` ile tek örnek 0,5 eklendiğinde `Ok(())` dönüyor, 12 kanalın 11'i geçersiz. |

Harita testleri 48 kHz'de 8.192 kare, 3D açık, oda ve hareket kapalı, sabit kazanç ve her ölçümde yeni motor kullanır. Her iki örnekte de sonlu, sessiz olmayan çıkış doğrulanır. Aynı PCM girdisinde tek bir ekseni değiştirmek, denetimin sinyale ulaşıp ulaşmadığını sınar. Dinleyicinin sesi hangi yönden algıladığını ölçmez.

## Yardım metinleri için kod denetimi

- [Arayüz eşlemesi](../src/main.rs#L8261-L8288) üst uçta yaklaşık +50 dB ara kazanç üretir. [Genişletilmiş eğri](../crates/volume-tools-router/src/lib.rs#L22-L30) [canlı rotada](../crates/volume-tools-router/src/live.rs#L1434-L1441) etkinleşir. Böylece koruma öncesi hedef +100 dB'ye kadar çıkabilir. [Son aşama](../crates/volume-tools-router/src/master.rs#L198-L210) sinyali sınırlar. Bu sayılardan fiziksel çıkış şiddeti çıkarılamaz.
- [Paylaşımlı mod önce denenir](../crates/volume-tools-router/src/live.rs#L1521-L1542). RAW, açık bir tercih veya geri dönüş yoludur. Amp düğmesi RAW sonucunu garanti etmez.
- [Mevcut Playwright testleri](../qa/web/help.spec.js) başlıkları, taşmayı, sayfa hatalarını ve SSS bağlantılarını kontrol eder. Sürücü gereksinimi, ana 3D anahtarı, kazanç ve WASAPI açıklamaları da kontrol edilir.
