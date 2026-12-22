[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('status','prepare','check','rust','web','setup')][string]$Task)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    $start = [DateTimeOffset]::UtcNow
    $stamp = $start.ToString('yyyyMMdd-HHmmss-fff')
    $dir = Join-Path $root 'target\qa-logs'
    $null = New-Item -Path $dir -ItemType Directory -Force
    $log = Join-Path $dir "$stamp-$Task.log"
    $history = Join-Path $root 'docs\console.md'
    $rev = git rev-parse --short=12 HEAD
    if ($LASTEXITCODE) { throw 'Expected a Git checkout.' }
    if (git status --porcelain -- . ':(exclude)docs/console.md') { $rev += '+local' }
    $commands = @{
        status = @('git','status','--short','--branch')
        prepare = @('powershell.exe','-NoProfile','-ExecutionPolicy','RemoteSigned','-File','scripts\prepare-vad.ps1')
        check = @('cargo','check','--workspace','--locked')
        rust = @('cargo','test','--workspace','--locked','--no-fail-fast')
        web = @('npm.cmd','test')
        setup = @('cmd.exe','/d','/c','scripts\build-setup.cmd')
    }
    $command = $commands[$Task]
    $program = $command[0]
    $arguments = $command[1..($command.Count-1)]
    $result = 1
    try {
        $null = Get-Command $program -ErrorAction Stop
        $ErrorActionPreference = 'Continue'
        & $program @arguments 2>&1 | Tee-Object -FilePath $log
        $result = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = 'Stop'
        $seconds = [int]([DateTimeOffset]::UtcNow - $start).TotalSeconds
        $line = "| $($start.ToString('u')) | $rev | $($command -join ' ') | $result | $seconds |"
        [IO.File]::AppendAllText($history, $line + [Environment]::NewLine, [Text.UTF8Encoding]::new($false))
        Write-Host "Exit $result | $log"
    }
    if ($result -ne 0) { throw "QA task $Task failed with exit code $result." }
} finally {
    Pop-Location
}
