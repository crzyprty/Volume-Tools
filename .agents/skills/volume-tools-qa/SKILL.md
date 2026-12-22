---
name: volume-tools-qa
description: Verify Windows builds, native Rust regressions, audio routing and packaging for Volume Tools. Use for changes to the desktop application or installer.
---

Read AGENTS.md, docs/journal.md and the current diff. From a Windows x64 Developer PowerShell with Rust MSVC, LLVM, CMake and Inno Setup 6 run the following from the repository root.

1. Run `./.agents/qa.ps1 prepare` and `./scripts/prepare-ort.ps1`. Stop on checksum failures.
2. Run `./.agents/qa.ps1 rust`. Check the number passed, skipped and failed. For window changes include `cargo test --locked --bin volume-tools window_fit -- --nocapture`. For DSP changes inspect the spatial_tests and route tests. Do not describe synthetic tests as listening tests.
3. For changed help and privacy pages follow the volume-tools-web-e2e skill.
4. Run `./.agents/qa.ps1 setup`. Check both executables in the sibling dist directory, version resources, DSP self-test, signature status and SHA-256. Avoid running installers or changing the boot mode on the user's PC.
5. Record commands, results, untested devices, problems and next steps in docs/journal.md. Include docs/console.md, exclude local logs. Verify the remote Git tree and the release workflow.
