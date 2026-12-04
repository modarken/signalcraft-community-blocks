<#
.SYNOPSIS
    Point this repository at the SignalCraft it builds against.

.DESCRIPTION
    Both packages here build against a SignalCraft that is not published
    anywhere, so they take it from an install on this machine:

    - the C# package references the SignalCraft.Core NuGet package. Every
      SignalCraft install carries it in nuget/; this script copies it into
      artifacts/nuget, which NuGet.config lists as the only source of
      SignalCraft.*.
    - the Rust package depends on the `signalcraft` crate. Every install carries
      its source in sdk/bin/rust/src/rust/signalcraft; native/Cargo.toml names
      it by a path into `.sdk/`, and this script makes `.sdk/rust` a link to
      it. `.sdk/install` links the install itself, whose `signalcraft` program
      eng/pack.ps1 and the example run.

    `.sdk/` and the feed's contents are gitignored, so nothing checked in names
    a folder on anybody's machine. Run this once per checkout, and again to
    move to another SignalCraft.

    The version is pinned, exactly, in Directory.Build.props
    (SignalCraftVersion), and this refuses an install of another version: a
    library published to strangers that floated with whatever SignalCraft was
    on the author's machine is not something anybody could depend on.

.PARAMETER SignalCraft
    An extracted SignalCraft zip, or an installed SignalCraft: the folder that
    holds signalcraft.cmd, nuget/ and sdk/.

.EXAMPLE
    ./eng/use-signalcraft.ps1 -SignalCraft D:/tools/signalcraft-0.7.46-win-x64
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)]
    [string]$SignalCraft
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$install = (Resolve-Path $SignalCraft).Path
# Given a link (.sdk/install itself, say), take what it points at: the links
# are remade below, and a path through one would go with it.
$item = Get-Item -LiteralPath $install
if ($item.LinkTarget) { $install = $item.ResolveLinkTarget($true).FullName }

$props = [xml](Get-Content (Join-Path $repoRoot 'Directory.Build.props') -Raw)
$version = ($props.Project.PropertyGroup.SignalCraftVersion | Where-Object { $_ }) | Select-Object -First 1
if (-not $version) { throw 'Directory.Build.props names no SignalCraftVersion' }

# The C# half: SignalCraft's packages, into the local feed. The blocks need
# only SignalCraft.Core; the example's generated program needs the rest
# (Engine, Blocks, Scripting, Utility.Display), and finds them through the
# same NuGet.config, so all of this version are copied.
$packages = Get-ChildItem (Join-Path $install 'nuget') -Filter "SignalCraft.*.$version.nupkg" -ErrorAction SilentlyContinue
if (-not ($packages | Where-Object Name -eq "SignalCraft.Core.$version.nupkg")) {
    $there = (Get-ChildItem (Join-Path $install 'nuget') -Filter 'SignalCraft.Core.*.nupkg' -ErrorAction SilentlyContinue).Name -join ', '
    throw "SignalCraft.Core.$version.nupkg is not in $install/nuget (it has: $there). This repository is pinned to SignalCraft $version in Directory.Build.props; use that install, or move the pin."
}
$feed = Join-Path $repoRoot 'artifacts/nuget'
New-Item -ItemType Directory -Force $feed | Out-Null
foreach ($p in $packages) {
    Copy-Item $p.FullName (Join-Path $feed $p.Name) -Force
    Write-Host "copied $($p.Name) into artifacts/nuget" -ForegroundColor Green
}

# The Rust half: the engine crate's source, linked.
$workspace = Join-Path $install 'sdk/bin/rust/src/rust'
if (-not (Test-Path (Join-Path $workspace 'signalcraft/Cargo.toml'))) {
    throw "no signalcraft crate under $install - expected sdk/bin/rust/src/rust/signalcraft/Cargo.toml"
}
$crateVersion = (Get-Content (Join-Path $workspace 'signalcraft/version.txt') -ErrorAction SilentlyContinue) -split '\s+' | Select-Object -First 1
if ($crateVersion -and $crateVersion -ne $version) {
    throw "the signalcraft crate in $install is $crateVersion, but this repository is pinned to $version"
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
New-Item -ItemType Junction -Path (Join-Path $sdk 'rust') -Target $workspace | Out-Null
New-Item -ItemType Junction -Path (Join-Path $sdk 'install') -Target $install | Out-Null
Write-Host "linked .sdk to SignalCraft $version" -ForegroundColor Green
Write-Host "  at $install"
