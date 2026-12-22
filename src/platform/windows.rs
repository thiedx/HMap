use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    GetDeviceCaps, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, LOGPIXELSX, SRCCOPY,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_END, VK_F1, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9,
    VK_TAB,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetSystemMetrics, GetWindowLongPtrW, SetLayeredWindowAttributes,
    SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, LWA_ALPHA, SM_CXSCREEN,
    SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::detector::CapturedFrame;
use crate::platform::GlobalKeyState;

fn is_vk_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Returns primary monitor dimensions in DPI-scaled logical points for egui/winit.
/// Subtracts 1 physical pixel from height to keep Windows DWM per-pixel alpha active
/// instead of promoting the borderless OpenGL window into opaque exclusive fullscreen.
pub fn primary_monitor_size() -> (f32, f32) {
    unsafe {
        let phys_w = GetSystemMetrics(SM_CXSCREEN).max(1280) as f32;
        let phys_h = (GetSystemMetrics(SM_CYSCREEN).max(720) - 1) as f32;

        let hdc = GetDC(null_mut());
        let dpi = if !hdc.is_null() {
            let d = GetDeviceCaps(hdc, LOGPIXELSX as i32);
            ReleaseDC(null_mut(), hdc);
            d.max(96) as f32
        } else {
            96.0
        };
        let scale = (dpi / 96.0).max(1.0);
        (phys_w / scale, phys_h / scale)
    }
}

/// Poll global key states via standard Win32 GetAsyncKeyState (no hooks, no game memory access).
pub fn poll_global_keys() -> GlobalKeyState {
    GlobalKeyState {
        tab: is_vk_down(VK_TAB),
        f1: is_vk_down(VK_F1),
        f2: is_vk_down(VK_F2),
        f3: is_vk_down(VK_F3),
        f4: is_vk_down(VK_F4),
        f5: is_vk_down(VK_F5),
        f6: is_vk_down(VK_F6),
        f7: is_vk_down(VK_F7),
        f8: is_vk_down(VK_F8),
        f9: is_vk_down(VK_F9),
        end: is_vk_down(VK_END),
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// Enforce Win32 extended window styles for click-through topmost overlay vs interactive editor.
///
/// Crucially calls `SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA)` whenever
/// `WS_EX_LAYERED` is applied so Windows does not leave the layered window invisible
/// (working around emilk/egui#2537 / winit's `set_cursor_hittest` caveat on Windows).
pub fn apply_window_passthrough(window_title: &str, passthrough: bool) {
    let wide = to_wide_null(window_title);
    unsafe {
        let hwnd = FindWindowW(null(), wide.as_ptr());
        if hwnd.is_null() {
            return;
        }
        let mut ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as usize;
        ex_style |= WS_EX_TOPMOST as usize;
        if passthrough {
            ex_style |= (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as usize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        } else {
            ex_style &= !((WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE) as usize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
        }
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
}

/// Capture a screen rectangle via standard Win32 GDI BitBlt from the desktop DC.
/// Pure external desktop screenshot — never opens or reads the game process.
pub fn capture_screen_region(x: i32, y: i32, width: i32, height: i32) -> Option<CapturedFrame> {
    if width < 8 || height < 8 {
        return None;
    }

    unsafe {
        let hdc_screen = GetDC(null_mut());
        if hdc_screen.is_null() {
            return None;
        }

        let hdc_mem = CreateCompatibleDC(hdc_screen);
        if hdc_mem.is_null() {
            ReleaseDC(null_mut(), hdc_screen);
            return None;
        }

        let hbm = CreateCompatibleBitmap(hdc_screen, width, height);
        if hbm.is_null() {
            DeleteDC(hdc_mem);
            ReleaseDC(null_mut(), hdc_screen);
            return None;
        }

        let old_obj = SelectObject(hdc_mem, hbm);
        let blt_ok = BitBlt(hdc_mem, 0, 0, width, height, hdc_screen, x, y, SRCCOPY);

        let result = if blt_ok != 0 {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    // Negative height requests top-down DIB scanlines.
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    biSizeImage: 0,
                    biXPelsPerMeter: 0,
                    biYPelsPerMeter: 0,
                    biClrUsed: 0,
                    biClrImportant: 0,
                },
                bmiColors: [std::mem::zeroed(); 1],
            };

            let pixel_count = (width as usize).checked_mul(height as usize)?;
            let mut bgra = vec![0u8; pixel_count * 4];
            let lines = GetDIBits(
                hdc_mem,
                hbm,
                0,
                height as u32,
                bgra.as_mut_ptr() as *mut _,
                &mut bmi,
                DIB_RGB_COLORS,
            );

            if lines > 0 {
                let mut rgb = Vec::with_capacity(pixel_count * 3);
                for px in bgra.chunks_exact(4) {
                    rgb.push(px[2]); // R
                    rgb.push(px[1]); // G
                    rgb.push(px[0]); // B
                }
                Some(CapturedFrame {
                    width: width as u32,
                    height: height as u32,
                    rgb,
                })
            } else {
                None
            }
        } else {
            None
        };

        SelectObject(hdc_mem, old_obj);
        DeleteObject(hbm);
        DeleteDC(hdc_mem);
        ReleaseDC(null_mut(), hdc_screen);

        result
    }
}
