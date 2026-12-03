# Install motion (CodeOps HQ Motion Kit) on Windows.
#
#   irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1 | iex
#
# With options:
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1))) -Version v0.1.0
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/CodeOpsHQ/motion-kit/main/install.ps1))) -Uninstall
#
# Options (or environment variables): -Version / MOTION_VERSION (default: latest release),
# -Dir / MOTION_INSTALL_DIR (default: %LOCALAPPDATA%\Programs\motion), -Uninstall,
# -NoPath (don't change PATH), -NoCompletions / MOTION_NO_COMPLETIONS=1 (no tab completion).
# MOTION_BASE_URL replaces the download location (URL or folder; tests).
#
# Installs for the current user only (no administrator rights needed) and adds the folder to the
# user PATH. The download is verified against the release's SHA256SUMS first. Tab completion: a
# motion-completions.ps1 next to motion.exe, loaded by one marked line in your PowerShell profile.

param(
    [string]$Version = $env:MOTION_VERSION,
    [string]$Dir = $env:MOTION_INSTALL_DIR,
    [switch]$Uninstall,
    [switch]$NoPath,
    [switch]$NoCompletions
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'   # Invoke-WebRequest is much faster without the progress bar
$Repo = 'CodeOpsHQ/motion-kit'

function Fail([string]$msg) {
    Write-Host "error: $msg" -ForegroundColor Red
    throw $msg
}

if (-not $Dir) { $Dir = Join-Path $env:LOCALAPPDATA 'Programs\motion' }

function Get-Target {
    # PROCESSOR_ARCHITEW6432 is set when a 32-bit PowerShell runs on 64-bit Windows
    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    if ($env:MOTION_TEST_ARCH) { $arch = $env:MOTION_TEST_ARCH }
    switch ($arch) {
        'AMD64' { return 'x86_64-pc-windows-gnu' }
        'ARM64' { return 'aarch64-pc-windows-gnullvm' }
        default { Fail "no prebuilt motion for CPU '$arch'. Build it from source: https://github.com/$Repo/blob/main/docs/building.md" }
    }
}

function Get-LatestVersion {
    # the API is the most reliable way from PowerShell; unauthenticated limit is 60 calls/hour
    try {
        $rel = Invoke-RestMethod -UseBasicParsing -Headers @{ 'User-Agent' = 'motion-installer' } "https://api.github.com/repos/$Repo/releases/latest"
        return $rel.tag_name
    } catch {
        Fail "could not find the latest release ($($_.Exception.Message)); pass -Version"
    }
}

function Get-File([string]$src, [string]$dest) {
    if ($src -match '^https?://') {
        try { Invoke-WebRequest -UseBasicParsing -Uri $src -OutFile $dest }
        catch { Fail "download failed: $src ($($_.Exception.Message))" }
    } else {
        $p = $src -replace '^file://', ''
        if (-not (Test-Path $p)) { Fail "not found: $src" }
        Copy-Item $p $dest
    }
}

$CompletionMark = '# motion completions'
function Get-ProfilePath { $PROFILE.CurrentUserAllHosts }

function Install-Completions([string]$exe) {
    if ($NoCompletions -or ($env:MOTION_NO_COMPLETIONS -and $env:MOTION_NO_COMPLETIONS -ne '0')) { return }
    try {
        $script = Join-Path $Dir 'motion-completions.ps1'
        # releases before v0.2.1 have no `completions` command: then there is nothing to install
        $text = & $exe completions powershell 2>$null
        if ($LASTEXITCODE -ne 0 -or -not $text) { return }
        Set-Content -Path $script -Value $text -Encoding UTF8
        $profilePath = Get-ProfilePath
        $line = ". `"$script`"  $CompletionMark"
        $existing = if (Test-Path $profilePath) { @(Get-Content $profilePath) } else { @() }
        if (-not ($existing | Where-Object { $_ -like "*$CompletionMark" })) {
            New-Item -ItemType Directory -Force -Path (Split-Path $profilePath) | Out-Null
            Add-Content -Path $profilePath -Value $line
        }
        Write-Host "tab completion: added to $profilePath (open a new terminal to use it)"
    } catch {
        Write-Host "warning: could not set up tab completion ($($_.Exception.Message))" -ForegroundColor Yellow
    }
}

function Uninstall-Completions {
    $profilePath = Get-ProfilePath
    if (Test-Path $profilePath) {
        $lines = @(Get-Content $profilePath)
        $kept = @($lines | Where-Object { $_ -notlike "*$CompletionMark" })
        if ($kept.Count -ne $lines.Count) {
            Set-Content -Path $profilePath -Value $kept
            Write-Host "removed tab completion from $profilePath"
        }
    }
}

function Get-UserPath { [Environment]::GetEnvironmentVariable('Path', 'User') }
function Set-UserPath([string]$value) { [Environment]::SetEnvironmentVariable('Path', $value, 'User') }

function Install-Motion {
    $target = Get-Target
    $ver = $Version
    if (-not $ver) { $ver = Get-LatestVersion }
    if (-not $ver.StartsWith('v')) { $ver = "v$ver" }
    $name = "motion-$ver-$target"
    $base = if ($env:MOTION_BASE_URL) { $env:MOTION_BASE_URL.TrimEnd('/', '\') } else { "https://github.com/$Repo/releases/download/$ver" }
    $sep = if ($base -match '^https?://') { '/' } else { [IO.Path]::DirectorySeparatorChar }

    Write-Host "installing motion $ver ($target)"
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ("motion-install-" + [Guid]::NewGuid())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        $zip = Join-Path $tmp "$name.zip"
        $sums = Join-Path $tmp 'SHA256SUMS'
        Get-File "$base$sep$name.zip" $zip
        Get-File "${base}${sep}SHA256SUMS" $sums

        $want = $null
        foreach ($line in Get-Content $sums) {
            $parts = $line -split '\s+', 2
            if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -eq "$name.zip") { $want = $parts[0].ToLower() }
        }
        if (-not $want) { Fail "$name.zip is not listed in SHA256SUMS" }
        $got = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLower()
        if ($got -ne $want) { Fail "checksum mismatch for $name.zip (expected $want, got $got); not installing" }
        Write-Host 'checksum ok'

        Expand-Archive -Path $zip -DestinationPath $tmp -Force
        $exe = Join-Path $tmp "$name\motion.exe"
        if (-not (Test-Path $exe)) { Fail "archive does not contain $name\motion.exe" }

        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        # copy the whole folder (licenses + README next to the exe)
        Get-ChildItem (Join-Path $tmp $name) | Copy-Item -Destination $Dir -Force
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }

    $installed = Join-Path $Dir 'motion.exe'
    Write-Host "installed: $installed"
    & $installed --version
    if ($LASTEXITCODE -ne 0) { Fail 'the installed motion.exe does not run on this system' }
    Install-Completions $installed

    if (-not $NoPath) {
        $userPath = Get-UserPath
        $entries = @($userPath -split ';' | Where-Object { $_ })
        if ($entries -notcontains $Dir) {
            Set-UserPath (($entries + $Dir) -join ';')
            Write-Host "added $Dir to your user PATH (open a new terminal to use 'motion')"
        }
        if (($env:Path -split ';') -notcontains $Dir) { $env:Path = "$env:Path;$Dir" }
    }
}

function Uninstall-Motion {
    $exe = Join-Path $Dir 'motion.exe'
    if (-not (Test-Path $exe)) { Fail "motion is not installed in $Dir" }
    $v = & $exe --version 2>$null
    if (-not ("$v" -like 'motion *')) { Fail "$exe does not look like CodeOps motion; not removing it" }
    Remove-Item -Recurse -Force $Dir
    Write-Host "removed $Dir"
    Uninstall-Completions
    $userPath = Get-UserPath
    if ($userPath) {
        $entries = @($userPath -split ';' | Where-Object { $_ -and $_ -ne $Dir })
        if ($entries.Count -ne @($userPath -split ';' | Where-Object { $_ }).Count) {
            Set-UserPath ($entries -join ';')
            Write-Host "removed $Dir from your user PATH"
        }
    }
}

if ($Uninstall) { Uninstall-Motion } else { Install-Motion }
