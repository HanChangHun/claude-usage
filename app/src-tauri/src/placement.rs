//! Save only usable, normal window bounds. Windows can report a minimized
//! rectangle as a normal window while monitors are being disconnected.
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, fs, io, sync::Mutex};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, RunEvent, Window, WindowEvent};

const FILE: &str = ".window-state.json";

#[derive(Clone, Copy)]
struct Profile {
    default: (f64, f64),
    min: (f64, f64),
}

pub const MAIN_SIZE: (f64, f64) = (440.0, 420.0);
pub const MAIN_MIN: (f64, f64) = (240.0, 180.0);
// At this height the chart and the line that explains it fit without scrolling.
pub const HISTORY_SIZE: (f64, f64) = (920.0, 720.0);
pub const HISTORY_MIN: (f64, f64) = (540.0, 420.0);

fn profile(w: &Window) -> Option<Profile> {
    match w.label() {
        "main" => Some(Profile {
            default: MAIN_SIZE,
            min: MAIN_MIN,
        }),
        "history" => Some(Profile {
            default: HISTORY_SIZE,
            min: HISTORY_MIN,
        }),
        _ => None, // Never manage the account sign-in window.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

struct WorkArea {
    rect: Bounds,
    scale: f64,
}

impl From<&tauri::Monitor> for WorkArea {
    fn from(m: &tauri::Monitor) -> Self {
        let a = m.work_area();
        Self {
            rect: Bounds {
                x: a.position.x,
                y: a.position.y,
                width: a.size.width,
                height: a.size.height,
            },
            scale: m.scale_factor(),
        }
    }
}

impl Bounds {
    fn current(w: &Window) -> tauri::Result<Self> {
        let p = w.outer_position()?;
        let s = w.inner_size()?;
        Ok(Self {
            x: p.x,
            y: p.y,
            width: s.width,
            height: s.height,
        })
    }

    fn usable(self, areas: &[WorkArea], profile: Profile) -> bool {
        areas.iter().any(|area| {
            let r = area.rect;
            let px = |v: f64| (v * area.scale).round() as u32;
            // The configured minimum limits the outer frame. A frameless window
            // hides its resize border inside it, so the client area is smaller.
            let (min_w, min_h) = (px(profile.min.0 - 16.0), px(profile.min.1 - 10.0));
            // Permit borders outside a snapped work area, including monitors
            // at negative coordinates. The drag region must remain reachable.
            let dx = i64::from(self.x) - i64::from(r.x);
            let dy = i64::from(self.y) - i64::from(r.y);
            let visible_width = (dx + i64::from(self.width)).min(i64::from(r.width)) - dx.max(0);
            self.width >= min_w
                && self.height >= min_h
                && self.width <= r.width.saturating_mul(2)
                && self.height <= r.height.saturating_mul(2)
                && visible_width >= i64::from(min_w.min(self.width / 2))
                && dy >= -i64::from(px(10.0))
                && dy + i64::from(min_h) <= i64::from(r.height) + i64::from(px(10.0))
        })
    }
}

fn screens(w: &Window) -> tauri::Result<Vec<WorkArea>> {
    Ok(w.available_monitors()?
        .iter()
        .map(WorkArea::from)
        .filter(|a| a.rect.width > 0 && a.rect.height > 0)
        .collect())
}

// Keep the previous plugin's file format, including any other window labels.
// A failed read must not overwrite a file we couldn't access.
fn read(path: &std::path::Path) -> io::Result<serde_json::Map<String, serde_json::Value>> {
    match fs::read(path) {
        Ok(data) => Ok(serde_json::from_slice(&data).unwrap_or_default()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e),
    }
}

fn write(path: &std::path::Path, label: &str, b: Bounds) -> io::Result<()> {
    let mut state = read(path)?;
    let entry = serde_json::json!({
        "x": b.x, "y": b.y, "width": b.width, "height": b.height,
        "prev_x": b.x, "prev_y": b.y, "maximized": false,
        "visible": true, "decorated": true, "fullscreen": false,
    });
    if state.get(label) == Some(&entry) {
        return Ok(());
    }
    state.insert(label.to_owned(), entry);
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(&state)?)?;
    fs::rename(tmp, path)
}

#[derive(Default)]
struct DisplayChange {
    active: bool,
    pending: HashSet<String>,
}

fn normal(w: &Window) -> tauri::Result<bool> {
    Ok(!w.is_minimized()? && !w.is_maximized()? && !w.is_fullscreen()?)
}

fn save(w: &Window) -> tauri::Result<()> {
    if !w.is_visible()? {
        return Ok(());
    }
    persist(w)
}

fn persist(w: &Window) -> tauri::Result<()> {
    let Some(p) = profile(w) else { return Ok(()) };
    // A reset across monitors can itself generate WM_DPICHANGED. Defer
    // that write until we can query the final geometry, even after Close.
    {
        let state = w.state::<Mutex<DisplayChange>>();
        let mut change = state.lock().unwrap();
        if change.active {
            change.pending.insert(w.label().to_owned());
            return Ok(());
        }
    }
    if !normal(w)? {
        return Ok(());
    }
    let bounds = Bounds::current(w)?;
    if bounds.usable(&screens(w)?, p) {
        let dir = w.app_handle().path().app_config_dir()?;
        fs::create_dir_all(&dir)?;
        write(&dir.join(FILE), w.label(), bounds)?;
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Startup,
    Repair,
    Reset,
}

fn restore(w: &Window, mode: Mode) -> tauri::Result<()> {
    let Some(p) = profile(w) else { return Ok(()) };
    if !normal(w)? {
        return Ok(());
    }
    let areas = screens(w)?;
    if areas.is_empty() || (mode == Mode::Repair && Bounds::current(w)?.usable(&areas, p)) {
        return Ok(());
    }
    if mode != Mode::Reset {
        let path = w.app_handle().path().app_config_dir()?.join(FILE);
        let saved = read(&path)
            .ok()
            .and_then(|mut state| state.remove(w.label()))
            .and_then(|v| serde_json::from_value::<Bounds>(v).ok());
        if let Some(b) = saved.filter(|b| b.usable(&areas, p)) {
            w.set_position(PhysicalPosition::new(b.x, b.y))?;
            return w.set_size(PhysicalSize::new(b.width, b.height));
        }
    }
    // Move first so the logical constraints apply at the destination DPI.
    let primary = w
        .primary_monitor()?
        .as_ref()
        .map(WorkArea::from)
        .filter(|a| a.rect.width > 0 && a.rect.height > 0);
    let a = primary.as_ref().unwrap_or(&areas[0]);
    let r = a.rect;
    w.set_position(PhysicalPosition::new(r.x, r.y))?;
    let fit = |v: f64, limit: u32| {
        ((v * a.scale).round() as u32)
            .min(limit.saturating_sub((24.0 * a.scale).round() as u32).max(1))
    };
    w.set_size(PhysicalSize::new(
        fit(p.default.0, r.width),
        fit(p.default.1, r.height),
    ))?;
    let outer = w.outer_size()?;
    w.set_position(PhysicalPosition::new(
        r.x + (r.width.saturating_sub(outer.width) / 2) as i32,
        r.y + (r.height.saturating_sub(outer.height) / 2) as i32,
    ))
}

fn report(result: tauri::Result<()>) {
    if let Err(e) = result {
        eprintln!("Window placement: {e}");
    }
}

pub fn repair_history(window: &tauri::WebviewWindow) {
    report(restore(&window.as_ref().window(), Mode::Repair));
}

pub fn show(app: &AppHandle, reset: bool) {
    let Some(main) = app.get_webview_window("main") else {
        return;
    };
    let w = main.as_ref().window();
    report(app.run_on_main_thread(move || {
        report(w.unminimize());
        if reset {
            if w.is_fullscreen().unwrap_or(false) {
                report(w.set_fullscreen(false));
            }
            if w.is_maximized().unwrap_or(false) {
                report(w.unmaximize());
            }
        }
        report(restore(&w, if reset { Mode::Reset } else { Mode::Repair }));
        // Always leave the tray usable even if querying a monitor failed.
        report(w.show());
        report(w.set_focus());
        report(save(&w));
    }));
}

#[cfg(windows)]
pub fn display_listener(app: &AppHandle) -> impl Fn(bool) + 'static {
    let app = app.clone();
    move |settled| {
        // Drop the lock before calling into Win32. A move can deliver a
        // nested DPI notification synchronously.
        let pending = {
            let state = app.state::<Mutex<DisplayChange>>();
            let mut change = state.lock().unwrap();
            change.active = !settled;
            if !settled {
                return;
            }
            std::mem::take(&mut change.pending)
        };
        for view in app.webview_windows().values() {
            let w = view.as_ref().window();
            if w.is_visible().unwrap_or(false) {
                report(restore(&w, Mode::Repair));
            }
            if pending.contains(w.label()) {
                report(persist(&w));
            }
        }
    }
}

// Register this builder listener before the close-to-tray listener. Separate
// per-window listeners have no ordering guarantee and may see a hidden HWND.
pub fn on_window_event(w: &Window, event: &WindowEvent) {
    if matches!(
        event,
        WindowEvent::CloseRequested { .. } | WindowEvent::Focused(false)
    ) {
        report(save(w));
    }
}

pub fn plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("placement")
        .setup(|app, _| {
            app.manage(Mutex::new(DisplayChange::default()));
            Ok(())
        })
        .on_window_ready(|w| report(restore(&w, Mode::Startup)))
        .on_event(|app, event| {
            if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
                for view in app.webview_windows().values() {
                    report(save(&view.as_ref().window()));
                }
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDGET: Profile = Profile {
        default: (660.0, 500.0),
        min: (280.0, 240.0),
    };

    fn area(x: i32, y: i32, width: u32, height: u32, scale: f64) -> WorkArea {
        WorkArea {
            rect: Bounds {
                x,
                y,
                width,
                height,
            },
            scale,
        }
    }

    #[test]
    fn rejects_minimized_rect_even_when_windows_reports_normal() {
        let work = [area(1440, 2160, 2400, 1528, 1.5)];
        let tiny = Bounds {
            x: 1440,
            y: 3649,
            width: 215,
            height: 26,
        };
        assert!(!tiny.usable(&work, WIDGET));
        assert!(!Bounds {
            x: 1550,
            y: 2350,
            ..tiny
        }
        .usable(&work, WIDGET));
    }

    #[test]
    fn keeps_snapped_position_and_rechecks_after_disconnect() {
        let snapped = Bounds {
            x: 5751,
            y: 1600,
            width: 636,
            height: 422,
        };
        let screens = [
            area(0, 0, 3840, 2088, 1.5),
            area(3840, 1600, 2560, 1528, 1.5),
        ];
        assert!(snapped.usable(&screens, WIDGET));
        assert!(!snapped.usable(&screens[..1], WIDGET));
        assert!(!Bounds { x: 6399, ..snapped }.usable(&screens, WIDGET));
        assert!(!Bounds {
            y: -400,
            x: 0,
            ..snapped
        }
        .usable(&screens, WIDGET));
        assert!(!Bounds {
            width: u32::MAX,
            ..snapped
        }
        .usable(&screens, WIDGET));
    }

    #[test]
    fn minimum_uses_destination_dpi_and_accepts_negative_coordinates() {
        let screens = [area(-1920, 0, 1920, 1040, 1.0), area(0, 0, 3840, 2088, 1.5)];
        let small = Bounds {
            x: -1700,
            y: 0,
            width: 280,
            height: 240,
        };
        assert!(small.usable(&screens, WIDGET));
        assert!(!Bounds { x: 300, ..small }.usable(&screens, WIDGET));
        assert!(Bounds {
            x: 300,
            width: 420,
            height: 360,
            ..small
        }
        .usable(&screens, WIDGET));
    }

    #[test]
    fn accepts_the_smallest_window_windows_allows() {
        // The smallest widget minus the hidden resize border at each scale.
        let min = Profile {
            default: MAIN_SIZE,
            min: MAIN_MIN,
        };
        assert_eq!(min.min, (240.0, 180.0));
        for (scale, frame_w, frame_h) in [
            (1.0, 16, 9),
            (1.25, 18, 10),
            (1.5, 22, 13),
            (1.75, 24, 14),
            (2.0, 26, 15),
        ] {
            let smallest = Bounds {
                x: 100,
                y: 100,
                width: (min.min.0 * scale) as u32 - frame_w,
                height: (min.min.1 * scale) as u32 - frame_h,
            };
            assert!(
                smallest.usable(&[area(0, 0, 3840, 2088, scale)], min),
                "scale {scale}"
            );
        }
    }
}
