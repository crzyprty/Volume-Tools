[CmdletBinding()]
param([string]$DriverPath = (Join-Path $PSScriptRoot '../target/signed/VolumeToolsAudio'))
$ErrorActionPreference = 'Stop'
$driver = (Resolve-Path -LiteralPath $DriverPath).ProviderPath
foreach ($ext in 'inf','sys','cat') {
    if (!(Test-Path -LiteralPath (Join-Path $driver "VolumeToolsAudio.$ext") -PathType Leaf)) {
        throw "Missing VolumeToolsAudio.$ext."
    }
}
$reviewed = Join-Path $PSScriptRoot '../package/VolumeToolsAudio.inf'
if (![Linq.Enumerable]::SequenceEqual([IO.File]::ReadAllBytes($reviewed),
        [IO.File]::ReadAllBytes((Join-Path $driver 'VolumeToolsAudio.inf')))) {
    throw 'The supplied INF differs from the reviewed INF.'
}
$tool = Get-Command signtool.exe -CommandType Application -ErrorAction SilentlyContinue |
    Select-Object -First 1 -ExpandProperty Source
if (!$tool) {
    $kits = Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Windows Kits/10/bin'
    $tool = Get-ChildItem "$kits/10.*/x64/signtool.exe" -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
        Select-Object -First 1 -ExpandProperty FullName
}
if (!$tool) { throw 'Install the Windows SDK SignTool before checking a signed package.' }
$catalog = Join-Path $driver 'VolumeToolsAudio.cat'
$failures = [System.Collections.Generic.List[string]]::new()
function Test-Signature([string]$name, [string[]]$arguments) {
    & $tool @arguments | Out-Host
    if ($LASTEXITCODE -ne 0) { $failures.Add($name) }
}
Test-Signature 'Driver catalog kernel signature' @('verify','/kp',$catalog)
foreach ($name in 'VolumeToolsAudio.sys','VolumeToolsAudio.inf') {
    Test-Signature "Driver catalog membership: $name" @(
        'verify','/kp','/c',$catalog,(Join-Path $driver $name)
    )
}
if ($failures.Count) { throw ('Package is not ready: ' + ($failures -join '; ')) }
Write-Host 'Signature checks passed. Clean-machine audio validation remains required.'
