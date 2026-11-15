//! Taking a picture of the screen.
//!
//! The picture is grabbed with GDI, the same way the screen recorder of
//! Windows does it, and written as a bitmap file. Nothing is uploaded and
//! nothing is left running in the background.

use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};

use crate::error::{win_err, Result};

/// A picture of the screen.
pub struct Screen {
    /// The pixels, four bytes per pixel, blue green red alpha.
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

/// Take a picture of the whole screen.
pub fn capture() -> Result<Screen> {
    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            return Err(win_err("GetSystemMetrics"));
        }
        capture_region(0, 0, width as u32, height as u32)
    }
}

/// Take a picture of one part of the screen.
pub fn capture_region(x: i32, y: i32, width: u32, height: u32) -> Result<Screen> {
    unsafe {
        let screen_dc = GetDC(None);
        if screen_dc.0.is_null() {
            return Err(win_err("GetDC"));
        }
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
        bi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bitmap = match CreateDIBSection(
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
        let old = SelectObject(mem_dc, windows::Win32::Graphics::Gdi::HGDIOBJ(bitmap.0));

        let copied = BitBlt(
            mem_dc,
            0,
            0,
            width as i32,
            height as i32,
            screen_dc,
            x,
            y,
            SRCCOPY,
        );

        // The pixels have to be read while the bitmap is still alive: once it
        // is deleted, `bits` points at freed memory.
        let len = (width as usize) * (height as usize) * 4;
        let mut pixels = vec![0u8; len];
        if !bits.is_null() {
            std::ptr::copy_nonoverlapping(bits as *const u8, pixels.as_mut_ptr(), len);
        }

        // Put the bitmap the context had back, then throw ours away.
        SelectObject(mem_dc, old);
        let _ = DeleteObject(windows::Win32::Graphics::Gdi::HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem_dc);
        let _ = ReleaseDC(None, screen_dc);

        copied.map_err(|_| win_err("BitBlt"))?;

        Ok(Screen {
            pixels,
            width,
            height,
        })
    }
}

/// Write a picture as a bitmap file.
///
/// The file has an alpha channel that is filled with 255, so that every
/// program shows it the way it was taken.
pub fn save_bmp(path: &Path, screen: &Screen) -> Result<()> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let stride = screen.width as usize * 4;
    let mut file = std::fs::File::create(path).map_err(|e| {
        crate::error::Error::new(format!("the picture could not be written: {e}"))
    })?;
    use std::io::Write;

    let pixel_bytes = (stride * screen.height as usize) as u32;
    let header = 14 + 40;
    let mut bitmap = Vec::with_capacity(header as usize + pixel_bytes as usize);
    bitmap.extend_from_slice(b"BM");
    bitmap.extend_from_slice(&(header + pixel_bytes).to_le_bytes());
    bitmap.extend_from_slice(&0u32.to_le_bytes());
    bitmap.extend_from_slice(&header.to_le_bytes());

    // The header of the picture itself.
    bitmap.extend_from_slice(&40u32.to_le_bytes());
    bitmap.extend_from_slice(&(screen.width as i32).to_le_bytes());
    bitmap.extend_from_slice(&(screen.height as i32).to_le_bytes());
    bitmap.extend_from_slice(&1u16.to_le_bytes());
    bitmap.extend_from_slice(&32u16.to_le_bytes());
    bitmap.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    bitmap.extend_from_slice(&pixel_bytes.to_le_bytes());
    bitmap.extend_from_slice(&[0u8; 16]);

    // A bitmap file is written from the bottom row up.
    for row in (0..screen.height as usize).rev() {
        let start = row * stride;
        let line = &screen.pixels[start..start + stride];
        for chunk in line.chunks_exact(4) {
            // The picture is blue green red alpha, the file wants red green blue.
            bitmap.extend_from_slice(&[chunk[2], chunk[1], chunk[0], 255]);
        }
    }

    file.write_all(&bitmap)
        .map_err(|e| crate::error::Error::new(format!("the picture could not be written: {e}")))
}

/// The folder the pictures are put in.
pub fn pictures_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Pictures").join("Atoll")
}

/// The name of a new picture, made of the current time.
pub fn new_file_name() -> String {
    let now = atoll_core::models::LocalTime::now();
    format!(
        "atoll-{:04}-{:02}-{:02}-{:02}{:02}{:02}.bmp",
        now.year, now.month, now.day, now.hour, now.minute, now.second
    )
}

/// Take a picture of the screen and write it into the pictures folder.
pub fn save_to_pictures() -> Result<PathBuf> {
    let screen = capture()?;
    let path = pictures_dir().join(new_file_name());
    save_bmp(&path, &screen)?;
    Ok(path)
}

/// Open a file with the program the system likes best.
pub fn open_file(path: &Path) -> bool {
    let wide: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().collect();
    let mut wide = wide;
    wide.push(0);
    unsafe {
        let result = windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR::null(),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
        );
        !result.0.is_null()
    }
}

/// The window the island belongs to; used for the screenshot of one window.
pub fn window_rect(hwnd: HWND) -> Option<(i32, i32, u32, u32)> {
    unsafe {
        let mut rect = windows::Win32::Foundation::RECT::default();
        if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }
        let width = (rect.right - rect.left).max(1) as u32;
        let height = (rect.bottom - rect.top).max(1) as u32;
        Some((rect.left, rect.top, width, height))
    }
}
