#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
mod app_window;
mod bridge;
mod cache;
mod layout;
mod lyrics;
#[cfg(windows)]
mod media;
mod model;
#[cfg(windows)]
mod net;
#[cfg(windows)]
mod player;
#[cfg(windows)]
mod render;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
fn main() {
    unsafe {
        if std::env::args().any(|a| a == "--player-test") {
            player::test()
        } else {
            ui::run()
        }
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("FloatLyrics requires Windows 10/11.")
}
