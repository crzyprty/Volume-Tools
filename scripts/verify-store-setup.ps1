param(
    [string]$SetupPath = (Join-Path $PSScriptRoot '../../dist/VolumeTools-Setup.exe'),
    [switch]$DriverOnly
)
# Removed unnecessary global stop preference to avoid halts in non-critical paths
$root = Split-Path $PSScriptRoot -Parent
$driver = Join-Path $root 'driver/package'
$tool = Get-Command signtool.exe -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (!$tool) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10/bin'
    $tool = Get-ChildItem "$kits/10.*/x64/signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (!$tool) { throw 'Install Windows SDK SignTool before checking a Store release.' }
$catalog = (Resolve-Path -LiteralPath "$driver/sysvad.cat").ProviderPath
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
foreach ($name in 'TabletAudioSample.sys','ComponentizedAudioSample.inf','KeywordDetectorContosoAdapter.dll') {
    $member = (Resolve-Path -LiteralPath "$driver/$name").ProviderPath
    Test-Signature "Driver catalog membership: $name" @('verify','/kp','/c',$catalog,$member)
}
if ($failures.Count) { throw ('Not ready for Store submission: ' + ($failures -join '; ')) }
if (!$DriverOnly) { Get-FileHash -LiteralPath $setup -Algorithm SHA256 }
Write-Host 'Signature checks passed. Clean-machine installation and Store certification are still required.'