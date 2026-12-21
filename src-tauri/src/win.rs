use tauri::WebviewWindow;

#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE,
    WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

#[cfg(windows)]
fn set_ex_style(hwnd: windows_sys::Win32::Foundation::HWND, style: isize) {
    unsafe {
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
        );
    }
}

/// Shows the overlay without taking focus from the window the user is working in.
#[cfg(windows)]
pub fn show_overlay(window: &WebviewWindow) -> tauri::Result<()> {
    // The window was created hidden, which also hides its WebView2
    // controller; make the controller visible, then show the window itself
    // without activating it.
    let webview: &tauri::Webview = window.as_ref();
    webview.show()?;
    let hwnd = window.hwnd()?.0;
    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn show_overlay(window: &WebviewWindow) -> tauri::Result<()> {
    window.show()?;
    // The overlay waits for Start, so it starts click-through.
    set_click_through(window, true)
}

/// Makes the overlay a no-activate tool window so it never appears in the
/// taskbar and never takes focus.
///
/// Must run after any tao call that re-applies window flags, because tao
/// rewrites the whole extended style from its own flag set.
#[cfg(windows)]
pub fn prepare_overlay(window: &WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0;
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let clear = WS_EX_APPWINDOW as isize;
        let extra = (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize;
        set_ex_style(hwnd, (style & !clear) | extra);
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn prepare_overlay(_window: &WebviewWindow) -> tauri::Result<()> {
    Ok(())
}

/// Lets mouse input fall through the overlay without going through tao's
/// `set_ignore_cursor_events`, which rewrites the whole extended style and
/// would drop the no-activate/tool-window flags applied by `prepare_overlay`.
///
/// Windows requires both `WS_EX_LAYERED` and `WS_EX_TRANSPARENT` for
/// hit-testing to skip the window.
#[cfg(windows)]
pub fn set_click_through(window: &WebviewWindow, enabled: bool) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0;
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let click_through = (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
        let next = if enabled {
            style | click_through
        } else {
            style & !click_through
        };
        if next != style {
            set_ex_style(hwnd, next);
        }
    }
    Ok(())
}

/// Lets mouse input fall through the whole overlay.
///
/// tao's `set_ignore_cursor_events` calls the GDK window method directly.
/// GtkWindow keeps its own "csd-region" input shape and rewrites the GDK shape
/// whenever it recalculates the client-side decoration, which restores a
/// full-window input region (notably after mapping on Wayland). Using the GTK
/// widget method stores the shape as the widget's input shape, which GTK
/// intersects with the CSD region and preserves.
#[cfg(target_os = "linux")]
pub fn set_click_through(window: &WebviewWindow, enabled: bool) -> tauri::Result<()> {
    let shape = if enabled {
        InputShape::Empty
    } else {
        InputShape::Full
    };
    apply_input_shape(window, shape)
}

/// Limits overlay input to the interaction rect (CSS px, window-relative) so
/// the compositor passes clicks everywhere else through while waiting for
/// Start. Replaces the cursor poll on Linux, where Wayland exposes no global
/// pointer position (tao's `cursor_position` returns 0,0).
#[cfg(target_os = "linux")]
pub fn set_input_rect(
    window: &WebviewWindow,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
) -> tauri::Result<()> {
    let left = x.floor() as i32;
    let top = y.floor() as i32;
    let right = (x + width).ceil() as i32;
    let bottom = (y + height).ceil() as i32;
    apply_input_shape(
        window,
        InputShape::Rect(left, top, (right - left).max(1), (bottom - top).max(1)),
    )
}

#[cfg(target_os = "linux")]
enum InputShape {
    Full,
    Empty,
    Rect(i32, i32, i32, i32),
}

#[cfg(target_os = "linux")]
fn apply_input_shape(window: &WebviewWindow, shape: InputShape) -> tauri::Result<()> {
    let target = window.clone();
    window.run_on_main_thread(move || {
        use gtk::prelude::*;
        let Ok(gtk_window) = target.gtk_window() else {
            return;
        };
        let region = match shape {
            InputShape::Full => None,
            InputShape::Empty => Some(gtk::cairo::Region::create()),
            InputShape::Rect(x, y, width, height) => Some(gtk::cairo::Region::create_rectangle(
                &gtk::cairo::RectangleInt::new(x, y, width, height),
            )),
        };
        gtk_window.input_shape_combine_region(region.as_ref());
        // Wayland applies a changed input region on the next surface commit;
        // queue a redraw so the change takes effect even while the pet waits.
        if let Some(gdk_window) = gtk_window.window() {
            gdk_window.invalidate_rect(None, false);
        }
    })
}

#[cfg(all(not(windows), not(target_os = "linux")))]
pub fn set_click_through(window: &WebviewWindow, enabled: bool) -> tauri::Result<()> {
    window.set_ignore_cursor_events(enabled)
}

/// Dismisses the active break when Windows locks the session or suspends.
///
/// A hidden top-level window on a small dedicated thread receives
/// `WM_WTSSESSION_CHANGE` and `WM_POWERBROADCAST` broadcasts; there is no
/// polling. The next break is scheduled from the moment of dismissal.
#[cfg(windows)]
pub fn watch_session(app: tauri::AppHandle) {
    use std::mem::{size_of, zeroed};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassExW,
        TranslateMessage, MSG, PBT_APMSUSPEND, WNDCLASSEXW, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE,
        WTS_CONSOLE_DISCONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_LOGOFF,
    };

    static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

    unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        let locking = msg == WM_WTSSESSION_CHANGE
            && matches!(
                wparam as u32,
                WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOGOFF | WTS_SESSION_LOCK
            );
        let suspending = msg == WM_POWERBROADCAST && wparam as u32 == PBT_APMSUSPEND;
        if locking || suspending {
            if let Some(app) = APP.get() {
                crate::overlay::finish_current(app);
            }
        }
        if msg == WM_POWERBROADCAST {
            return 1;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    let _ = APP.set(app);
    let _ = std::thread::Builder::new()
        .name("session-watch".into())
        .spawn(|| unsafe {
            let class_name: Vec<u16> = "PausePawsSessionWatch\0".encode_utf16().collect();
            let instance = GetModuleHandleW(std::ptr::null());
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: class_name.as_ptr(),
                hIconSm: std::ptr::null_mut(),
            };
            if RegisterClassExW(&class) == 0 {
                return;
            }
            // Hidden top-level window so it also receives power broadcasts.
            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                instance,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }
            let _ = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
}

#[cfg(target_os = "linux")]
pub fn watch_session(app: tauri::AppHandle) {
    crate::linux::watch_session(app);
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn watch_session(_app: tauri::AppHandle) {}
