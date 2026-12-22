param(
    [Parameter(Mandatory, Position=0)][string]$File,
    [switch]$TestBuild
)
$ErrorActionPreference = 'Stop'
$thumbprint = if ($TestBuild) { $env:VT_TEST_SIGNING_THUMBPRINT } else { $env:VT_SIGNING_THUMBPRINT }
if ($thumbprint -notmatch '^[a-fA-F0-9]{40}$') { throw 'Set the signing certificate thumbprint.' }
$store = [System.Security.Cryptography.X509Certificates.X509Store]::new('My', 'CurrentUser')
$store.Open('ReadOnly')
try {
    $cert = $store.Certificates.Find('FindByThumbprint', $thumbprint, $false) | Select-Object -First 1
} finally {
    $store.Close()
}
if (!$cert.HasPrivateKey) { throw 'The signing key is unavailable.' }
if (!$TestBuild -and $cert.Subject -eq $cert.Issuer) { throw 'Use a production publisher certificate for release signing.' }
$tool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source
if (!$tool) {
    $kits = Join-Path ([Environment]::GetEnvironmentVariable('ProgramFiles(x86)')) 'Windows Kits\10\bin'
    $tool = Get-ChildItem "$kits\10.*\x64\signtool.exe" |
        Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (!$tool) { throw 'Install the Windows SDK signing tools.' }
$options = @('sign', '/fd', 'SHA256', '/sha1', $thumbprint)
if (!$TestBuild) {
    if (!$env:VT_TIMESTAMP_URL) { throw 'Set VT_TIMESTAMP_URL to the publisher timestamp service.' }
    $options += @('/tr', $env:VT_TIMESTAMP_URL, '/td', 'SHA256')
}
& $tool @options $File
if ($LASTEXITCODE) { exit $LASTEXITCODE }
if (!$TestBuild) {
    & $tool verify /pa $File
    exit $LASTEXITCODE
}
