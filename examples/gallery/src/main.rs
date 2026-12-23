#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    havasu_ui::run(|cx| gallery::window().open(cx, |_, cx| gallery::Gallery::build(cx)));
}
