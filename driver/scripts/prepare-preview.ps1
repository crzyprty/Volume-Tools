# Run only against the fresh output of build-driver.ps1.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$DriverPath)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$driver = (Resolve-Path -LiteralPath $DriverPath).ProviderPath
$inf = Join-Path $driver 'VolumeToolsAudio.inf'
if ((Get-FileHash -LiteralPath $inf).Hash -ne (Get-FileHash -LiteralPath "$root/package/VolumeToolsAudio.inf").Hash) {
    throw 'Unexpected INF.'
}
$version = (Get-Item -LiteralPath "$driver/VolumeToolsAudio.sys").VersionInfo.FileVersionRaw.ToString()
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -cnotmatch "^v$([regex]::Escape($version))-preview\.[0-9]+$") {
    throw "Preview tag must match driver version $version."
}
foreach ($extension in 'sys','cat') {
    $signature = Get-AuthenticodeSignature -LiteralPath "$driver/VolumeToolsAudio.$extension"
    if ($signature.Status -ne 'NotSigned') { throw "Expected unsigned $extension." }
}
try {
    & "$PSScriptRoot/verify-driver.ps1" -DriverPath $driver
    throw 'Unsigned package unexpectedly passed production verification.'
} catch {
    if ($_.Exception.Message -notlike 'Package is not ready: Driver catalog kernel signature*') { throw }
    Write-Host 'Confirmed that production verification rejected the unsigned package.'
    $global:LASTEXITCODE = 0
}

# Positive allowlist excludes the submission CAB, PDB, logs and any local files.
$out = Join-Path $root 'target/preview'
$null = New-Item -ItemType Directory -Path $out -Force
$zip = Join-Path $out 'VolumeToolsAudio-x64-UNSIGNED.zip'
$files = @(
    "$driver/VolumeToolsAudio.sys", $inf, "$driver/VolumeToolsAudio.cat",
    "$root/LICENSE", "$root/README.md", "$root/CODE_SIGNING_POLICY.md", "$root/signing.md"
)
Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
$archive = [IO.Compression.ZipFile]::OpenRead($zip)
try {
    $expected = $files | ForEach-Object { Split-Path -Leaf $_ }
    if (Compare-Object $expected $archive.Entries.FullName) { throw 'Unexpected archive contents.' }
} finally {
    $archive.Dispose()
}
Write-Host "Developer preview SHA256 $((Get-FileHash -LiteralPath $zip).Hash)"
