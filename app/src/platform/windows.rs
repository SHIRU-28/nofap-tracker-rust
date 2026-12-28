//! Windows backend: native Win32 layered window (per-pixel alpha).
//!
//! softbuffer on Win32 presents via a DIB and ignores the alpha byte, so
//! the crystal widget would render as an opaque slab there. This backend
//! instead uses a `WS_EX_LAYERED` window presented with
//! `UpdateLayeredWindow(ULW_ALPHA)` + `BLENDFUNCTION{AC_SRC_OVER,
//! SourceConstantAlpha=255, AlphaFormat=AC_SRC_ALPHA}` from a reused
//! memory DC / 32bpp top-down DIB section — true per-pixel alpha.
//!
//! Redraw-on-demand, mirroring the Linux/macOS backends: a frame is
//! presented only when dirty (input/resize) or while a bounded Core
//! animation runs. Animation frames are driven by `SetTimer(16ms)`
//! started only while `DrawOutcome.animating` and killed on settle.
//! Idle: message pump blocked in GetMessageW, no timers, no redraws.

use std::ffi::c_void;
use std::mem::size_of;

use tiny_skia::Pixmap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetMonitorInfoW,
    MonitorFromWindow, SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, GDI_ERROR, HBITMAP, HDC, HGDIOBJ, MONITORINFO,
    MONITOR_DEFAULTTOPRIMARY, RGBQUAD,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_F4, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassW,
    SetCursor, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, HWND_TOPMOST, IDC_ARROW, IDC_HAND,
    MSG, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, ULW_ALPHA, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CLOSE, WM_CREATE, WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

/// WM_MOUSELEAVE (0x02A3) is not exported as a named constant by the
/// windows crate in this feature set.
const WM_MOUSELEAVE: u32 = 0x02A3;

use crate::core::{Core, RunOptions};
use crate::render::{LOGICAL_H, LOGICAL_W};

const TIMER_ID: usize = 1;
const TIMER_MS: u32 = 16;
const CLASS_NAME: &str = "NoFapTrackerWidget";

struct WinState {
    core: Core,
    hwnd: HWND,
    mem_dc: HDC,
    dib: HBITMAP,
    dib_bits: *mut u8,
    /// The object selected in mem_dc before our first DIB (restored on cleanup).
    default_obj: HGDIOBJ,
    dib_w: i32,
    dib_h: i32,
    pixmap: Option<Pixmap>,
    scale: f32,
    dirty: bool,
    animating: bool,
    timer_on: bool,
    tracking_leave: bool,
    present_fails: u32,
}

// The state pointer is only ever dereferenced on the thread that created
// the window (GWLP_USERDATA set in WM_NCCREATE), never shared across threads.
unsafe impl Send for WinState {}

impl WinState {
    fn logical_pos(&self, params: LPARAM) -> (f64, f64) {
        let x = (params.0 & 0xFFFF) as u16 as i16 as f64;
        let y = ((params.0 >> 16) & 0xFFFF) as u16 as i16 as f64;
        let s = self.scale.max(0.25) as f64;
        (x / s, y / s)
    }

    fn set_timer(&mut self, on: bool) {
        unsafe {
            if on && !self.timer_on {
                SetTimer(Some(self.hwnd), TIMER_ID, TIMER_MS, None);
                self.timer_on = true;
            } else if !on && self.timer_on {
                let _ = KillTimer(Some(self.hwnd), TIMER_ID);
                self.timer_on = false;
            }
        }
    }

    /// Count a persistent presentation failure; after 3 consecutive
    /// failures stop the animation timer instead of retry-spamming.
    fn note_present_failure(&mut self) {
        self.present_fails += 1;
        if self.present_fails >= 3 {
            self.animating = false;
            self.set_timer(false);
        }
    }

