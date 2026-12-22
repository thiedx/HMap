use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
    GetDeviceCaps, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, LOGPIXELSX, SRCCOPY,
};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowW, GetForegroundWindow, GetSystemMetrics, GetWindow,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
    IsWindow, IsWindowVisible, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, GWL_EXSTYLE, GW_HWNDPREV, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, LWA_ALPHA,
    SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOREDRAW,
    SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

use crate::detector::CapturedFrame;
use crate::model::KeyCode;

struct OverlayWatchdog {
    hwnd_raw: isize,
    last_fg_raw: isize,
    last_check: Option<Instant>,
    burst_until: Option<Instant>,
    last_cycle: Option<Instant>,
}

impl OverlayWatchdog {
    const fn new() -> Self {
        Self {
            hwnd_raw: 0,
            last_fg_raw: 0,
            last_check: None,
            burst_until: None,
            last_cycle: None,
        }
    }
}

static WATCHDOG: Mutex<OverlayWatchdog> = Mutex::new(OverlayWatchdog::new());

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

/// Poll any user-configured key via standard Win32 GetAsyncKeyState (no hooks, no game memory access).
pub fn is_key_down(key: KeyCode) -> bool {
    is_vk_down(key.to_vk())
}

pub fn is_escape_down() -> bool {
    is_vk_down(VK_ESCAPE)
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

struct EnumSearch {
    target_pid: u32,
    target_title: Vec<u16>,
    exact_match: HWND,
    fallback_match: HWND,
}

unsafe extern "system" fn enum_own_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let search = &mut *(lparam as *mut EnumSearch);
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid != search.target_pid {
        return 1;
    }
    let mut buf = [0u16; 256];
    let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
    if len > 0 && &buf[..len] == search.target_title.as_slice() {
        search.exact_match = hwnd;
        return 0;
    }
    if search.fallback_match.is_null() && IsWindowVisible(hwnd) != 0 {
        search.fallback_match = hwnd;
    }
    1
}

unsafe fn resolve_own_hwnd(window_title: &str, cached_raw: &mut isize) -> HWND {
    if *cached_raw != 0 {
        let h = *cached_raw as HWND;
        if IsWindow(h) != 0 {
            return h;
        }
        *cached_raw = 0;
    }

    let title_no_null: Vec<u16> = OsStr::new(window_title).encode_wide().collect();
    let mut search = EnumSearch {
        target_pid: GetCurrentProcessId(),
        target_title: title_no_null,
        exact_match: null_mut(),
        fallback_match: null_mut(),
    };
    EnumWindows(Some(enum_own_window_proc), &mut search as *mut EnumSearch as LPARAM);

    let hwnd = if !search.exact_match.is_null() {
        search.exact_match
    } else if !search.fallback_match.is_null() {
        search.fallback_match
    } else {
        let wide = to_wide_null(window_title);
        FindWindowW(null(), wide.as_ptr())
    };

    if !hwnd.is_null() {
        *cached_raw = hwnd as isize;
    }
    hwnd
}

