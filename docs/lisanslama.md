# Volume Tools lisans ve dağıtım kararları

## Hangi parçayı hangi koşullarla kullanabilirim?

| Kapsam | Koşul |
| --- | --- |
| All Tools’un bu sürümde sağladığı özgün uygulama kodu, geliştirme araçları, testler ve belgeler | Aksi belirtilmedikçe [PolyForm Shield 1.0.0](../LICENSE). Rakip ürün veya hizmet sunma sınırı var. |
| v1.3.11 ve `bb86f72` sürümüne kadar MIT altında sunulan kod ve belgeler | [MIT metni ve telif bildirimi](../licenses/Volume-Tools-MIT.txt) korunur. Eski kopyalar için verilmiş haklar sürer. |
| Microsoft SysVAD, yerel sürücü yaması ve INF | [Microsoft Public License](../licenses/Microsoft-driver.txt). Kaynak dağıtımına lisansın tamamını ve mevcut bildirimleri ekleyin. İkili dağıtım için MS-PL ile uyumlu koşullar kullanın. |
| Harici kütüphaneler, model ağırlıkları, sesler, veri ve yazı tipleri | Bileşenin kendi koşulları geçerlidir. [Üçüncü taraf listesi](../licenses/THIRD_PARTY_NOTICES.txt) ilk başvuru kaynağıdır. |

Kök [LICENSE](../LICENSE) dosyası kapsamı ve tam İngilizce metni içerir. Bu sayfa uygulama rehberidir. Lisans metnine yeni kısıt eklemez.

## Ticari kullanım ve SaaS

[PolyForm Shield](https://polyformproject.org/licenses/shield/1.0.0) rakip olmayan ticari kullanıma izin verir. Örneğin bir stüdyonun uygulamayı kendi kayıt işinde kullanması genellikle mümkündür. Yeni kodu alıp eşdeğer bir ses ürününü farklı adla satmak veya aynı işlevi rakip bir bulut hizmeti olarak sunmak rekabet hükmüne girebilir. Ücretsiz rakipler de kapsama girebilir. Lisans tüm yeniden dağıtımları veya her türlü satışı yasaklamaz. Dağıtımda lisans koşullarını veya resmî adresini ve zorunlu bildirimleri aktarın.

İleride sunulacak farklı bir SaaS özelliği için otomatik münhasırlık varsaymayın. Önceden rakip olmayan bir ürüne tanınmış haklar, lisansın **New Products** maddesi uyarınca eski sürümler için devam edebilir. Özel sunucu kodunu, müşteri verisini ve erişim anahtarlarını dağıtılan istemci paketinin dışında tutun. Ayrı ticari SDK sözleşmesi yapmadan önce ilgili kod üzerindeki hakları, çalışan ve katkıcı izinlerini doğrulayın. Başkasına ait bileşenlere kendi başınıza yeni koşullar veremezsiniz.

## Yeni bir dağıtımdan önce

1. **Ses kütüphanesini ve kurulum içeriğini denetleyin.** 1.3.14, [sherpa-onnx 2.0.4](https://github.com/k2-fsa/sherpa-onnx/releases/tag/v2.0.4) kullanır. [Üst projenin değişikliği](https://github.com/k2-fsa/sherpa-onnx/pull/4055) sesbirimlerine dönüştürme işini kütüphaneden ayırdı. Kurulum paketinde eSpeak NG, Piper komut satırı aracı ve Piper ses modelleri bulunmaz. Piper sesleri için model kurulumu [ayrı aracı](https://github.com/rhasspy/piper-phonemize/releases/tag/2023.11.14-4) doğrudan kaynağından indirir. Araç kendi işleminde çalışır ve kendi lisansına tabidir. Bu bileşenleri kurulum paketine eklemeden önce koşullarını ayrıca değerlendirin. Eski 1.3.11 paketindeki 1.13.8 DLL’i için [önceki dağıtım konusu](https://github.com/k2-fsa/sherpa-onnx/issues/3731) ayrıca incelenmelidir.
2. Model bazında kaynak, sürüm, özet, lisans, yeniden dağıtım ve barındırma haklarını kaydedin. Kullanıcı indirmesi ile ücretli sunucu kullanımı farklı koşullara tabi olabilir.
3. Uygulama ve sürücü için [imza kontrollerini](surucu-imzalama.md) ayrı yapın. Sürücü onayı olmadan yükleyiciye sürücü eklemeyin.
4. Yeni sürüm numarası, kaynak ağacı ve kullanım hakları doğrulandıktan sonra yayın kararı verin. Windows QA iş akışında kurulum dosyasını yüklemek ve sürüm yayımlamak için **main** üzerinde elle **Run workflow** başlatıp **publish** seçmek gerekir. Otomatik testler ve lisans metni hukuki incelemenin yerini tutmaz.

## Depo gizliliği

GitHub görünürlüğü erişimi, lisans ise edinilen kopyaların kullanımını düzenler. Gizli depo önceki indirmeleri geri almaz. [GitHub görünürlük ayarlarını](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/managing-repository-settings/setting-repository-visibility) ve ekip erişimlerini denetleyin. Ayrı bir yedek tutun. Gizli depoya dahi özel anahtar, parola, PDB veya ham kullanıcı kaydı eklemeyin.
