# Volume Tools

Start here, then read [the project journal](docs/journal.md), [console summaries](docs/console.md) and the most recent GitHub Actions run. Check `git status -sb`, `git fetch origin` and `git log -5 --oneline --decorate`. Use the latest verified main branch at https://github.com/crzyprty/Volume-Tools. Keep local uncommitted changes safe. Never import earlier project copies or unrelated folders.

- Use the project skills in `.agents/skills/`. Record every development task in Turkish in docs/journal.md with date, scope, files, commands, failures, results and next steps. Use .agents/qa.ps1 for routine commands. Summarize other commands manually. Never publish credentials, personal paths, transcripts, raw console dumps, model weights or private signing material.
- Preserve the native Volume Tools endpoint and the interactive 3D map. Keep third-party virtual cable setup and file-player controls out of the app. Do not change boot policy or install test drivers.
- After code changes or a release build run `scripts\build-setup.cmd` and verify both `../dist/VolumeTools-Setup.exe` and `../dist/VolumeTools-Setup-Test.exe`. Bump the package, worker, lockfiles, build.rs and installer version for each public code release.
- Commit the reviewed source and journal together. Push to the authorized repository without force. Check that the remote tree matches. Verify the Actions result and the release tag, installer and checksum before claiming publication.
