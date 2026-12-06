//! Forma's desktop shell: windows, tray, gestures and background jobs around `forma-core`.

mod jobs;
#[cfg(target_os = "macos")]
mod macos;
mod settings;
#[cfg(windows)]
mod win;
mod windows;

use base64::Engine;
use forma_core::catalog::{ACTIONS, QuickAction, TOOLS, Tool};
use forma_core::format::FormatInfo;
use forma_core::tools::{FileInfo, ToolRequest};
use forma_core::{Ctx, Format};
use parking_lot::Mutex;
use serde::Serialize;
use settings::AppSettings;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use tauri_plugin_opener::OpenerExt;

pub struct State {
    pub settings: Mutex<AppSettings>,
    pub settings_path: PathBuf,
    pub jobs: Arc<jobs::Jobs>,
    pub wheel: Mutex<windows::WheelState>,
}

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn quiet_ctx(app: &AppHandle) -> Ctx {
    let settings = app.state::<State>().settings.lock().engine.clone();
    Ctx::new(settings, Default::default(), |_| {})
}

// MARK: Information

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: String,
    platform: &'static str,
    ffmpeg: Option<PathBuf>,
    ffprobe: bool,
    pdfium: bool,
    ocr: Option<&'static str>,
    routes: usize,
}

#[tauri::command]
fn app_info(app: AppHandle) -> AppInfo {
    let settings = app.state::<State>().settings.lock().engine.clone();
    let ocr = if cfg!(target_os = "macos") {
        Some("Apple Vision")
    } else if forma_core::external::find("tesseract", None).is_some() {
        Some("Tesseract")
    } else {
        None
    };
    AppInfo {
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS,
        ffmpeg: forma_core::external::find("ffmpeg", settings.ffmpeg_path.as_deref()),
        ffprobe: forma_core::external::find("ffprobe", settings.ffmpeg_path.as_deref()).is_some(),
        pdfium: forma_core::pdf::has_renderer(),
        ocr,
        routes: Format::route_count(),
    }
}

#[derive(Serialize)]
struct Catalog {
    formats: Vec<FormatInfo>,
    tools: &'static [Tool],
    actions: &'static [QuickAction],
}

#[tauri::command]
fn catalog() -> Catalog {
    Catalog {
        formats: Format::ALL.into_iter().map(FormatInfo::from).collect(),
        tools: TOOLS,
        actions: ACTIONS,
    }
}

#[tauri::command]
fn targets(files: Vec<PathBuf>) -> Vec<&'static str> {
    let formats: Vec<Format> = files.iter().filter_map(|f| Format::detect(f)).collect();
    if formats.len() != files.len() {
        return Vec::new();
    }
    Format::common_targets(&formats)
        .into_iter()
        .map(|f| f.ext())
        .collect()
}

#[tauri::command]
fn tools_for(files: Vec<PathBuf>) -> Vec<&'static str> {
    Tool::available(&files).into_iter().map(|t| t.id).collect()
}

#[tauri::command]
async fn inspect(app: AppHandle, path: PathBuf) -> FileInfo {
    forma_core::tools::inspect(&path, &quiet_ctx(&app)).await
}

// MARK: Work

#[tauri::command]
fn convert(app: AppHandle, files: Vec<PathBuf>, target: String) -> CmdResult<u64> {
    let target = Format::from_id(&target).ok_or("Unknown format")?;
    if files.is_empty() {
        return Err("No files".into());
    }
    Ok(app.state::<State>().jobs.convert(files, target))
}

#[tauri::command]
fn run_tool(app: AppHandle, request: ToolRequest) -> u64 {
    app.state::<State>().jobs.tool(request)
}

#[tauri::command]
fn jobs(app: AppHandle) -> Vec<jobs::Batch> {
    app.state::<State>().jobs.snapshot()
}

#[tauri::command]
fn cancel(app: AppHandle, id: Option<u64>) {
    app.state::<State>().jobs.cancel(id);
}

#[tauri::command]
fn clear_jobs(app: AppHandle) {
    app.state::<State>().jobs.clear();
}

