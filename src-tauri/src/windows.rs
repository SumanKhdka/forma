//! The three windows: main, the radial wheel, and the progress island.

use forma_core::catalog::{ACTIONS, Tool};
use forma_core::{Family, Format};
use serde::Serialize;
use std::path::PathBuf;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const MAIN: &str = "main";
pub const WHEEL: &str = "wheel";
pub const ISLAND: &str = "island";

#[derive(Default)]
pub struct WheelState {
    pub files: Vec<PathBuf>,
    pub mode: String,
    pub clickable: bool,
    pub visible: bool,
    /// Centre in logical screen coordinates.
    pub center: (f64, f64),
    /// Set when a drop or pick was handled, so the gesture doesn't reopen the wheel.
    pub handled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slice {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelView {
    pub mode: String,
    pub files: Vec<PathBuf>,
    pub clickable: bool,
    pub slices: Vec<Slice>,
    pub note: Option<String>,
    pub headline: String,
    pub side: f64,
}

/// Matches the frontend's ring geometry: one ring up to nine slices, two beyond.
pub fn wheel_side(count: usize) -> f64 {
    let outer = if count > 9 { 236.0 } else { 172.0 };
    (outer + 26.0) * 2.0
}

pub fn slices(files: &[PathBuf], mode: &str) -> (Vec<Slice>, Option<String>) {
    if files.is_empty() {
        return (Vec::new(), Some("Reading files…".into()));
    }
    match mode {
        "convert" => {
            let formats: Vec<Format> = files.iter().filter_map(|f| Format::detect(f)).collect();
            if formats.len() != files.len() {
                return (Vec::new(), Some("Some files aren't a known format".into()));
            }
            let pictures = formats.iter().all(|f| f.family() == Family::Picture);
            let list: Vec<Slice> = Format::common_targets(&formats)
                .into_iter()
                .map(|t| Slice {
                    id: t.ext().into(),
                    label: t.label().to_uppercase(),
                    detail: if t == Format::Txt && pictures {
                        "Text via OCR".into()
                    } else {
                        format!(".{}", t.ext())
                    },
                    kind: format!("{:?}", t.family()).to_lowercase(),
                })
                .collect();
            let note = list
                .is_empty()
                .then(|| "No shared format for this mix".to_string());
            (list, note)
        }
        "tools" => {
            let list: Vec<Slice> = Tool::available(files)
                .into_iter()
                .map(|t| Slice {
                    id: t.id.into(),
                    label: t.short.into(),
                    detail: t.name.into(),
                    kind: t.id.into(),
                })
                .collect();
            let note = list
                .is_empty()
                .then(|| "No tools for this selection".to_string());
            (list, note)
        }
        _ => (
            ACTIONS
                .iter()
                .map(|a| Slice {
                    id: a.id.into(),
                    label: a.short.into(),
                    detail: a.name.into(),
                    kind: a.id.into(),
                })
                .collect(),
            None,
        ),
    }
}

fn view(state: &WheelState) -> WheelView {
    let (slices, note) = slices(&state.files, &state.mode);
    let headline = match state.files.as_slice() {
        [] => state.mode.clone(),
        [one] => forma_core::error::file_name(one),
        many => format!("{} files", many.len()),
    };
    let side = wheel_side(slices.len());
    WheelView {
        mode: state.mode.clone(),
        files: state.files.clone(),
        clickable: state.clickable,
        slices,
        note,
        headline,
        side,
    }
}

pub fn create(app: &AppHandle, show_main: bool) -> tauri::Result<()> {
    let main = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("Forma")
        .inner_size(1040.0, 720.0)
        .min_inner_size(780.0, 560.0)
        .visible(show_main);
    #[cfg(target_os = "macos")]
    let main = main
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    main.build()?;

    let wheel =
        WebviewWindowBuilder::new(app, WHEEL, WebviewUrl::App("index.html?view=wheel".into()))
            .title("Forma Wheel")
            .inner_size(396.0, 396.0)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            .visible_on_all_workspaces(true)
            .build()?;

    let island = WebviewWindowBuilder::new(
        app,
        ISLAND,
        WebviewUrl::App("index.html?view=island".into()),
    )
    .title("Forma Activity")
    .inner_size(400.0, 96.0)
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .resizable(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false)
    .focused(false)
    .visible_on_all_workspaces(true)
    .build()?;

    #[cfg(target_os = "macos")]
    {
        crate::macos::float(&wheel, 101); // NSPopUpMenuWindowLevel
        crate::macos::float(&island, 25); // NSStatusWindowLevel
    }
    let _ = (wheel, island);
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Opens a tool in the main window with these files.
pub fn open_tool(app: &AppHandle, tool: &str, files: Vec<PathBuf>) {
    show_main(app);
    let _ = app.emit_to(
        MAIN,
        "open-tool",
        serde_json::json!({ "tool": tool, "files": files }),
    );
}

fn wheel(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WHEEL)
}

/// The monitor containing a point in logical coordinates. (`monitor_from_point` takes physical
/// pixels on Windows, which differ on scaled displays.)
fn monitor_at(app: &AppHandle, at: (f64, f64)) -> Option<tauri::Monitor> {
    app.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .find(|m| {
            let s = m.scale_factor();
            let (x, y) = (m.position().x as f64 / s, m.position().y as f64 / s);
            let (w, h) = (m.size().width as f64 / s, m.size().height as f64 / s);
            at.0 >= x && at.1 >= y && at.0 < x + w && at.1 < y + h
        })
        .or_else(|| app.primary_monitor().ok().flatten())
}

fn place_wheel(app: &AppHandle, w: &WebviewWindow, center: (f64, f64), side: f64) {
    // Keep the whole wheel on the screen under the pointer.
    let (mut x, mut y) = (center.0 - side / 2.0, center.1 - side / 2.0);
    if let Some(m) = monitor_at(app, center).or_else(|| w.current_monitor().ok().flatten()) {
        let s = m.scale_factor();
        let (mx, my) = (m.position().x as f64 / s, m.position().y as f64 / s);
        let (mw, mh) = (m.size().width as f64 / s, m.size().height as f64 / s);
        x = x.clamp(mx, mx + mw - side);
        y = y.clamp(my + 24.0, my + mh - side);
    }
    let _ = w.set_size(LogicalSize::new(side, side));
    let _ = w.set_position(LogicalPosition::new(x, y));
}

pub fn show_wheel(
    app: &AppHandle,
    files: Vec<PathBuf>,
    mode: &str,
    at: (f64, f64),
    clickable: bool,
) {
    let Some(w) = wheel(app) else { return };
    let v = {
        let state = app.state::<crate::State>();
        let mut s = state.wheel.lock();
        *s = WheelState {
            files,
            mode: mode.into(),
            clickable,
            visible: true,
            center: at,
            handled: false,
        };
        view(&s)
    };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        place_wheel(&app2, &w, at, v.side);
        let _ = app2.emit_to(WHEEL, "wheel", &v);
        if clickable {
            let _ = w.show();
            let _ = w.set_focus();
        } else {
            #[cfg(target_os = "macos")]
            crate::macos::order_front(&w);
            #[cfg(windows)]
            crate::win::order_front(&w);
            #[cfg(not(any(target_os = "macos", windows)))]
            let _ = w.show();
        }
    });
}