/// Apply Win32 extended styles directly without relying on winit's `set_cursor_hittest`
/// (which overwrites GWL_EXSTYLE and strips WS_EX_NOACTIVATE / WS_EX_TOOLWINDOW).
/// Returns true if any extended style bit was modified.
unsafe fn ensure_window_styles(hwnd: HWND, passthrough: bool) -> bool {
    let cur = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as usize;
    let mut desired = cur;
    desired |= WS_EX_TOPMOST as usize;

    if passthrough {
        desired |= (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as usize;
        desired &= !(WS_EX_APPWINDOW as usize);
    } else {
        desired &= !((WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as usize);
        desired |= WS_EX_APPWINDOW as usize;
    }

    if desired != cur {
        let was_layered = (cur & (WS_EX_LAYERED as usize)) != 0;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, desired as isize);
        if passthrough && !was_layered {
            // Keep layered OpenGL/DWM window visible (works around emilk/egui#2537).
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        }
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
        return true;
    }

    false
}

/// Returns true if the active foreground window or another large visible window
/// is currently stacked above our overlay in the Windows Z-order.
unsafe fn is_covered_by_visible_window(our_hwnd: HWND, fg_hwnd: HWND) -> bool {
    let mut cur = GetWindow(our_hwnd, GW_HWNDPREV);
    let mut steps = 0;
    while !cur.is_null() && steps < 64 {
        steps += 1;
        if cur != our_hwnd && IsWindowVisible(cur) != 0 && IsIconic(cur) == 0 {
            if !fg_hwnd.is_null() && cur == fg_hwnd {
                return true;
            }
            let mut rect: RECT = std::mem::zeroed();
            if GetWindowRect(cur, &mut rect) != 0 {
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                // Ignore small helper/IME windows and thin taskbars; catch games & app windows.
                if w >= 300 && h >= 200 {
                    return true;
                }
            }
        }
        cur = GetWindow(cur, GW_HWNDPREV);
    }
    false
}

/// Raise our overlay window above games (including CryEngine borderless windows that re-assert
/// topmost on focus) WITHOUT stealing mouse or keyboard focus from the game.
unsafe fn promote_topmost_noactivate(hwnd: HWND, fg_hwnd: HWND, allow_cycle: bool) -> bool {
    if IsIconic(hwnd) != 0 || IsWindowVisible(hwnd) == 0 {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }

    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    if !is_covered_by_visible_window(hwnd, fg_hwnd) {
        return false;
    }

    // Move explicitly to the top of the topmost band without leaving topmost.
    SetWindowPos(
        hwnd,
        HWND_TOP,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    if !is_covered_by_visible_window(hwnd, fg_hwnd) || !allow_cycle {
        return false;
    }

    // Throttled zero-redraw cycle breaks Windows DWM topmost caching when a borderless
    // fullscreen game promotes itself above existing topmost windows.
    SetWindowPos(
        hwnd,
        HWND_NOTOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOREDRAW,
    );
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    true
}

/// Enforce Win32 extended window styles for click-through topmost overlay vs interactive control panel.
pub fn apply_window_passthrough(window_title: &str, passthrough: bool) {
    maintain_overlay_window(window_title, passthrough, true);
}

/// Continuous lightweight Win32 Z-order & extended-style watchdog called every frame.
/// Immediately re-promotes the overlay above games whenever the user clicks into the game
/// (foreground window changes), presses Tab (`force_topmost`), or another visible window
/// rises above our overlay in Z-order — without ever stealing focus from the game.
pub fn maintain_overlay_window(window_title: &str, passthrough: bool, force_topmost: bool) {
    let Ok(mut state) = WATCHDOG.lock() else {
        return;
    };

    unsafe {
        let hwnd = resolve_own_hwnd(window_title, &mut state.hwnd_raw);
        if hwnd.is_null() {
            return;
        }

        let now = Instant::now();
        let fg = GetForegroundWindow();
        let fg_raw = fg as isize;
        let fg_changed = fg_raw != state.last_fg_raw;
        if fg_changed {
            state.last_fg_raw = fg_raw;
            // After clicking into a game (e.g. Hunt: Showdown), CryEngine may re-assert its own
            // window Z-order 30–300ms later; keep checking rapidly for 600ms to stay above it.
            state.burst_until = Some(now + Duration::from_millis(600));
        }

        let in_burst = state.burst_until.map(|until| now < until).unwrap_or(false);
        let check_interval = if in_burst {
            Duration::from_millis(50)
        } else {
            Duration::from_millis(160)
        };
        let due = state
            .last_check
            .map(|t| now.duration_since(t) >= check_interval)
            .unwrap_or(true);

        if !force_topmost && !fg_changed && !due {
            return;
        }
        state.last_check = Some(now);

        let style_changed = ensure_window_styles(hwnd, passthrough);
        let covered = is_covered_by_visible_window(hwnd, fg);
        if force_topmost
            || fg_changed
            || style_changed
            || covered
            || IsIconic(hwnd) != 0
            || IsWindowVisible(hwnd) == 0
        {
            if passthrough && (force_topmost || style_changed) {
                SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
            let allow_cycle = state
                .last_cycle
                .map(|t| now.duration_since(t) >= Duration::from_millis(900))
                .unwrap_or(true);
            if promote_topmost_noactivate(hwnd, fg, allow_cycle) {
                state.last_cycle = Some(now);
            }
        }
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
                    rgb.push(px[2]);
                    rgb.push(px[1]);
                    rgb.push(px[0]);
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
