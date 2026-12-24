// A release build is a GUI program, so Windows opens no console beside it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> tauri::Result<()> {
    stem_app::run()
}
