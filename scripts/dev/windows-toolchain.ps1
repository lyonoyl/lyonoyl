<#
.SYNOPSIS
    Installs what building Lyonoyl Mail on Windows needs.

.DESCRIPTION
    Visual Studio's C++ build tools for the processor a build is for, Strawberry Perl, LLVM for arm64,
    Rust through rustup with the toolchain rust-toolchain.toml pins, and Node.js. Each is asked for
    first and left alone when it is there. What is missing is installed and then asked for again, so a
    run that ends in "Ready" has been checked rather than assumed, and running it again changes nothing.

    Run it elevated, from the root of the tree:

        powershell -NoProfile -ExecutionPolicy Bypass -File scripts\dev\windows-toolchain.ps1

    A build is for this machine's processor unless -For names the other, as -For x64 does on arm64,
    whose Visual Studio has a compiler for x64 too: then it is that processor's tools, and Rust's
    library for it, that are installed.

    A terminal opened before it ran keeps the PATH it had, so the build is run from a new one. The
    build asks the same questions before it starts, through scripts\checks\machine.mjs.

    What it downloads comes from where each project publishes it: winget's catalog for Perl, LLVM and
    Node.js, Microsoft for the Build Tools installer, whose signature is checked, and rust-lang.org
    for rustup, whose digest is checked against the one published beside it.

    This file stays ASCII. Windows PowerShell 5.1 reads a file without a byte order mark as ANSI, and
    scripts/checks/layering.sh fails if a byte above 0x7F appears here.
#>
[CmdletBinding()]
param(
    [ValidateSet('arm64', 'x64')]
    [string] $For
)

$ErrorActionPreference = 'Stop'
# Invoke-WebRequest draws a progress bar that makes a large download many times slower.
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

function Write-Step { param([string] $Text) Write-Host ""; Write-Host "== $Text" -ForegroundColor Cyan }
function Write-Ok { param([string] $Text) Write-Host "   ok: $Text" -ForegroundColor Green }
function Stop-Here { param([string] $Text) Write-Host "   FAILED: $Text" -ForegroundColor Red; exit 2 }

# A native program writing to the error stream is not failing, and with 'Stop' PowerShell would take
# its first line for an error: the exit code is what says, so the preference is eased around it.
function Invoke-Native {
    param([string] $File, [string[]] $Arguments)
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    & $File @Arguments | Out-Host
    $code = $LASTEXITCODE
    $ErrorActionPreference = $previous
    return $code
}

function Test-Command { param([string] $Name) return [bool](Get-Command $Name -ErrorAction SilentlyContinue) }

# The PATH a new terminal would get, read again after an installer changed it.
function Update-Path {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
}

function Add-ToPath {
    param([string] $Directory)
    $machine = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    if (($machine -split ';') -notcontains $Directory) {
        [Environment]::SetEnvironmentVariable('Path', $machine.TrimEnd(';') + ';' + $Directory, 'Machine')
    }
    Update-Path
}

function Install-WithWinget {
    param([string] $Id, [string[]] $More = @())
    if (-not (Test-Command 'winget')) {
        Stop-Here "winget is not here to install ${Id}: install App Installer from the Microsoft Store, then run this again"
    }
    $arguments = @('install', '--id', $Id, '--exact', '--silent', '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity') + $More
    $code = Invoke-Native 'winget' $arguments
    Update-Path
    return $code
}

# The first version a program prints, three numbers.
function Get-Version {
    param([string] $Command, [string[]] $Arguments)
    if (-not (Test-Command $Command)) { return $null }
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $said = (& $Command @Arguments 2>&1 | Out-String)
    $ErrorActionPreference = $previous
    $found = [regex]::Match($said, '(\d+\.\d+\.\d+)')
    if ($found.Success) { return $found.Groups[1].Value }
    return $null
}

# --- Who is running this, on what ---------------------------------------------------------------

