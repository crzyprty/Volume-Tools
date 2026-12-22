# Populate the local build input without committing model weights.
$ErrorActionPreference = 'Stop'
function Get-VadDigest([string]$Path) {
    $stream = [System.IO.File]::OpenRead($Path)
    $hasher = [System.Security.Cryptography.SHA256]::Create()
    try {
        return [BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '')
    } finally {
        $hasher.Dispose()
        $stream.Dispose()
    }
}
$folder = Join-Path $PSScriptRoot '..\assets\models'
$null = New-Item -Path $folder -ItemType Directory -Force
$name = 'ggml-silero-v6.2.0.bin'
$file = Join-Path $folder $name
$expected = '2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987'
if ((Test-Path -LiteralPath $file) -and (Get-VadDigest $file) -eq $expected) { return }
$tmp = Join-Path $folder ([guid]::NewGuid().ToString() + '.bin')
try {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -Uri "https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/$($name)?download=true" -OutFile $tmp
    if ((Get-VadDigest $tmp) -ne $expected) { throw 'Silero VAD checksum mismatch' }
    Move-Item -LiteralPath $tmp -Destination $file -Force
} finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp }
}
