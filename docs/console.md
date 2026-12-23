# Komut günlüğü

Bu tabloyu `.agents/qa.ps1` günceller. `+local` işareti henüz commit edilmemiş değişiklikleri gösterir. Ham konsol çıktısı bilgisayarda `target/qa-logs/` altında kalır. GitHub Actions çıktıları [çalıştırma geçmişinde](https://github.com/crzyprty/Volume-Tools/actions) bulunur. İlk aktarımın özetleri [çalışma günlüğünde](journal.md) yer alır.

| UTC | Git | Komut | Çıkış kodu | Saniye |
| --- | --- | --- | ---: | ---: |
| 2026-12-22 18:40:19Z | 21fda49bb344+local | git status --short --branch | 0 | 0 |
| 2026-12-22 18:40:19Z | 21fda49bb344+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-22 18:40:28Z | 21fda49bb344+local | npm.cmd test | 0 | 39 |
| 2026-12-22 18:41:28Z | 21fda49bb344+local | cargo test --workspace --locked --no-fail-fast | 0 | 12 |
| 2026-12-22 21:19:33Z | 4d875cd70629 | git status --short --branch | 0 | 0 |
| 2026-12-22 21:19:33Z | 4d875cd70629 | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-22 21:19:53Z | 4d875cd70629 | cargo test --workspace --locked --no-fail-fast | 101 | 204 |
| 2026-12-22 21:23:41Z | 4d875cd70629 | cargo test --workspace --locked --no-fail-fast | 0 | 153 |
| 2026-12-22 21:27:04Z | 4d875cd70629+local | npm.cmd test | 0 | 44 |
| 2026-12-22 21:24:41Z | 4d875cd70629 | cmd.exe /d /c scripts\build-setup.cmd | 0 | 655 |
| 2026-12-22 21:55:45Z | 787b0916cc91 | git status --short --branch | 0 | 0 |
| 2026-12-22 21:55:45Z | 787b0916cc91 | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-22 22:15:43Z | 787b0916cc91+local | cargo test --workspace --locked --no-fail-fast | 101 | 76 |
| 2026-12-22 22:17:11Z | 787b0916cc91+local | npm.cmd test | 0 | 39 |
| 2026-12-22 22:18:16Z | 787b0916cc91+local | cargo test --workspace --locked --no-fail-fast | 0 | 54 |
| 2026-12-22 22:17:09Z | 787b0916cc91+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 258 |
| 2026-12-23 02:34:51Z | 787b0916cc91+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 177 |