$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = New-Object Security.Principal.WindowsPrincipal($identity)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host "This has to run elevated: Start, right-click Terminal, Run as administrator." -ForegroundColor Red
    exit 1
}

# A program emulated on another processor is told that one; the second variable names the real one.
$native = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
switch ($native) {
    'ARM64' { $Processor = 'arm64'; $Triple = 'aarch64-pc-windows-msvc' }
    'AMD64' { $Processor = 'x64'; $Triple = 'x86_64-pc-windows-msvc' }
    default { Stop-Here "Lyonoyl Mail is built on Windows on arm64 or x64, and this is $native" }
}
# The processor the build is for, and the Visual Studio component and Rust target that build for it.
if (-not $For) { $For = $Processor }
switch ($For) {
    'arm64' { $Target = 'aarch64-pc-windows-msvc'; $Component = 'Microsoft.VisualStudio.Component.VC.Tools.ARM64' }
    'x64' { $Target = 'x86_64-pc-windows-msvc'; $Component = 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' }
}

$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if (-not (Test-Path (Join-Path $Root 'rust-toolchain.toml'))) { Stop-Here "this script is not in scripts\dev of the tree" }

$building = if ($For -eq $Processor) { $Processor } else { "$Processor, for a build for $For" }
Write-Host "What building Lyonoyl Mail needs, on Windows $((Get-CimInstance Win32_OperatingSystem).Version), $building"

# --- Visual Studio's C++ build tools --------------------------------------------------------------

Write-Step "Visual Studio's C++ build tools for $For"

$installer = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer'
$vswhere = Join-Path $installer 'vswhere.exe'

function Get-VisualStudio {
    if (-not (Test-Path $vswhere)) { return $null }
    $said = & $vswhere -latest -products * -requires $Component -property catalog_productDisplayVersion
    if ($said) { return ("$said").Trim() }
    return $null
}

$version = Get-VisualStudio
if ($version) {
    Write-Ok "Visual Studio $version, with its C++ tools for $For"
} else {
    $present = $null
    if (Test-Path $vswhere) { $present = & $vswhere -latest -products * -property installationPath }
    if ($present) {
        # Visual Studio is here without the tools for that processor, and its own installer adds them:
        # the component alone, which every edition of Visual Studio has, where a workload differs.
        $code = Invoke-Native (Join-Path $installer 'setup.exe') @('modify', '--installPath', "$present", '--add', $Component, '--quiet', '--norestart')
    } else {
        $bootstrapper = Join-Path $env:TEMP 'vs_BuildTools.exe'
        Invoke-WebRequest -UseBasicParsing -Uri 'https://aka.ms/vs/17/release/vs_BuildTools.exe' -OutFile $bootstrapper
        $signature = Get-AuthenticodeSignature $bootstrapper
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') {
            Remove-Item $bootstrapper -Force
            Stop-Here "the Build Tools installer that was downloaded is not signed by Microsoft"
        }
        $code = Invoke-Native $bootstrapper @('--add', 'Microsoft.VisualStudio.Workload.VCTools', '--add', $Component, '--includeRecommended', '--quiet', '--wait', '--norestart', '--nocache')
        Remove-Item $bootstrapper -Force
    }
    $version = Get-VisualStudio
    if (-not $version) { Stop-Here "Visual Studio's C++ tools for $For are still not there after installing them, exit code $code" }
    Write-Ok "Visual Studio $version, with its C++ tools for $For"
    # 3010 is the installer's success that asks for a restart.
    if ($code -eq 3010) { Write-Host "   Windows asks for a restart to finish it." }
}

# --- Perl -----------------------------------------------------------------------------------------

Write-Step "Perl, which builds the OpenSSL the databases are encrypted with"

