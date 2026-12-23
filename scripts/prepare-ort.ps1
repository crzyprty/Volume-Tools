# Only the native x64 CPU runtime and its notices are packaged. No Python installation is needed.
$ErrorActionPreference = 'Stop'
function Get-RuntimeDigest([string]$Path) {
    $stream = [System.IO.File]::OpenRead($Path)
    $hasher = [System.Security.Cryptography.SHA256]::Create()
    try {
        return [BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '')
    } finally {
        $hasher.Dispose()
        $stream.Dispose()
    }
}
$dir = Join-Path $PSScriptRoot '..\target\inference'
$null = New-Item -ItemType Directory -Force -Path $dir
$archive = Join-Path $dir 'ort-1.32.0.zip'
$sha = 'efe7456952c243a05a53d5b8732953625144642c2f3989094277f6217f0c0c40'
$files = @{
    'onnxruntime/capi/onnxruntime.dll' = 'onnxruntime.dll'
    'onnxruntime/capi/onnxruntime_providers_shared.dll' = 'onnxruntime_providers_shared.dll'
    'onnxruntime/LICENSE' = 'ONNXRuntime-LICENSE.txt'
    'onnxruntime/ThirdPartyNotices.txt' = 'ONNXRuntime-ThirdPartyNotices.txt'
}
if (!(Test-Path -LiteralPath $archive) -or (Get-RuntimeDigest $archive) -ne $sha) {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -Uri 'https://files.pythonhosted.org/packages/a9/3e/27039badc39a1b01628b6b40b1ff1bf4a886e6dfb2f311c483606b7c86f7/onnxruntime-1.32.0-cp312-cp312-win_amd64.whl' -OutFile $archive
}
if ((Get-RuntimeDigest $archive) -ne $sha) { throw 'Invalid ONNX runtime archive' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead($archive)
try {
    foreach ($key in $files.Keys) {
        $item = $zip.GetEntry($key)
        $path = Join-Path $dir $files[$key]
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($item, $path, $true)
    }
} finally { $zip.Dispose() }
# Older Cargo releases start test binaries in deps. Prefer the pinned runtime there.
$testDir = Join-Path $PSScriptRoot '..\target\debug\deps'
$null = New-Item -ItemType Directory -Force -Path $testDir
foreach ($name in $files.Values) {
    if ($name.EndsWith('.dll')) {
        $src = Join-Path $dir $name
        $dst = Join-Path $testDir $name
        if (!(Test-Path -LiteralPath $dst) -or (Get-RuntimeDigest $src) -ne (Get-RuntimeDigest $dst)) {
            Copy-Item -LiteralPath $src -Destination $dst -Force
        }
    }
}
