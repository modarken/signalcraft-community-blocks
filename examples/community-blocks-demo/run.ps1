<#
.SYNOPSIS
    The demo, end to end: install both packages, validate the design, compile
    it to a C# program, run it, and check what came out.

.DESCRIPTION
    Each step a person would take, printed as it runs:

    1. make-mpx writes build/mpx.f32: an FM multiplex carrying a test station.
    2. `signalcraft blocks install` puts the two packages eng/pack.ps1 made
       into build/libraries - a scratch libraries folder, through
       SIGNALCRAFT_LIBRARIES, never your own.
    3. `signalcraft validate` builds every block of the design, the packages'
       included.
    4. `signalcraft build --emit csharp` writes the program, which carries both
       packages in its packages/ folder; dotnet builds it, and it runs for
       -Seconds, headless, printing each block's rate.
    5. listen runs the same generated class and prints what the RDS block
       decoded.
    6. build/audio.f32 is measured: the 60 Hz hum the notch removed against
       the 1 kHz tone it left.
    7. `signalcraft build --emit rust` writes the same design as a Cargo
       program over the prebuilt engine library - both packages carried in its
       packages/ folder and loaded, the C# one through the .NET host and Notch
       as a plug-in - which cargo builds and which runs and is measured the
       same way.

    Run ../../eng/use-signalcraft.ps1 and ../../eng/pack.ps1 first.

.PARAMETER Seconds
    How long each program runs. Default 8.
#>
[CmdletBinding()]
param(
    [double]$Seconds = 8
)

$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $here '../..')).Path
$signalcraft = Join-Path $repoRoot '.sdk/install/signalcraft.cmd'
$packages = Join-Path $repoRoot 'build/packages'
if (-not (Test-Path $signalcraft)) { throw 'no SignalCraft linked - run eng/use-signalcraft.ps1 first' }

function Step([string]$what) { Write-Host "`n$what" -ForegroundColor Cyan }
function Check([string]$what) { if ($LASTEXITCODE -ne 0) { throw "$what failed ($LASTEXITCODE)" } }

# Goertzel over the last second of build/audio.f32: the amplitude at 60 Hz
# (0.5 going in) and at 1 kHz (0.2 going in).
function Measure-Audio {
    $bytes = [IO.File]::ReadAllBytes((Join-Path $here 'build/audio.f32'))
    $n = 48000
    $count = $bytes.Length / 4
    if ($count -lt $n) { throw "build/audio.f32 holds $count samples, less than a second" }
    $x = [float[]]::new($n)
    [Buffer]::BlockCopy($bytes, ($count - $n) * 4, $x, 0, $n * 4)
    foreach ($hz in 60, 1000) {
        $w = 2 * [Math]::PI * $hz / 48000
        $c = 2 * [Math]::Cos($w)
        $s1 = 0.0; $s2 = 0.0
        foreach ($v in $x) { $s0 = $v + $c * $s1 - $s2; $s2 = $s1; $s1 = $s0 }
        $amp = [Math]::Sqrt($s1 * $s1 + $s2 * $s2 - $c * $s1 * $s2) * 2 / $n
        Write-Host ("  {0,5} Hz: amplitude {1:F6}" -f $hz, $amp)
    }
}

$env:SIGNALCRAFT_LIBRARIES = Join-Path $here 'build/libraries'
Push-Location $here
try {
    Step '1. the multiplex'
    dotnet run --project make-mpx -c Release -- build/mpx.f32 10
    Check 'make-mpx'

    Step "2. install the packages into $env:SIGNALCRAFT_LIBRARIES"
    if (Test-Path $env:SIGNALCRAFT_LIBRARIES) { Remove-Item -Recurse -Force $env:SIGNALCRAFT_LIBRARIES }
    foreach ($id in 'community-blocks', 'community-blocks-native') {
        $scpkg = Get-ChildItem $packages -Filter '*.scpkg' |
            Where-Object Name -match "^$([regex]::Escape($id))-\d" | Select-Object -First 1
        if (-not $scpkg) { throw "no $id package in build/packages - run eng/pack.ps1" }
        & $signalcraft blocks install $scpkg.FullName --yes
        Check "installing $($scpkg.Name)"
    }
    & $signalcraft blocks list

    Step '3. validate'
    & $signalcraft validate community-blocks-demo.scg.json
    Check 'validate'

    Step '4. the generated C# program'
    & $signalcraft build community-blocks-demo.scg.json --emit csharp -o build/csharp --refresh
    Check 'build --emit csharp'
    dotnet build build/csharp -c Release --nologo -v quiet -nodeReuse:false
    Check 'dotnet build'
    Remove-Item build/audio.f32, build/symbols.f32 -ErrorAction SilentlyContinue
    $program = Get-ChildItem build/csharp/bin/Release -Recurse -Filter 'community-blocks-demo.exe' | Select-Object -First 1
    & $program.FullName $Seconds --headless --meters
    Check 'the program'

    Step '5. what the RDS block decoded'
    dotnet build listen -c Release --nologo -v quiet -nodeReuse:false
    Check 'dotnet build listen'
    $listen = Get-ChildItem listen/bin/Release -Recurse -Filter 'listen.exe' | Select-Object -First 1
    & $listen.FullName $Seconds
    Check 'listen'

    Step '6. the hum the notch removed, in the C# program''s output'
    Measure-Audio

    Step '7. the same design as a Rust program'
    & $signalcraft build community-blocks-demo.scg.json --emit rust -o build/rust --refresh
    Check 'build --emit rust'
    $env:CARGO_TARGET_DIR = Join-Path $here 'build/rust-target'
    cargo build --release --manifest-path build/rust/Cargo.toml
    Check 'cargo build'
    Remove-Item build/audio.f32, build/symbols.f32 -ErrorAction SilentlyContinue
    & (Join-Path $env:CARGO_TARGET_DIR "release/community-blocks-demo$(if ($IsWindows) { '.exe' })") --seconds $Seconds --headless --meters
    Check 'the Rust program'
    Measure-Audio}
finally {
    Pop-Location
}