$strawberry = 'C:\Strawberry\perl\bin'
if (-not (Get-Version 'perl' @('-v')) -and (Test-Path (Join-Path $strawberry 'perl.exe'))) { Add-ToPath $strawberry }
if (-not (Get-Version 'perl' @('-v'))) {
    $code = Install-WithWinget 'StrawberryPerl.StrawberryPerl'
    if (-not (Get-Version 'perl' @('-v')) -and (Test-Path (Join-Path $strawberry 'perl.exe'))) { Add-ToPath $strawberry }
}
$version = Get-Version 'perl' @('-v')
if (-not $version) { Stop-Here "Perl is still not there after installing it, exit code $code" }
Write-Ok "Perl $version"

# --- LLVM -----------------------------------------------------------------------------------------

if ($For -eq 'arm64') {
    Write-Step "LLVM, whose clang compiles the code that encrypts connections on arm64"

    $places = @('C:\LLVM\bin', (Join-Path $env:ProgramFiles 'LLVM\bin'))
    foreach ($place in $places) {
        if (-not (Get-Version 'clang' @('--version')) -and (Test-Path (Join-Path $place 'clang.exe'))) { Add-ToPath $place }
    }
    if (-not (Get-Version 'clang' @('--version'))) {
        $code = Install-WithWinget 'LLVM.LLVM' @('--architecture', 'arm64')
        # The LLVM installer, run silently, leaves PATH alone.
        foreach ($place in $places) {
            if (-not (Get-Version 'clang' @('--version')) -and (Test-Path (Join-Path $place 'clang.exe'))) { Add-ToPath $place }
        }
    }
    $version = Get-Version 'clang' @('--version')
    if (-not $version) { Stop-Here "LLVM is still not there after installing it, exit code $code" }
    Write-Ok "LLVM $version"
}

# --- Rust -----------------------------------------------------------------------------------------

Write-Step "Rust, through rustup"

# Asked for its version inside the tree, rustup installs the toolchain rust-toolchain.toml pins out of
# sight, behind the question: it is told not to, and the toolchain is installed below, where it shows.
$env:RUSTUP_AUTO_INSTALL = '0'

$cargoBin = Join-Path $env:USERPROFILE '.cargo\bin'
if (-not (Test-Command 'rustup') -and (Test-Path (Join-Path $cargoBin 'rustup.exe'))) { $env:Path = "$env:Path;$cargoBin" }
if (-not (Test-Command 'rustup')) {
    $init = Join-Path $env:TEMP 'rustup-init.exe'
    $address = "https://static.rust-lang.org/rustup/dist/$Triple/rustup-init.exe"
    $sum = "$init.sha256"
    Invoke-WebRequest -UseBasicParsing -Uri $address -OutFile $init
    Invoke-WebRequest -UseBasicParsing -Uri "$address.sha256" -OutFile $sum
    $published = (Get-Content $sum -Raw).Trim().Split(' ')[0].ToLower()
    $digest = (Get-FileHash -Algorithm SHA256 $init).Hash.ToLower()
    Remove-Item $sum -Force
    if ($digest -ne $published) {
        Remove-Item $init -Force
        Stop-Here "rustup-init.exe does not match the digest rust-lang.org publishes for it"
    }
    # No toolchain of its own: the one the tree pins is installed below, and nothing else.
    $code = Invoke-Native $init @('-y', '--profile', 'minimal', '--default-toolchain', 'none')
    Remove-Item $init -Force
    Update-Path
    if (-not (Test-Command 'rustup') -and (Test-Path (Join-Path $cargoBin 'rustup.exe'))) { $env:Path = "$env:Path;$cargoBin" }
    if (-not (Test-Command 'rustup')) { Stop-Here "rustup is still not there after installing it, exit code $code" }
}
Write-Ok "rustup $(Get-Version 'rustup' @('--version'))"

