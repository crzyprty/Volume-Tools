# Native Windows endpoint

The desktop app expects the Volume Tools endpoint. An existing working driver is required for system-wide effects. This source snapshot retains the project's changes against the Microsoft driver sample. It contains no compiled or test-signed driver package.

To inspect the source on a separate development machine from the repository root, use a clean checkout and apply the patch once.

```powershell
git clone --no-checkout https://github.com/microsoft/Windows-driver-samples.git target/driver-source
git -C target/driver-source checkout --detach d49bb7d72f3651952b2b6e4ad28d14fe2247eb69
git -C target/driver-source apply --check ../../driver/sysvad-local.patch
git -C target/driver-source apply ../../driver/sysvad-local.patch
```

The customized INF is in package/ComponentizedAudioSample.inf. See ../licenses/Microsoft-driver.txt. WDK validation, normal-mode signing and hardware checks are outstanding. The desktop installer does not install the driver.
