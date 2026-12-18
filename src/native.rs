use eframe::egui::ColorImage;
use std::{
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::*},
};

pub fn icon5() -> std::sync::Arc<eframe::egui::IconData> {
    static ICON: std::sync::OnceLock<std::sync::Arc<eframe::egui::IconData>> =
        std::sync::OnceLock::new();
    ICON.get_or_init(|| {
        eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/icon5.png")))
            .expect("icon5 PNG")
            .into()
    })
    .clone()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn error(message: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(message).as_ptr(),
            wide("SOBar").as_ptr(),
            MB_ICONERROR,
        );
    }
}

pub fn browse() -> Option<PathBuf> {
    let mut name = vec![0u16; 32768];
    let filter = wide("Programas y scripts\0*.exe;*.bat;*.cmd\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: unsafe { GetForegroundWindow() },
        lpstrFilter: filter.as_ptr(),
        lpstrFile: name.as_mut_ptr(),
        nMaxFile: name.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
        ..Default::default()
    };
    // Buffer and filter live until the modal dialog returns.
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&name[..name.iter().position(|v| *v == 0)?]).into())
}

pub fn menu(window: isize, entries: &[&str]) -> usize {
    let hwnd = window as HWND;
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return 0;
        }
        for (idx, label) in entries.iter().enumerate() {
            AppendMenuW(
                menu,
                if label.is_empty() {
                    MF_SEPARATOR
                } else {
                    MF_STRING
                },
                idx + 1,
                wide(label).as_ptr(),
            );
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let action = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        action as usize
    }
}

const TRAY: u32 = WM_APP + 401;
fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: TRAY,
        // icon5: resource 5 in assets/icon5.rc. Windows owns this shared handle.
        hIcon: unsafe {
            let module = GetWindowLongPtrW(hwnd, GWLP_HINSTANCE) as HINSTANCE;
            LoadImageW(
                module,
                5 as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_SHARED,
            )
        },
        ..Default::default()
    };
    let tip = wide("SOBar");
    data.szTip[..tip.len()].copy_from_slice(&tip);
    data
}

pub fn install_tray(window: isize) -> bool {
    let hwnd = window as HWND;
    unsafe {
        SetWindowSubclass(hwnd, Some(tray_proc), 1, 0) != 0
            && Shell_NotifyIconW(NIM_ADD, &tray_data(hwnd)) != 0
    }
}

pub fn hide(window: isize) {
    unsafe {
        ShowWindow(window as HWND, SW_HIDE);
    }
}

unsafe extern "system" fn tray_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // The subclass belongs to this window and is removed on destruction.
    unsafe {
        if msg == WM_NCHITTEST && CAN_RESIZE.get() {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                let x = l as i16 as i32 - rect.left;
                let y = (l >> 16) as i16 as i32 - rect.top;
                let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd);
                if let Some(hit) = edge(
                    x,
                    y,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    (dpi.max(96) / 16) as i32,
                ) {
                    return hit as LRESULT;
                }
            }
        }
        if msg == WM_EXITSIZEMOVE && CAN_RESIZE.get() {
            FINISHED.set(true);
            InvalidateRect(hwnd, null(), 0);
        }
        if msg == TRAY {
            let action = match l as u32 {
                WM_LBUTTONUP => 1,
                WM_RBUTTONUP => menu(hwnd as isize, &["Mostrar barra", "Ocultar barra", "Salir"]),
                _ => 0,
            };
            match action {
                1 => {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                2 => hide(hwnd as isize),
                3 => {
                    ShowWindow(hwnd, SW_SHOW);
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
                _ => {}
            }
            return 0;
        }
        if msg == WM_NCDESTROY {
            Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
            RemoveWindowSubclass(hwnd, Some(tray_proc), 1);
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

pub fn icon(path: &str) -> Option<ColorImage> {
    let mut info = SHFILEINFOW::default();
    // SHGetFileInfo returns an owned icon. Draw into a top-down 32-bit DIB,
    // copy pixels before restoring and releasing every GDI object.
    unsafe {
        if SHGetFileInfoW(
            wide(path).as_ptr(),
            0,
            &mut info,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        ) == 0
        {
            return None;
        }
        let dc = CreateCompatibleDC(null_mut());
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: 32,
                biHeight: -32,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut ptr = null_mut();
        let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
        let mut image = None;
        if !dc.is_null() && !bitmap.is_null() && !ptr.is_null() {
            let old = SelectObject(dc, bitmap);
            if DrawIconEx(dc, 0, 0, info.hIcon, 32, 32, 0, null_mut(), DI_NORMAL) != 0 {
                GdiFlush();
                let pixels = std::slice::from_raw_parts_mut(ptr.cast::<u8>(), 4096);
                for p in pixels.as_chunks_mut::<4>().0 {
                    p.swap(0, 2);
                }
                if pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0) {
                    image = Some(ColorImage::from_rgba_premultiplied([32, 32], pixels));
                }
            }
            SelectObject(dc, old);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !dc.is_null() {
            DeleteDC(dc);
        }
        DestroyIcon(info.hIcon);
        image
    }
}
pub fn open_config() -> Result<(), String> {
    let path = std::path::absolute("config.json").map_err(|e| e.to_string())?;
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            wide("open").as_ptr(),
            wide(&path.to_string_lossy()).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    if result as isize <= 32 {
        return Err("No se pudo abrir config.json en el editor predeterminado".into());
    }
    Ok(())
}

// The main HWND and its subclass run on the same UI thread.
thread_local! {
    static CAN_RESIZE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
    static FINISHED:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
}

pub fn allow_resize(enabled: bool) {
    CAN_RESIZE.set(enabled);
}
pub fn geometry_changed() -> bool {
    FINISHED.replace(false)
}

fn edge(x: i32, y: i32, w: i32, h: i32, border: i32) -> Option<u32> {
    if x < 0 || y < 0 || x >= w || y >= h {
        return None;
    }
    let left = x < border;
    let right = x >= w - border;
    let top = y < border;
    let bottom = y >= h - border;
    if !(left || right || top || bottom) {
        return None;
    }
    Some(
        match (
            x < 2 * border,
            x >= w - 2 * border,
            y < 2 * border,
            y >= h - 2 * border,
        ) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            _ if left => HTLEFT,
            _ if right => HTRIGHT,
            _ if top => HTTOP,
            _ => HTBOTTOM,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resize_targets() {
        for (x, y, hit) in [
            (0, 0, HTTOPLEFT),
            (359, 0, HTTOPRIGHT),
            (0, 51, HTBOTTOMLEFT),
            (359, 51, HTBOTTOMRIGHT),
            (180, 0, HTTOP),
            (180, 51, HTBOTTOM),
            (0, 24, HTLEFT),
            (359, 24, HTRIGHT),
        ] {
            assert_eq!(edge(x, y, 360, 52, 6), Some(hit));
        }
        assert_eq!(edge(20, 25, 360, 52, 6), None);
    }
}
