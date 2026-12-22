[CmdletBinding()]
param([string]$Filter = '')
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath (Split-Path -Parent $PSScriptRoot)
try {
    # Bu deneyler ses aygıtı açmaz. Uygulamanın normal testlerinden ayrı çalışır.
    $dir = 'target/spatial-audit'
    $null = New-Item -ItemType Directory -Force -Path $dir
    $lib = "$dir/libvolume_boss_dsp.rlib"
    $bin = "$dir/spatial-audit.exe"
    rustc --edition=2024 --crate-name volume_boss_dsp --crate-type rlib -O crates/volume-boss-dsp/src/lib.rs -o $lib
    if ($LASTEXITCODE) { throw 'DSP derlenemedi.' }
    rustc --edition=2024 --test -O .agents/spatial-audit.rs --extern "volume_boss_dsp=$lib" -o $bin
    if ($LASTEXITCODE) { throw 'Deneyler derlenemedi.' }
    & $bin --nocapture --test-threads=1 $Filter
    if ($LASTEXITCODE) { throw 'Beklenen davranıştan sapma var. Ayrıntılar için docs/hatalar.md dosyasına bakın.' }
} finally {
    Pop-Location
}
