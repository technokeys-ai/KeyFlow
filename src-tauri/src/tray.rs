use crate::state::AppState;
use crate::widget::toggle_widget;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

pub fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "Show / Hide KeyFlow", true, None::<&str>)?;
    let widget_item = MenuItem::with_id(
        app,
        "toggle_widget",
        "Toggle Floating Speed Pill (Alt+S)",
        true,
        None::<&str>,
    )?;
    let pause_item = MenuItem::with_id(app, "pause_all", "Pause All Downloads", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit KeyFlow", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&show_item, &widget_item, &pause_item, &sep, &quit_item])?;

    let icon_bytes = include_bytes!("../icons/32x32.png");
    let icon = Image::from_bytes(icon_bytes)?;

    let _tray = TrayIconBuilder::with_id("keyflow-tray")
        .icon(icon)
        .tooltip("KeyFlow — Crafted by TechnoKeys")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => {
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        let _ = win.show();
                        let _ = win.unminimize();
                        let _ = win.set_focus();
                    }
                }
            }
            "toggle_widget" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let _ = toggle_widget(app, &state);
                }
            }
            "pause_all" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let engine = state.engine.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = engine.pause_all().await;
                    });
                }
            }
            "quit" => {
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
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.show();
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
        })
        .build(app)?;

    Ok(())
}
