# SignalCraft community blocks

A block library for [SignalCraft](https://github.com/modarken/signalcraft), and a
worked example of how to write one.

It ships **two C# blocks** (`Rds`, `Squelch`) and **one Rust block** (`Notch`),
as **two block packages built from this one repository** - one per language,
because a SignalCraft block package is one kind of library. If you are writing
your own library, copy this layout.

| Block | Package | Language | What it does |
|---|---|---|---|
| `Community.Rds` | `community-blocks` | C# | Decodes the RDS subcarrier out of an FM multiplex - station name, programme type, radio text |
| `Community.Squelch` | `community-blocks` | C# | Passes audio while it is loud enough, mutes it when it is not |
| `Notch` | `community-blocks-native` | Rust | Removes one frequency and leaves the rest |

**`Rds` is also the largest worked example here**, and the most honest one about
what a library is for. It is ~400 lines of hand-written DSP - mixer, matched
filter, AGC, timing recovery, carrier recovery, slicer - written before
SignalCraft had digital-demodulation blocks. The file says so at the top and
lists what each stage could become. A library is where that work can live and
be useful, instead of waiting for the core to grow.

This is **2.0.18**, built against **SignalCraft 0.8.21**, for the Rust SignalCraft
(block interface 1); 2.0.0, 2.0.1, 2.0.2, 2.0.3, 2.0.4, 2.0.5, 2.0.6, 2.0.7, 2.0.8,
2.0.9, 2.0.10, 2.0.11, 2.0.12, 2.0.13, 2.0.14, 2.0.16 and 2.0.17 are the same blocks built against
0.8.0, 0.8.1, 0.8.2, 0.8.3, 0.8.4, 0.8.5, 0.8.6, 0.8.11, 0.8.12, 0.8.13, 0.8.14,
0.8.15, 0.8.16, 0.8.17, 0.8.18, 0.8.19 and 0.8.20, and 2.0.15 is 2.0.14 built with C#
warnings as errors.
The last release for the C++ SignalCraft (0.7.45) is **1.1.4**, tag `v1.1.4`.

---

## Using it

### In a design: install the packages

Each package is a `.scpkg` attached to the GitHub release. Install the ones
whose blocks you use:

```powershell
signalcraft blocks install modarken/signalcraft-community-blocks@v2.0.18/community-blocks
signalcraft blocks install modarken/signalcraft-community-blocks@v2.0.18/community-blocks-native
```

The release carries both packages; the last part names the one you want.
Installing puts a package in your libraries folder
(`%LOCALAPPDATA%\SignalCraft\libraries\`, `~/.local/share/SignalCraft/libraries/`)
and never replaces one already there - `signalcraft blocks remove <id>` first.

The project file says what the design needs, and each block names its package
with `from`:

```jsonc
// my-radio.scproj
{ "imports": [
    { "name": "community-blocks",        "version": "2.0.18" },
    { "name": "community-blocks-native", "version": "2.0.18" } ] }
```

```jsonc
{ "id": "rds",   "type": "Community.Rds",     "from": "community-blocks",        "params": { "mpx_rate": 240000 } }
{ "id": "quiet", "type": "Community.Squelch", "from": "community-blocks",        "params": { "threshold": 0.02 } }
{ "id": "hum",   "type": "Notch",             "from": "community-blocks-native", "params": { "sample_rate": 48000, "frequency": 60 } }
```

The studio shows each package's blocks under its own name on the palette and
reads only its `blocks.json`; the code is loaded by the process that runs the
graph. A program a design compiles into carries the packages it uses in its own
`packages/` folder, so it runs on a machine with no libraries installed.

### In a C# program you write: NuGet

`SignalCraft.Community.Blocks` is the same C# assembly as a NuGet package, for a
program that references blocks the ordinary .NET way, and for a project's
imports as `{ "name": "SignalCraft.Community.Blocks", "kind": "nuget" }`.
`community-blocks` names it in its manifest's `also`, so SignalCraft can tell a
design that imports both routes that it has the same blocks twice (`SCG118`):
**use one route, not two.**

### In a Rust program you write: Cargo

`community-blocks-native` is an ordinary crate as well as a plug-in.
`community_blocks_native::create("Notch", &settings)` makes the block compiled
in, with nothing crossing a table, in a program you write against the
`signalcraft` crate. A Rust program a design compiles into does not: since
SignalCraft 0.8.17 it is a thin program over the prebuilt engine library, and
it carries the plug-in in its `packages/` folder and loads it, as a C# program
does. Cargo builds neither the block nor the engine for it.

---

## Layout

```
dotnet/                      the package community-blocks: Rds, Squelch
  signalcraft-library.json     its id and version, and its NuGet name
  SignalCraft.Community.Blocks.csproj
  Rds.cs, Squelch.cs
native/                      the package community-blocks-native: Notch
  signalcraft-library.json
  Cargo.toml, src/
tests/SignalCraft.Community.Blocks.Tests/   the C# blocks' tests
examples/community-blocks-demo/             every block in one design, run

Directory.Build.props        the SignalCraft version, pinned exactly
NuGet.config                 where SignalCraft's packages come from
eng/use-signalcraft.ps1      points this checkout at a SignalCraft install
eng/pack.ps1                 builds and packs both packages
```

Why two packages, and why these names: a block package is one kind of library
- a C# assembly the .NET host loads (`kind: dotnet`), or a library that fills
the C block table (`kind: plugin`) - so a library with blocks in two languages
is two packages. `community-blocks` keeps the id the library has always had,
because `id` is permanent and the C# blocks are the ones designs already name
by that id. `community-blocks-native` is the plug-in half; "native" names the
kind of package, not the language, so a C or C++ block added later belongs in
it too. The folders are named the same way.

There is no root `signalcraft-library.json`, so this repository is not a
source library the studio imports with **Blocks > Import block library**: it
publishes built packages.

---

## Building it

Only needed if you are changing this repository. SignalCraft's NuGet packages
and its crate are not on nuget.org or crates.io; every SignalCraft carries them,
so both packages build against SignalCraft as it is installed on your machine
([SignalCraft releases](https://github.com/modarken/signalcraft/releases)).

```powershell
./eng/use-signalcraft.ps1        # the installed SignalCraft
# or: ./eng/use-signalcraft.ps1 -SignalCraft <an extracted release zip>

dotnet test tests/SignalCraft.Community.Blocks.Tests -c Release   # Rds, Squelch
cargo test --release --manifest-path native/Cargo.toml            # Notch

./eng/pack.ps1                         # build/packages/*.scpkg
dotnet pack dotnet -c Release -o build/nuget    # the NuGet package
./examples/community-blocks-demo/run.ps1        # install, validate, run, check
```

`use-signalcraft.ps1` finds the installed SignalCraft's two roots (the
application, and the SDK under `%LOCALAPPDATA%\SignalCraft\sdk`), copies its
NuGet packages into `artifacts/nuget` (the only source `NuGet.config` allows
for `SignalCraft.*`) and links its Rust crate source into `.sdk/`, where
`native/Cargo.toml` finds it. Both are gitignored, so nothing checked in names a
folder on anybody's machine. It refuses an install whose version is not the one
`Directory.Build.props` pins: a library published to strangers that floated with
whatever SignalCraft was on the author's machine would not be something anybody
could depend on.

### What the tests hold

- **Squelch**, sample by sample, against its rule: open at the threshold, muted
  after `hold` quiet samples, state carried across calls.
- **Notch**, from its own coefficients: the notch frequency removed, 1 kHz
  passed, and the distance between the -3 dB points equal to `width` to a
  millionth of a hertz at five frequencies and two rates; a sine at either edge
  comes out 3 dB down; a frequency or width at or above half the rate is
  refused by name, at construction and while running.
- **Rds**, end to end: `RdsEncoder` writes an FM multiplex carrying a station
  (PI, PS, PTY, radio text, written from the standard with its own checkword
  arithmetic), and the block has to decode it - clean with **no block errors**
  at 192, 240 and 480 kHz, through noise, with a radio-text A/B change.
- Before the fixes below, the port was checked against 1.1.4 directly: the C#
  blocks gave the same bytes and readings on SignalCraft 0.7.45 and on this
  SignalCraft, and the Rust Notch the C++ Notch's samples bit for bit.

### Fixed in 2.0.0

Each was a defect in 1.1.4, and each now has a test.

- **Rds lost about a quarter of all groups, even on a clean signal.** The
  Gardner timing loop added its error where it had to subtract it. Through the
  biphase matched filter that made the seam between two bits the loop's one
  stable point and the eye centre an unstable one, so the sampling instant
  wandered off the eye, the phase hunt jumped it back half a symbol, and it
  landed a whole bit early or late: three bad blocks and a resync each time.
  On 8 s of a clean test station 1.1.4 decoded 71 groups with 39 block errors;
  2.0.0 decodes 91 with none, and the phase hunt never fires. The "two lock
  points" the source described were this bug.
- **Notch's `width` was narrower than asked by a factor of ln 2** - a 10 Hz
  notch was 6.9 Hz wide at -3 dB - because Hz were turned into the cookbook's
  octaves as `width / frequency`. It is now exactly the distance between the
  -3 dB points.
- **Notch at half the sample rate was a filter of NaN**, and every sample after
  it NaN. A frequency or width at or above half the rate is now refused by
  name - "Notch: frequency 24000 Hz must be above zero and below half the
  sample rate (24000 Hz)" - and a running change that would make one is not
  taken.
- **Squelch with `hold` 0 muted everything**, loud samples included. It now
  means no hold: a quiet sample is muted at once and a loud one always passes.

With the timing fixed, `Rds`'s `lock` reading read up to 4.7 against its
declared -2 to 2: it was |Re| - |Im| of the symbols unscaled, and sampling the
eye centre makes them larger. It is now divided by |Re| + |Im|, so it reads -1
to 1 whatever the level: 1 on the real axis (locked), 0 a ring.

And one change of declaration: `Notch`'s `frequency` and `width` lost their
ceilings (1 MHz and 10 kHz). SignalCraft now holds every set to a declared
range, and a ceiling that is only true at some sample rates would silently move
a notch at a higher one; the block holds both below half its own rate instead.
### Moving a design from 1.1.4

- `Rds` and `Squelch` are the same types, `Community.Rds` and
  `Community.Squelch`, `from: "community-blocks"`.
- The C++ `CommunityNotch` is now `Notch`, `from: "community-blocks-native"`,
  with the same settings.
- The vcpkg port and the CMake package are gone, with vcpkg from SignalCraft.

---

## Writing your own

Copy this repository, then:

1. Change each `id` in the `signalcraft-library.json` files to something nobody
   else will use - reverse-DNS (`com.example.blocks`) is fine, and so is a plain
   dashed name - and the crate's `name` in `native/Cargo.toml` to the same id:
   a plug-in's id is its crate's name, and `blocks pack` refuses a library
   whose id disagrees with its manifest.
2. Put your C# blocks in `dotnet/` and your Rust ones in `native/`, and delete
   the folder you do not need.
3. `./eng/pack.ps1`, then attach the `.scpkg` files to a GitHub release.
   There is no account to make and no registry to be listed in.

---

## Licensing

**Blocks here are MIT. SignalCraft itself is not** - it is all rights reserved
(see its `LICENSE`), and that is deliberate on its author's part rather than an
oversight. The two are separate works with separate terms, and this repository
being MIT says nothing about the SDK it is written against.

What that means in practice: you may take, change and redistribute the blocks in
this repository freely. Running them still requires a SignalCraft you are
entitled to have.

An out-of-tree library is also the right home for a block whose licensing does
**not** fit - the licence stays yours, and somebody who wants the block chooses
it deliberately by installing it. That is a large part of why this mechanism
exists.
