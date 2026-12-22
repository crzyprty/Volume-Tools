# Komut günlüğü

Bu tabloyu `.agents/qa.ps1` günceller. `+local` işareti henüz commit edilmemiş değişiklikleri gösterir. Ham konsol çıktısı bilgisayarda `target/qa-logs/` altında kalır. GitHub Actions çıktıları [çalıştırma geçmişinde](https://github.com/crzyprty/Volume-Tools/actions) bulunur. İlk aktarımın özetleri [çalışma günlüğünde](journal.md) yer alır.

| UTC | Git | Komut | Çıkış kodu | Saniye |
| --- | --- | --- | ---: | ---: |
| 2026-12-22 18:40:19Z | 21fda49bb344+local | git status --short --branch | 0 | 0 |
| 2026-12-22 18:40:19Z | 21fda49bb344+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-22 18:40:28Z | 21fda49bb344+local | npm.cmd test | 0 | 39 |
| 2026-12-22 18:41:28Z | 21fda49bb344+local | cargo test --workspace --locked --no-fail-fast | 0 | 12 |
