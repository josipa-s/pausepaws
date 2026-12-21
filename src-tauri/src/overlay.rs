use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use crate::settings::{Settings, ANIMALS, RANDOM_ANIMAL};
use crate::{timer, win, AppState};

pub const OVERLAY_LABEL: &str = "overlay";
const HARD_TIMEOUT_GRACE_SECONDS: u64 = 5 * 60 + 30;
#[cfg(not(target_os = "linux"))]
const HIT_POLL_INTERVAL_MS: u64 = 50;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) struct ActiveBreak {
    id: u64,
    animal: String,
    break_seconds: u32,
    sound: String,
    /// Height of the taskbar/panel below the monitor work area, in CSS px.
    bottom_inset: f64,
    timeout: tauri::async_runtime::JoinHandle<()>,
    poller: Option<tauri::async_runtime::JoinHandle<()>>,
    awaiting_start: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct HitRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Serialize)]
pub struct BreakInfo {
    pub animal: String,
    pub break_seconds: u32,
    pub sound: String,
    pub bottom_inset: f64,
}

pub fn start(app: &AppHandle) {
    let state = app.state::<Mutex<AppState>>();

    if state.lock().unwrap().active_break.is_some() {
        return;
    }

    let (animal, break_seconds, sound) = {
        let current = state.lock().unwrap();
        (
            pick_animal(&current.settings),
            current.settings.break_seconds,
            current.settings.sound.clone(),
        )
    };
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);

    {
        let mut current = state.lock().unwrap();
        current.next_break_at = None;
        current.active_break = Some(ActiveBreak {
            id,
            animal,
            break_seconds,
            sound,
            bottom_inset: 0.0,
            timeout: spawn_timeout(app, id, break_seconds),
            poller: None,
            awaiting_start: true,
        });
    }

    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = create_window(&app_handle, id) {
            eprintln!("failed to create overlay: {err}");
            finish(&app_handle, id);
        }
    });
}

pub fn show(app: &AppHandle) -> Result<BreakInfo, String> {
    let info = {
        let state = app.state::<Mutex<AppState>>();
        let current = state.lock().unwrap();
        current
            .active_break
            .as_ref()
            .map(|active| BreakInfo {
                animal: active.animal.clone(),
                break_seconds: active.break_seconds,
                sound: active.sound.clone(),
                bottom_inset: active.bottom_inset,
            })
            .ok_or("no active break")?
    };

    let window = app
        .get_webview_window(OVERLAY_LABEL)
        .ok_or("overlay window missing")?;
    win::show_overlay(&window).map_err(|err| err.to_string())?;
    Ok(info)
}

pub fn finish_current(app: &AppHandle) {
    if let Some(id) = active_id(app) {
        finish(app, id);
    }
}

/// Stores the interaction island rectangle reported by the frontend and starts
/// hit-testing it. An empty rectangle stops waiting (used on auto-dismiss).
pub fn set_hit_rect(app: &AppHandle, rect: HitRect) {
    let valid = rect.x.is_finite()
        && rect.y.is_finite()
        && rect.width.is_finite()
        && rect.height.is_finite()
        && rect.width > 0.0
        && rect.height > 0.0;
    if !valid {
        stop_waiting(app);
        return;
    }

    let state = app.state::<Mutex<AppState>>();
    let mut current = state.lock().unwrap();
    let Some(active) = current.active_break.as_mut() else {
        return;
    };
    if !active.awaiting_start || active.poller.is_some() {
        return;
    }
    let id = active.id;
    if let Some(poller) = spawn_poller(app.clone(), id, rect) {
        active.poller = Some(poller);
    }
}

/// Called when the user clicks Start: stop polling and force click-through.
pub fn started(app: &AppHandle) {
    stop_waiting(app);
}

fn stop_waiting(app: &AppHandle) {
    let poller = {
        let state = app.state::<Mutex<AppState>>();
        let mut current = state.lock().unwrap();
        let Some(active) = current.active_break.as_mut() else {
            return;
        };
        active.awaiting_start = false;
        active.poller.take()
    };
    if let Some(poller) = poller {
        poller.abort();
    }
    if let Some(window) = app.get_webview_window(OVERLAY_LABEL) {
        let _ = win::set_click_through(&window, true);
    }
}

#[cfg(target_os = "linux")]
fn spawn_poller(
    app: AppHandle,
    _id: u64,
    rect: HitRect,
) -> Option<tauri::async_runtime::JoinHandle<()>> {
    // Wayland exposes no global cursor position to clients (tao returns 0,0),
    // so the cursor poll cannot work there. Shape the overlay's input region to
    // the island instead: the compositor passes every other click through and
    // hit-tests the island for us. The same GTK widget shape works on X11 too.
    let window = app.get_webview_window(OVERLAY_LABEL)?;
    let _ = win::set_input_rect(&window, rect.x, rect.y, rect.width, rect.height);
    None
}

