//! The shape of the frosted glass.
//!
//! The blur that Windows puts behind a window covers the whole rectangle of
//! the window, but the island only fills a rounded part of it: the pill sits at
//! the top, centred, and is smaller than the window. A window region cuts the
//! window, blur included, down to the shape of the island.
//!
//! The handles come in as plain integers so the caller does not have to use the
//! same version of the `windows` crate as this one.

use std::ffi::c_void;

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, HGDIOBJ, HRGN};
use windows::Win32::UI::WindowsAndMessaging::SetWindowRgn;

use crate::error::{win_err, Result};

/// Cut the window down to a rounded rectangle.
///
/// The rectangle is in pixels, from the top left corner of the window. `radius`
/// is the radius of the corners, not the diameter.
pub fn clip_rounded(
    hwnd: isize,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    radius: i32,
) -> Result<()> {
    unsafe {
        let hwnd = HWND(hwnd as *mut c_void);
        // The far edges of a region are exclusive, hence the `+ 1`; the corner
        // call takes the width and the height of the ellipse, hence `* 2`.
        let region =
            CreateRoundRectRgn(x, y, x + width + 1, y + height + 1, radius * 2, radius * 2);
        if region.0.is_null() {
            return Err(win_err("CreateRoundRectRgn"));
        }
        // After a successful call the window owns the region and frees it.
        if SetWindowRgn(hwnd, region, true) == 0 {
            let _ = DeleteObject(HGDIOBJ(region.0));
            return Err(win_err("SetWindowRgn"));
        }
    }
    Ok(())
}

/// Give the window its whole rectangle back.
pub fn clear_clip(hwnd: isize) {
    unsafe {
        let hwnd = HWND(hwnd as *mut c_void);
        let _ = SetWindowRgn(hwnd, HRGN(std::ptr::null_mut()), true);
    }
}
