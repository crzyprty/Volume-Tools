# Volume Tools virtual output for Windows x64

**Unsigned developer preview 2.0.1.1. Do not install.** The driver creates a virtual audio output for routing stereo, 5.1 and 7.1 PCM through WASAPI loopback. Microsoft signing and normal-mode playback tests remain open. The desktop installer contains no driver. Track [issue #1](https://github.com/crzyprty/Volume-Tools/issues/1), the [signing plan](signing.md) and the [Code signing policy](CODE_SIGNING_POLICY.md).

## Developer downloads

[Releases](https://github.com/crzyprty/Volume-Tools-Driver/releases) hosts inspection builds. Check the ZIP against SHA256SUMS.txt before inspecting its contents. A matching hash verifies file integrity only. Keep Windows security settings enabled.

[GitHub Actions](https://github.com/crzyprty/Volume-Tools-Driver/actions/workflows/driver.yml) builds on Windows Server 2022 with WDK 10.0.26100.0. Pushes to main and pull requests run checks only. To publish an unsigned preview, the maintainer reviews the successful main build and tags that exact commit with the INF version and a preview counter, such as `v2.0.1.1-preview.1`. The workflow validates the package, checks that production verification rejects it and excludes PDBs, submission CABs and logs. Signing requires separate review.

## License and signing

The SysVAD sample, local source patch and device INF are distributed under
the [Microsoft Public License (MS-PL)](LICENSE).
Include the complete license and preserve notices when sharing the driver
source. Compiled distributions must comply with MS-PL. The application
license does not replace these terms. A software license does not sign a
Windows kernel driver. Never install the unsigned submission candidate.

## Identify the endpoint

| Property | Expected value |
| --- | --- |
| Primary hardware ID | `Root\AllTools_VolumeToolsAudio` |
| Service | `VolumeToolsAudio` |
| Provider | `All Tools` |
| Package | `VolumeToolsAudio.inf`, `VolumeToolsAudio.sys`, `VolumeToolsAudio.cat` |
| Architecture | Windows x64, build 19041 or later, subject to testing |

The router checks the parent of the Windows playback endpoint. It prefers this identity and can recognize the old project-specific combination of hardware, service and provider. A display name or environment override cannot grant capture access. The configurator only targets the new device. It leaves older and unrelated SysVAD installations alone.

The [patch](sysvad-local.patch) adapts the [pinned Microsoft SysVAD sample](https://github.com/microsoft/Windows-driver-samples/tree/d49bb7d72f3651952b2b6e4ad28d14fe2247eb69/audio/sysvad) under its [original license](LICENSE). The sole speaker uses the two-pin WaveRT render topology with a DAC node. The sample's offload engine and synthetic loopback pin are absent. [WASAPI software loopback](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording) can then copy the shared mix. The sample's microphone endpoints are omitted. Recording to disk, test tone and sideband transports default to disabled. The supported format table contains stereo, 5.1 and 7.1 PCM. It does not establish which format a Windows installation will negotiate.

## Build a local unsigned candidate

Use x64 Developer PowerShell with Git, MSBuild, the C++ toolset, Windows SDK and matching WDK integration. The tested combination was Visual Studio 18 and WDK 10.0.28000.0. From the project root run

```powershell
scripts/build-driver.ps1
```

The script fetches the pinned revision into `target/driver-cache`, exports a fresh source tree under `target/wdk-*`, checks and applies the patch, builds with signing disabled, and runs InfVerif and Inf2Cat. It packages SYS, INF, CAT and matching PDB in one subdirectory of `VolumeToolsAudio-unsigned.cab`, then extracts and hashes all four members. Paths and debug information in PDBs may be private. The build script never installs a device, uploads files or changes security settings. Timestamps and debug information can change file hashes between builds.

## Check a returned package

Run the following in the repository after receiving a signed package from a trusted build. Use the actual directory containing the returned files.

```powershell
scripts/verify-driver.ps1 -DriverPath './target/signed/VolumeToolsAudio'
```

The check requires the reviewed INF, kernel-policy catalog verification and matching SYS and INF entries. The unsigned build must fail it. Inspect the Microsoft signer and verify the submission ID and version against the returned package. Never substitute a local signing certificate for approval.

Before enabling distribution, test the signed build on clean Windows with normal security settings. Check successful PnP startup, a single render endpoint and no sample microphones. Confirm non-silent channel-specific loopback at low volume, no generated tones, correct speaker order and no feedback. Exercise unplug/replug, changing the physical destination, sleep/resume, uninstall and restoration of the original output with a second unrelated SysVAD device present.