    /// Ensure the DIB section matches (bw, bh); returns bits pointer.
    fn ensure_dib(&mut self, bw: i32, bh: i32) -> Option<*mut u8> {
        if bw == self.dib_w && bh == self.dib_h && !self.dib_bits.is_null() {
            return Some(self.dib_bits);
        }
        unsafe {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: bw,
                    biHeight: -bh, // top-down
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                bmiColors: [RGBQUAD::default()],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let dib = match CreateDIBSection(
                Some(self.mem_dc),
                &mut bmi,
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            ) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("warning: CreateDIBSection failed: {e}");
                    return None;
                }
            };
            if bits.is_null() {
                eprintln!("warning: CreateDIBSection returned null bits");
                let _ = DeleteObject(HGDIOBJ(dib.0));
                return None;
            }
            let old = SelectObject(self.mem_dc, HGDIOBJ(dib.0));
            if old.0 as isize == GDI_ERROR as isize {
                eprintln!("warning: SelectObject(DIB) failed (GDI_ERROR)");
                let _ = DeleteObject(HGDIOBJ(dib.0));
                return None;
            }
            if self.default_obj.0.is_null() {
                self.default_obj = old;
            } else if !old.0.is_null() && old.0 != dib.0 && old.0 != self.default_obj.0 {
                let _ = DeleteObject(old);
            }
            self.dib = dib;
            self.dib_bits = bits as *mut u8;
            self.dib_w = bw;
            self.dib_h = bh;
            Some(self.dib_bits)
        }
    }

    /// Render one frame (if dirty/animating handled by callers) + present.
    fn present(&mut self) {
        let bw = (LOGICAL_W * self.scale).round() as i32;
        let bh = (LOGICAL_H * self.scale).round() as i32;
        if bw <= 0 || bh <= 0 {
            return;
        }
        let Some(bits) = self.ensure_dib(bw, bh) else {
            self.note_present_failure();
            return;
        };
        let mut pix = match self.pixmap.take() {
            Some(p) if p.width() == bw as u32 && p.height() == bh as u32 => p,
            _ => match Pixmap::new(bw as u32, bh as u32) {
                Some(p) => p,
                None => {
                    self.note_present_failure();
                    return;
                }
            },
        };
        let outcome = self.core.render(&mut pix, self.scale);
        self.animating = outcome.animating;
        self.dirty = false;

        // tiny-skia premultiplied RGBA -> DIB memory order BGRA (premultiplied),
        // which is exactly what UpdateLayeredWindow(ULW_ALPHA) expects.
        // Checked byte count: bw/bh derive from OS-supplied DPI, so never
        // let i32 multiplication overflow into a bogus slice length.
        let Some(byte_len) = (bw as usize)
            .checked_mul(bh as usize)
            .and_then(|n| n.checked_mul(4))
        else {
            self.note_present_failure();
            return;
        };
        unsafe {
            let dst = std::slice::from_raw_parts_mut(bits, byte_len);
            for (src, d) in pix.data().chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d[0] = src[2];
                d[1] = src[1];
                d[2] = src[0];
                d[3] = src[3];
            }
        }
        self.pixmap = Some(pix);

        unsafe {
            let mut rect = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut rect);
            let pt_dst = POINT {
                x: rect.left,
                y: rect.top,
            };
            let size = SIZE { cx: bw, cy: bh };
            let pt_src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let present_ok = UpdateLayeredWindow(
                self.hwnd,
                None,
                Some(&pt_dst),
                Some(&size),
                Some(self.mem_dc),
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            if let Err(e) = present_ok {
                eprintln!("warning: UpdateLayeredWindow failed: {e}");
                self.note_present_failure();
                return;
            }
            self.present_fails = 0;
        }
        self.set_timer(self.animating);
    }

    fn cleanup(&mut self) {
        self.set_timer(false);
        unsafe {
            if self.dib.0 != std::ptr::null_mut() {
                // Restore the DC's original object before deleting the DIB
                // (a bitmap cannot be deleted while selected into a DC).
                if !self.default_obj.0.is_null() {
                    SelectObject(self.mem_dc, self.default_obj);
                }
                let dib = std::mem::take(&mut self.dib);
                let _ = DeleteObject(HGDIOBJ(dib.0));
                self.dib_bits = std::ptr::null_mut();
            }
            if self.mem_dc.0 != std::ptr::null_mut() {
                let dc = std::mem::take(&mut self.mem_dc);
                let _ = DeleteDC(dc);
            }
        }
    }
}

