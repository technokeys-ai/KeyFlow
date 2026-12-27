use keyflow_core::AppSettings;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Position, Size};

pub fn widget_dimensions(size: &str) -> (f64, f64) {
    match size {
        "compact" => (176.0, 48.0),
        "expanded" => (268.0, 72.0),
        _ => (226.0, 60.0),
    }
}

pub fn apply_widget_settings(app: &AppHandle, settings: &AppSettings) {
    let Some(win) = app.get_webview_window("widget") else {
        return;
    };

    let (w, h) = widget_dimensions(&settings.widget_size);
    let _ = win.set_size(Size::Logical(LogicalSize::new(w, h)));

    if settings.widget_enabled {
        // Position neatly in bottom-right above taskbar if not yet visible
        if !win.is_visible().unwrap_or(false) {
            if let Ok(Some(monitor)) = win.primary_monitor() {
                let scale = monitor.scale_factor();
                let mon_w = monitor.size().width as f64 / scale;
                let mon_h = monitor.size().height as f64 / scale;
                let x = (mon_w - w - 24.0).max(16.0);
                let y = (mon_h - h - 72.0).max(16.0);
                let _ = win.set_position(Position::Logical(LogicalPosition::new(x, y)));
            }
        }
        let _ = win.set_always_on_top(settings.widget_always_on_top);
        let _ = win.show();
    } else {
        let _ = win.hide();
    }

    let _ = app.emit("keyflow://settings-changed", settings);
}

pub fn toggle_widget(app: &AppHandle, state: &crate::state::AppState) -> Result<bool, String> {
    let mut settings = state.db.load_settings().map_err(|e| e.to_string())?;
    settings.widget_enabled = !settings.widget_enabled;
    state.db.save_settings(&settings).map_err(|e| e.to_string())?;
    apply_widget_settings(app, &settings);
    Ok(settings.widget_enabled)
}
