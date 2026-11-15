//! The island's window: a layered, always-on-top, tool-window that shows a
//! picture the app draws itself.
//!
//! The window has no background of its own. Every frame the app draws a RGBA
//! picture and hands it over; Windows puts it on the screen with per-pixel
//! transparency, so the rounded island has real soft edges and clicks fall
//! through the transparent parts without any extra work.

use std::ffi::c_void;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    COLORREF, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, DIB_RGB_COLORS,
    GET_STOCK_OBJECT_FLAGS, HBRUSH, HGDIOBJ,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::error::{win_err, Result};

/// The message the window sends when the user clicked the tray icon.
pub const WM_TRAY: u32 = 0x8001;
/// The message the window sends when the tray icon was clicked with the right button.
pub const WM_TRAY_MENU: u32 = 0x8002;
/// The message the window sends when a global hotkey was pressed.
pub const WM_HOTKEY_MSG: u32 = 0x8003;
/// The message the window sends when the clipboard changed.
pub const WM_CLIPBOARD_MSG: u32 = 0x8004;

/// What the window needs to know about itself.
pub struct WindowInit {
    /// Called for every message. The return value is passed to Windows.
    pub on_message: Box<dyn FnMut(HWND, u32, WPARAM, LPARAM) -> LRESULT + Send>,
}

struct WindowState {
    on_message: Box<dyn FnMut(HWND, u32, WPARAM, LPARAM) -> LRESULT + Send>,
}

/// A handle to the island's window.
///
/// It is only ever used from the thread that made the window, but it is handed
/// to the message handler, which lives somewhere else.
pub struct WindowHandle(HWND);

// The handle only points at a window of this thread.
unsafe impl Send for WindowHandle {}

impl WindowHandle {
    /// The window handle itself.
    pub fn raw(&self) -> HWND {
        self.0
    }

    /// Show or hide the island.
    pub fn set_visible(&self, visible: bool) {
        unsafe {
            let _ = ShowWindow(self.0, if visible { SW_SHOW } else { SW_HIDE });
        }
    }

    /// Whether the island is on screen.
    pub fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.0).as_bool() }
    }

    /// Put the island back on top of other windows.
    pub fn keep_topmost(&self) {
        unsafe {
            let _ = SetWindowPos(
                self.0,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOOWNERZORDER,
            );
        }
    }

    /// Draw a picture on the screen.
    ///
    /// `pixels` holds `width * height` BGRA pixels, top row first. The picture
    /// is placed at `x`, `y` in screen pixels.
    pub fn present(
        &self,
        pixels: &[u8],
        width: u32,
        height: u32,
        x: i32,
        y: i32,
    ) -> Result<()> {
        unsafe {
            if pixels.len() < (width as usize) * (height as usize) * 4 {
                return Err(win_err("present: the picture is too small"));
            }
            let screen_dc = GetDC(None);
            if screen_dc.0.is_null() {
                return Err(win_err("GetDC"));
            }

            // A memory device context with a picture of our own.
            let mem_dc = CreateCompatibleDC(screen_dc);
            if mem_dc.0.is_null() {
                let _ = ReleaseDC(None, screen_dc);
                return Err(win_err("CreateCompatibleDC"));
            }

            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = width as i32;
            bi.bmiHeader.biHeight = -(height as i32); // top-down
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = windows::Win32::Graphics::Gdi::BI_RGB.0;

            let mut bits: *mut c_void = std::ptr::null_mut();
            let mem = match CreateDIBSection(
                mem_dc,
                &bi,
                DIB_RGB_COLORS,
                &mut bits,
                HANDLE(std::ptr::null_mut()),
                0,
            ) {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    let _ = DeleteDC(mem_dc);
                    let _ = ReleaseDC(None, screen_dc);
                    return Err(e.into());
                }
            };
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
            let _ = SelectObject(mem_dc, HGDIOBJ(mem.0));

            // Put the picture on the layered window.
            let size = SIZE {
                cx: width as i32,
                cy: height as i32,
            };
            let source = POINT { x: 0, y: 0 };
            let dest = POINT { x, y };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let result = UpdateLayeredWindow(
                self.0,
                screen_dc,
                Some(&dest),
                Some(&size),
                mem_dc,
                Some(&source),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );

            let _ = DeleteObject(HGDIOBJ(mem.0));
            let _ = DeleteDC(mem_dc);
            let _ = ReleaseDC(None, screen_dc);

            // The picture is only pushed to the screen. Raising the window on
            // every frame is not done here: it costs a z-order change and a
            // repaint for nothing, and the window is topmost from the start.
            result?;
            Ok(())
        }
    }
}

/// The island's window.
pub struct IslandWindow {
    hwnd: HWND,
}

/// The window procedure. Windows calls it with the pointer the create call
/// gave us.
unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let create = &*(lparam.0 as *const CREATESTRUCTW);
            let state = create.lpCreateParams as *mut WindowState;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);
        }

        let stored = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if stored != 0 {
            let state = &mut *(stored as *mut WindowState);
            return (state.on_message)(hwnd, msg, wparam, lparam);
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

/// Register the window class. Done once per process.
pub fn register_class() -> Result<()> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class_name = w!("AtollIslandWindow");
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(window_proc);
        wc.hInstance = instance.into();
        wc.lpszClassName = class_name;
        wc.hCursor = LoadCursorW(None, IDC_ARROW)?;
        wc.hbrBackground = HBRUSH(
            windows::Win32::Graphics::Gdi::GetStockObject(GET_STOCK_OBJECT_FLAGS(5)).0,
        );
        let result = RegisterClassW(&wc);
        if result == 0 {
            let err = windows::Win32::Foundation::GetLastError();
            eprintln!("[atoll] RegisterClassW error: {err:?}");
            if err != windows::Win32::Foundation::ERROR_CLASS_ALREADY_EXISTS {
                return Err(win_err("RegisterClassW"));
            }
        }
    }
    Ok(())
}

impl IslandWindow {
    /// Create the window. The window starts hidden.
    pub fn new(init: WindowInit) -> Result<IslandWindow> {
        register_class()?;
        unsafe {
            let instance = GetModuleHandleW(None)?;
            let state = Box::new(WindowState {
                on_message: init.on_message,
            });
            let state_ptr = Box::into_raw(state);

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE_FLAGS,
                w!("AtollIslandWindow"),
                w!("Atoll"),
                WS_POPUP,
                0,
                0,
                400,
                60,
                None,
                None,
                HINSTANCE::from(instance),
                Some(state_ptr as *const c_void),
            );
            match hwnd {
                Ok(hwnd) => Ok(IslandWindow { hwnd }),
                Err(e) => {
                    eprintln!("[atoll] the window could not be made: {e}");
                    Err(e.into())
                }
            }
        }
    }

    /// The window handle.
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// A handle that can be given to the message handler.
    pub fn handle(&self) -> WindowHandle {
        WindowHandle(self.hwnd)
    }
}

impl Drop for IslandWindow {
    fn drop(&mut self) {
        unsafe {
            // Take the callback out before the window goes away: DestroyWindow
            // sends messages, and the window procedure must not read a pointer
            // that has already been freed.
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA);
            if ptr != 0 {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                let _ = Box::from_raw(ptr as *mut WindowState);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// The window styles the island needs: on top of everything, no taskbar button,
/// able to fade, not in the Alt+Tab list.
const WINDOW_EX_STYLE_FLAGS: WINDOW_EX_STYLE =
    WINDOW_EX_STYLE(WS_EX_LAYERED.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0);

/// The window's own class name.
pub const CLASS_NAME: PCWSTR = w!("AtollIslandWindow");
