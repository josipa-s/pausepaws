use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder};

#[cfg(target_os = "linux")]
mod linux;
mod overlay;
mod settings;
mod timer;
mod win;

use settings::Settings;

pub(crate) struct AppState {
    pub(crate) settings: Settings,
    pub(crate) paused: bool,
    pub(crate) next_break_at: Option<SystemTime>,
    pub(crate) pause_remaining: Option<Duration>,
    pub(crate) active_break: Option<overlay::ActiveBreak>,
}

impl AppState {
    pub(crate) fn interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.settings.interval_minutes) * 60)
    }

    pub(crate) fn schedule_from_now(&mut self, now: SystemTime) {
        self.next_break_at = Some(now + self.interval());
    }

    pub(crate) fn pause(&mut self, now: SystemTime) {
        if self.paused {
            return;
        }
        self.paused = true;
        self.pause_remaining = self
            .next_break_at
            .and_then(|at| at.duration_since(now).ok());
        self.next_break_at = None;
    }

    pub(crate) fn resume(&mut self, now: SystemTime) {
        if !self.paused {
            return;
        }
        self.paused = false;
        let remaining = self
            .pause_remaining
            .take()
            .unwrap_or_else(|| self.interval());
        self.next_break_at = Some(now + remaining);
    }
}

#[derive(Clone, Serialize)]
struct Status {
    paused: bool,
    break_in_progress: bool,
    seconds_until_next_break: Option<u64>,
}

struct Quitting(AtomicBool);

struct TrayHandles {
    pause: MenuItem<tauri::Wry>,
    start: MenuItem<tauri::Wry>,
}

fn settings_file(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join("settings.json"))
}

fn show_settings(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("settings") {
        window.unminimize()?;
        window.set_focus()?;
        return Ok(());
    }

    WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title("PausePaws")
        .inner_size(860.0, 640.0)
        .build()?;
    Ok(())
}

/// Entry point for a due break; also used by the tray and preview command.
pub(crate) fn start_break(app: &AppHandle) {
    overlay::start(app);
    sync_break_label(app);
}

pub(crate) fn sync_break_label(app: &AppHandle) {
    if let Some(handles) = app.try_state::<TrayHandles>() {
        let active = app
            .state::<Mutex<AppState>>()
            .lock()
            .unwrap()
            .active_break
            .is_some();
        let label = if active {
            "Stop break"
        } else {
            "Start break now"
        };
        let _ = handles.start.set_text(label);
    }
}

fn apply_paused(app: &AppHandle, paused: bool) {
    timer::set_paused(app, paused);
    sync_pause_label(app, paused);
}

fn toggle_pause(app: &AppHandle) {
    let paused = {
        let state = app.state::<Mutex<AppState>>();
        let current = state.lock().unwrap();
        !current.paused
    };
    apply_paused(app, paused);
}

fn sync_pause_label(app: &AppHandle, paused: bool) {
    if let Some(handles) = app.try_state::<TrayHandles>() {
        let label = if paused {
            "Resume reminders"
        } else {
            "Pause reminders"
        };
        let _ = handles.pause.set_text(label);
    }
}

fn sync_autostart(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;

    let autolaunch = app.autolaunch();
    if autolaunch.is_enabled().unwrap_or(false) == enabled {
        return;
    }
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    if let Err(err) = result {
        eprintln!("failed to update autostart: {err}");
    }
}

fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open-settings", "Open settings", true, None::<&str>)?;
    let pause = MenuItem::with_id(
        app,
        "toggle-pause",
        "Pause reminders",
        true,
        None::<&str>,
    )?;
    let start = MenuItem::with_id(
        app,
        "start-break",
        "Start break now",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &start, &quit])?;

    let mut tray = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("PausePaws")
        .show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }

    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "open-settings" => {
            let _ = show_settings(app);
        }
        "toggle-pause" => toggle_pause(app),
        "start-break" => {
            let active = app
                .state::<Mutex<AppState>>()
                .lock()
                .unwrap()
                .active_break
                .is_some();
            if active {
                overlay::finish_current(app);
            } else {
                start_break(app);
            }
        }
        "quit" => {
            app.state::<Quitting>().0.store(true, Ordering::SeqCst);
            app.exit(0);
        }
        _ => {}
    })
    .on_tray_icon_event(|tray, event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = show_settings(tray.app_handle());
        }
    })
    .build(app)?;

    app.manage(TrayHandles { pause, start });
    Ok(())
}

#[tauri::command]
fn get_settings(state: State<'_, Mutex<AppState>>) -> Settings {
    state.lock().unwrap().settings.clone()
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    mut settings: Settings,
) -> Result<Settings, String> {
    settings.sanitize();
    let path = settings_file(&app).map_err(|err| err.to_string())?;
    settings
        .save(&path)
        .map_err(|err| format!("failed to save settings: {err}"))?;

    let (autostart_changed, rescheduled) = {
        let mut current = state.lock().unwrap();
        let autostart_changed = current.settings.autostart != settings.autostart;
        let timing_changed = current.settings.interval_minutes != settings.interval_minutes
            || current.settings.break_seconds != settings.break_seconds;
        current.settings = settings.clone();

        let rescheduled = timing_changed && !current.paused && current.next_break_at.is_some();
        if rescheduled {
            current.schedule_from_now(SystemTime::now());
        }
        (autostart_changed, rescheduled)
    };

    if autostart_changed {
        sync_autostart(&app, settings.autostart);
    }
    if rescheduled {
        timer::notify(&app);
    }

    Ok(settings)
}

