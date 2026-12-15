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
use xcap::{image::{DynamicImage, ImageFormat}, Monitor};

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

fn encode_frame(monitor: &Monitor) -> Result<ScreenFrame, String> {
    let image = monitor
        .capture_image()
        .map_err(|error| format!("Screen capture failed: {error}"))?;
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
fn capture_screenshot(monitor_id: u32) -> Result<ScreenFrame, String> {
    let monitor = monitor_by_id(monitor_id)?;
    encode_frame(&monitor)
}

#[tauri::command]
fn start_screen_share(
    app: AppHandle,
    state: State<'_, CaptureState>,
    monitor_id: u32,
) -> Result<(), String> {
    // Validate the display before reporting that sharing has started.
    monitor_by_id(monitor_id)?;

    state
        .running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .map_err(|_| "Screen sharing is already running".to_string())?;

    let running = Arc::clone(&state.running);
    thread::spawn(move || {
        while running.load(Ordering::SeqCst) {
            let result = monitor_by_id(monitor_id).and_then(|monitor| encode_frame(&monitor));
            match result {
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
            capture_screenshot,
            start_screen_share,
            stop_screen_share
        ])
        .run(tauri::generate_context!())
        .expect("error while running Game2Text");
}