fn state_from(h: HWND) -> Option<&'static mut WinState> {
    unsafe {
        let ptr = GetWindowLongPtrW(h, GWLP_USERDATA);
        if ptr == 0 {
            None
        } else {
            Some(&mut *(ptr as *mut WinState))
        }
    }
}

extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Panics must not unwind across the FFI boundary (that aborts). Catch
    // them here instead: quit the message loop and return 0.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        wnd_proc_inner(hwnd, msg, wparam, lparam)
    })) {
        Ok(r) => r,
        Err(_) => {
            eprintln!("error: panic in window procedure; quitting");
            unsafe {
                PostQuitMessage(0);
            }
            LRESULT(0)
        }
    }
}

unsafe fn wnd_proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let cs_ptr = lparam.0 as *const windows::Win32::UI::WindowsAndMessaging::CREATESTRUCTW;
            if cs_ptr.is_null() {
                // Cannot recover the state pointer; accept creation but
                // leave userdata unset (later messages take DefWindowProc).
                return LRESULT(1);
            }
            let cs = &*cs_ptr;
            let state_ptr = cs.lpCreateParams as *mut WinState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
            return LRESULT(1);
        }
        let Some(state) = state_from(hwnd) else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        match msg {
            WM_CREATE => LRESULT(0),
            WM_MOUSEMOVE => {
                if !state.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    if TrackMouseEvent(&mut tme).is_ok() {
                        state.tracking_leave = true;
                    }
                }
                let pos = state.logical_pos(lparam);
                if state.core.on_pointer_move(pos) {
                    // Pointing hand over interactive elements (QML
                    // MouseAreas all use PointingHandCursor).
                    unsafe {
                        let name = if state.core.hover_in {
                            IDC_HAND
                        } else {
                            IDC_ARROW
                        };
                        if let Ok(cur) = LoadCursorW(None, name) {
                            SetCursor(Some(cur));
                        }
                    }
                    state.dirty = true;
                    state.present();
                }
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                state.tracking_leave = false;
                if state.core.on_pointer_leave() {
                    unsafe {
                        if let Ok(cur) = LoadCursorW(None, IDC_ARROW) {
                            SetCursor(Some(cur));
                        }
                    }
                    state.dirty = true;
                    state.present();
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let pos = state.logical_pos(lparam);
                // Mirror linux.rs: action (persistence inside Core) then
                // redraw; no hit still redraws for the pressed visual.
                if let Some(action) = state.core.on_press(pos) {
                    state.core.handle_action(action, pos);
                }
                state.dirty = true;
                state.present();
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                state.core.on_release();
                state.dirty = true;
                state.present();
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                // HIWORD(wparam) is the wheel delta (WHEEL_DELTA=120/notch).
                // Positive delta (wheel up/forward) -> +1 month, the same
                // sign convention as linux.rs Axis and winit_soft.
                let delta = ((wparam.0 >> 16) & 0xFFFF) as u16 as i16 as f64;
                if state.core.on_axis(delta, 0) {
                    state.dirty = true;
                    state.present();
                }
                LRESULT(0)
            }
            WM_TIMER => {
                if wparam.0 == TIMER_ID as usize && state.animating {
                    state.present();
                }
                LRESULT(0)
            }
            WM_DPICHANGED => {
                // wparam low word = new X DPI; lparam = suggested RECT*.
                let dpi = (wparam.0 & 0xFFFF) as u32;
                if dpi != 0 {
                    state.scale = dpi as f32 / 96.0;
                }
                let rect_ptr = lparam.0 as *const RECT;
                if !rect_ptr.is_null() {
                    let rect = &*rect_ptr;
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        rect.left,
                        rect.top,
                        rect.right - rect.left,
                        rect.bottom - rect.top,
                        SWP_NOACTIVATE,
                    );
                }
                state.dirty = true;
                state.present();
                LRESULT(0)
            }
            WM_CLOSE => {
                // Alt+F4 / system close: destroy the window; WM_DESTROY
                // then posts the quit message.
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                // Belt-and-braces Alt+F4 (normally delivered as WM_CLOSE).
                if wparam.0 == VK_F4.0 as usize && GetKeyState(VK_MENU.0 as i32) < 0 {
                    let _ = DestroyWindow(hwnd);
                    LRESULT(0)
                } else {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                }
            }
            WM_DESTROY => {
                state.set_timer(false);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Entry point for the Windows backend. Blocks in the message loop until
/// the window is destroyed; returns normally (exit 0) on WM_QUIT.
pub fn run(opts: &RunOptions) {
    let core = match Core::load(opts) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };

    // Per-monitor DPI awareness (best effort; failure just means we keep
    // the system scaling the process already has).
    #[allow(unused_unsafe)]
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }

    let state_ptr: *mut WinState = Box::into_raw(Box::new(WinState {
        core,
        hwnd: HWND::default(),
        mem_dc: HDC::default(),
        dib: HBITMAP::default(),
        dib_bits: std::ptr::null_mut(),
        default_obj: HGDIOBJ::default(),
        dib_w: 0,
        dib_h: 0,
        pixmap: None,
        scale: 1.0,
        dirty: true,
        animating: false,
        timer_on: false,
        tracking_leave: false,
        present_fails: 0,
    }));

    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_inner(state_ptr, opts)));
    match result {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            eprintln!("error: {e}");
            unsafe {
                let mut state = Box::from_raw(state_ptr);
                state.cleanup();
            }
            std::process::exit(1);
        }
        Err(_) => {
            eprintln!("error: windows backend panicked");
            // Best-effort cleanup before exit (state may be mid-frame;
            // destroying the window posts WM_DESTROY -> quit, harmless).
            unsafe {
                let mut state = Box::from_raw(state_ptr);
                state.cleanup();
                if !state.hwnd.0.is_null() {
                    let _ = DestroyWindow(state.hwnd);
                }
            }
            std::process::exit(1);
        }
    }
    unsafe {
        let mut state = Box::from_raw(state_ptr);
        state.cleanup();
    }
}

