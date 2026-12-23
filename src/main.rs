#![cfg_attr(windows, windows_subsystem = "windows")]

mod device;
#[cfg(windows)]
mod gui;
#[cfg(windows)]
mod i18n;
#[cfg(windows)]
mod keyboard;
mod platform;
#[cfg(windows)]
mod profiles;

#[cfg(windows)]
include!("windows_app.rs");

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    platform::linux::run()
}
