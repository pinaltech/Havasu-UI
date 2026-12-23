#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    havasu_ui::run(|cx| calculator::window().open(cx, calculator::CalculatorView::build));
}
