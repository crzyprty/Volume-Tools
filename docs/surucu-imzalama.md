# Volume Tools sürücüsü nasıl imzalanır?

**23 Aralık 2026** · [Açık iş #1](https://github.com/crzyprty/Volume-Tools/issues/1) · [Derleme ve doğrulama](../driver/README.md)

Bu bilgisayardaki eski 2.0.0.1 sürücüsünün yerel test imzası var. Windows [Kod 52](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/cm-prob-unsigned-driver) bildiriyor. Uygulama imzası, dosya özeti ve çekirdek sürücüsü imzası ayrı kontrollerdir. Yeni 2.0.1.0 adayı henüz imzasız. Kurulmadı ve 1.3.9 yükleyicisine eklenmedi.

## Ücretsiz seçenekler ve sınırları

| Yol | Kapsam | Volume Tools için durum |
| --- | --- | --- |
| [OSSign](https://ossign.org/#apply) | Uygun açık kaynak projelerine ücretsiz hizmet. [Daha önce](https://github.com/OSSign) bir sürücü için Microsoft attestation sürecini yürütmüş. | Kontrol tarihinde başvurular askıda. İletişim formundan başvuru almıyorlar. [Kurallar](https://github.com/OSSign/ossign-docs/blob/ossign/pages/02-project-rules.md) düzenli faaliyet, topluluk ve denetlenebilir kaynak geçmişi arıyor. 22 Aralık 2026 tarihinde başlatılan bu depo tek başına altı aylık geçmiş göstermiyor. Kabul ve sürücü desteği garanti edilmiyor. |
| [SignPath Foundation](https://signpath.org/terms) | Koşulları karşılayan açık kaynak uygulamalarının yayıncı imzası için değerlendirilebilir. | Kurulum EXE’sini imzalamak Windows’un çekirdek imzası şartını karşılamaz. Ekip rolleri, her yayın için onay, lisanslar, derleme zinciri ve proje geçmişi ayrıca değerlendirilir. Başvuru veya onay yok. |
| [Microsoft donanım programı](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/register-for-the-hardware-program) | Kuruluş kaydı, yetkili Entra hesabı ve EV kod imzalama sertifikası gerekir. | Kullanılabilir bir üretim sertifikası saptanmadı. Açık kaynak projeleri için bu koşulları otomatik kaldıran bir seçenek doğrulanamadı. |

[Microsoft imza seçeneklerine](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings) göre attestation test senaryoları içindir. Perakende Windows Update dağıtımı sağlamaz. Genel dağıtım için uygun HLK testleri ve Windows Hardware Compatibility Program süreci planlanmalı. [Gönderim kuralları](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/code-signing-attestation) CAB içeriğini ve Microsoft’un kataloğu yeniden oluşturduğunu açıklar. Sponsor onaylarsa kendi incelemesinden geçen kaynaktan derlemelidir. Kişisel sertifika, özel anahtar veya yerel PDB paylaşılmamalı.

## Başvuru açıldığında kullanılabilecek proje bilgileri

- [Volume Tools](https://github.com/crzyprty/Volume-Tools) Windows x64 için MIT lisanslı bir ses uygulamasıdır. [Lisans bildirimleri](../licenses/THIRD_PARTY_NOTICES.txt) bağımlılıkları ve isteğe bağlı modelleri ayrı listeler. Başvuru kapsamı sanal ses sürücüsüyle sınırlıdır.
- Kaynaklar [Microsoft sürücü örneğinin sabit sürümü](https://github.com/microsoft/Windows-driver-samples/tree/d49bb7d72f3651952b2b6e4ad28d14fe2247eb69/audio/sysvad), [yerel değişiklikler](../driver/sysvad-local.patch), [INF](../driver/package/VolumeToolsAudio.inf) ve [derleme betiğidir](../scripts/build-driver.ps1). [Windows CI](https://github.com/crzyprty/Volume-Tools/actions/workflows/release.yml) uygulamayı sınar. WDK derlemesi ayrıca yerelde doğrulandı.
- Gereken inceleme, normal Windows güvenlik ayarları altında tek sanal ses çıkışının çalışması ve yanındaki diğer ses sürücülerinin korunmasıdır. Çalışan bir aygıtta henüz uçtan uca ses ölçümü yoktur.
- Başvuru öncesi gerçek kullanım ve düzenli bakım geçmişini belgeleyin. Güvenlik ve bağımlılık kontrollerini, herkese açık yapılandırmayı ve sorumlu proje sahibini doğrulayın. Ücretsiz Microsoft sürücü incelemesinin kapsamını sponsorla netleştirin.

### İngilizce başvuru taslağı

> Volume Tools is an MIT-licensed Windows audio application. We are requesting a review of our x64 virtual playback driver for possible sponsored Microsoft driver signing. The project uses a pinned Microsoft SysVAD revision, a public patch and a render-only INF. The driver has one software-mixed speaker endpoint. The desktop app processes PCM locally for spatial audio, EQ and gain. The installer currently ships without a driver. Our unsigned build passed InfVerif and Inf2Cat, and the CAB contents were verified after extraction. Normal-mode installation and audio validation are pending. Can you confirm whether this driver qualifies for your review and which test evidence you would require for attestation or HLK certification?

Bu taslak gönderilmedi. Onaylı paket gelince [kontrol adımları](../driver/README.md#check-a-returned-package) uygulanmalı. Başlangıç güvenliğini değiştirmek, test sertifikasına güven eklemek veya imzasız paketi kurmak bu işlemin parçası değildir.
