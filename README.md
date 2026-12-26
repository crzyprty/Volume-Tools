# Volume Tools

**Source available under [PolyForm Shield 1.0.0](LICENSE)** · [Licensing guide in Turkish](docs/lisanslama.md)

Windows x64 desktop audio controls written in Rust. The app includes a 3D stage, equalizer, local and online speech translation, speech synthesis, wallpaper and display controls.

[Latest installer](https://github.com/crzyprty/Volume-Tools/releases/latest) · [Build status](https://github.com/crzyprty/Volume-Tools/actions/workflows/release.yml) · [Çalışma günlüğü](docs/journal.md) · [Komut günlüğü](docs/console.md) · [AI handoff](AGENTS.md)

## Licensing and distribution

[PolyForm Shield 1.0.0](LICENSE) covers the original application, tools, tests and documentation provided by All Tools in this revision. The terms restrict competing products, including hosted services. Noncompeting commercial use is possible. The [earlier MIT grant](licenses/Volume-Tools-MIT.txt) continues for previously released code. The [SysVAD driver](driver/README.md) uses [MS-PL](licenses/Microsoft-driver.txt). See the [licensing checklist](docs/lisanslama.md) before distribution. The 2.0.4 speech runtime separates phonemization from the installer. Models have separate terms.

## Windows audio

System-wide boost, spatial processing and EQ need a functioning Volume Tools virtual output. The installer does not install a driver or change Windows test mode. [The native driver](driver/README.md) now builds as an unsigned candidate. [Microsoft signing and device tests](docs/surucu-imzalama.md) remain open. The Amp panel distinguishes a missing output from a blocked signature (Code 52). Changing the stage while the route is inactive edits its settings without processing system audio. Start at a low playback level.

[Dolby Atmos ve Volume Tools 1.3.24 — kullanım kararı, ölçümler ve geliştirici rehberi](docs/dolby-atmos-karsilastirma-1.3.24.md) · [1.3.23 karşılaştırması](docs/dolby-atmos-karsilastirma-1.3.23.md) · [1.3.14 karşılaştırması](docs/dolby-atmos-karsilastirma-1.3.14.md) · [Önceki teknik karşılaştırma](docs/dolby-atmos.md) · [1.3.10 teknik raporu](docs/dolby-atmos-kapsamli-rapor.md) · [Hata listesi ve tekrarlanabilir ses testleri](docs/hatalar.md) · [GitHub Issues](https://github.com/crzyprty/Volume-Tools/issues)

Live dubbing can capture other applications independently via Windows process loopback on supported systems. It excludes this process to avoid translating its own speech. Local mode stores selected models in `%LOCALAPPDATA%\Volume Tools\models`. Online translation sends recognized text to the chosen service. See [privacy information](assets/privacy.html).

## Listening and dubbing in 1.3.24

If the volume card shows **BOOST INACTIVE**, the requested gain above 100% is pending. The card reports the current Windows level and the reason. With Amp off (the default on a fresh install), volume applies direct gain. Amp optionally restores stereo input. **Clean output** is enabled for new profiles and uses a linked lookahead peak protector with a small, fixed delay. It keeps the output below digital full scale when the requested gain would clip. **RAW** is an explicit choice for linear gain and can clip, so start with low device volume and lower the request if the meter shows **OVER**. At 1000%, the digital gain reaches 316.23× (about +50 dB). On upgrade, older saved requests above 100% reset to 100% once. Turning Volume off leaves the physical output level and mute state alone. The Amp panel reports the endpoint format selected by Windows, for example 24-bit PCM at 48 kHz when the device advertises it. The internal route remains 32-bit float and Windows may resample or encode Bluetooth audio, so the app cannot force a codec or DAC resolution.

Open the 3D map gear for dialogue clarity, center level, relative head size, ear cues, independent headphone trims and the height mix. **Output** reports the endpoint format. **Check effects** compares the same Windows playback samples in memory. **Object test** plays a quiet moving sound. The optional Windows object path also works with the app’s own dubbed speech. Original game objects cannot be recovered from mixed PCM.

**3D Stage** keeps saved positions, mute and solo settings across restarts. The manual monitor shows your saved band positions. Automatic tracking updates while the audio route is live. Front-band adjustments also work with 5.1 and 7.1 speakers and with 7.1 input rendered to headphones. Switching off 3D fades the height channels back to the speaker bed.

**Display & Dubbing** offers 21 providers. The ten added services are Cerebras, SambaNova, Together AI, Fireworks AI, NVIDIA NIM, DeepInfra, Z.ai, Cohere, MiniMax and Scaleway. Each added service keeps its own model settings and protected key. For Hugging Face use a token with Inference Providers permission.

**Local** is the default. Set the source and target languages in the Dubbing card. The three menus each offer 20 choices. Language compatibility determines which options are available.

- **Speech** includes automatic language detection with Whisper and Qwen3-ASR. Selecting a supported spoken language also enables Omnilingual, Parakeet and Cohere.
- **Translate** adds HY-MT1.5 and HY-MT2 (1.8B and 7B), mBART-50, Qwen3 (4B Instruct and 8B), Riva Translate 4B v2, TowerInstruct 7B and Tri Translation 1.8B. These use 64-bit Python 3.12. Riva requires English on one side of the translation. The menu shows the download size of each package.
- **Voice** prioritizes compatible voices from 19 Piper packs, Pokka, Windows and Supertonic. Turkish offers DFKI, Fahrettin, Fettah and ten fixed Supertonic 3 speakers alongside the automatic voices. F1–F5 and M1–M5 share one pack. Windows uses installed voices.

Save with Update enabled to download optional packages such as Whisper Large, [Hy-MT3 7B](https://huggingface.co/noxymon/Hy-MT3-7B-ONNX) (4.31 GB), [Pokka](https://huggingface.co/bgub/pokka) (497 MB) and Paola (Italian). Pokka covers 24 languages, excluding Japanese. Voice credits ship in each Pokka pack under `voices/ATTRIBUTION.md`. Older saved models remain active until replaced. NLLB-200 is non-commercial. Index-Translate, PLaMo, MADLAD, TranslateGemma and VoxNexus require 64-bit Python 3.12. Update installs isolated PyPI packages and downloads the selected model. PLaMo and VoxNexus run pinned model-specific Python code. For TranslateGemma and VoxNexus approve access on Hugging Face and set HF_TOKEN before starting the app. Smart Match considers speech, languages and hardware. Turn Smart Match off and on to reset manual choices. Save downloads only selected packages and their dependencies when Update is enabled. Unpacking, older selections and fallback models can require more space. For English to Turkish, try Whisper Small Q5, M2M100 and Supertonic 3. Save checks language compatibility. After upgrading, save your Piper voice once to download the [Piper command-line tool](https://github.com/rhasspy/piper-phonemize/releases/tag/2023.11.14-4) (62 MB). It runs locally and receives text through standard input.

**Duck** lowers the original audio during speech. **Speed** requests 0.75×–2.00× speech or automatically catches up to 1.28×. Double-click either slider to reset it to Auto. The player raises quiet lines by up to 6 dB and leaves headroom for the original soundtrack. Windows mixes these streams separately.

[1.3.14 onarım raporu ve sınama sonuçları](docs/onarim-raporu-1.3.14.md)

## Reproduce the build

Use Windows x64, Visual Studio C++ build tools and a Windows SDK, current stable Rust MSVC, CMake, LLVM/libclang, Git and Inno Setup 6. For browser checks install Node.js 22+ and Chrome. Run in Developer PowerShell from the repo root.

```powershell
git clone https://github.com/crzyprty/Volume-Tools.git
Set-Location Volume-Tools
./.agents/qa.ps1 prepare
./scripts/prepare-ort.ps1
npm ci --ignore-scripts
./.agents/qa.ps1 web
./.agents/qa.ps1 rust
./.agents/qa.ps1 setup
```

The setup script prepares hash-verified Silero VAD and ONNX Runtime inputs and builds the separate locked ASR worker. Both installers are written to `../dist/` alongside the checkout. Only the main installer and checksum belong in Releases. Unsigned builds can trigger Windows publisher warnings.

## Maintenance

Start each change from the latest main branch. Record decisions, test failures, repairs and remaining work in [the journal](docs/journal.md). Use [the QA guide](.agents/skills/volume-tools-qa/SKILL.md) for native changes and [the Playwright guide](.agents/skills/volume-tools-web-e2e/SKILL.md) for HTML surfaces. Increment the application and worker versions, both lockfiles, PE metadata and Inno version before publishing a new build. Pushes to main run QA for relevant changes. Uploading an installer and creating a release require a manual workflow run on main with `publish` checked after license review. An existing tag cannot be reassigned to another commit.

See [LICENSE](LICENSE) and [third-party notices](licenses/THIRD_PARTY_NOTICES.txt).