#[cfg(not(target_os = "linux"))]
fn spawn_poller(
    app: AppHandle,
    id: u64,
    rect: HitRect,
) -> Option<tauri::async_runtime::JoinHandle<()>> {
    let window = app.get_webview_window(OVERLAY_LABEL)?;
    Some(tauri::async_runtime::spawn(async move {
        let scale = match window.scale_factor() {
            Ok(scale) => scale,
            Err(_) => return,
        };
        let position = match window.inner_position() {
            Ok(position) => position,
            Err(_) => return,
        };
        let left = f64::from(position.x) + rect.x * scale;
        let top = f64::from(position.y) + rect.y * scale;
        let right = f64::from(position.x) + (rect.x + rect.width) * scale;
        let bottom = f64::from(position.y) + (rect.y + rect.height) * scale;

        let mut click_through = true;
        let mut ticker = tokio::time::interval(Duration::from_millis(HIT_POLL_INTERVAL_MS));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            let inside = match app.cursor_position() {
                Ok(cursor) => {
                    cursor.x >= left && cursor.x <= right && cursor.y >= top && cursor.y <= bottom
                }
                Err(_) => false,
            };
            let want_click_through = !inside;
            if want_click_through == click_through {
                continue;
            }

            let state = app.state::<Mutex<AppState>>();
            let current = state.lock().unwrap();
            let still_waiting = current
                .active_break
                .as_ref()
                .is_some_and(|active| active.id == id && active.awaiting_start);
            if !still_waiting {
                return;
            }
            if win::set_click_through(&window, want_click_through).is_err() {
                return;
            }
            click_through = want_click_through;
        }
    }))
}

fn active_id(app: &AppHandle) -> Option<u64> {
    let state = app.state::<Mutex<AppState>>();
    let current = state.lock().unwrap();
    current.active_break.as_ref().map(|active| active.id)
}

fn finish(app: &AppHandle, id: u64) {
    let active = {
        let state = app.state::<Mutex<AppState>>();
        let mut current = state.lock().unwrap();
        match current.active_break.as_ref() {
            Some(active) if active.id == id => current.active_break.take(),
            _ => None,
        }
    };
    let Some(active) = active else {
        return;
    };

    active.timeout.abort();
    if let Some(poller) = active.poller {
        poller.abort();
    }
    if let Some(window) = app.get_webview_window(OVERLAY_LABEL) {
        let _ = window.destroy();
    }

    {
        let state = app.state::<Mutex<AppState>>();
        let mut current = state.lock().unwrap();
        if !current.paused {
            current.schedule_from_now(SystemTime::now());
        }
    }
    timer::notify(app);
    crate::sync_break_label(app);
}

fn spawn_timeout(
    app: &AppHandle,
    id: u64,
    break_seconds: u32,
) -> tauri::async_runtime::JoinHandle<()> {
    let app = app.clone();
    let wait = Duration::from_secs(u64::from(break_seconds) + HARD_TIMEOUT_GRACE_SECONDS);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(wait).await;
        if active_id(&app) == Some(id) {
            finish(&app, id);
        }
    })
}

fn create_window(app: &AppHandle, id: u64) -> Result<(), String> {
    if active_id(app) != Some(id) {
        return Ok(());
    }

    let (position, size, scale, bottom_inset) =
        monitor_bounds(app).ok_or("no monitor available")?;
    {
        let state = app.state::<Mutex<AppState>>();
        let mut current = state.lock().unwrap();
        let Some(active) = current.active_break.as_mut() else {
            return Ok(());
        };
        if active.id != id {
            return Ok(());
        }
        active.bottom_inset = bottom_inset;
    }
    let logical_position = position.to_logical::<f64>(scale);
    let logical_size = size.to_logical::<f64>(scale);

    let builder = WebviewWindowBuilder::new(
        app,
        OVERLAY_LABEL,
        WebviewUrl::App("overlay.html".into()),
    )
    .title("PausePaws")
    .transparent(true)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .shadow(false)
    .resizable(false)
    .focused(false)
    .visible(false)
    .position(logical_position.x, logical_position.y)
    .inner_size(logical_size.width, logical_size.height);

    // On Linux, keep the overlay non-focusable for its whole lifetime so it
    // never takes keyboard focus from the window the user is typing in.
    // (Windows uses the no-activate helper in `win.rs` instead.)
    #[cfg(target_os = "linux")]
    let builder = builder.focusable(false);

    let window = builder.build().map_err(|err| err.to_string())?;

    if active_id(app) != Some(id) {
        let _ = window.destroy();
        return Ok(());
    }

    // Keep the window on the exact monitor bounds in physical pixels,
    // regardless of DPI conversion done by the builder.
    window
        .set_position(position)
        .map_err(|err| err.to_string())?;
    window.set_size(size).map_err(|err| err.to_string())?;

    win::prepare_overlay(&window).map_err(|err| err.to_string())?;
    win::set_click_through(&window, true).map_err(|err| err.to_string())?;

    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            finish(&app_handle, id);
        }
    });

    Ok(())
}

fn monitor_bounds(
    app: &AppHandle,
) -> Option<(tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>, f64, f64)> {
    let monitor = app
        .cursor_position()
        .ok()
        .and_then(|cursor| app.monitor_from_point(cursor.x, cursor.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;

    let position = *monitor.position();
    let size = *monitor.size();
    let scale = monitor.scale_factor();
    // Walk on top of the taskbar: lift the pet from the monitor bottom to the
    // bottom of the work area. Zero when there is no bottom taskbar (or on
    // platforms where the work area equals the monitor).
    let work_area = monitor.work_area();
    let monitor_bottom = i64::from(position.y) + i64::from(size.height);
    let work_bottom = i64::from(work_area.position.y) + i64::from(work_area.size.height);
    let bottom_inset = (monitor_bottom - work_bottom).max(0) as f64 / scale;

    Some((position, size, scale, bottom_inset))
}

fn pick_animal(settings: &Settings) -> String {
    if settings.animal != RANDOM_ANIMAL {
        return settings.animal.clone();
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.subsec_nanos() as usize)
        .unwrap_or_default();
    ANIMALS[nanos % ANIMALS.len()].to_owned()
}
