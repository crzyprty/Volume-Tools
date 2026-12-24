# Keep both entry points on the reviewed driver build. Outputs live under driver/target/.
[CmdletBinding()]
param([string]$KitVersion = '10.0.28000.0')
$ErrorActionPreference = 'Stop'
& (Join-Path $PSScriptRoot '../driver/scripts/build-driver.ps1') -KitVersion $KitVersion