fn quick_action(app: &AppHandle, id: &str, files: Vec<PathBuf>) -> CmdResult<()> {
    let Some(first) = files.first().cloned() else {
        return Err("No files".into());
    };
    let jobs = app.state::<State>().jobs.clone();
    match id {
        "reveal" => app.opener().reveal_item_in_dir(&first).map_err(err)?,
        "copyPaths" => app
            .clipboard()
            .write_text(
                files
                    .iter()
                    .map(|f| f.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
            .map_err(err)?,
        "copyFiles" => {
            #[cfg(target_os = "macos")]
            macos::copy_files(&files);
            #[cfg(windows)]
            win::copy_files(&files);
            #[cfg(not(any(target_os = "macos", windows)))]
            app.clipboard()
                .write_text(
                    files
                        .iter()
                        .map(|f| f.to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
                .map_err(err)?;
        }
        "duplicate" => {
            jobs.tool(ToolRequest::Duplicate { files });
        }
        "checksum" => {
            jobs.tool(ToolRequest::Checksum { files });
        }
        "zip" => {
            jobs.tool(ToolRequest::Zip { files });
        }
        other => return Err(format!("Unknown action {other}")),
    }
    Ok(())
}

#[tauri::command]
fn action(app: AppHandle, id: String, files: Vec<PathBuf>) -> CmdResult<()> {
    quick_action(&app, &id, files)
}

// MARK: Previews (as data URLs, so the webview needs no file access for them)

fn data_url(img: &image::DynamicImage) -> CmdResult<String> {
    let (bytes, mime) = if img.color().has_alpha() {
        (
            forma_core::picture::encode_png(img).map_err(err)?,
            "image/png",
        )
    } else {
        (
            forma_core::picture::jpeg_bytes(img, 86).map_err(err)?,
            "image/jpeg",
        )
    };
    Ok(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

#[tauri::command]
async fn preview(path: PathBuf, max: u32) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let img = forma_core::picture::load(&path).map_err(err)?;
        let img = if img.width().max(img.height()) > max {
            img.thumbnail(max, max)
        } else {
            img
        };
        data_url(&img)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn pdf_pages(path: PathBuf) -> CmdResult<usize> {
    tauri::async_runtime::spawn_blocking(move || forma_core::pdf::page_count(&path).map_err(err))
        .await
        .map_err(err)?
}

#[tauri::command]
async fn pdf_page(path: PathBuf, page: usize, width: u32) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        data_url(&forma_core::pdf::render_page(&path, page, width.clamp(32, 2400)).map_err(err)?)
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn video_frame(app: AppHandle, path: PathBuf, at: f64, width: u32) -> CmdResult<String> {
    let png = forma_core::media::still_frame(&path, at, width, &quiet_ctx(&app))
        .await
        .map_err(err)?;
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    ))
}

#[tauri::command]
fn reveal(app: AppHandle, path: PathBuf) -> CmdResult<()> {
    app.opener().reveal_item_in_dir(path).map_err(err)
}

#[tauri::command]
fn open_path(app: AppHandle, path: PathBuf) -> CmdResult<()> {
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(err)
}

// MARK: Settings

#[tauri::command]
fn get_settings(app: AppHandle) -> AppSettings {
    app.state::<State>().settings.lock().clone()
}

#[tauri::command]
fn set_settings(app: AppHandle, settings: AppSettings) -> CmdResult<AppSettings> {
    let state = app.state::<State>();
    let old = std::mem::replace(&mut *state.settings.lock(), settings.clone());
    settings.save(&state.settings_path).map_err(err)?;
    if old.parallel != settings.parallel {
        state.jobs.set_parallel(settings.parallel);
    }
    if old.shortcut != settings.shortcut {
        let gs = app.global_shortcut();
        let _ = gs.unregister(old.shortcut.as_str());
        if !settings.shortcut.trim().is_empty() {
            gs.register(settings.shortcut.as_str())
                .map_err(|e| format!("That shortcut can't be used: {e}"))?;
        }
    }
    let _ = app.emit("settings", &settings);
    Ok(settings)
}

// MARK: Wheel and island

#[tauri::command]
fn wheel_state(app: AppHandle) -> Option<windows::WheelView> {
    let s = app.state::<State>();
    let w = s.wheel.lock();
    if !w.visible {
        return None;
    }
    let (slices, note) = windows::slices(&w.files, &w.mode);
    Some(windows::WheelView {
        mode: w.mode.clone(),
        files: w.files.clone(),
        clickable: w.clickable,
        side: windows::wheel_side(slices.len()),
        slices,
        note,
        headline: w
            .files
            .first()
            .map(|f| forma_core::error::file_name(f))
            .unwrap_or_default(),
    })
}

#[tauri::command]
fn wheel_pick(app: AppHandle, mode: String, id: String, files: Vec<PathBuf>) -> CmdResult<()> {
    let files = if files.is_empty() {
        app.state::<State>().wheel.lock().files.clone()
    } else {
        files
    };
    app.state::<State>().wheel.lock().handled = true;
    windows::hide_wheel(&app);
    if files.is_empty() {
        return Err("No files".into());
    }
    match mode.as_str() {
        "convert" => {
            convert(app, files, id)?;
        }
        "tools" => windows::open_tool(&app, &id, files),
        _ => quick_action(&app, &id, files)?,
    }
    Ok(())
}

#[tauri::command]
fn wheel_mode(app: AppHandle, mode: String) {
    windows::switch_wheel_mode(&app, &mode);
}

#[tauri::command]
fn wheel_hide(app: AppHandle) {
    windows::hide_wheel(&app);
}

#[tauri::command]
fn island_fit(app: AppHandle, height: f64, visible: bool) {
    let Some(w) = app.get_webview_window(windows::ISLAND) else {
        return;
    };
    if !visible {
        let _ = w.hide();
        return;
    }
    let _ = w.set_size(tauri::LogicalSize::new(400.0, height.clamp(40.0, 420.0)));
}

#[tauri::command]
fn show_main(app: AppHandle) {
    windows::show_main(&app);
}

// MARK: Start-up

/// Opens the wheel for whatever is selected in Finder (or the main window when nothing is).
fn wheel_for_selection(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let app = app.clone();
        std::thread::spawn(move || {
            let files = macos::finder_selection();
            if files.is_empty() {
                windows::show_main(&app);
                return;
            }
            let at = macos::mouse_location(&app);
            windows::show_wheel(&app, files, "convert", at, true);
        });
    }
    #[cfg(windows)]
    {
        // Read the selection before anything of Forma's comes to the front.
        let app = app.clone();
        let at = win::mouse_location(&app);
        std::thread::spawn(move || {
            let files = win::explorer_selection();
            if files.is_empty() {
                windows::show_main(&app);
            } else {
                windows::show_wheel(&app, files, "convert", at, true);
            }
        });
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    windows::show_main(app);
}

fn files_from_args(args: &[String]) -> Vec<PathBuf> {
    args.iter()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .collect()
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let gestures = app.state::<State>().settings.lock().gestures;
    let open = MenuItem::with_id(app, "open", "Open Forma", true, None::<&str>)?;
    let wheel = MenuItem::with_id(
        app,
        "wheel",
        if cfg!(windows) {
            "Convert Explorer Selection…"
        } else {
            "Convert Finder Selection…"
        },
        cfg!(any(target_os = "macos", windows)),
        None::<&str>,
    )?;
    let activity = MenuItem::with_id(app, "activity", "Show Activity", true, None::<&str>)?;
    let gesture = CheckMenuItem::with_id(
        app,
        "gestures",
        "Drag Gestures",
        cfg!(any(target_os = "macos", windows)),
        gestures,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?;
    let quit = MenuItem::with_id(app, "quit", "Quit Forma", true, Some("CmdOrCtrl+Q"))?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &wheel,
            &activity,
            &sep()?,
            &gesture,
            &settings,
            &sep()?,
            &quit,
        ],
    )?;
    let tray = TrayIconBuilder::with_id("forma");
    // macOS tints a one-colour template icon to suit the menu bar; elsewhere use the full icon.
    #[cfg(target_os = "macos")]
    let tray = tray.icon_templated(tauri::image::Image::from_bytes(include_bytes!(
        "../icons/tray.png"
    ))?);
    #[cfg(not(target_os = "macos"))]
    let tray = match app.default_window_icon() {
        Some(icon) => tray.icon(icon.clone()),
        None => tray,
    };
    tray.tooltip("Forma")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => windows::show_main(app),
            "wheel" => wheel_for_selection(app),
            "activity" => {
                windows::show_main(app);
                let _ = app.emit_to(windows::MAIN, "navigate", "activity");
            }
            "settings" => {
                windows::show_main(app);
                let _ = app.emit_to(windows::MAIN, "navigate", "settings");
            }
            "gestures" => {
                let state = app.state::<State>();
                let mut s = state.settings.lock().clone();
                s.gestures = !s.gestures;
                let _ = gesture.set_checked(s.gestures);
                let _ = set_settings(app.clone(), s);
            }
            "quit" => {
                app.state::<State>().jobs.cancel(None);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            windows::show_main(app);
            let files = files_from_args(&args);
            if !files.is_empty() {
                let _ = app.emit_to(windows::MAIN, "add-files", files);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        wheel_for_selection(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            let settings_path = app.path().app_config_dir()?.join("settings.json");
            let settings = AppSettings::load(&settings_path);
            if let Ok(dir) = app.path().resource_dir() {
                forma_core::pdf::set_pdfium_dir(dir.join("resources").join("pdfium"));
            }
            #[cfg(target_os = "macos")]
            forma_core::picture::set_ocr_hook(macos::recognize_text);
            let jobs = Arc::new(jobs::Jobs::new(handle.clone(), settings.parallel));
            let shortcut = settings.shortcut.clone();
            let show_main = settings.open_at_launch || !cfg!(any(target_os = "macos", windows));
            app.manage(State {
                settings: Mutex::new(settings),
                settings_path,
                jobs,
                wheel: Mutex::new(Default::default()),
            });

            windows::create(&handle, show_main)?;
            tray(&handle)?;
            if !shortcut.trim().is_empty()
                && let Err(e) = handle.global_shortcut().register(shortcut.as_str())
            {
                log::warn!("shortcut {shortcut}: {e}");
            }
            #[cfg(target_os = "macos")]
            macos::watch_gestures(handle.clone());
            #[cfg(windows)]
            win::watch_gestures(handle.clone());

            let files = files_from_args(&std::env::args().collect::<Vec<_>>());
            if !files.is_empty() {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(800));
                    let _ = h.emit_to(windows::MAIN, "add-files", files);
                });
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the main window keeps Forma running in the menu bar.
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == windows::MAIN
            {
                api.prevent_close();
                let _ = window.hide();
            }
            // On Windows the dragged files are only revealed once the drag reaches the wheel.
            if let WindowEvent::DragDrop(tauri::DragDropEvent::Enter { paths, .. }) = event
                && window.label() == windows::WHEEL
            {
                let files: Vec<PathBuf> = paths.iter().filter(|p| p.is_file()).cloned().collect();
                if !files.is_empty() {
                    windows::update_wheel_files(window.app_handle(), files);
                }
            }
            if let WindowEvent::Focused(false) = event
                && window.label() == windows::WHEEL
                && window.app_handle().state::<State>().wheel.lock().clickable
            {
                windows::hide_wheel(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            catalog,
            targets,
            tools_for,
            inspect,
            convert,
            run_tool,
            jobs,
            cancel,
            clear_jobs,
            action,
            preview,
            pdf_pages,
            pdf_page,
            video_frame,
            reveal,
            open_path,
            get_settings,
            set_settings,
            wheel_state,
            wheel_pick,
            wheel_mode,
            wheel_hide,
            island_fit,
            show_main
        ])
        .build(tauri::generate_context!())
        .expect("error while building Forma");

    app.run(|app, event| match event {
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let files: Vec<PathBuf> = urls
                .into_iter()
                .filter_map(|u| u.to_file_path().ok())
                .collect();
            windows::show_main(app);
            if !files.is_empty() {
                let _ = app.emit_to(windows::MAIN, "add-files", files);
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => windows::show_main(app),
        RunEvent::ExitRequested { api, code, .. }
            // ⌘Q quits; closing windows does not.
            if code.is_none() && app.state::<State>().jobs.any_running() => {
                api.prevent_exit();
            }
        _ => {}
    });
}
