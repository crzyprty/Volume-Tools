param(
    [string]$SetupPath = (Join-Path $PSScriptRoot '../../dist/VolumeTools-Setup.exe'),
    [string]$DriverPath = (Join-Path $PSScriptRoot '../driver/package'),
    [switch]$DriverOnly
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$driver = (Resolve-Path -LiteralPath $DriverPath).ProviderPath
foreach ($ext in 'inf','sys','cat') {
    if (!(Test-Path -LiteralPath "$driver/VolumeToolsAudio.$ext" -PathType Leaf)) {
        throw "Missing VolumeToolsAudio.$ext in driver package."
    }
}
if ((Get-FileHash -LiteralPath "$driver/VolumeToolsAudio.inf").Hash -ne
    (Get-FileHash -LiteralPath "$root/driver/package/VolumeToolsAudio.inf").Hash) {
    throw 'The INF does not match the reviewed Volume Tools driver.'
}
$tool = Get-Command signtool.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (!$tool) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
    $tool = Get-ChildItem "$kits/10.*/x64/signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (!$tool) { throw 'Install Windows SDK SignTool before checking a Store release.' }
$catalog = (Resolve-Path -LiteralPath "$driver/VolumeToolsAudio.cat").ProviderPath
if (!$DriverOnly) { $setup = (Resolve-Path -LiteralPath $SetupPath).ProviderPath }
$failures = [System.Collections.Generic.List[string]]::new()
function Test-Signature([string]$Name, [string[]]$Arguments) {
    & $tool @Arguments | Out-Host
    if ($LASTEXITCODE -ne 0) { $failures.Add($Name) }
}
if (!$DriverOnly) {
    Test-Signature 'Installer Authenticode signature/timestamp' @('verify','/pa','/tw',$setup)
    foreach ($name in 'volume-tools.exe','conf.exe') {
        $payload = Join-Path $root "target/release/$name"
        Test-Signature "Payload $name" @('verify','/pa','/tw',$payload)
    }
}
Test-Signature 'Driver catalog kernel signature' @('verify','/kp',$catalog)
foreach ($name in 'VolumeToolsAudio.sys','VolumeToolsAudio.inf') {
    $member = (Resolve-Path -LiteralPath "$driver/$name").ProviderPath
    Test-Signature "Driver catalog membership: $name" @('verify','/kp','/c',$catalog,$member)
}
if ($failures.Count) { throw ('Not ready for Store submission: ' + ($failures -join '; ')) }
if (!$DriverOnly) { Get-FileHash -LiteralPath $setup -Algorithm SHA256 }
Write-Host 'Signature checks passed. Clean-machine installation and Store certification are still required.'