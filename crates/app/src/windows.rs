//! What Windows needs done to the window that GPUI leaves undone. Elsewhere these do nothing.

/// Look after `window` from now on. Call it once, as the window is made.
#[cfg(windows)]
pub fn look_after(window: &gpui_kit::Window, dark: bool) {
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    let Some(hwnd) = handle(window) else { return };
    // SAFETY: the window is this thread's own, and `ours` keeps no data of its own.
    if unsafe { SetWindowSubclass(hwnd, Some(ours), 1, 0) } == 0 {
        log::warn!("couldn't look after the window");
    }
    title_bar(window, dark);
}

/// Dark or light window edges, to go with the theme: Windows' own setting is another matter, and gave a
/// dark Lorewright a white title bar.
#[cfg(windows)]
pub fn title_bar(window: &gpui_kit::Window, dark: bool) {
    DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
    if let Some(hwnd) = handle(window) {
        colour(hwnd);
    }
}

#[cfg(not(windows))]
pub fn look_after(_: &gpui_kit::Window, _dark: bool) {}
#[cfg(not(windows))]
pub fn title_bar(_: &gpui_kit::Window, _dark: bool) {}

#[cfg(windows)]
static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
fn handle(window: &gpui_kit::Window) -> Option<windows_sys::Win32::Foundation::HWND> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    // By the trait's name, as GPUI's window has a handle of its own that is called the same.
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as _),
        _ => None,
    }
}

#[cfg(windows)]
fn colour(hwnd: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    let dark = i32::from(DARK.load(std::sync::atomic::Ordering::Relaxed));
    // SAFETY: the value is a BOOL, of the size given. A Windows without it says so and does nothing.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            size_of::<i32>() as u32,
        );
    }
}

/// The window's messages on their way to GPUI.
#[cfg(windows)]
unsafe extern "system" fn ours(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    w: windows_sys::Win32::Foundation::WPARAM,
    l: windows_sys::Win32::Foundation::LPARAM,
    _: usize,
    _: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    use windows_sys::Win32::UI::WindowsAndMessaging::{SIZE_MINIMIZED, WM_SETTINGCHANGE, WM_SIZE};
    static WAS_MINIMIZED: AtomicBool = AtomicBool::new(false);
    // SAFETY: passes on what Windows gave.
    let answer = unsafe { DefSubclassProc(hwnd, message, w, l) };
    match message {
        WM_SIZE => {
            let minimized = w == SIZE_MINIMIZED as usize;
            // GPUI doesn't give its picture the new size when a minimised window comes back, so one that
            // comes back at another size (maximised, say) was drawn in a corner. Told twice, it does.
            if WAS_MINIMIZED.swap(minimized, Ordering::Relaxed) && !minimized {
                // SAFETY: as above.
                return unsafe { DefSubclassProc(hwnd, message, w, l) };
            }
        }
        // GPUI follows Windows' setting here.
        WM_SETTINGCHANGE => colour(hwnd),
        _ => {}
    }
    answer
}
