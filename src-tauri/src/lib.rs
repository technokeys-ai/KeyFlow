mod bridge;
mod browsers;
mod commands;
mod state;
mod taskbar;
mod tray;
mod widget;

use state::AppState;
use tauri::Manager;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use widget::{apply_widget_settings, toggle_widget};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "keyflow_core=info,keyflow_app=info".into()),
        )
        .init();

    let app_state = AppState::init().expect("Failed to initialize KeyFlow core state");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed
                        && shortcut.matches(Modifiers::ALT, Code::KeyS)
                    {
                        if let Some(st) = app.try_state::<AppState>() {
                            let _ = toggle_widget(app, &st);
                        }
                    }
                })
                .build(),
        )
        .manage(app_state)
        .setup(|app| {
            let handle = app.handle().clone();
            let _ = tray::setup_tray(&handle);

            // Register global Alt+S shortcut for Floating Speed Pill toggle
            let alt_s = Shortcut::new(Some(Modifiers::ALT), Code::KeyS);
            let _ = app.global_shortcut().register(alt_s);

            if let Some(st) = app.try_state::<AppState>() {
                st.spawn_background_loops(handle.clone());
                bridge::spawn_local_bridge(handle.clone(), st.bridge_token.clone());
                let _ = browsers::register_all_native_hosts();
                if let Ok(settings) = st.db.load_settings() {
                    apply_widget_settings(&handle, &settings);
                }
            }

            // Reveal main window cleanly after setup (zero white flash)
            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.show();
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    let app = window.app_handle();
                    let minimize = app
                        .try_state::<AppState>()
                        .and_then(|st| st.db.load_settings().ok())
                        .map(|s| s.minimize_to_tray)
                        .unwrap_or(true);
                    if minimize {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_downloads,
            commands::add_download,
            commands::add_batch_downloads,
            commands::start_download,
            commands::pause_download,
            commands::pause_all_downloads,
            commands::remove_download,
            commands::refresh_download_url,
            commands::verify_download_hash,
            commands::get_settings,
            commands::preview_settings,
            commands::update_settings,
            commands::toggle_speed_widget,
            commands::run_speed_test_cmd,
            commands::list_speed_tests,
            commands::open_file_in_os,
            commands::reveal_in_folder,
            commands::detect_clipboard_content,
            commands::show_main_window,
            commands::list_queues,
            commands::save_queue,
            commands::delete_queue,
            commands::move_download_in_queue,
            commands::start_queue_now,
            commands::stop_queue_now,
            commands::check_is_media_url,
            commands::inspect_media_url_cmd,
            commands::start_media_download_cmd,
            commands::move_download_file,
            commands::find_duplicate_url,
            commands::clear_completed_downloads,
            commands::execute_completion_action,
            commands::check_file_exists,
            commands::get_browser_integration,
            commands::register_browsers_cmd,
        ])
        .run(tauri::generate_context!())
        .expect("error while running KeyFlow");
}
