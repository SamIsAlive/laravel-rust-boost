#Requires -Version 5.1
param(
    [switch]$SkipDaemon,
    [int]$PollSecs = 1800
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$DataDir = if ($env:LARAVEL_RUST_BOOST_DATA_DIR) {
    $env:LARAVEL_RUST_BOOST_DATA_DIR
} else {
    Join-Path $env:LOCALAPPDATA "laravel-rust-boost"
}
$BinDir = Join-Path $DataDir "bin"
$ExeDest = Join-Path $BinDir "laravel-rust-boost.exe"

Write-Host "[install] Building laravel-rust-boost (release) for Windows..."
cargo build --release --manifest-path (Join-Path $RepoRoot "Cargo.toml")

New-Item -ItemType Directory -Force -Path $BinDir, $DataDir | Out-Null

Write-Host "[install] Installing binary and guidelines..."
Copy-Item -Force (Join-Path $RepoRoot "target\release\laravel-rust-boost.exe") $ExeDest

$GuidelinesDest = Join-Path $DataDir "guidelines"
if (Test-Path $GuidelinesDest) {
    Remove-Item -Recurse -Force $GuidelinesDest
}
Copy-Item -Recurse -Force (Join-Path $RepoRoot "guidelines") $GuidelinesDest

# Install companion skill into detected client homes without creating unused folders.
foreach ($ClientHome in @((Join-Path $env:USERPROFILE ".codex"), (Join-Path $env:USERPROFILE ".claude"))) {
    if (Test-Path $ClientHome) {
        $SkillDir = Join-Path $ClientHome "skills\laravel-rust-boost"
        New-Item -ItemType Directory -Force -Path $SkillDir | Out-Null
        Copy-Item -Force (Join-Path $RepoRoot "skills\laravel-rust-boost\SKILL.md") (Join-Path $SkillDir "SKILL.md")
    }
}

# Ensure BinDir is on the User PATH.
$UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (-not ($UserPath -split ";" | Where-Object { $_ -eq $BinDir })) {
    $NewPath = if ([string]::IsNullOrWhiteSpace($UserPath)) { $BinDir } else { "$UserPath;$BinDir" }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    $env:Path = "$env:Path;$BinDir"
    Write-Host "[install] Added $BinDir to User PATH."
}

Write-Host "[install] Running initial sync + FTS5 index build..."
& $ExeDest sync

if (-not $SkipDaemon) {
    $TaskName = "LaravelRustBoostDaemon"
    Write-Host "[install] Registering background Windows Scheduled Task '$TaskName'..."
    $Action = New-ScheduledTaskAction -Execute $ExeDest -Argument "daemon --poll-secs $PollSecs"
    $Trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
    $Settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -ExecutionTimeLimit (New-TimeSpan -Seconds 0) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
    Register-ScheduledTask -TaskName $TaskName -Action $Action -Trigger $Trigger -Settings $Settings -Description "Continuous upstream docs & skills sync daemon for Laravel Rust Boost MCP" -Force | Out-Null
    Start-ScheduledTask -TaskName $TaskName
    Write-Host "[install] Scheduled Task '$TaskName' started."
}

& $ExeDest doctor
