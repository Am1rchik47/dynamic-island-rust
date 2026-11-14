use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, VK_I, VK_R, VK_S, VK_SPACE, VK_T,
};

fn register_hotkeys(hwnd: i32) {
    let ctrl_alt = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0 | MOD_NOREPEAT.0);
    
    // The problem is that RegisterHotKey can fail for various reasons:
    // - The hotkey is already registered (by Windows or another app)
    // - The application doesn't have focus
    // - Invalid combination
    
    // Windows error 1409 means "Another application has already registered a hot key"
    // This specifically happens with Alt+Space which is used by Windows for task switching
    
    // Check if Alt+Space is already registered
    unsafe {
        let result = RegisterHotKey(hwnd as _, 1, MOD_ALT.0 | MOD_NOREPEAT.0, VK_SPACE.0 as u32);
        println!("RegisterHotKey result: {}", result.is_ok());
    }
}

fn main() {
    register_hotkeys(0);
}