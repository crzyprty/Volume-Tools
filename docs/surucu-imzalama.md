# Volume Tools sürücüsü nasıl imzalanır?

**25 Aralık 2026** · [Açık iş #1](https://github.com/crzyprty/Volume-Tools/issues/1) · [Derleme ve doğrulama](../driver/README.md)

Bu bilgisayardaki eski 2.0.0.1 sürücüsünün yerel test imzası var. Windows [Kod 52](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-unsigned-driver) bildiriyor. Uygulama imzası, dosya özeti ve çekirdek sürücüsü imzası ayrı kontrollerdir. Yeni 2.0.1.1 ön sürümü imzasız ve yalnızca teknik inceleme içindir. Kurulmadı ve 1.3.11 yükleyicisine eklenmedi.

## İnceleme paketi

[2.0.1.1 ön sürümü](https://github.com/crzyprty/Volume-Tools-Driver/releases/tag/v2.0.1.1-preview.1) yalnız teknik inceleme içindir. [Windows derlemesi ve paket denetimi](https://github.com/crzyprty/Volume-Tools-Driver/actions/runs/51683695350) sonrasında oluşturulan ZIP içinde SYS, INF, CAT, MS-PL ve belgeler bulunur. SHA256SUMS.txt ile bütünlüğü kontrol edebilirsiniz. Sürücüyü kurmayın. Microsoft gönderimi için gereken PDB ve CAB bu arşivde yer almaz.

## Lisans ile Windows imzasının kapsamı

Sabitlenmiş Microsoft SysVAD kaynağının lisansı [MS-PL](../licenses/Microsoft-driver.txt). Kaynak yaması ve INF de bu lisansla sunulur. Uygulamadaki [PolyForm Shield koşulları](lisanslama.md) sürücüye uygulanmaz. MS-PL kullanmak, Windows çekirdek güven denetimine bir imza sağlamaz.

## Normal Windows için izlenecek yol

1. Kuruluşun Entra genel yöneticisi ve sözleşme yetkilisi ile [Partner Center donanım kaydını](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/register-for-the-hardware-program) tamamlayın. Kuruluş için geçerli EV kod imzalama sertifikasını ilişkilendirin. Windows'un yerel test sertifikası bu kaydın yerine geçmez.
2. [Derleme betiği](../scripts/build-driver.ps1) ile yetkili incelemeye ayrılan kaynaktan yeni aday oluşturun. 25 Aralık'ta x64 sürümü InfVerif, Inf2Cat ve CAB içindeki INF, SYS, CAT ve PDB dosyalarının özet karşılaştırmalarını geçti. İmzasız paket için SignTool doğrulaması beklendiği gibi reddedildi. Bu aday kuruluma uygun değildir.
3. Yalnız test amaçlı attestation için [Microsoft CAB yönergesini](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation) izleyin. İçeriği ve sembolleri kontrol edip CAB'ı kayıtlı, uygun sertifikayla imzalayın. Yalnız yetkili donanım hesabından gönderin. EV imzası tek başına sürücüyü yüklenebilir hale getirmez.
4. Üretim için uygun [Windows HLK](https://learn.microsoft.com/en-us/windows-hardware/test/hlk/getstarted/windows-hlk-getting-started) testlerini ve Windows Hardware Compatibility Program gönderimini planlayın. Bu yolun test paketi ile attestation CAB'ı farklıdır.
5. Microsoft'tan dönen paketi [doğrulama adımlarına](../driver/README.md#check-a-returned-package) göre kontrol edin. İmzalayanı, gönderim kimliğini, sürümü, katalog üyeliğini ve incelenen INF'yi karşılaştırın. Temiz, normal güvenlik ayarlı bir test bilgisayarında tek çıkış aygıtı, kanal sırası, ses, kaldırma ve geri dönüş sınamalarından sonra dağıtıma karar verin.

## İmza seçenekleri ve sınırları

| Yol | Kapsam | Volume Tools için durum |
| --- | --- | --- |
| [OSSign](https://ossign.org/#apply) | Uygun açık kaynak projelerine ücretsiz hizmet. [Daha önce](https://github.com/OSSign) bir sürücü için Microsoft attestation sürecini yürütmüş. | 23 Aralık incelemesinde başvurular askıdaydı. Güncel koşulları ve bağımsız sürücünün uygunluğunu ayrıca doğrulayın. [Kurallar](https://github.com/OSSign/ossign-docs/blob/ossign/pages/02-project-rules.md) düzenli faaliyet, topluluk ve denetlenebilir kaynak geçmişi arıyor. 22 Aralık 2026 tarihinde başlatılan bu depo tek başına altı aylık geçmiş göstermiyor. Kabul ve sürücü desteği garanti edilmiyor. |
| [SignPath Foundation](https://signpath.org/terms) | Ücretsiz program tüm bileşenler için OSI onaylı lisans arıyor. Shield kapsamlı uygulamanın tamamı bu koşulu karşılamaz. | Kurulum EXE’sini imzalamak Windows’un çekirdek imzası şartını karşılamaz. Ekip rolleri, her yayın için onay, lisanslar, derleme zinciri ve proje geçmişi ayrıca değerlendirilir. Başvuru gönderimi ve onay doğrulanmadı. SysVAD örneğine yama uygulayan yapının uygunluğunu vakıf değerlendirmeli. |
| [Microsoft donanım programı](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/register-for-the-hardware-program) | Kuruluş kaydı, yetkili Entra hesabı ve EV kod imzalama sertifikası gerekir. | Kullanılabilir bir üretim sertifikası saptanmadı. Açık kaynak projeleri için bu koşulları otomatik kaldıran bir seçenek doğrulanamadı. |

[Microsoft imza seçenekleri](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings) attestation imzasını test amaçlarıyla sınırlar. Bu yol genel Windows Update dağıtımı sağlamaz. Sponsor kabul ederse kendi incelemesinden geçen kaynaktan derlemeli. Özel anahtar paylaşmayın. Sembolleri herkese açık depoya veya sürüm dosyalarına koymayın.

## Sürücü sponsorluğu için proje bilgileri

- [Volume Tools](https://github.com/crzyprty/Volume-Tools) Windows x64 için bir ses uygulamasıdır. Bu talep yalnız MS-PL kapsamındaki sürücü içindir. [Lisans bildirimleri](../licenses/THIRD_PARTY_NOTICES.txt) bağımlılıkları ve isteğe bağlı modelleri ayrı listeler. Başvuru kapsamı sanal ses sürücüsüyle sınırlıdır.
- Kaynaklar [Microsoft sürücü örneğinin sabit sürümü](https://github.com/microsoft/Windows-driver-samples/tree/d49bb7d72f3651952b2b6e4ad28d14fe2247eb69/audio/sysvad), [yerel değişiklikler](../driver/sysvad-local.patch), [INF](../driver/package/VolumeToolsAudio.inf) ve [derleme betiğidir](../scripts/build-driver.ps1). [Windows CI](https://github.com/crzyprty/Volume-Tools/actions/workflows/release.yml) uygulamayı sınar. [Sürücü CI](https://github.com/crzyprty/Volume-Tools-Driver/actions/workflows/driver.yml) ayrı depoda WDK ile derler. [İmza politikası](https://github.com/crzyprty/Volume-Tools-Driver/blob/main/CODE_SIGNING_POLICY.md) bakım sorumlusunu, gizlilik koşullarını ve yayın kontrollerini açıklar.
- Gereken inceleme, normal Windows güvenlik ayarları altında tek sanal ses çıkışının çalışması ve yanındaki diğer ses sürücülerinin korunmasıdır. Çalışan bir aygıtta henüz uçtan uca ses ölçümü yoktur.
- Başvuru öncesi gerçek kullanım ve düzenli bakım geçmişini belgeleyin. Güvenlik ve bağımlılık kontrollerini, herkese açık yapılandırmayı ve sorumlu proje sahibini doğrulayın. Ücretsiz Microsoft sürücü incelemesinin kapsamını sponsorla netleştirin.

### İngilizce başvuru taslağı

> The Volume Tools driver is based on Microsoft SysVAD and distributed under MS-PL. This inquiry is limited to the driver, separate from the source-available desktop application. We are requesting a review of our x64 virtual playback driver for possible sponsored Microsoft driver signing. The project uses a pinned Microsoft SysVAD revision, a source patch and a render-only INF. The driver has one software-mixed speaker endpoint. The desktop app processes PCM locally for spatial audio, EQ and gain. The installer currently ships without a driver. Our unsigned build passed InfVerif and Inf2Cat, and the CAB contents were verified after extraction. Normal-mode installation and audio validation are pending. Can you confirm whether this driver qualifies for your review and which test evidence you would require for attestation or HLK certification?

Bu taslak gönderilmedi. Onaylı paket gelince [kontrol adımları](../driver/README.md#check-a-returned-package) uygulanmalı. Başlangıç güvenliğini değiştirmek, test sertifikasına güven eklemek veya imzasız paketi kurmak bu işlemin parçası değildir.