fn run_inner(state_ptr: *mut WinState, opts: &RunOptions) -> Result<(), String> {
    unsafe {
        let hmodule =
            GetModuleHandleW(PCWSTR::null()).map_err(|e| format!("GetModuleHandleW: {e}"))?;
        let instance = HINSTANCE(hmodule.0);

        let class_name = wide(CLASS_NAME);
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: instance,
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        // 0 atom = failure (incl. already-registered); CreateWindowExW
        // below surfaces any real problem.
        let _ = RegisterClassW(&wc);

        let title = wide("NoFap Tracker");
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(
                WS_EX_LAYERED.0 | WS_EX_TOPMOST.0 | WS_EX_TOOLWINDOW.0 | WS_EX_NOACTIVATE.0,
            ),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WINDOW_STYLE(WS_POPUP.0),
            0,
            0,
            LOGICAL_W as i32,
            LOGICAL_H as i32,
            None,
            None,
            Some(instance),
            Some(state_ptr as *const c_void),
        )
        .map_err(|e| format!("CreateWindowExW: {e}"))?;

        {
            let state = &mut *state_ptr;
            state.hwnd = hwnd;
            let dpi = GetDpiForWindow(hwnd);
            if dpi != 0 {
                state.scale = dpi as f32 / 96.0;
            }
            state.mem_dc = CreateCompatibleDC(None);
            if state.mem_dc.0.is_null() {
                return Err("CreateCompatibleDC returned null".to_string());
            }
        }

        // Position: corner of the primary monitor's work area.
        let state = &mut *state_ptr;
        let bw = (LOGICAL_W * state.scale).round() as i32;
        let bh = (LOGICAL_H * state.scale).round() as i32;
        let margin = (10.0 * state.scale).round() as i32;
        let (x, y) = {
            let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let work = mi.rcWork;
                match opts.anchor.as_str() {
                    "bottom-right" => (work.right - bw - margin, work.bottom - bh - margin),
                    "top-left" => (work.left + margin, work.top + margin),
                    "bottom-left" => (work.left + margin, work.bottom - bh - margin),
                    _ => (work.right - bw - margin, work.top + margin),
                }
            } else {
                (100, 100)
            }
        };
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            bw,
            bh,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        state.dirty = true;
        state.present();

        let mut msg = MSG::default();
        loop {
            let r = GetMessageW(&mut msg, None, 0, 0);
            if r.0 <= 0 {
                break; // 0 = WM_QUIT, -1 = error
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}
