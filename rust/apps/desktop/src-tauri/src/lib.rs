use std::{
    io::Cursor,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use xcap::{
    image::{imageops::FilterType, DynamicImage, ImageFormat, RgbaImage},
    Monitor, Window,
};
#[cfg(windows)]
use windows_capture::{
    capture::{CaptureControl, Context, GraphicsCaptureApiHandler},
    frame::Frame,
    graphics_capture_api::InternalCaptureControl,
    settings::{
        ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
        MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
    },
    window::Window as WgcWindow,
};

type CaptureError = Box<dyn std::error::Error + Send + Sync>;

struct CaptureState {
    running: Arc<AtomicBool>,
    #[cfg(windows)]
    window_control: Mutex<Option<CaptureControl<WgcWindowCapture, CaptureError>>>,
}

impl Default for CaptureState {
    fn default() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
            #[cfg(windows)]
            window_control: Mutex::new(None),
        }
    }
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

struct WgcWindowCapture {
    app: AppHandle,
    running: Arc<AtomicBool>,
    scratch: Vec<u8>,
}

#[cfg(windows)]
impl GraphicsCaptureApiHandler for WgcWindowCapture {
    type Flags = (AppHandle, Arc<AtomicBool>);
    type Error = CaptureError;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            app: ctx.flags.0.clone(),
            running: Arc::clone(&ctx.flags.1),
            scratch: Vec::new(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame<'_>,
        capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if !self.running.load(Ordering::Acquire) {
            capture_control.stop();
            return Ok(());
        }

        let result = (|| -> Result<(), CaptureError> {
            let width = frame.width();
            let height = frame.height();
            let mut buffer = frame.buffer()?;
            let pixels = buffer.as_nopadding_buffer(&mut self.scratch).to_vec();
            let image = RgbaImage::from_raw(width, height, pixels)
                .ok_or("WGC returned an invalid RGBA frame buffer")?;

            // This is a UI preview, not the source image for OCR. Keep the event payload
            // small enough that the WebView can consume frames without building a
            // queue of stale screenshots behind the live capture.
            const PREVIEW_MAX_WIDTH: u32 = 960;
            let preview = if width > PREVIEW_MAX_WIDTH {
                let preview_height = ((height as u64 * PREVIEW_MAX_WIDTH as u64) / width as u64).max(1) as u32;
                xcap::image::imageops::resize(&image, PREVIEW_MAX_WIDTH, preview_height, FilterType::Triangle)
            } else {
                image
            };

            let preview_width = preview.width();
            let preview_height = preview.height();
            let mut encoded = Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(preview).write_to(&mut encoded, ImageFormat::Jpeg)?;
            let payload = ScreenFrame {
                data_url: format!(
                    "data:image/jpeg;base64,{}",
                    BASE64.encode(encoded.into_inner())
                ),
                width: preview_width,
                height: preview_height,
            };

            self.app.emit("screen-frame", payload)?;
            Ok(())
        })();

        if let Err(error) = result {
            self.running.store(false, Ordering::Release);
            let _ = self.app.emit("screen-capture-error", error.to_string());
            capture_control.stop();
        }

        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        self.running.store(false, Ordering::Release);
        let _ = self.app.emit("screen-share-stopped", ());
        Ok(())
    }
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
        if window.pid().ok() == Some(std::process::id()) {
            continue;
        }
        let title = window.title().unwrap_or_default().trim().to_string();
        let app_name = window.app_name().unwrap_or_default();
        let width = window.width().unwrap_or(0);
        let height = window.height().unwrap_or(0);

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
) -> Result<String, String> {
    #[cfg(windows)]
    {
        // XCap exposes the native HWND as a u32 identifier on Windows. Resolve the
        // target once, then keep a WGC session alive instead of re-enumerating and
        // recapturing the window for every frame.
        let target = window_by_id(window_id)?;
        let wgc_window = WgcWindow::from_raw_hwnd(window_id as usize as *mut std::ffi::c_void);
        if !wgc_window.is_valid() {
            return Err(format!("Window {window_id} is no longer a valid capture target"));
        }
        drop(target);

        state
            .running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "A screen share is already running".to_string())?;

        // Reap a previous session if its source closed or capture failed.
        if let Some(previous) = state
            .window_control
            .lock()
            .map_err(|_| "Capture control lock was poisoned".to_string())?
            .take()
        {
            let _ = previous.stop();
        }

        let settings = Settings::new(
            wgc_window,
            CursorCaptureSettings::Default,
            DrawBorderSettings::Default,
            SecondaryWindowSettings::Default,
            // JPEG + base64 + Tauri event delivery is relatively expensive. A 10 FPS
            // preview avoids flooding the WebView with frames it cannot display.
            MinimumUpdateIntervalSettings::Custom(Duration::from_millis(100)),
            DirtyRegionSettings::Default,
            ColorFormat::Rgba8,
            (app.clone(), Arc::clone(&state.running)),
        );

        match WgcWindowCapture::start_free_threaded(settings) {
            Ok(control) => {
                *state
                    .window_control
                    .lock()
                    .map_err(|_| "Capture control lock was poisoned".to_string())? = Some(control);
                Ok("Live application-window preview is running with Windows Graphics Capture.".to_string())
            }
            Err(error) => {
                state.running.store(false, Ordering::Release);
                start_capture_loop(app, state, move || {
                    let window = window_by_id(window_id)?;
                    encode_window_frame(&window)
                })?;
                Ok(format!(
                    "Windows Graphics Capture could not start ({error}); using slower XCap window capture."
                ))
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = window_by_id(window_id)?;
        start_capture_loop(app, state, move || {
            let window = window_by_id(window_id)?;
            encode_window_frame(&window)
        })?;
        Ok("Live application-window preview is running with XCap.".to_string())
    }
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
fn stop_screen_share(state: State<'_, CaptureState>) -> Result<(), String> {
    state.running.store(false, Ordering::Release);

    #[cfg(windows)]
    if let Some(control) = state
        .window_control
        .lock()
        .map_err(|_| "Capture control lock was poisoned".to_string())?
        .take()
    {
        // The source may already have closed and ended its capture thread.
        let _ = control.stop();
    }

    Ok(())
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
