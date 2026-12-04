//! SignalCraft community blocks, native half.
//!
//! The blocks of this library that are written in Rust - today one, [`Notch`].
//! The C# blocks (Rds, Squelch) are the package `community-blocks`, built
//! from `dotnet/` beside this folder.
//!
//! `export_blocks!` at the bottom makes the blocks one plug-in when this crate
//! is built on its own (what `signalcraft blocks pack` does); in a program
//! that has the crate as a dependency it writes [`create`] only, and the
//! blocks are compiled in and called directly.
//!
//! In a design a block names this package as where it comes from:
//!
//! ```json
//! { "id": "hum", "type": "Notch", "from": "community-blocks-native",
//!   "params": { "sample_rate": 48000, "frequency": 60, "width": 4 } }
//! ```

mod notch;

pub use notch::Notch;

signalcraft::export_blocks!(Notch);
