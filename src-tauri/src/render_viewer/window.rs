//! VIEW-0A: one native Render Viewer tool window. It never owns an RT/GPU session.
//! Construct hidden during Tauri setup (not in a synchronous IPC handler: on
//! Windows creating a WebView2 there can deadlock the UI message pump).
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};

pub const VIEWER_LABEL: &str = "render-viewer";
const GEOMETRY_FILE: &str = "render-viewer-window-0.1.json";

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct SavedGeometry { x: i32, y: i32, width: u32, height: u32 }

impl SavedGeometry {
    fn valid(self) -> bool {
        (760..=8192).contains(&self.width) &&
        (480..=8192).contains(&self.height) &&
        (-200_000..=200_000).contains(&self.x) &&
        (-200_000..=200_000).contains(&self.y)
    }
    // A disconnected secondary monitor must never strand the Viewer offscreen.
    fn visible_on(self, monitors: &[tauri::Monitor]) -> bool {
        monitors.iter().any(|monitor| {
            let p = monitor.position();
            let s = monitor.size();
            let left = self.x.max(p.x) as i64;
            let top = self.y.max(p.y) as i64;
            let right = (i64::from(self.x) + i64::from(self.width))
                .min(i64::from(p.x) + i64::from(s.width));
            let bottom = (i64::from(self.y) + i64::from(self.height))
                .min(i64::from(p.y) + i64::from(s.height));
            right - left >= 80 && bottom - top >= 80
        })
    }
}

fn config_path(app: &tauri::AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|p| p.join(GEOMETRY_FILE))
}
fn load_geometry(app: &tauri::AppHandle) -> Option<SavedGeometry> {
    let bytes = std::fs::read(config_path(app)?).ok()?;
    serde_json::from_slice::<SavedGeometry>(&bytes).ok().filter(|g| g.valid())
}
fn persist_geometry(window: &tauri::WebviewWindow) {
    let Ok(position) = window.outer_position() else { return };
    let Ok(size) = window.outer_size() else { return };
    let geometry = SavedGeometry { x: position.x, y: position.y,
        width: size.width, height: size.height };
    if !geometry.valid() { return }
    let Some(path) = config_path(window.app_handle()) else { return };
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() { return }
    // Tiny preference, not a render asset: overwrite on every close so moving
    // between two monitors is saved even when a previous settings file exists.
    if let Ok(contents) = serde_json::to_vec(&geometry) {
        if let Err(error) = std::fs::write(&path, contents) {
            eprintln!("[VIEW0A][WARN] geometry save failed: {error}");
        }
    }
}

pub fn setup(app: &mut tauri::App) -> tauri::Result<()> {
    let viewer = WebviewWindowBuilder::new(app, VIEWER_LABEL,
        WebviewUrl::App("render-viewer.html".into()))
        .title("RW_KERNEL_MAX · Render Viewer")
        .inner_size(1180.0, 760.0)
        .min_inner_size(760.0, 480.0)
        .resizable(true)
        .visible(false)
        .build()?;
    if let Some(geometry) = load_geometry(app.handle()) {
        if let Ok(monitors) = viewer.available_monitors() {
            if geometry.visible_on(&monitors) {
                // Saved dimensions/coordinates are physical pixels, so the restore
                // remains attached to a real monitor even with differing DPI.
                let _ = viewer.set_size(PhysicalSize::new(geometry.width, geometry.height));
                let _ = viewer.set_position(PhysicalPosition::new(geometry.x, geometry.y));
            }
        }
    }
    Ok(())
}

/// Caller-gated, fixed-label entry point: no arbitrary URL or window label.
#[tauri::command]
pub fn rw_render_viewer_open(caller: tauri::WebviewWindow) -> Result<(), String> {
    if caller.label() != "main" { return Err("VIEW0A_MAIN_WINDOW_REQUIRED".into()) }
    let window = caller.app_handle().get_webview_window(VIEWER_LABEL)
        .ok_or_else(|| "VIEW0A_NOT_INITIALIZED".to_string())?;
    window.show().map_err(|e| format!("VIEW0A_SHOW_FAILED:{e}"))?;
    window.set_focus().map_err(|e| format!("VIEW0A_FOCUS_FAILED:{e}"))
}

pub fn handle_viewer_event(window: &tauri::Window, event: &tauri::WindowEvent) {
    if window.label() != VIEWER_LABEL { return }
    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
        // Hide rather than destroy, so reopening needs no WebView2 construction.
        if let Some(viewer) = window.app_handle().get_webview_window(VIEWER_LABEL) {
            persist_geometry(&viewer);
        }
        api.prevent_close();
        let _ = window.hide();
    }
}

pub fn close_with_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window(VIEWER_LABEL) {
        persist_geometry(&window);
        // Destroy bypasses CloseRequested/hide; main app can exit normally.
        let _ = window.destroy();
    }
}
