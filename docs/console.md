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
| 2026-12-23 09:04:48Z | 09c1be5ce25c | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-23 09:19:03Z | 09c1be5ce25c+local | cargo test --workspace --locked --no-fail-fast | 0 | 79 |
| 2026-12-23 09:23:44Z | 09c1be5ce25c+local | npm.cmd test | 0 | 39 |
| 2026-12-23 09:26:17Z | 09c1be5ce25c+local | cargo test --workspace --locked --no-fail-fast | 101 | 54 |
| 2026-12-23 09:26:26Z | 09c1be5ce25c+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 194 |
| 2026-12-23 09:31:27Z | 09c1be5ce25c+local | cargo test --workspace --locked --no-fail-fast | 0 | 51 |
| 2026-12-23 09:31:35Z | 09c1be5ce25c+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 187 |
| 2026-12-23 09:59:57Z | 9537b5a8ebee | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-23 09:59:58Z | 9537b5a8ebee | cargo test --workspace --locked --no-fail-fast | 0 | 14 |
| 2026-12-23 18:45:18Z | 9537b5a8ebee+local | cargo test --workspace --locked --no-fail-fast | 1 | 1 |
| 2026-12-23 19:33:08Z | 56bdfe548808+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-23 19:33:10Z | 56bdfe548808+local | cargo test --workspace --locked --no-fail-fast | 0 | 211 |
| 2026-12-23 19:49:24Z | 56bdfe548808+local | cargo test --workspace --locked --no-fail-fast | 101 | 126 |
| 2026-12-23 19:51:26Z | 56bdfe548808+local | cargo test --workspace --locked --no-fail-fast | 0 | 62 |
| 2026-12-23 19:51:35Z | 56bdfe548808+local | cmd.exe /d /c scripts\build-setup.cmd | 1 | 503 |
| 2026-12-23 23:19:48Z | 56bdfe548808+local | cargo test --workspace --locked --no-fail-fast | 0 | 216 |
| 2026-12-23 23:18:26Z | 56bdfe548808+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 377 |
| 2026-12-23 23:25:41Z | 56bdfe548808+local | cargo test --workspace --locked --no-fail-fast | 0 | 67 |
| 2026-12-24 18:03:10Z | bb86f723181a | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-24 18:04:16Z | bb86f723181a+local | npm.cmd test | 0 | 39 |
| 2026-12-24 18:04:55Z | bb86f723181a+local | cargo test --workspace --locked --no-fail-fast | 0 | 61 |
| 2026-12-24 18:05:20Z | bb86f723181a+local | npm.cmd test | 0 | 38 |
| 2026-12-24 18:04:44Z | bb86f723181a+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 162 |
| 2026-12-24 18:10:43Z | 9ca965c0365e+local | npm.cmd test | 0 | 39 |
| 2026-12-24 18:11:22Z | 9ca965c0365e+local | cargo test --workspace --locked --no-fail-fast | 0 | 13 |
| 2026-12-24 23:04:01Z | faf105249a4b | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-24 23:04:02Z | faf105249a4b | cargo test --workspace --locked --no-fail-fast | 0 | 57 |
| 2026-12-24 23:05:11Z | faf105249a4b+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 237 |
| 2026-12-25 01:20:35Z | 13471fc544ce+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 93 |
| 2026-12-25 01:22:34Z | 13471fc544ce+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 19 |
| 2026-12-25 01:24:31Z | 13471fc544ce+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 9 |
| 2026-12-25 03:45:52Z | 13471fc544ce+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-25 03:48:07Z | 13471fc544ce+local | npm.cmd test | 0 | 39 |
| 2026-12-25 03:47:39Z | 13471fc544ce+local | cargo test --workspace --locked --no-fail-fast | 0 | 155 |
| 2026-12-25 03:45:52Z | 13471fc544ce+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 342 |
| 2026-12-25 03:51:38Z | 13471fc544ce+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 26 |
| 2026-12-25 04:05:11Z | 84c24156a164+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-25 04:05:32Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 26 |
| 2026-12-25 04:06:44Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 22 |
| 2026-12-25 04:07:14Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 28 |
| 2026-12-25 04:05:11Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 157 |
| 2026-12-25 04:07:51Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 7 |
| 2026-12-25 04:08:46Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 25 |
| 2026-12-25 04:09:29Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 44 |
| 2026-12-25 04:10:57Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 1 | 1 |
| 2026-12-25 04:08:29Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 1 | 153 |
| 2026-12-25 04:11:54Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 28 |
| 2026-12-25 04:12:57Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 36 |
| 2026-12-25 04:13:47Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 33 |
| 2026-12-25 04:12:19Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 149 |
| 2026-12-25 04:15:08Z | 84c24156a164+local | cargo test --workspace --locked --no-fail-fast | 0 | 27 |
| 2026-12-25 04:14:48Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 131 |
| 2026-12-25 04:17:03Z | 84c24156a164+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 133 |
| 2026-12-25 17:55:06Z | 76ecaf4f7570+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-25 17:55:07Z | 76ecaf4f7570+local | cargo test --workspace --locked --no-fail-fast | 0 | 84 |
| 2026-12-25 17:56:31Z | 76ecaf4f7570+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 237 |
| 2026-12-25 18:20:33Z | 467f08757b5d | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-25 18:27:35Z | 467f08757b5d+local | cargo test --workspace --locked --no-fail-fast | 101 | 56 |
| 2026-12-25 18:30:00Z | 467f08757b5d+local | cargo test --workspace --locked --no-fail-fast | 0 | 26 |
| 2026-12-25 18:29:57Z | 467f08757b5d+local | npm.cmd test | 0 | 37 |
| 2026-12-25 18:33:20Z | 467f08757b5d+local | cargo test --workspace --locked --no-fail-fast | 0 | 31 |
| 2026-12-25 18:36:54Z | 467f08757b5d+local | cargo test --workspace --locked --no-fail-fast | 0 | 39 |
| 2026-12-25 18:37:47Z | 467f08757b5d+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 185 |
| 2026-12-25 19:04:14Z | d72cbdc889d7 | cmd.exe /d /c scripts\build-setup.cmd | 101 | 92 |
| 2026-12-25 19:05:54Z | d72cbdc889d7 | cmd.exe /d /c scripts\build-setup.cmd | 101 | 8 |
| 2026-12-25 19:12:46Z | d72cbdc889d7+local | cargo test --workspace --locked --no-fail-fast | 101 | 257 |
| 2026-12-25 19:17:15Z | d72cbdc889d7+local | cargo test --workspace --locked --no-fail-fast | 0 | 30 |
| 2026-12-25 19:17:47Z | d72cbdc889d7+local | npm.cmd test | 1 | 38 |
| 2026-12-25 19:18:37Z | d72cbdc889d7+local | npm.cmd test | 0 | 39 |
| 2026-12-25 19:19:21Z | d72cbdc889d7+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 885 |
| 2026-12-25 20:04:20Z | ed5b749cf1bb | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-25 20:10:01Z | ed5b749cf1bb+local | npm.cmd test | 0 | 36 |
| 2026-12-25 20:13:39Z | ed5b749cf1bb+local | cargo test --workspace --locked --no-fail-fast | 0 | 75 |
| 2026-12-25 20:12:46Z | ed5b749cf1bb+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 234 |
| 2026-12-25 20:57:23Z | ed5b749cf1bb+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 60 |
| 2026-12-25 21:50:16Z | 63bd0541e16a | git status --short --branch | 0 | 0 |
| 2026-12-26 07:28:47Z | 67db00b6b883+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 1 |
| 2026-12-26 07:31:16Z | 67db00b6b883+local | cargo test --workspace --locked --no-fail-fast | 101 | 80 |
| 2026-12-26 07:31:33Z | 67db00b6b883+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 178 |
| 2026-12-26 07:32:49Z | 67db00b6b883+local | cargo test --workspace --locked --no-fail-fast | 101 | 102 |
| 2026-12-26 07:34:43Z | 67db00b6b883+local | cargo test --workspace --locked --no-fail-fast | 0 | 52 |
| 2026-12-26 07:34:38Z | 67db00b6b883+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 202 |
| 2026-12-26 07:39:24Z | 67db00b6b883+local | cargo test --workspace --locked --no-fail-fast | 0 | 34 |
| 2026-12-26 07:40:42Z | 67db00b6b883+local | cargo test --workspace --locked --no-fail-fast | 0 | 29 |
| 2026-12-26 07:40:42Z | 67db00b6b883+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 165 |
| 2026-12-26 07:48:54Z | 195f6e0cfb31+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 07:52:35Z | 195f6e0cfb31+local | npm.cmd test | 1 | 54 |
| 2026-12-26 07:54:06Z | 195f6e0cfb31+local | npm.cmd test | 0 | 37 |
| 2026-12-26 07:56:50Z | 195f6e0cfb31+local | npm.cmd test | 0 | 39 |
| 2026-12-26 07:56:53Z | 195f6e0cfb31+local | cargo test --workspace --locked --no-fail-fast | 0 | 72 |
| 2026-12-26 07:56:31Z | 195f6e0cfb31+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 229 |
| 2026-12-26 08:00:59Z | 195f6e0cfb31+local | cargo test --workspace --locked --no-fail-fast | 0 | 55 |
| 2026-12-26 08:00:35Z | 195f6e0cfb31+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 172 |
| 2026-12-26 08:09:14Z | 195f6e0cfb31+local | cargo test --workspace --locked --no-fail-fast | 0 | 32 |
| 2026-12-26 08:11:26Z | 195f6e0cfb31+local | cmd.exe /d /c scripts\build-setup.cmd | 1 | 1 |
| 2026-12-26 08:09:14Z | 195f6e0cfb31+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 144 |
| 2026-12-26 08:11:26Z | 195f6e0cfb31+local | cargo test --workspace --locked --no-fail-fast | 0 | 29 |
| 2026-12-26 08:11:44Z | 195f6e0cfb31+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 138 |
| 2026-12-26 08:29:00Z | 63d4268d291a+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 08:29:09Z | 63d4268d291a+local | cargo test --workspace --locked --no-fail-fast | 0 | 43 |
| 2026-12-26 08:29:09Z | 63d4268d291a+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 157 |
| 2026-12-26 08:38:29Z | 63d4268d291a+local | cargo test --workspace --locked --no-fail-fast | 0 | 93 |
| 2026-12-26 08:39:30Z | 63d4268d291a+local | npm.cmd test | 0 | 42 |
| 2026-12-26 08:39:39Z | 63d4268d291a+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 236 |
| 2026-12-26 08:50:26Z | 4071e9ddeca3+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 08:51:15Z | 4071e9ddeca3+local | npm.cmd test | 0 | 50 |
| 2026-12-26 08:51:26Z | 4071e9ddeca3+local | cargo test --workspace --locked --no-fail-fast | 101 | 72 |
| 2026-12-26 08:50:56Z | 4071e9ddeca3+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 125 |
| 2026-12-26 08:54:52Z | 4071e9ddeca3+local | cargo test --workspace --locked --no-fail-fast | 0 | 80 |
| 2026-12-26 08:56:02Z | 4071e9ddeca3+local | cargo test --workspace --locked --no-fail-fast | 0 | 60 |
| 2026-12-26 08:57:01Z | 4071e9ddeca3+local | npm.cmd test | 0 | 42 |
| 2026-12-26 08:55:59Z | 4071e9ddeca3+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 256 |
| 2026-12-26 09:08:50Z | 3e1cf78ef9e3+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 09:11:43Z | 3e1cf78ef9e3+local | cargo test --workspace --locked --no-fail-fast | 0 | 42 |
| 2026-12-26 09:11:49Z | 3e1cf78ef9e3+local | npm.cmd test | 0 | 39 |
| 2026-12-26 09:13:04Z | 3e1cf78ef9e3+local | npm.cmd test | 0 | 38 |
| 2026-12-26 09:13:03Z | 3e1cf78ef9e3+local | cargo test --workspace --locked --no-fail-fast | 0 | 46 |
| 2026-12-26 09:12:58Z | 3e1cf78ef9e3+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 204 |
| 2026-12-26 09:18:35Z | 3e1cf78ef9e3+local | cargo test --workspace --locked --no-fail-fast | 0 | 31 |
| 2026-12-26 09:18:05Z | 3e1cf78ef9e3+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 164 |
| 2026-12-26 09:23:56Z | 9f8abee3caaf+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 09:26:35Z | 9f8abee3caaf+local | cargo test --workspace --locked --no-fail-fast | 0 | 46 |
| 2026-12-26 09:26:44Z | 9f8abee3caaf+local | npm.cmd test | 0 | 41 |
| 2026-12-26 09:26:39Z | 9f8abee3caaf+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 188 |
| 2026-12-26 09:34:03Z | 4ae229e860dd+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 09:46:00Z | 4ae229e860dd+local | npm.cmd test | 0 | 40 |
| 2026-12-26 09:46:52Z | 4ae229e860dd+local | cargo test --workspace --locked --no-fail-fast | 101 | 17 |
| 2026-12-26 09:45:52Z | 4ae229e860dd+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 139 |
| 2026-12-26 09:48:47Z | 4ae229e860dd+local | cargo test --workspace --locked --no-fail-fast | 0 | 35 |
| 2026-12-26 09:48:33Z | 4ae229e860dd+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 139 |
| 2026-12-26 09:57:26Z | edebd0047aa8+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 0 |
| 2026-12-26 10:00:21Z | edebd0047aa8+local | cargo test --workspace --locked --no-fail-fast | 101 | 52 |
| 2026-12-26 10:00:36Z | edebd0047aa8+local | npm.cmd test | 1 | 60 |
| 2026-12-26 10:01:27Z | edebd0047aa8+local | cargo test --workspace --locked --no-fail-fast | 0 | 42 |
| 2026-12-26 10:00:07Z | edebd0047aa8+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 175 |
| 2026-12-26 10:03:06Z | edebd0047aa8+local | cargo test --workspace --locked --no-fail-fast | 0 | 23 |
| 2026-12-26 10:03:19Z | edebd0047aa8+local | npm.cmd test | 0 | 39 |
| 2026-12-26 10:05:37Z | edebd0047aa8+local | cargo test --workspace --locked --no-fail-fast | 101 | 42 |
| 2026-12-26 10:03:46Z | edebd0047aa8+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 185 |
| 2026-12-26 10:06:24Z | edebd0047aa8+local | cargo test --workspace --locked --no-fail-fast | 101 | 32 |
| 2026-12-26 10:07:53Z | edebd0047aa8+local | cargo test --workspace --locked --no-fail-fast | 0 | 36 |
| 2026-12-26 10:07:45Z | edebd0047aa8+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 189 |
| 2026-12-26 10:54:32Z | 2d655f83ae41+local | npm.cmd test | 0 | 42 |
| 2026-12-26 10:55:20Z | 2d655f83ae41+local | cargo test --workspace --locked --no-fail-fast | 0 | 40 |
| 2026-12-26 10:56:04Z | 2d655f83ae41+local | cmd.exe /d /c scripts\build-setup.cmd | 101 | 163 |
| 2026-12-26 10:58:21Z | 2d655f83ae41+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 356 |
| 2026-12-26 11:06:05Z | 2d655f83ae41+local | cargo check --workspace --locked | 0 | 140 |
| 2026-12-26 13:34:59Z | b24721e532a1+local | powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File scripts\prepare-vad.ps1 | 0 | 2 |
| 2026-12-26 13:48:35Z | b24721e532a1+local | cargo test --workspace --locked --no-fail-fast | 101 | 80 |
| 2026-12-26 13:49:37Z | b24721e532a1+local | npm.cmd test | 0 | 42 |
| 2026-12-26 13:54:14Z | b24721e532a1+local | cargo test --workspace --locked --no-fail-fast | 0 | 38 |
| 2026-12-26 13:54:32Z | b24721e532a1+local | cmd.exe /d /c scripts\build-setup.cmd | 0 | 229 |
| 2026-12-26 14:29:55Z | b282b45374bf+local | git status --short --branch | 0 | 0 |
