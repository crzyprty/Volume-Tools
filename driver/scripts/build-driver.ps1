# Build an unsigned submission candidate only. This script never installs a device.
[CmdletBinding()]
param([string]$KitVersion = '10.0.28000.0')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$revision = 'd49bb7d72f3651952b2b6e4ad28d14fe2247eb69'
$upstream = 'https://github.com/microsoft/Windows-driver-samples.git'
$cache = Join-Path $root 'target/driver-cache'
$work = Join-Path $root ('target/wdk-' + [Guid]::NewGuid().ToString('N').Substring(0, 8))
$package = Join-Path $work 'VolumeToolsAudio'
$kit = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits/10'
$infverif = Join-Path $kit "Tools/$KitVersion/x64/InfVerif.exe"
$inf2cat = Join-Path $kit "bin/$KitVersion/x86/Inf2Cat.exe"
$previousKit = $env:WDKContentRoot

function Invoke-DriverTool([string]$Program, [string[]]$Arguments) {
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program failed with exit code $LASTEXITCODE" }
}

function Get-FileSha256([string]$Path) {
    $sha = [Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::OpenRead($Path)
    try { return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-', '') }
    finally { $stream.Dispose(); $sha.Dispose() }
}

try {
    $null = Get-Command msbuild.exe,git.exe
    foreach ($tool in $infverif,$inf2cat) {
        if (!(Test-Path -LiteralPath $tool)) { throw "Missing WDK tool $tool" }
    }
    $env:WDKContentRoot = $kit + '\'
    $null = New-Item -ItemType Directory -Path $package
    if (!(Test-Path -LiteralPath "$cache/.git")) {
        Invoke-DriverTool git @('init','-q',$cache)
        Invoke-DriverTool git @('-C',$cache,'remote','add','origin',$upstream)
    }
    if ((git -C $cache remote get-url origin) -ne $upstream) { throw 'Unexpected driver cache origin.' }
    $null = git -C $cache rev-parse --verify --quiet "$revision^{commit}"
    if ($LASTEXITCODE) {
        Invoke-DriverTool git @('-C',$cache,'config','remote.origin.promisor','true')
        Invoke-DriverTool git @('-C',$cache,'fetch','--depth=1','--filter=blob:none','origin',$revision)
    }
    # Export the pinned tree, ignoring all previous builds and working tree changes.
    $archive = Join-Path $work 'sysvad.zip'
    Invoke-DriverTool git @('-c','core.autocrlf=false','-C',$cache,'archive','--format=zip',"-o",$archive,$revision,'audio/sysvad')
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::ExtractToDirectory($archive, $work)
    Invoke-DriverTool git @('init','-q',$work)
    $patch = Join-Path $root 'sysvad-local.patch'
    Invoke-DriverTool git @('-c','core.autocrlf=true','-C',$work,'apply','--check',$patch)
    Invoke-DriverTool git @('-c','core.autocrlf=true','-C',$work,'apply',$patch)

    $src = Join-Path $work 'audio/sysvad'
    $rc = Join-Path $src 'TabletAudioSample/TabletAudioSample.rc'
    $resource = [IO.File]::ReadAllText($rc).Replace('Microsoft Virtual Audio Tablet Sample Driver','Volume Tools Virtual Audio').Replace('TabletAudioSample.sys','VolumeToolsAudio.sys')
    $inf = Join-Path $root 'package/VolumeToolsAudio.inf'
    if ([IO.File]::ReadAllText($inf) -notmatch '(?m)^DriverVer=[0-9/]+,(\d+\.\d+\.\d+\.\d+)\r?$') {
        throw 'Expected a four-part DriverVer in VolumeToolsAudio.inf.'
    }
    $version = $Matches[1]
    # Preserve the upstream copyright while replacing the DDK sample identity.
    $metadata = @"
#undef VER_PRODUCTNAME_STR
#undef VER_COMPANYNAME_STR
#undef VER_PRODUCTVERSION
#undef VER_PRODUCTVERSION_STR
#undef VER_FILEVERSION
#undef VER_FILEVERSION_STR
#define VER_PRODUCTNAME_STR "Volume Tools Driver"
#define VER_COMPANYNAME_STR "All Tools"
#define VER_PRODUCTVERSION $($version.Replace('.', ','))
#define VER_PRODUCTVERSION_STR "$version"
#include "common.ver"
"@
    [IO.File]::WriteAllText($rc, $resource.Replace('#include "common.ver"', $metadata))
    $flags = @('/nologo','/m:3','/v:m','/p:Platform=x64','/p:Configuration=Release','/p:SignMode=Off',
        "/p:WindowsTargetPlatformVersion=$KitVersion",'/p:KMDF_VERSION_MINOR=15')
    Invoke-DriverTool msbuild.exe (@("$src/EndpointsCommon/EndpointsCommon.vcxproj") + $flags)
    Invoke-DriverTool msbuild.exe (@("$src/TabletAudioSample/TabletAudioSample.vcxproj",'/p:TargetName=VolumeToolsAudio') + $flags)
    Copy-Item -LiteralPath "$src/TabletAudioSample/x64/Release/VolumeToolsAudio.sys" -Destination $package
    $info = (Get-Item -LiteralPath "$package/VolumeToolsAudio.sys").VersionInfo
    if ($info.ProductName -ne 'Volume Tools Driver' -or $info.CompanyName -ne 'All Tools' -or
        $info.FileVersionRaw.ToString() -ne $version -or $info.ProductVersionRaw.ToString() -ne $version) {
        throw "Unexpected SYS metadata for driver $version."
    }
    Copy-Item -LiteralPath $inf -Destination $package
    Invoke-DriverTool $infverif @('/w',"$package/VolumeToolsAudio.inf")
    Invoke-DriverTool $inf2cat @("/driver:$package",'/os:10_VB_X64,10_CO_X64,10_NI_X64,10_GE_X64')
    if (!(Test-Path -LiteralPath "$package/VolumeToolsAudio.cat")) { throw 'No catalog generated.' }
    # Prepare the structure required by Hardware Dev Center. No signing or upload.
    Copy-Item -LiteralPath "$src/TabletAudioSample/x64/Release/VolumeToolsAudio.pdb" -Destination $package
    Push-Location -LiteralPath $work
    try {
        @(
            '.OPTION EXPLICIT', '.Set Cabinet=on', '.Set Compress=on',
            '.Set CompressionType=MSZIP', '.Set MaxDiskSize=0', '.Set MaxCabinetSize=0',
            '.Set DiskDirectoryTemplate=.', '.Set CabinetNameTemplate=VolumeToolsAudio-unsigned.cab',
            '.Set DestinationDir=VolumeToolsAudio',
            'VolumeToolsAudio\VolumeToolsAudio.inf', 'VolumeToolsAudio\VolumeToolsAudio.sys',
            'VolumeToolsAudio\VolumeToolsAudio.cat', 'VolumeToolsAudio\VolumeToolsAudio.pdb'
        ) | Set-Content -LiteralPath 'driver.ddf' -Encoding Ascii
        Invoke-DriverTool makecab.exe @('/F','driver.ddf')
        $null = New-Item -ItemType Directory -Path 'cab-check'
        Invoke-DriverTool expand.exe @('-F:*','VolumeToolsAudio-unsigned.cab','cab-check')
        foreach ($file in Get-ChildItem -LiteralPath $package -File) {
            $copy = Join-Path $work "cab-check/VolumeToolsAudio/$($file.Name)"
            if ((Get-FileSha256 $file.FullName) -ne (Get-FileSha256 $copy)) {
                throw "CAB integrity check failed for $($file.Name)"
            }
        }
        Write-Host "CAB SHA256 $(Get-FileSha256 (Join-Path $work 'VolumeToolsAudio-unsigned.cab'))"
    } finally {
        Pop-Location
    }
    Write-Host "Unsigned candidate, not for installation: $package"
    Get-ChildItem -LiteralPath $package -File | ForEach-Object {
        Write-Host "$($_.Name) SHA256 $(Get-FileSha256 $_.FullName)"
    }
} finally {
    $env:WDKContentRoot = $previousKit
}
