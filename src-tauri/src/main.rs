// Evita la finestra di console su Windows nelle build release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    photo_organizer_lib::run()
}