fn refresh_wheel(app: &AppHandle, change: impl FnOnce(&mut WheelState) -> bool) {
    let Some(w) = wheel(app) else { return };
    let (v, center) = {
        let state = app.state::<crate::State>();
        let mut s = state.wheel.lock();
        if !s.visible || !change(&mut s) {
            return;
        }
        (view(&s), s.center)
    };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        place_wheel(&app2, &w, center, v.side);
        let _ = app2.emit_to(WHEEL, "wheel", &v);
    });
}

pub fn switch_wheel_mode(app: &AppHandle, mode: &str) {
    refresh_wheel(app, |s| {
        if s.mode != mode {
            s.mode = mode.into();
            true
        } else {
            false
        }
    });
}

pub fn update_wheel_files(app: &AppHandle, files: Vec<PathBuf>) {
    refresh_wheel(app, |s| {
        if s.files != files {
            s.files = files;
            true
        } else {
            false
        }
    });
}

pub fn hide_wheel(app: &AppHandle) {
    {
        let state = app.state::<crate::State>();
        let mut s = state.wheel.lock();
        s.visible = false;
        s.clickable = false;
    }
    if let Some(w) = wheel(app) {
        let _ = app.emit_to(WHEEL, "wheel-hide", ());
        let _ = w.hide();
    }
}

/// Shows the island (top centre of the screen with the pointer) when the setting allows it.
pub fn show_island(app: &AppHandle) {
    if !app.state::<crate::State>().settings.lock().island {
        return;
    }
    let Some(w) = app.get_webview_window(ISLAND) else {
        return;
    };
    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        place_island(&app2, &w);
        #[cfg(target_os = "macos")]
        crate::macos::order_front(&w);
        #[cfg(windows)]
        crate::win::order_front(&w);
        #[cfg(not(any(target_os = "macos", windows)))]
        let _ = w.show();
    });
}

pub fn place_island(app: &AppHandle, w: &WebviewWindow) {
    let size = w
        .outer_size()
        .ok()
        .zip(w.scale_factor().ok())
        .map(|(s, f)| (s.width as f64 / f, s.height as f64 / f))
        .unwrap_or((400.0, 96.0));
    #[cfg(target_os = "macos")]
    let at = crate::macos::mouse_location(app);
    #[cfg(windows)]
    let at = crate::win::mouse_location(app);
    #[cfg(not(any(target_os = "macos", windows)))]
    let at = app
        .cursor_position()
        .map(|p| (p.x, p.y))
        .unwrap_or((0.0, 0.0));
    if let Some(m) = monitor_at(app, at) {
        let s = m.scale_factor();
        let (mx, mw) = (m.position().x as f64 / s, m.size().width as f64 / s);
        let top = m.work_area().position.y as f64 / s;
        let _ = w.set_position(LogicalPosition::new(mx + (mw - size.0) / 2.0, top + 8.0));
    }
}
