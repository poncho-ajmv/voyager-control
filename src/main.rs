#![cfg_attr(windows, windows_subsystem = "windows")]

mod device;
mod gui;
mod i18n;
mod keyboard;
mod platform;
mod profiles;

include!("app.rs");
