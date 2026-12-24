# Code signing policy

Volume Tools Driver is evaluating the [SignPath Foundation program](https://signpath.org/terms).
The intended attribution upon approval is “Free code signing provided by
[SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org)”.
No approval or signature is confirmed. Microsoft kernel signing remains a separate requirement.
Until approval, every build from this repository is an unsigned candidate and
must not be distributed as ready for normal Windows installation.

## Source and build

- [Volume Tools Driver](https://github.com/crzyprty/Volume-Tools-Driver) contains the build scripts, device INF and modifications to [Microsoft SysVAD](https://github.com/microsoft/Windows-driver-samples/tree/d49bb7d72f3651952b2b6e4ad28d14fe2247eb69/audio/sysvad). It applies a patch to pinned upstream source. SignPath eligibility for this approach has not been confirmed.
- A signed artifact must be produced from a reviewed commit on the default
  branch by a repeatable build.
- The private submission package must contain the reviewed INF, SYS, CAT and matching PDB. Public previews exclude symbols and submission packages.
- The maintainer reviews the commit, build log and returned signature before
  release.

## Release checks

The maintainer verifies the catalog with Windows SignTool using kernel policy,
checks catalog membership for the INF and SYS, and records the artifact hash.
The signed package is tested on clean Windows x64 with normal security settings
before distribution. Unsigned, test-signed and locally self-signed packages are
never presented as production releases.

## Roles and privacy

The maintainer [@crzyprty](https://github.com/crzyprty) is the committer, reviewer
and release approver. Signing requires multi-factor authentication for repository
and signing service access and manual approval of each signing request.

The driver processes audio locally. It has no network telemetry and sends no
audio or personal information to remote systems. Applications using Windows
loopback can access the shared audio mix. Their own privacy policies apply.
The build fetches Microsoft source from GitHub. Public builds and downloads
are subject to [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
Private keys, passwords, tax documents and personal files must stay out of the repository.
