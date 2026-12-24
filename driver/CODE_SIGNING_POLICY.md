# Code signing policy

Volume Tools Driver is requesting free code signing provided by SignPath.io,
with a certificate supplied by SignPath Foundation. Approval is not granted yet.
Until approval, every build from this repository is an unsigned candidate and
must not be distributed as ready for normal Windows installation.

## Source and build

- The public source repository is the canonical source for signed artifacts.
- A signed artifact must be produced from a reviewed commit on the default
  branch by a repeatable build.
- The build output must contain the reviewed INF, SYS, CAT and matching PDB.
- The maintainer reviews the commit, build log and returned signature before
  release.

## Release checks

The maintainer verifies the catalog with Windows SignTool using kernel policy,
checks catalog membership for the INF and SYS, and records the artifact hash.
The signed package is tested on clean Windows x64 with normal security settings
before distribution. Unsigned, test-signed and locally self-signed packages are
never presented as production releases.

## Roles and privacy

The repository maintainer approves source commits and releases. SignPath.io
and SignPath Foundation operate the signing service and certificate under their
own policies. Only project metadata, source revisions, build output and the
minimum account information required by that service may be submitted. Private
keys, passwords, tax documents and personal files are never committed here.
