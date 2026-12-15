use std::{
    io::Cursor,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use xcap::{
    image::{DynamicImage, ImageFormat, RgbaImage},
    Monitor, Window,
};

#[derive(Default)]
struct CaptureState {
    running: Arc<AtomicBool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MonitorInfo {
    id: u32,
    name: String,
    width: u32,
    height: u32,
    primary: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WindowInfo {
    id: u32,
    title: String,
    app_name: String,
    width: u32,
    height: u32,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ScreenFrame {
    data_url: String,
    width: u32,
    height: u32,
}

fn monitor_by_id(id: u32) -> Result<Monitor, String> {
    Monitor::all()
        .map_err(|error| format!("Could not enumerate displays: {error}"))?
        .into_iter()
        .find(|monitor| monitor.id().ok() == Some(id))
        .ok_or_else(|| format!("Display {id} is no longer available"))
}

fn window_by_id(id: u32) -> Result<Window, String> {
    Window::all()
        .map_err(|error| format!("Could not enumerate windows: {error}"))?
        .into_iter()
        .find(|window| window.id().ok() == Some(id))
        .ok_or_else(|| format!("Window {id} is no longer available"))
}

fn encode_image(image: RgbaImage) -> Result<ScreenFrame, String> {
    let width = image.width();
    let height = image.height();
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut bytes, ImageFormat::Jpeg)
        .map_err(|error| format!("Could not encode captured frame: {error}"))?;

    Ok(ScreenFrame {
        data_url: format!("data:image/jpeg;base64,{}", BASE64.encode(bytes.into_inner())),
        width,
        height,
    })
}

fn encode_monitor_frame(monitor: &Monitor) -> Result<ScreenFrame, String> {
    let image = monitor
        .capture_image()
        .map_err(|error| format!("Screen capture failed: {error}"))?;
    encode_image(image)
}

fn encode_window_frame(window: &Window) -> Result<ScreenFrame, String> {
    let image = window
        .capture_image()
        .map_err(|error| format!("Window capture failed: {error}"))?;
    encode_image(image)
}

#[tauri::command]
fn ping() -> String {
    "Hello from the Game2Text Rust backend.".to_string()
}

#[tauri::command]
fn list_monitors() -> Result<Vec<MonitorInfo>, String> {
    let monitors = Monitor::all().map_err(|error| format!("Could not enumerate displays: {error}"))?;
    monitors
        .into_iter()
        .map(|monitor| {
            Ok(MonitorInfo {
                id: monitor.id().map_err(|error| error.to_string())?,
                name: monitor.friendly_name().unwrap_or_else(|_| "Display".to_string()),
                width: monitor.width().map_err(|error| error.to_string())?,
                height: monitor.height().map_err(|error| error.to_string())?,
                primary: monitor.is_primary().unwrap_or(false),
            })
        })
        .collect()
}

#[tauri::command]
fn list_windows() -> Result<Vec<WindowInfo>, String> {
    let windows = Window::all().map_err(|error| format!("Could not enumerate windows: {error}"))?;
    let mut result = Vec::new();

    for window in windows {
        let id = match window.id() {
            Ok(id) => id,
            Err(_) => continue,
        };
        // Do not offer the Game2Text window itself as a capture source.
        if window.pid().ok() == Some(std::process::id()) {
            continue;
        }
        let title = window.title().unwrap_or_default().trim().to_string();
        let app_name = window.app_name().unwrap_or_default();
        let width = window.width().unwrap_or(0);
        let height = window.height().unwrap_or(0);

        // Exclude invisible/utility entries that are not useful capture targets.
        if title.is_empty()
            || width == 0
            || height == 0
            || window.is_minimized().unwrap_or(true)
        {
            continue;
        }

        result.push(WindowInfo {
            id,
            title,
            app_name,
            width,
            height,
        });
    }

    Ok(result)
}

#[tauri::command]
fn capture_screenshot(monitor_id: u32) -> Result<ScreenFrame, String> {
    let monitor = monitor_by_id(monitor_id)?;
    encode_monitor_frame(&monitor)
}

#[tauri::command]
fn capture_window_screenshot(window_id: u32) -> Result<ScreenFrame, String> {
    let window = window_by_id(window_id)?;
    encode_window_frame(&window)
}

#[tauri::command]
fn start_screen_share(
    app: AppHandle,
    state: State<'_, CaptureState>,
    monitor_id: u32,
) -> Result<(), String> {
    monitor_by_id(monitor_id)?;
    start_capture_loop(app, state, move || {
        let monitor = monitor_by_id(monitor_id)?;
        encode_monitor_frame(&monitor)
    })
}

#[tauri::command]
fn start_window_share(
    app: AppHandle,
    state: State<'_, CaptureState>,
    window_id: u32,
) -> Result<(), String> {
    window_by_id(window_id)?;
    start_capture_loop(app, state, move || {
        let window = window_by_id(window_id)?;
        encode_window_frame(&window)
    })
}

fn start_capture_loop<F>(
    app: AppHandle,
    state: State<'_, CaptureState>,
    mut capture: F,
) -> Result<(), String>
where
    F: FnMut() -> Result<ScreenFrame, String> + Send + 'static,
{
    state
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .map_err(|_| "A screen share is already running".to_string())?;

    let running = Arc::clone(&state.running);
    thread::spawn(move || {
        while running.load(Ordering::SeqCst) {
            match capture() {
                Ok(frame) => {
                    if app.emit("screen-frame", frame).is_err() {
                        break;
                    }
                }
                Err(error) => {
                    let _ = app.emit("screen-capture-error", error);
                    break;
                }
            }
            thread::sleep(Duration::from_millis(250));
        }
        running.store(false, Ordering::SeqCst);
        let _ = app.emit("screen-share-stopped", ());
    });

    Ok(())
}

#[tauri::command]
fn stop_screen_share(state: State<'_, CaptureState>) {
    state.running.store(false, Ordering::SeqCst);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(CaptureState::default())
        .invoke_handler(tauri::generate_handler![
            ping,
            list_monitors,
            list_windows,
            capture_screenshot,
            capture_window_screenshot,
            start_screen_share,
            start_window_share,
            stop_screen_share
        ])
        .run(tauri::generate_context!())
        .expect("error while running Game2Text");
}
