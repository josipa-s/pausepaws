//! Linux-only helper: dismiss the active break on session lock or suspend.
//!
//! Listens to D-Bus signals from systemd-logind and the desktop screen saver.
//! Each signal source blocks on its own thread, so there is no polling.

use std::sync::OnceLock;
use std::time::Duration;

use tauri::AppHandle;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type as MessageType;
use zbus::MatchRule;

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Clone, Copy)]
enum Bus {
    System,
    Session,
}

/// Dismisses the active break when the session locks, the screensaver becomes
/// active, or the machine suspends.
pub fn watch_session(app: AppHandle) {
    let _ = APP.set(app);

    // systemd-logind: the current session was locked.
    spawn_watcher(
        "session-watch-lock",
        Bus::System,
        || {
            Ok(MatchRule::builder()
                .msg_type(MessageType::Signal)
                .interface("org.freedesktop.login1.Session")?
                .member("Lock")?
                .path_namespace("/org/freedesktop/login1/session")?
                .build())
        },
        |_| true,
    );

    // systemd-logind: the machine is about to suspend (argument: true).
    spawn_watcher(
        "session-watch-sleep",
        Bus::System,
        || {
            Ok(MatchRule::builder()
                .msg_type(MessageType::Signal)
                .interface("org.freedesktop.login1.Manager")?
                .member("PrepareForSleep")?
                .build())
        },
        |message| deserialize_bool(message) == Some(true),
    );

    // Desktop screen savers: became active (argument: true).
    for (name, interface) in [
        ("session-watch-gnome-screensaver", "org.gnome.ScreenSaver"),
        ("session-watch-screensaver", "org.freedesktop.ScreenSaver"),
    ] {
        spawn_watcher(
            name,
            Bus::Session,
            move || {
                Ok(MatchRule::builder()
                    .msg_type(MessageType::Signal)
                    .interface(interface)?
                    .member("ActiveChanged")?
                    .build())
            },
            |message| deserialize_bool(message) == Some(true),
        );
    }
}

fn deserialize_bool(message: &zbus::Message) -> Option<bool> {
    message.body().deserialize::<bool>().ok()
}

fn spawn_watcher(
    name: &'static str,
    bus: Bus,
    rule: impl Fn() -> zbus::Result<MatchRule<'static>> + Send + 'static,
    trigger: fn(&zbus::Message) -> bool,
) {
    let _ = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let mut last_error = String::new();
            loop {
                let error = match watch(bus, &rule, trigger) {
                    Ok(()) => "signal stream ended".to_owned(),
                    Err(err) => err.to_string(),
                };
                if error != last_error {
                    eprintln!("{name}: {error}");
                    last_error = error;
                }
                // Retry slowly when the bus or service is unavailable; normal
                // operation blocks in `watch` and never reaches this sleep.
                std::thread::sleep(Duration::from_secs(30));
            }
        });
}

fn watch(
    bus: Bus,
    rule: &impl Fn() -> zbus::Result<MatchRule<'static>>,
    trigger: fn(&zbus::Message) -> bool,
) -> zbus::Result<()> {
    let connection = match bus {
        Bus::System => Connection::system()?,
        Bus::Session => Connection::session()?,
    };
    let messages = MessageIterator::for_match_rule(rule()?, &connection, Some(16))?;
    for message in messages {
        let message = message?;
        if trigger(&message) {
            if let Some(app) = APP.get() {
                crate::overlay::finish_current(app);
            }
        }
    }
    Ok(())
}
