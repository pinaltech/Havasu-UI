#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    havasu_ui::run(|cx| music::window().open(cx, |_, cx| music::Music::build(cx)));
}
