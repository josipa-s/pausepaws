use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Manager};
use tokio::sync::Notify;

use crate::AppState;

pub const SLEEP_SKIP_THRESHOLD: Duration = Duration::from_secs(120);

pub struct Scheduler {
    notify: Notify,
}

impl Scheduler {
    pub fn new() -> Self {
        Self {
            notify: Notify::new(),
        }
    }
}

pub fn notify(app: &AppHandle) {
    if let Some(scheduler) = app.try_state::<Scheduler>() {
        scheduler.notify.notify_one();
    }
}

pub fn set_paused(app: &AppHandle, paused: bool) {
    let now = SystemTime::now();
    {
        let state = app.state::<Mutex<AppState>>();
        let mut current = state.lock().unwrap();
        if paused {
            current.pause(now);
        } else {
            current.resume(now);
        }
    }
    notify(app);
}

pub fn spawn(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let scheduler = app.state::<Scheduler>();
            let deadline = app.state::<Mutex<AppState>>().lock().unwrap().next_break_at;

            match deadline {
                Some(at) => {
                    let wait = at.duration_since(SystemTime::now()).unwrap_or(Duration::ZERO);
                    tokio::select! {
                        () = tokio::time::sleep(wait) => on_deadline(&app),
                        () = scheduler.notify.notified() => {}
                    }
                }
                None => scheduler.notify.notified().await,
            }
        }
    });
}

fn on_deadline(app: &AppHandle) {
    let now = SystemTime::now();
    let (due, paused, active) = {
        let state = app.state::<Mutex<AppState>>();
        let current = state.lock().unwrap();
        (
            current.next_break_at,
            current.paused,
            current.active_break.is_some(),
        )
    };
    let Some(due) = due else {
        return;
    };

    if active {
        let state = app.state::<Mutex<AppState>>();
        state.lock().unwrap().next_break_at = None;
        return;
    }

    if paused {
        let state = app.state::<Mutex<AppState>>();
        state.lock().unwrap().next_break_at = None;
        return;
    }

    if should_skip(now, due) {
        {
            let state = app.state::<Mutex<AppState>>();
            let mut current = state.lock().unwrap();
            current.schedule_from_now(now);
        }
        notify(app);
        return;
    }

    crate::start_break(app);
}

pub fn should_skip(now: SystemTime, due: SystemTime) -> bool {
    now.duration_since(due).unwrap_or(Duration::ZERO) > SLEEP_SKIP_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn does_not_skip_on_time_deadline() {
        let due = SystemTime::now();
        assert!(!should_skip(due, due));
    }

    #[test]
    fn does_not_skip_small_overshoot() {
        let due = SystemTime::now();
        assert!(!should_skip(due + Duration::from_secs(60), due));
    }

    #[test]
    fn skips_after_a_long_sleep() {
        let due = SystemTime::now();
        assert!(should_skip(due + Duration::from_secs(10 * 60), due));
    }
}
