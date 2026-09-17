//! octavius-tauri-shell binary — loads the EXACT React UI, no rebuild.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    octavius_tauri_shell::run()
}
