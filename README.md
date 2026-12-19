# PausePaws — 20-20-20 Eye Break Reminder with a Pixel Pet

PausePaws is a lightweight, tray-only desktop eye break reminder for Windows and Linux. Every
20 minutes a cute pixel pet walks along the bottom of your screen, just above the
taskbar, asks if you're ready, and guides you through a 20-second eye break — then
walks away. It's a friendly way to follow the **20-20-20 rule** and reduce digital eye
strain: every 20 minutes, look at something about 20 feet away for 20 seconds.

Built with [Tauri 2](https://tauri.app) (Rust) and TypeScript, with a hand-crafted
dark **"Dusk Sill"** pixel-art UI, 12 animated pixel pets, and optional completion
chimes. No framework, no bundler, no telemetry, and near-zero resource use while idle.

**Platform:** Windows (primary, tested in v0.1.0) · Linux (X11/XWayland) · macOS (untested) · **Stack:** Tauri 2, Rust, TypeScript, plain HTML/CSS

![PausePaws eye break reminder overlay: a pixel baby dragon asking "Step away from the glow?" with a Start button](docs/hero.png)

## Download

[![Download for Windows](https://img.shields.io/badge/Download_for_Windows-Setup.exe-0078D6?style=for-the-badge&logo=windows&logoColor=white)](../../releases/latest/download/PausePaws-Windows-Setup.exe)
[![Download for Linux](https://img.shields.io/badge/Download_for_Linux-AppImage-FCC624?style=for-the-badge&logo=linux&logoColor=black)](../../releases/latest/download/PausePaws-Linux.AppImage)

Also available: [Windows .msi](../../releases/latest/download/PausePaws-Windows.msi) ·
[Linux .deb](../../releases/latest/download/PausePaws-Linux.deb) ·
[all releases](../../releases/latest)

## Features

- **20-20-20 friendly** — reminds you to look away on a configurable interval (1–120
  min, default 20) and runs a configurable countdown break (5–120 s, default 20).
- **12 pixel pets** (or pick Random) — Baby Dragon, Bat, Bear, Bee, Dolphin, Dragon,
  Dragonfly, Elephant, Giraffe, Lion, Panda and White Bat. Winged pets keep flapping
  while parked; ground pets hold a still pose.
- **Dusk Sill UI theme** — a night-sky hero with pixel stars, a gold sun resting on a
  sill, and the selected pet standing in front of it with its name in the Silkscreen
  pixel font. Deep purple panels, cream text, gold accents and chunky pixel-style
  controls.
- **Starts only when you're ready** — the pet waits for you to click **Start**.
  Ignore it and it leaves after 5 minutes.
- **Friendly, varied messages** — generic, pet-specific and time-of-day prompts
  (morning, afternoon, evening, late night) plus completion lines. The previous
  prompt and completion message are never repeated back-to-back.
- **Completion chimes** — choose **Chime**, **Sparkle**, **Pixel** or **Mute**
  (default Chime). Click a sound in settings to preview it; it plays once when a
  break countdown finishes.
- **Non-intrusive overlay** — transparent, always-on-top, placed on the monitor under
  your cursor, click-through everywhere except the small pet + bubble area, and it
  never steals keyboard focus on Windows or Linux.
- **Quiet when you're away** — breaks are dismissed on lock/suspend, and reminders
  skipped after a long sleep.
- **Tray controls** — open settings, pause/resume reminders, start or stop a break,
  quit.
- **Launch at login** (optional) — starts hidden in the tray.
- **Live settings** — interval, break length, animal, completion sound and autostart
  apply immediately and persist between runs.

## How the 20-20-20 eye break works

1. When a break is due, the pet walks in from the left of the monitor under your
   cursor and shows a speech bubble with a friendly prompt and a **Start** button.
2. Click **Start** when you're ready — the countdown and progress bar begin from
   that click. Clicking anywhere else on screen keeps working as normal.
3. When the countdown hits zero, the pet says a short completion line (for example
   "Nice!"), optionally plays the chosen chime, then walks off to the right.

The overlay window is created fresh for each break and destroyed afterwards, so there
is no live webview at idle. The event-driven scheduler sleeps until the next deadline
instead of polling.

## Getting started

### Prerequisites

- [Node.js](https://nodejs.org/) (for the Tauri CLI and TypeScript)
- [Rust](https://www.rust-lang.org/tools/install) with Cargo
- Tauri's platform prerequisites: see the
  [Tauri setup guide](https://tauri.app/start/prerequisites/) (on Windows:
  Microsoft C++ Build Tools and WebView2, which ships with Windows 11)

On Debian/Ubuntu Linux, install the Tauri dependencies plus GStreamer (WebKitGTK
uses it for the completion chimes):

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev \
  libssl-dev libayatana-appindicator3-dev librsvg2-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good
```

Use the equivalent packages on other distributions (e.g. `webkit2gtk4.1-devel`,
`gtk3-devel`, `librsvg2-devel`, `ayatana-appindicator-gtk3-devel`,
`gstreamer1-plugins-base`, `gstreamer1-plugins-good` on Fedora).

### Run in development

```powershell
npm install
npm run dev        # compile UI once, then `tauri dev`
```

Optional, in a second terminal for UI iteration:

```powershell
npm run ui:watch   # recompile ui/src/*.ts on save
```

Reopen the settings window (or wait for the next break) to pick up UI changes.

### Build a release

```powershell
npm run build
```

Installers are written to `src-tauri/target/release/bundle/` (MSI and NSIS `.exe` on
Windows; `.deb` and `.AppImage` on Linux — see `src-tauri/tauri.linux.conf.json`). Use
`npm run tauri build -- --bundles rpm` to build an RPM instead of the AppImage, or
`npm run tauri build -- --no-bundle` to build only the binary.

### Other scripts

| Command | What it does |
| --- | --- |
| `npm run ui:build` | One-shot TypeScript compile (`ui/src` → `ui/js`) |
| `npm run tauri dev` | Run Tauri without rebuilding the UI first |
| `npm run tauri build` | Build without rebuilding the UI first |

> `ui/js/` is generated by `tsc` — never edit it by hand. Edit `ui/src/*.ts` instead.

## Usage

PausePaws lives in the system tray. On first launch it opens the settings window;
after that, launching while already running just focuses the existing instance.
With settings already saved, launching with `--hidden` starts straight to the tray
(as autostart does).

**Tray menu**

- **Open settings** — also opens on left click
- **Pause reminders / Resume reminders**
- **Start break now / Stop break**
- **Quit**

Closing the settings window destroys it; the app keeps running in the tray.

**Settings**

![PausePaws settings window with the dark Dusk Sill theme and the Baby Dragon selected](docs/settings.png)

- Pet picker (Random + 12 animals). Hover or focus a card to preview that pet on the
  stage and animate its sprite frames; selecting a pet makes it hop.
- Reminder interval: 1–120 minutes (default 20)
- Break length: 5–120 seconds (default 20)
- Live status ("Next break in 17:32" / "Paused" / "Break in progress")
- Preview break, Pause/Resume, Quit
- Launch at login toggle
- Completion sound: Chime / Sparkle / Pixel / Mute (click to select and preview)

Changes save automatically (debounced) and apply live. The layout reflows on narrower
windows, and animations respect `prefers-reduced-motion`.

Settings are saved to the app config directory (`%APPDATA%\com.pausepaws.desktop\settings.json`
on Windows, `~/.config/com.pausepaws.desktop/settings.json` on Linux). Missing or
unreadable settings fall back to defaults.

## Resource use

Measured on an installed release build (Windows 11, 1920×1200 @ 125%):

| State | CPU | Memory |
| --- | --- | --- |
| Idle (5 min, settings closed) | ~0.001% total (~0.01% of one core) | ~15 MB working set |
| Overlay waiting for Start | ~0.75% total (~9% of one core) | ~355 MB across WebView2 processes |

At idle there are no `msedgewebview2` processes belonging to the app — the overlay
and settings webviews only exist while those windows are open.

## Linux notes

- PausePaws runs on Tauri's default X11 backend, which also works under Wayland
  sessions through XWayland. A session without XWayland is not supported.
- The overlay is non-focusable, and breaks are dismissed on lock/suspend through
  D-Bus (systemd-logind and ScreenSaver signals).
- Transparency and always-on-top need a compositing window manager (on by default on
  GNOME, KDE Plasma, Xfce, Cinnamon and most other desktops).
- If windows render blank/black with an NVIDIA driver, launch with
  `WEBKIT_DISABLE_DMABUF_RENDERER=1` (or `WEBKIT_DISABLE_COMPOSITING_MODE=1`).
- The tray icon needs a StatusNotifierItem host so left-click and tooltips work. GNOME
  requires the AppIndicator extension (Ubuntu enables it by default); KDE, Xfce,
  Cinnamon and others support it natively.
- Launch at login works for installed `.deb`/`.rpm` builds. AppImage autostart is not
  reliable because the executable path changes between runs.
- Completion chimes require the GStreamer plugins listed under Prerequisites.

## Known limitations

- Windows is the primary tested platform (v0.1.0). Linux support is implemented and
  compiles/passes its unit tests, but desktop-specific behaviour (transparency, focus,
  tray, lock/suspend dismissal) has not been exercised on every desktop environment.
  macOS is untested.
- No idle or fullscreen-app detection: reminders still appear during fullscreen video.
- Exclusive-fullscreen games can cover the always-on-top overlay.
- Start is mouse-only; the tray's **Start break now** / **Stop break** are the
  keyboard-free escape hatch.
- Random pet selection may repeat the same animal twice in a row.
- Multi-monitor with mixed DPI was not exercised in the initial release testing.
- Sound is limited to the completion chime; there is no reminder sound or separate
  volume control in the UI.

## Project structure

```
docs/                     screenshots used in this README
package.json              npm scripts (ui:build, ui:watch, dev, build)
ui/
  index.html              settings window
  overlay.html            transparent pet layer
  css/                    Dusk Sill theme tokens, settings and overlay styles
  src/                    TypeScript sources (settings, overlay, animals, messages, sounds, shared)
  js/                     generated by tsc — do not edit
  sprites/<Animal>/       bundled pixel sprites
  sounds/                 completion chimes (chime, sparkle, pixel) + CREDITS.txt
  fonts/silkscreen.woff2  bundled heading font (SIL OFL)
src-tauri/
  tauri.conf.json         Tauri config (no startup windows)
  capabilities/           permissions
  icons/                  app and tray icons
  src/
    main.rs               entry point
    lib.rs                app setup, tray, commands, windows
    settings.rs           settings struct, load/save, defaults
    timer.rs              event-driven scheduler + break lifecycle
    overlay.rs            overlay creation, placement, hit-rect polling
    win.rs                Windows no-activate and session-watch helpers
    linux.rs              Linux D-Bus lock/suspend watcher
```

## Credits

- Sprites: [**"Cute Pixel Animal Character Pack"**](https://sagittarius01.itch.io/cute-pixel-animal-character-pack)
  — used with permission for inclusion in projects; not redistributable as a
  standalone asset pack. The original pack folder (`Cute_Pixel_Animal_Character_Pack/`)
  is left untouched and ignored by git; only the sprite copies needed by the app under
  `ui/sprites/` are tracked.
- Completion sounds: both **Chime** and **Sparkle** are derived from CC0 1.0 packs
  (Kenney Interface Sounds and SpritePilot free sound effects); **Pixel** is an
  original PausePaws chime released as CC0 1.0. Details are in `ui/sounds/CREDITS.txt`.
- Font: **Silkscreen** (SIL Open Font License).
- Built with [Tauri](https://tauri.app).
