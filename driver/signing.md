# Volume Tools Driver signing notes

This repository contains the Volume Tools render-only virtual audio driver adaptation.
The source, patch and INF are distributed under the Microsoft Public License in
`LICENSE`. The driver is independent of the desktop application's PolyForm Shield
terms.

## Free signing request

This project requests review for a free open-source code-signing program. No
certificate has been granted yet. Any signed artifact must be reproducibly built
from this repository and manually reviewed before release.

The project does not install a device, change boot policy, or publish an unsigned
driver as production-ready. Microsoft-signed output must be tested on a clean
Windows x64 system with normal security settings before distribution.

## Microsoft submission

A Hardware Developer Program account and an accepted EV code-signing certificate
are required before Microsoft attestation or Windows Hardware Compatibility
submission. The local build script output is an unsigned submission candidate.
Do not install it on a normal Windows system.
