//! Operating-system services selected at compile time.
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) use windows::*;