$toml = Get-Content (Join-Path $Root 'rust-toolchain.toml') -Raw
$channel = [regex]::Match($toml, '(?m)^channel\s*=\s*"([^"]+)"').Groups[1].Value
$listed = [regex]::Match($toml, '(?m)^components\s*=\s*\[([^\]]*)\]').Groups[1].Value
$components = @([regex]::Matches($listed, '"([^"]+)"') | ForEach-Object { $_.Groups[1].Value })
if (-not $channel) { Stop-Here "rust-toolchain.toml names no channel" }

function Test-Toolchain {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $toolchains = (& rustup toolchain list 2>&1 | Out-String)
    $ErrorActionPreference = $previous
    return $toolchains -match "(?m)^$([regex]::Escape($channel))(-|\s|$)"
}

# The components the tree names that this toolchain has not got.
function Get-Missing {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $installed = (& rustup component list --installed --toolchain $channel 2>&1 | Out-String)
    $ErrorActionPreference = $previous
    return @($components | Where-Object { $installed -notmatch "(?m)^$([regex]::Escape($_))(-|\s|$)" })
}

if (-not (Test-Toolchain)) {
    $arguments = @('toolchain', 'install', $channel, '--profile', 'minimal')
    if ($components.Count -gt 0) { $arguments += @('--component', ($components -join ',')) }
    $code = Invoke-Native 'rustup' $arguments
    if (-not (Test-Toolchain)) { Stop-Here "Rust $channel is still not there after installing it, exit code $code" }
}
$missing = Get-Missing
if ($missing.Count -gt 0) {
    $code = Invoke-Native 'rustup' (@('component', 'add', '--toolchain', $channel) + $missing)
    $missing = Get-Missing
    if ($missing.Count -gt 0) { Stop-Here "Rust $channel still has no $($missing -join ', ') after adding them, exit code $code" }
}
Write-Ok "Rust $channel, which rust-toolchain.toml pins, with $($components -join ', ')"

# A build for the other processor links Rust's standard library for that processor's target.
function Test-Target {
    $previous = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    $targets = (& rustup target list --installed --toolchain $channel 2>&1 | Out-String)
    $ErrorActionPreference = $previous
    return $targets -match "(?m)^$([regex]::Escape($Target))\s*$"
}

if ($Target -ne $Triple) {
    if (-not (Test-Target)) {
        $code = Invoke-Native 'rustup' @('target', 'add', '--toolchain', $channel, $Target)
        if (-not (Test-Target)) { Stop-Here "Rust $channel still has no library for $Target after adding it, exit code $code" }
    }
    Write-Ok "Rust's library for $Target, for a build for $For"
}

# --- Node.js ----------------------------------------------------------------------------------------

Write-Step "Node.js"

if (-not (Get-Version 'node' @('--version'))) {
    $code = Install-WithWinget 'OpenJS.NodeJS.LTS'
}
$version = Get-Version 'node' @('--version')
if (-not $version) { Stop-Here "Node.js is still not there after installing it, exit code $code" }
# What Vite and Vitest accept: 20.19 and newer, 22.12 and newer, or 24 and newer.
$major, $minor = $version.Split('.')[0..1] | ForEach-Object { [int] $_ }
if (-not (($major -eq 20 -and $minor -ge 19) -or ($major -eq 22 -and $minor -ge 12) -or $major -ge 24)) {
    Stop-Here "Node.js $version is older than a build takes, 20.19, 22.12, or 24 and newer: winget upgrade --id OpenJS.NodeJS.LTS"
}
Write-Ok "Node.js $version"

# PowerShell refuses npm's own PowerShell launcher under the policy Windows starts with, and the
# policy this run was started under says nothing of the next terminal's: npm.cmd, which Node.js
# installs beside it, runs in either shell under any policy.
Write-Host ""
Write-Host "Ready. Open a new terminal, which has the PATH this set, and from the root of the tree:" -ForegroundColor Green
Write-Host "    npm.cmd ci"
if ($For -eq $Processor) { Write-Host "    npm.cmd run app:release" } else { Write-Host "    npm.cmd run app:release:windows:$For" }
