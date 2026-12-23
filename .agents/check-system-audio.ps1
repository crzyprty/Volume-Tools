# A short, very quiet stereo signal through Windows. No recording or file playback.
[CmdletBinding()]
param([string]$Router = (Join-Path $PSScriptRoot '..\target\release\volume-tools-router.exe'))
$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Router -PathType Leaf)) { throw 'Build volume-tools-router --release first' }
Add-Type -AssemblyName System
$stream = [System.IO.MemoryStream]::new()
$writer = [System.IO.BinaryWriter]::new($stream)
$frames = 72000
# PCM16 stereo, 48 kHz. Peak below -66 dBFS with 100 ms fades.
$writer.Write([Text.Encoding]::ASCII.GetBytes('RIFF'))
$writer.Write([int](36+4*$frames))
$writer.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
$writer.Write([int]16)
$writer.Write([int16]1)
$writer.Write([int16]2)
$writer.Write([int]48000)
$writer.Write([int]192000)
$writer.Write([int16]4)
$writer.Write([int16]16)
$writer.Write([Text.Encoding]::ASCII.GetBytes('data'))
$writer.Write([int](4*$frames))
for ($i=0; $i -lt $frames; $i++) {
    $gain = 15.0 * [Math]::Min(1.0, [Math]::Min($i, $frames-1-$i) / 4800.0)
    $writer.Write([int16]($gain * [Math]::Sin($i * 0.059)))
    $writer.Write([int16]($gain * [Math]::Sin($i * 0.113)))
}
$writer.Flush()
$stream.Position = 0
$player = [System.Media.SoundPlayer]::new($stream)
try {
    $player.Load()
    $player.Play()
    & $Router --check-effects
    if ($LASTEXITCODE) { throw 'Audio check did not pass' }
} finally {
    $player.Dispose()
    $writer.Dispose()
    $stream.Dispose()
}
