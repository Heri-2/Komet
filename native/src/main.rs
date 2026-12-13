#![cfg_attr(not(test), windows_subsystem = "windows")]
mod access;
mod audio;
mod data;
mod gaussian_blur;
mod geometry;
mod pages;
mod platform;
mod render;
mod shell;
mod start_button;
mod startup;
mod strings;
mod ui;
mod window;

fn main() {
    if let Err(error) = window::run() {
        let root = data::root();
        let _ = std::fs::write(root.join("native-error.log"), format!("{error:?}"));
        let message = data::Config::load(&root).text(strings::START_ERROR);
        unsafe {
            use windows::{
                Win32::UI::WindowsAndMessaging::*,
                core::{HSTRING, w},
            };
            MessageBoxW(
                None,
                &HSTRING::from(format!("{message}\n\n{error}")),
                w!("Komet"),
                MB_ICONERROR,
            );
        }
    }
}
