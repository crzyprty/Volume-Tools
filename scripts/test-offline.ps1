# Run after the release worker and the local model packs have been prepared.
# Cargo can put each test executable in its own directory, separate from OUT_DIR.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if (!(Test-Path 'target/release/volume-tools-asr.exe')) {
        throw 'Build the ASR worker with scripts/build-setup.cmd first.'
    }
    & "$PSScriptRoot/prepare-ort.ps1"
    $binary = cargo test --locked --bin volume-tools --no-run --message-format=json |
        ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.target.name -eq 'volume-tools' -and $_.executable } |
        Select-Object -Last 1 -ExpandProperty executable
    if ($LASTEXITCODE -or !$binary) { throw 'No test binary found.' }

    # Windows resolves the native imports before main. Stage the same DLLs
    # that Setup installs, next to the actual test executable.
    $dir = Split-Path -Parent $binary
    $sherpa = 'target/debug/sherpa-onnx-c-api.dll'
    if ((Get-FileHash $sherpa -Algorithm SHA256).Hash -ne '31E8F5556639C8688DEE865499F7684F40751BF4B7FFBC506BFDD5D1181991E4') {
        throw 'Unexpected sherpa-onnx runtime.'
    }
    Copy-Item -Path $sherpa,'target/inference/*.dll' -Destination $dir -Force
    foreach ($test in 'verify_piper_cli','exercise_quick_speech_and_voices','exercise_quick_translations') {
        cargo test --locked --bin volume-tools $test -- --ignored --nocapture --test-threads=1
        if ($LASTEXITCODE) { throw "$test failed." }
    }
} finally {
    Pop-Location
}
