//! Windows-only pieces: the file-drag gesture, Explorer selection, copying files, and showing the
//! wheel and island above other windows without taking focus.

pub mod sys;

use std::path::PathBuf;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};

/// Shows a window above everything without activating Forma.
pub fn order_front(window: &WebviewWindow) {
    if let Ok(hwnd) = window.hwnd() {
        sys::show_topmost_without_focus(hwnd.0 as isize);
    } else {
        let _ = window.show();
    }
}

/// The pointer in Tauri's logical screen coordinates (each monitor at its own scale).
pub fn mouse_location(app: &AppHandle) -> (f64, f64) {
    let (x, y) = sys::cursor();
    let scale = app
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .find(|m| {
            let (p, s) = (m.position(), m.size());
            x >= p.x && y >= p.y && x < p.x + s.width as i32 && y < p.y + s.height as i32
        })
        .map(|m| m.scale_factor())
        .unwrap_or(1.0);
    (x as f64 / scale, y as f64 / scale)
}

/// Files selected in the Explorer window in front, if that is what's in front.
pub fn explorer_selection() -> Vec<PathBuf> {
    let front = sys::foreground_window();
    match sys::class_name(front).as_str() {
        "CabinetWClass" | "ExploreWClass" => sys::explorer_selection(front),
        _ => Vec::new(),
    }
}

pub fn copy_files(paths: &[PathBuf]) -> bool {
    sys::copy_files(paths)
}

/// Which wheel a held key asks for: Shift → convert, Ctrl → tools, Alt → actions.
fn wanted_mode() -> Option<&'static str> {
    let m = sys::modifiers();
    if m.alt {
        Some("actions")
    } else if m.ctrl {
        Some("tools")
    } else if m.shift {
        Some("convert")
    } else {
        None
    }
}

/// Watches for file drags that start in Explorer or on the desktop by polling the mouse button,
/// the pointer and modifier keys. The dragged files arrive when the drag reaches the wheel
/// (Windows only reveals them to the window under the pointer).
pub fn watch_gestures(app: AppHandle) {
    std::thread::Builder::new()
        .name("forma-gesture".into())
        .spawn(move || {
            let (mut pressed, mut moved, mut showing, mut blocked) = (false, false, false, false);
            let mut start = (0, 0);
            loop {
                let down = sys::primary_down();
                let interval = if down { 16 } else { 50 };
                if down && !pressed {
                    pressed = true;
                    moved = false;
                    showing = false;
                    start = sys::cursor();
                    let root = sys::window_at(start.0, start.1);
                    let program = sys::program_of(root);
                    let state = app.state::<crate::State>();
                    let settings = state.settings.lock();
                    blocked = !settings.gestures
                        || !sys::is_file_window(&sys::class_name(root))
                        || settings
                            .excluded_apps
                            .iter()
                            .any(|a| a.trim().eq_ignore_ascii_case(&program));
                    state.wheel.lock().handled = false;
                } else if !down && pressed {
                    pressed = false;
                    if showing {
                        showing = false;
                        let app2 = app.clone();
                        std::thread::spawn(move || {
                            // Give a drop a moment to land on the wheel before it goes away.
                            std::thread::sleep(Duration::from_millis(220));
                            if !app2.state::<crate::State>().wheel.lock().clickable {
                                crate::windows::hide_wheel(&app2);
                            }
                        });
                    }
                } else if down && !blocked && !app.state::<crate::State>().wheel.lock().handled {
                    if !moved {
                        let (x, y) = sys::cursor();
                        let (tx, ty) = sys::drag_threshold();
                        moved = (x - start.0).abs() > tx.max(4) * 2
                            || (y - start.1).abs() > ty.max(4) * 2;
                    }
                    if moved && let Some(mode) = wanted_mode() {
                        if !showing {
                            showing = true;
                            let at = mouse_location(&app);
                            crate::windows::show_wheel(&app, Vec::new(), mode, at, false);
                        } else {
                            crate::windows::switch_wheel_mode(&app, mode);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(interval));
            }
        })
        .expect("gesture thread");
}
