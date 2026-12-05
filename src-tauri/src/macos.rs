//! macOS-only pieces: floating window levels, the file-drag gesture, Finder selection, copying
//! files to the clipboard, and text recognition with Apple Vision.

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_app_kit::{
    NSEvent, NSEventModifierFlags, NSPasteboard, NSPasteboardNameDrag, NSPasteboardTypeFileURL,
    NSWindow, NSWindowCollectionBehavior, NSWorkspace,
};
use objc2_foundation::{NSArray, NSString, NSURL};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};

/// Raises a window above normal ones (and full-screen apps) on every Space.
pub fn float(window: &WebviewWindow, level: isize) {
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(ptr) = w.ns_window() {
            let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
            ns.setLevel(level);
            ns.setHidesOnDeactivate(false);
            ns.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Transient
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
        }
    });
}

/// Shows a window without activating Forma, so the app being dragged from keeps focus.
pub fn order_front(window: &WebviewWindow) {
    let w = window.clone();
    let _ = window.run_on_main_thread(move || {
        if let Ok(ptr) = w.ns_window() {
            let ns: &NSWindow = unsafe { &*(ptr as *const NSWindow) };
            ns.orderFrontRegardless();
        }
    });
}

/// Mouse position in Tauri's logical, top-left-origin screen coordinates.
pub fn mouse_location(app: &AppHandle) -> (f64, f64) {
    let p = NSEvent::mouseLocation();
    // AppKit measures from the bottom of the primary screen.
    let height = app
        .primary_monitor()
        .ok()
        .flatten()
        .map(|m| m.size().height as f64 / m.scale_factor())
        .unwrap_or(900.0);
    (p.x, height - p.y)
}

fn frontmost_bundle() -> String {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .and_then(|a| a.bundleIdentifier())
        .map(|s| s.to_string())
        .unwrap_or_default()
}

/// Regular files on a pasteboard, resolving Finder's file-reference URLs and skipping folders.
fn files_on(board: &NSPasteboard) -> Vec<PathBuf> {
    let Some(items) = board.pasteboardItems() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items.iter() {
        let Some(s) = item.stringForType(unsafe { NSPasteboardTypeFileURL }) else {
            continue;
        };
        let Some(url) = NSURL::URLWithString(&s) else {
            continue;
        };
        let url = url.filePathURL().unwrap_or(url);
        if let Some(path) = url.path() {
            let p = PathBuf::from(path.to_string());
            if p.is_file() {
                out.push(p);
            }
        }
    }
    out
}

pub fn copy_files(paths: &[PathBuf]) -> bool {
    let urls: Vec<Retained<ProtocolObject<dyn objc2_app_kit::NSPasteboardWriting>>> = paths
        .iter()
        .map(|p| {
            ProtocolObject::from_retained(NSURL::fileURLWithPath(&NSString::from_str(
                &p.to_string_lossy(),
            )))
        })
        .collect();
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    board.writeObjects(&NSArray::from_retained_slice(&urls))
}

/// Files selected in the frontmost Finder window (asks for Automation permission once).
pub fn finder_selection() -> Vec<PathBuf> {
    let script = r#"tell application "Finder" to set sel to selection as alias list
set out to ""
repeat with f in sel
set out to out & POSIX path of f & linefeed
end repeat
return out"#;
    std::process::Command::new("/usr/bin/osascript")
        .args(["-e", script])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(PathBuf::from)
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default()
}

/// Recognises text with Apple Vision (no extra software needed).
pub fn recognize_text(path: &Path) -> forma_core::Result<String> {
    use objc2::AnyThread;
    use objc2_foundation::NSDictionary;
    use objc2_vision::{
        VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel,
    };

    // Vision reads what ImageIO reads; hand it a PNG so WebP/AVIF/SVG work too.
    let dir = tempfile_dir()?;
    let png = dir.join("ocr.png");
    forma_core::picture::load(path)?
        .save_with_format(&png, image::ImageFormat::Png)
        .map_err(|e| forma_core::Error::msg(e.to_string()))?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&png.to_string_lossy()));
    let text = objc2::rc::autoreleasepool(|_| -> forma_core::Result<String> {
        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(true);
        let handler = unsafe {
            VNImageRequestHandler::initWithURL_options(
                VNImageRequestHandler::alloc(),
                &url,
                &NSDictionary::new(),
            )
        };
        let as_request: Retained<VNRequest> =
            Retained::into_super(Retained::into_super(request.clone()));
        handler
            .performRequests_error(&NSArray::from_retained_slice(&[as_request]))
            .map_err(|e| forma_core::Error::msg(e.localizedDescription().to_string()))?;
        let mut lines = Vec::new();
        if let Some(results) = request.results() {
            for obs in results.iter() {
                if let Some(best) = obs.topCandidates(1).firstObject() {
                    lines.push(best.string().to_string());
                }
            }
        }
        Ok(lines.join("\n"))
    });
    let _ = std::fs::remove_dir_all(&dir);
    text
}

fn tempfile_dir() -> forma_core::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!(
        "forma-ocr-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

// MARK: Gesture

/// Which wheel a held modifier asks for: Shift → convert, ⌘ (or ⌥⇧) → tools, Control → actions.
fn wanted_mode() -> Option<&'static str> {
    let flags = NSEvent::modifierFlags_class();
    if flags.contains(NSEventModifierFlags::Control) {
        return Some("actions");
    }
    if flags.contains(NSEventModifierFlags::Command)
        || (flags.contains(NSEventModifierFlags::Option)
            && flags.contains(NSEventModifierFlags::Shift))
    {
        return Some("tools");
    }
    if flags.contains(NSEventModifierFlags::Shift) {
        return Some("convert");
    }
    None
}

/// Watches system-wide file drags by polling the mouse button, the drag pasteboard and modifier
/// keys. Needs no Accessibility permission.
pub fn watch_gestures(app: AppHandle) {
    std::thread::Builder::new()
        .name("forma-gesture".into())
        .spawn(move || {
            let own = app.config().identifier.clone();
            let (mut pressed, mut baseline, mut seen, mut showing, mut blocked) =
                (false, 0isize, 0isize, false, false);
            let mut files: Vec<PathBuf> = Vec::new();
            loop {
                let down = NSEvent::pressedMouseButtons() & 1 == 1;
                let interval = if down { 16 } else { 50 };
                if down && !pressed {
                    pressed = true;
                    showing = false;
                    files.clear();
                    baseline = unsafe { NSPasteboard::pasteboardWithName(NSPasteboardNameDrag) }
                        .changeCount();
                    seen = baseline;
                    let state = app.state::<crate::State>();
                    let settings = state.settings.lock();
                    let front = frontmost_bundle();
                    blocked = !settings.gestures
                        || front == own
                        || settings.excluded_apps.contains(&front);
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
                    let board = unsafe { NSPasteboard::pasteboardWithName(NSPasteboardNameDrag) };
                    let count = board.changeCount();
                    if count != seen {
                        seen = count;
                        if count != baseline {
                            files = files_on(&board);
                            if showing && !files.is_empty() {
                                crate::windows::update_wheel_files(&app, files.clone());
                            }
                        }
                    }
                    if !files.is_empty()
                        && let Some(mode) = wanted_mode()
                    {
                        if !showing {
                            showing = true;
                            let at = mouse_location(&app);
                            crate::windows::show_wheel(&app, files.clone(), mode, at, false);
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
