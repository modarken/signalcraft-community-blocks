<#
.SYNOPSIS
    Point this repository at the SignalCraft it builds against.

.DESCRIPTION
    Both packages here build against SignalCraft as it is installed on this
    machine, and take what they need from that install:

    - the C# package references the SignalCraft.Core NuGet package. Every
      SignalCraft carries its NuGet packages; this script copies them into
      artifacts/nuget, which NuGet.config lists as the only source of
      SignalCraft.*.
    - the Rust package depends on the `signalcraft` crate, whose source every
      SignalCraft carries. native/Cargo.toml names it by a path into `.sdk/`,
      and this script makes `.sdk/rust` a link to it. `.sdk/install` links the
      folder holding the `signalcraft` program, which eng/pack.ps1 and the
      example run.

    Two shapes of SignalCraft are understood:

    - INSTALLED (docs/INSTALL.md): the application in one root
      (%LOCALAPPDATA%\Programs\SignalCraft, ~/.local/share/signalcraft/app)
      and the SDK in another (%LOCALAPPDATA%\SignalCraft\sdk,
      ~/.local/share/signalcraft/sdk), with nuget/ and
      native/bin/rust/src/rust/signalcraft. With no -SignalCraft this script
      uses the installed one: the `signalcraft` on PATH, or the default root.
    - EXTRACTED: a release zip unpacked anywhere, holding signalcraft.cmd,
      nuget/ and sdk/bin/rust/src/rust/signalcraft in one folder.

    `.sdk/` and the feed's contents are gitignored, so nothing checked in names
    a folder on anybody's machine. Run this once per checkout, and again to
    move to another SignalCraft.

    The version is pinned, exactly, in Directory.Build.props
    (SignalCraftVersion), and this refuses an install of another version: a
    library published to strangers that floated with whatever SignalCraft was
    on the author's machine is not something anybody could depend on.

.PARAMETER SignalCraft
    An extracted SignalCraft zip, or the application root of an installed
    SignalCraft. Omit it to use the installed SignalCraft.

.EXAMPLE
    ./eng/use-signalcraft.ps1
    ./eng/use-signalcraft.ps1 -SignalCraft D:/tools/signalcraft-0.8.16-win-x64
#>
[CmdletBinding()]
param(
    [string]$SignalCraft = ''
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$dataRoot = if ($IsWindows) { Join-Path $env:LOCALAPPDATA 'SignalCraft' } else { Join-Path $HOME '.local/share/signalcraft' }

if (-not $SignalCraft) {
    $onPath = Get-Command signalcraft -CommandType Application, ExternalScript -ErrorAction SilentlyContinue | Select-Object -First 1
    $SignalCraft = if ($onPath) { Split-Path $onPath.Source -Parent }
                   elseif ($IsWindows) { Join-Path $env:LOCALAPPDATA 'Programs/SignalCraft' }
                   else { Join-Path $HOME '.local/share/signalcraft/app' }
}
$install = (Resolve-Path $SignalCraft).Path
# Given a link (.sdk/install itself, say), take what it points at: the links
# are remade below, and a path through one would go with it.
$item = Get-Item -LiteralPath $install
if ($item.LinkTarget) { $install = $item.ResolveLinkTarget($true).FullName }

if (Test-Path (Join-Path $install 'sdk/bin/rust/src/rust/signalcraft/Cargo.toml')) {
    $nugetFrom = Join-Path $install 'nuget'
    $workspace = Join-Path $install 'sdk/bin/rust/src/rust'
    Write-Host "an extracted SignalCraft at $install"
} else {
    $sdkRoot = Join-Path $dataRoot 'sdk'
    $nugetFrom = Join-Path $sdkRoot 'nuget'
    $workspace = Join-Path $sdkRoot 'native/bin/rust/src/rust'
    Write-Host "an installed SignalCraft: the application at $install, the SDK at $sdkRoot"
}
$props = [xml](Get-Content (Join-Path $repoRoot 'Directory.Build.props') -Raw)
$version = ($props.Project.PropertyGroup.SignalCraftVersion | Where-Object { $_ }) | Select-Object -First 1
if (-not $version) { throw 'Directory.Build.props names no SignalCraftVersion' }

# The C# half: SignalCraft's packages, into the local feed. The blocks need
# only SignalCraft.Core; the example's generated program needs the rest
# (Engine, Blocks, Scripting, Utility.Display), and finds them through the
# same NuGet.config, so all of this version are copied.
$packages = Get-ChildItem $nugetFrom -Filter "SignalCraft.*.$version.nupkg" -ErrorAction SilentlyContinue
if (-not ($packages | Where-Object Name -eq "SignalCraft.Core.$version.nupkg")) {
    $there = (Get-ChildItem $nugetFrom -Filter 'SignalCraft.Core.*.nupkg' -ErrorAction SilentlyContinue).Name -join ', '
    throw "SignalCraft.Core.$version.nupkg is not in $nugetFrom (it has: $there). This repository is pinned to SignalCraft $version in Directory.Build.props; use that install, or move the pin."
}
$feed = Join-Path $repoRoot 'artifacts/nuget'
New-Item -ItemType Directory -Force $feed | Out-Null
foreach ($p in $packages) {
    Copy-Item $p.FullName (Join-Path $feed $p.Name) -Force
    Write-Host "copied $($p.Name) into artifacts/nuget" -ForegroundColor Green
}

# The Rust half: the engine crate's source, linked.
if (-not (Test-Path (Join-Path $workspace 'signalcraft/Cargo.toml'))) {
    throw "no signalcraft crate at $workspace/signalcraft"
}
$crateVersion = (Get-Content (Join-Path $workspace 'signalcraft/version.txt') -ErrorAction SilentlyContinue) -split '\s+' | Select-Object -First 1
if ($crateVersion -and $crateVersion -ne $version) {
    throw "the signalcraft crate at $workspace is $crateVersion, but this repository is pinned to $version"
}

$sdk = Join-Path $repoRoot '.sdk'
if (Test-Path $sdk) {
    # Junctions are removed as links; what they point at is left alone.
    Get-ChildItem $sdk | ForEach-Object { $_.Delete() }
} else {
    New-Item -ItemType Directory -Path $sdk | Out-Null
}
# The crate inherits its edition and lints from its workspace, so the link is
# to the workspace and Cargo finds it above the crate.
$link = if ($IsWindows) { 'Junction' } else { 'SymbolicLink' }
New-Item -ItemType $link -Path (Join-Path $sdk 'rust') -Target $workspace | Out-Null
New-Item -ItemType $link -Path (Join-Path $sdk 'install') -Target $install | Out-Null
Write-Host "linked .sdk to SignalCraft $version" -ForegroundColor Green
Write-Host "  at $install"
