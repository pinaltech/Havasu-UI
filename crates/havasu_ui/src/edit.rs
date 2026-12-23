//! What an Edit menu does with the [text field](crate::TextField) that has the focus.

use gpui::{App, KeyBinding, MenuItem, OsAction, actions};

actions!(edit, [Undo, Redo, Cut, Copy, Paste, SelectAll]);

/// A key with Command on macOS, and with Control elsewhere.
#[cfg(target_os = "macos")]
#[macro_export]
macro_rules! shortcut {
    ($key:literal) => {
        concat!("cmd-", $key)
    };
}

/// A key with Command on macOS, and with Control elsewhere.
#[cfg(not(target_os = "macos"))]
#[macro_export]
macro_rules! shortcut {
    ($key:literal) => {
        concat!("ctrl-", $key)
    };
}

/// Binds the usual keys, so that the menu shows them.
pub fn bind_keys(cx: &mut App) {
    const CONTEXT: Option<&str> = Some("TextField");
    cx.bind_keys([
        KeyBinding::new(shortcut!("z"), Undo, CONTEXT),
        KeyBinding::new(shortcut!("shift-z"), Redo, CONTEXT),
        KeyBinding::new(shortcut!("x"), Cut, CONTEXT),
        KeyBinding::new(shortcut!("c"), Copy, CONTEXT),
        KeyBinding::new(shortcut!("v"), Paste, CONTEXT),
        KeyBinding::new(shortcut!("a"), SelectAll, CONTEXT),
    ]);
}

/// The items that every Edit menu starts with.
pub fn menu_items() -> [MenuItem; 7] {
    [
        MenuItem::os_action("Undo", Undo, OsAction::Undo),
        MenuItem::os_action("Redo", Redo, OsAction::Redo),
        MenuItem::separator(),
        MenuItem::os_action("Cut", Cut, OsAction::Cut),
        MenuItem::os_action("Copy", Copy, OsAction::Copy),
        MenuItem::os_action("Paste", Paste, OsAction::Paste),
        MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
    ]
}
