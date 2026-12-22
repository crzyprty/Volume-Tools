# Volume Tools çalışma günlüğü

Her iş için bu dosyanın başına tarih, amaç, değişen dosyalar, denenen komutlar, test sonuçları ve sıradaki işi ekleyin. [Komut tablosu](console.md) kısa sonuçları, [GitHub Actions](https://github.com/crzyprty/Volume-Tools/actions) sunucudaki derleme çıktısını saklar. Parolaları, ham konuşmaları, imzalama dosyalarını ve kişisel yolları eklemeyin.

## 22 Aralık 2026 · 1.3.8

**Başlangıç** — Güncel Windows 1.3.7 çalışma kopyasından temiz bir GitHub deposuna geçildi. Eski proje kopyaları, geçmiş kurulumlar, model ağırlıkları ve test imzalı sürücüler taşınmadı. [Kaynak aktarımı](https://github.com/crzyprty/Volume-Tools/commit/ec184e8f75caf2a9eaeca58d0cf275ba2b591b76) sonrasında yerel ve uzak Git ağaçları karşılaştırıldı.

**Uygulama** — `src/main.rs` içindeki 3D kutusu yeniden Dubbing ile aynı ölçüde. Dosya oynatma düğmeleri ve üçüncü taraf sanal kablo yönlendirmesi kaldırıldı. Sağ üstteki dişli ve etkileşimli sahne korundu. `src/spatial_tests.rs` sinyal testlerini içeriyor. `crates/volume-tools-router/src/live.rs` sistem efektleri için yalnızca uygulamanın kendi sanal çıkışını seçer. `driver/` altındaki INF ve kaynak yaması gelecekteki sürücü çalışması içindir.

**Kontrol ve düzeltme**

- `git status -sb`, `git ls-remote origin`, `git fetch origin main` ve `git write-tree` ile kaynaklar ve uzak dal karşılaştırıldı. Yerel Git kimlik yardımcısı çalışmadığından yazma işlemleri GitHub bağlantısıyla yapıldı.
- Silero modelini uzak depoya yükleme işlemi otomatik denetimden geçmedi. `scripts/prepare-vad.ps1` sabitlenmiş sürümü indiriyor ve SHA-256 doğruluyor. Temiz kopyada denendi. Eski PowerShell ortamında bulunmayan Get-FileHash yerine .NET doğrulaması kullanıldı.
- `npm ci --ignore-scripts` ve `npm test` ile Playwright, 360 pikselde yardım sayfasında 14 piksel taşma buldu. `assets/faq.html` satır kaydırma ve tablo genişliği düzeltildi. 360, 1280 ve 1920 pikselde iki sayfa için 6 test geçti.
- `cargo test --locked --workspace --no-fail-fast` temiz kopyada indirilebilir Whisper Base dosyasının varlığını varsayan bir test buldu. Silero ve model seçim sırası varsayılan testlere alındı. Gerçek Base kontrolü isteğe bağlı kaldı. Son yerel sonuç 416 başarılı, 49 atlanan, 0 başarısız. Bunlar test hedefi bazında sayılardır.
- `scripts/build-setup.cmd` ile iki yerel setup üretildi. DSP öz sınaması geçti. Dosya sürümleri 1.3.8.0 ve iki yerel paketin SHA-256 değeri aynı. Yerel özet `A7A0351A1E1747AEC4D9B7BA68B90145FE030C7DAA6766D0EF3712019330730A`. GitHub derlemesi için o sürümün kendi SHA256SUMS.txt dosyasını kullanın.
- [Yayın iş akışı](https://github.com/crzyprty/Volume-Tools/actions/workflows/release.yml) Windows üzerinde tarayıcı ve Rust testlerini, sürüm kontrolünü ve setup üretimini çalıştırır. Yayın izni yalnızca main için ayrılmış yayın işindedir.

**Yayın doğrulaması** — [GitHub Actions 51138549369](https://github.com/crzyprty/Volume-Tools/actions/runs/51138549369) başarıyla tamamlandı. [v1.3.8](https://github.com/crzyprty/Volume-Tools/releases/tag/v1.3.8) etiketi 21fda49bb344e32560f94fd60fc15f30ea56fef8 commit'ini gösteriyor. Güncel sürüm bağlantısından indirilen 18.402.222 baytlık dosyanın sürümü 1.3.8.0. SHA-256 değeri 23221999C443A46D899C3F229C357EB7A784F38B7998FDCAFCB0102E4FA8F261. GitHub API ve SHA256SUMS.txt ile eşleşti. Yerel derleme ve GitHub derlemesi farklı dosyalardır. Dağıtım için Releases kullanın.

**Devam** — Sürücü için [kaynak yönergesini](../driver/README.md) okuyun. Microsoft imzası ve normal Windows'ta yükleme henüz çözülmedi. Kablolu ve Bluetooth çıkışlarda fiziksel dinleme testi bekliyor. Dublajı gerçek uzun konuşmalarda gecikme ve sözcük kaybı bakımından ayrıca ölçün. Setup yayıncı imzası yok. Sürüm numarasını değiştirmeden yeni uygulama sürümü yayımlamayın.
