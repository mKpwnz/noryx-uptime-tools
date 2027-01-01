//! GPUI draws the header; explicit asynchronous Windows commands operate this window.
use anyhow::{Result, ensure};
use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{mem::size_of, ptr::null};
use windows_sys::Win32::{
    Foundation::*, Graphics::Dwm::DwmSetWindowAttribute, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};

#[path = "window/work_area.rs"]
mod work_area;

fn native_style(current: isize) -> isize {
    (current & !(WS_CAPTION as isize))
        | WS_SYSMENU as isize
        | WS_THICKFRAME as isize
        | WS_MINIMIZEBOX as isize
        | WS_MAXIMIZEBOX as isize
}

pub fn icons_available() -> bool {
    // SAFETY: resource 1 is embedded at build time; shared icons remain owned by the module.
    unsafe {
        let module = GetModuleHandleW(null());
        !module.is_null()
            && !LoadImageW(module, 1usize as _, IMAGE_ICON, 32, 32, LR_SHARED).is_null()
            && !LoadImageW(module, 1usize as _, IMAGE_ICON, 16, 16, LR_SHARED).is_null()
    }
}

/// Reveal an initialized window after its startup surface finishes.
pub fn show_prepared(window: &Window) {
    if let Ok(native) = HasWindowHandle::window_handle(window)
        && let RawWindowHandle::Win32(handle) = native.as_raw()
    {
        // SAFETY: this live GPUI window owns the handle throughout the call.
        unsafe {
            ShowWindowAsync(handle.hwnd.get() as HWND, SW_SHOW);
        }
        window.activate_window();
    }
}

pub fn configure(window: &Window) -> Result<()> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow::anyhow!("Cannot access native window: {error:?}"))?
        .as_raw()
    else {
        anyhow::bail!("A native Windows window is required");
    };
    let hwnd = handle.hwnd.get() as HWND;
    ensure!(
        !hwnd.is_null() && icons_available(),
        "Native window or embedded NORYX icon is missing"
    );
    // SAFETY: HWND belongs to this GPUI window. GPUI retains non-client hit tests; the bounds hook only constrains maximization.
    unsafe {
        work_area::install(hwnd)?;
        let style = native_style(GetWindowLongPtrW(hwnd, GWL_STYLE));
        SetLastError(0);
        let previous = SetWindowLongPtrW(hwnd, GWL_STYLE, style);
        ensure!(
            previous != 0 || GetLastError() == 0,
            "Cannot configure native caption style"
        );
        let module = GetModuleHandleW(null());
        for (kind, size) in [(ICON_SMALL, 16), (ICON_BIG, 32)] {
            let icon = LoadImageW(module, 1usize as _, IMAGE_ICON, size, size, LR_SHARED);
            ensure!(!icon.is_null(), "Cannot load NORYX window icon");
            SendMessageW(hwnd, WM_SETICON, kind as usize, icon as isize);
        }
        ensure!(
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
            ) != 0,
            "Cannot refresh native window frame"
        );
        let installed = GetWindowLongPtrW(hwnd, GWL_STYLE);
        ensure!(
            installed & native_style(0) == native_style(0) && installed & WS_CAPTION as isize == 0,
            "Windows caption controls are incomplete"
        );
    }
    Ok(())
}

pub fn appearance(window: &Window, dark: bool, background: u32, foreground: u32) -> Result<()> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow::anyhow!("Cannot access native window: {error:?}"))?
        .as_raw()
    else {
        anyhow::bail!("Windows window required");
    };
    let colorref = |rgb: u32| ((rgb >> 16) & 255) | (rgb & 0x00FF00) | ((rgb & 255) << 16);
    let dark = i32::from(dark);
    let background = colorref(background);
    let foreground = colorref(foreground);
    // One native DWM edge in a subdued neutral color, shared by every consumer.
    let border = colorref(if dark != 0 { 0x303038 } else { 0xC8CBD3 });
    // SAFETY: this HWND belongs to the GPUI window and the attribute values have the required 32-bit layout.
    unsafe {
        for (attribute, value) in [
            (20, &dark as *const _ as *const _),
            (35, &background as *const _ as *const _),
            (34, &border as *const _ as *const _),
            (36, &foreground as *const _ as *const _),
        ] {
            let _ = DwmSetWindowAttribute(
                handle.hwnd.get() as HWND,
                attribute,
                value,
                size_of::<u32>() as u32,
            );
        }
    }
    Ok(())
}

pub fn request_move(window: &Window) -> Result<()> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow::anyhow!("Cannot access native window: {error:?}"))?
        .as_raw()
    else {
        anyhow::bail!("Windows window required");
    };
    // SAFETY: this is our GPUI window. Post rather than send to avoid reentering its borrowed event state.
    unsafe {
        let mut cursor = POINT::default();
        ensure!(GetCursorPos(&mut cursor) != 0, "Cannot read drag position");
        let position = (cursor.x as u16 as u32) | ((cursor.y as u16 as u32) << 16);
        let _ = windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        ensure!(
            PostMessageW(
                handle.hwnd.get() as HWND,
                WM_SYSCOMMAND,
                (SC_MOVE | HTCAPTION) as usize,
                position as isize
            ) != 0,
            "Cannot begin native window move"
        );
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Minimize,
    ToggleMaximize,
    Close,
}

fn action_command(action: Action, maximized: bool) -> u32 {
    match action {
        Action::Minimize => SC_MINIMIZE,
        Action::ToggleMaximize => {
            if maximized {
                SC_RESTORE
            } else {
                SC_MAXIMIZE
            }
        }
        Action::Close => SC_CLOSE,
    }
}

pub fn request_action(window: &Window, action: Action) -> Result<()> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window)
        .map_err(|error| anyhow::anyhow!("Cannot access native window: {error:?}"))?
        .as_raw()
    else {
        anyhow::bail!("Windows window required");
    };
    let hwnd = handle.hwnd.get() as HWND;
    // SAFETY: this HWND belongs to the calling GPUI window. Post avoids synchronous event reentry.
    unsafe {
        let command = action_command(action, IsZoomed(hwnd) != 0);
        if action == Action::ToggleMaximize {
            let _ = windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
        }
        ensure!(
            PostMessageW(hwnd, WM_SYSCOMMAND, command as usize, 0) != 0,
            "Cannot post native window action: {}",
            std::io::Error::last_os_error()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_actions_map_to_native_commands_and_restore_maximized_windows() {
        assert_eq!(action_command(Action::Minimize, false), SC_MINIMIZE);
        assert_eq!(action_command(Action::ToggleMaximize, false), SC_MAXIMIZE);
        assert_eq!(action_command(Action::ToggleMaximize, true), SC_RESTORE);
        assert_eq!(action_command(Action::Close, false), SC_CLOSE);
    }

    #[test]
    fn integrated_caption_retains_native_controls_without_a_second_titlebar() {
        let custom = WS_CLIPCHILDREN as isize;
        let result = native_style(custom | WS_CAPTION as isize);
        let required = (WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as isize;
        assert_eq!(result & required, required);
        assert_ne!(result & custom, 0);
        assert_eq!(result & WS_CAPTION as isize, 0);
    }
}
