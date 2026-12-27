//! H2Overdrive's virtual desktop cabinet, loaded as the game's cbw32 import.
#![cfg_attr(all(windows, target_arch = "x86"), no_std)]
#[cfg(all(windows, target_arch = "x86"))]
mod hook;
