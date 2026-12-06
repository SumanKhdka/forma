//! Plain Win32 calls used by the Windows shell code. Nothing here knows about Tauri.

use std::path::PathBuf;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND, POINT};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_LBUTTON, VK_MENU, VK_RBUTTON, VK_SHIFT,
};
use windows::Win32::UI::Shell::DROPFILES;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics,
    GetWindowThreadProcessId, HWND_TOPMOST, SM_CXDRAG, SM_CYDRAG, SM_SWAPBUTTON, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, WindowFromPoint,
};

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut core::ffi::c_void)
}

/// Shows a window above everything without activating it, so the app being dragged from keeps
/// focus.
pub fn show_topmost_without_focus(raw: isize) {
    unsafe {
        let _ = SetWindowPos(
            hwnd(raw),
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

/// The pointer in physical screen pixels.
pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

fn key_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Whether the primary mouse button (honouring swapped buttons) is held.
pub fn primary_down() -> bool {
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    key_down(if swapped { VK_RBUTTON.0 } else { VK_LBUTTON.0 })
}

pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

pub fn modifiers() -> Modifiers {
    Modifiers {
        shift: key_down(VK_SHIFT.0),
        ctrl: key_down(VK_CONTROL.0),
        alt: key_down(VK_MENU.0),
    }
}

/// How far the pointer must move before Windows starts a drag.
pub fn drag_threshold() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) }
}

/// The top-level window under a screen point.
pub fn window_at(x: i32, y: i32) -> isize {
    unsafe {
        let w = WindowFromPoint(POINT { x, y });
        GetAncestor(w, GA_ROOT).0 as isize
    }
}

pub fn foreground_window() -> isize {
    unsafe { GetForegroundWindow().0 as isize }
}

pub fn class_name(raw: isize) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(hwnd(raw), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The program file name (for example `explorer.exe`) that owns a window, in lower case.
pub fn program_of(raw: isize) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd(raw), Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(process);
        if !ok {
            return String::new();
        }
        PathBuf::from(String::from_utf16_lossy(&buf[..len as usize]))
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    }
}

/// Windows that hold files you can drag: Explorer folders and the desktop.
pub fn is_file_window(class: &str) -> bool {
    matches!(
        class,
        "CabinetWClass" | "ExploreWClass" | "Progman" | "WorkerW"
    )
}

/// Puts files on the clipboard the way Explorer does (CF_HDROP), so they paste as files.
pub fn copy_files(paths: &[PathBuf]) -> bool {
    let mut list: Vec<u16> = Vec::new();
    for p in paths {
        list.extend(p.as_os_str().to_string_lossy().encode_utf16());
        list.push(0);
    }
    list.push(0);
    let header = std::mem::size_of::<DROPFILES>();
    let bytes = header + list.len() * 2;
    unsafe {
        let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, bytes) else {
            return false;
        };
        let base = GlobalLock(memory) as *mut u8;
        if base.is_null() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        let drop = DROPFILES {
            pFiles: header as u32,
            fWide: true.into(),
            ..Default::default()
        };
        std::ptr::write_unaligned(base as *mut DROPFILES, drop);
        std::ptr::copy_nonoverlapping(list.as_ptr() as *const u8, base.add(header), list.len() * 2);
        let _ = GlobalUnlock(memory);
        if OpenClipboard(None).is_err() {
            let _ = GlobalFree(Some(memory));
            return false;
        }
        let _ = EmptyClipboard();
        let placed = SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(memory.0))).is_ok();
        let _ = CloseClipboard();
        if !placed {
            let _ = GlobalFree(Some(memory));
        }
        placed
    }
}

/// Files selected in an Explorer window, read through the Shell's own scripting interface.
pub fn explorer_selection(window: isize) -> Vec<PathBuf> {
    use std::os::windows::process::CommandExt;
    let script = format!(
        "$ErrorActionPreference='SilentlyContinue';\
         foreach($w in (New-Object -ComObject Shell.Application).Windows()){{\
           if([int64]$w.HWND -eq {window}){{ foreach($i in $w.Document.SelectedItems()){{ $i.Path }} }}\
         }}"
    );
    std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x0800_0000)
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| PathBuf::from(l.trim()))
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default()
}