#[tauri::command]
fn get_status(state: State<'_, Mutex<AppState>>) -> Status {
    let current = state.lock().unwrap();
    let now = SystemTime::now();
    let seconds_until_next_break = current.next_break_at.and_then(|at| {
        at.duration_since(now).ok().map(|left| {
            left.as_secs() + if left.subsec_nanos() > 0 { 1 } else { 0 }
        })
    });

    Status {
        paused: current.paused,
        break_in_progress: current.active_break.is_some(),
        seconds_until_next_break,
    }
}

#[tauri::command]
fn overlay_ready(app: AppHandle) -> Result<overlay::BreakInfo, String> {
    overlay::show(&app)
}

#[tauri::command]
fn overlay_hit_rect(app: AppHandle, x: f64, y: f64, width: f64, height: f64) {
    overlay::set_hit_rect(
        &app,
        overlay::HitRect {
            x,
            y,
            width,
            height,
        },
    );
}

#[tauri::command]
fn overlay_started(app: AppHandle) {
    overlay::started(&app);
}

#[tauri::command]
fn overlay_finished(app: AppHandle, _reason: String) {
    overlay::finish_current(&app);
}

#[tauri::command]
fn preview_break(app: AppHandle) {
    start_break(&app);
}

#[tauri::command]
fn set_paused(app: AppHandle, paused: bool) {
    apply_paused(&app, paused);
}

#[tauri::command]
fn open_settings(app: AppHandle) -> Result<(), String> {
    show_settings(&app).map_err(|err| err.to_string())
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.state::<Quitting>().0.store(true, Ordering::SeqCst);
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let _ = show_settings(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--hidden"]),
        ))
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_status,
            set_paused,
            preview_break,
            open_settings,
            quit_app,
            overlay_ready,
            overlay_hit_rect,
            overlay_started,
            overlay_finished
        ])
        .setup(|app| {
            let path = settings_file(app.handle())?;
            let first_run = !path.exists();
            let settings = Settings::load(&path).unwrap_or_default();

            app.manage(Mutex::new(AppState {
                settings: settings.clone(),
                paused: false,
                next_break_at: None,
                pause_remaining: None,
                active_break: None,
            }));
            app.manage(timer::Scheduler::new());
            app.manage(Quitting(AtomicBool::new(false)));

            build_tray(app)?;
            win::watch_session(app.handle().clone());
            sync_autostart(app.handle(), settings.autostart);

            {
                let state = app.state::<Mutex<AppState>>();
                let mut current = state.lock().unwrap();
                current.schedule_from_now(SystemTime::now());
            }
            timer::spawn(app.handle());

            let hidden = std::env::args().any(|arg| arg == "--hidden");
            if first_run || !hidden {
                show_settings(app.handle())?;
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building PausePaws")
        .run(|app, event| {
            if let RunEvent::ExitRequested { api, .. } = event {
                if !app.state::<Quitting>().0.load(Ordering::SeqCst) {
                    api.prevent_exit();
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_state_after(now: SystemTime, after: Duration) -> AppState {
        AppState {
            settings: Settings::default(),
            paused: false,
            next_break_at: Some(now + after),
            pause_remaining: None,
            active_break: None,
        }
    }

    #[test]
    fn interval_comes_from_settings() {
        let state = AppState {
            settings: Settings {
                interval_minutes: 5,
                ..Settings::default()
            },
            paused: false,
            next_break_at: None,
            pause_remaining: None,
            active_break: None,
        };
        assert_eq!(state.interval(), Duration::from_secs(5 * 60));
    }

    #[test]
    fn pausing_stores_remaining_and_clears_deadline() {
        let now = SystemTime::now();
        let mut state = app_state_after(now, Duration::from_secs(600));

        state.pause(now);

        assert!(state.paused);
        assert_eq!(state.next_break_at, None);
        assert_eq!(state.pause_remaining, Some(Duration::from_secs(600)));
    }

    #[test]
    fn resuming_continues_from_remaining() {
        let now = SystemTime::now();
        let mut state = app_state_after(now, Duration::from_secs(600));
        state.pause(now);

        let resumed_at = now + Duration::from_secs(100);
        state.resume(resumed_at);

        assert!(!state.paused);
        assert_eq!(state.pause_remaining, None);
        assert_eq!(
            state.next_break_at,
            Some(resumed_at + Duration::from_secs(600))
        );
    }

    #[test]
    fn resuming_without_a_deadline_uses_a_full_interval() {
        let now = SystemTime::now();
        let mut state = AppState {
            settings: Settings::default(),
            paused: true,
            next_break_at: None,
            pause_remaining: None,
            active_break: None,
        };

        state.resume(now);

        let left = state
            .next_break_at
            .expect("deadline")
            .duration_since(now)
            .expect("future deadline");
        assert_eq!(left, Duration::from_secs(20 * 60));
    }
}
