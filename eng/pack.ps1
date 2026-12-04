<#
.SYNOPSIS
    Build and pack both block packages: community-blocks (C#) and
    community-blocks-native (Rust).

.DESCRIPTION
    `signalcraft blocks pack` builds a library the way its language does,
    loads it in a child process, asks it what blocks it brings and writes
    blocks.json, the manifest's build and hash, and <id>-<version>.scpkg.
    It writes into the folder it packs, so this packs COPIES, in
    build/stage, and the checked-in folders stay as they are.

    The packages land in build/packages:
        community-blocks-<version>.scpkg          dotnet/  - Rds, Squelch
        community-blocks-native-<version>.scpkg   native/  - Notch

    Run eng/use-signalcraft.ps1 first; this uses the `signalcraft` program of
    the install it linked.

.PARAMETER Only
    dotnet or native, to pack one of the two.
#>
[CmdletBinding()]
param(
    [ValidateSet('dotnet', 'native')]
    [string[]]$Only = @('dotnet', 'native')
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$signalcraft = Join-Path $repoRoot '.sdk/install/signalcraft.cmd'
if (-not (Test-Path $signalcraft)) {
    throw 'no SignalCraft linked - run ./eng/use-signalcraft.ps1 -SignalCraft <install> first'
}

$stage = Join-Path $repoRoot 'build/stage'
$out = Join-Path $repoRoot 'build/packages'
New-Item -ItemType Directory -Force $out | Out-Null

# The staged folders sit at the depth the real ones do, so what they find by
# relative path is the same: ../README.md for the NuGet package, ../.sdk for
# the crate (a link back to the repository's), and Directory.Build.props and
# NuGet.config by walking up to the repository root.
if (Test-Path $stage) {
    $link = Join-Path $stage '.sdk'
    if (Test-Path $link) { (Get-Item $link).Delete() }
    Remove-Item -Recurse -Force $stage
}
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item (Join-Path $repoRoot 'README.md') $stage
Copy-Item (Join-Path $repoRoot 'LICENSE') $stage
New-Item -ItemType Junction -Path (Join-Path $stage '.sdk') -Target (Join-Path $repoRoot '.sdk') | Out-Null

foreach ($folder in $Only) {
    # A package this folder made before - at another version, say - goes, so
    # build/packages holds one of each and nothing stale is installed from it.
    $id = (Get-Content (Join-Path $repoRoot "$folder/signalcraft-library.json") -Raw | ConvertFrom-Json).id
    Get-ChildItem $out -Filter '*.scpkg' |
        Where-Object Name -match "^$([regex]::Escape($id))-\d" |
        Remove-Item -Force

    $from = Join-Path $repoRoot $folder
    $to = Join-Path $stage $folder
    # The source, without what a build leaves behind.
    robocopy $from $to /E /XD bin obj target /NFL /NDL /NJH /NJS /NP | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "copying $folder failed (robocopy $LASTEXITCODE)" }
    Copy-Item (Join-Path $repoRoot 'LICENSE') $to

    Write-Host "packing $folder" -ForegroundColor Cyan
    & $signalcraft blocks pack $to -o $out
    if ($LASTEXITCODE -ne 0) { throw "signalcraft blocks pack $folder failed ($LASTEXITCODE)" }
}

Get-ChildItem $out -Filter *.scpkg | ForEach-Object {
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Host ("{0}  {1}" -f $hash, $_.Name)
}
