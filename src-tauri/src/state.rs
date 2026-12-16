use crate::taskbar::set_taskbar_progress;
use keyflow_core::{
    net_monitor::measure_tcp_ping_ms, Database, DownloadEngine, EngineEvent, NetworkSpeedSnapshot,
    SystemNetMonitor,
};
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub struct AppState {
    pub db: Arc<Database>,
    pub engine: Arc<DownloadEngine>,
    pub speedtest_running: Arc<AtomicBool>,
    pub net_monitor: Arc<Mutex<SystemNetMonitor>>,
    pub active_media: Arc<Mutex<std::collections::HashMap<String, (tokio::task::AbortHandle, Arc<AtomicU32>)>>>,
    pub bridge_token: String,
}

impl AppState {
    pub fn init() -> Result<Self, String> {
        let data_dir = dirs::data_local_dir()
            .unwrap_or_else(|| std::env::temp_dir())
            .join("KeyFlow");
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        let db_path = data_dir.join("keyflow.db");

        let db = Arc::new(Database::open(db_path).map_err(|e| e.to_string())?);
        let engine = Arc::new(DownloadEngine::new(Arc::clone(&db)).map_err(|e| e.to_string())?);

        let bridge_token = crate::bridge::load_or_create_bridge_token();

        Ok(Self {
            db,
            engine,
            speedtest_running: Arc::new(AtomicBool::new(false)),
            net_monitor: Arc::new(Mutex::new(SystemNetMonitor::new())),
            active_media: Arc::new(Mutex::new(std::collections::HashMap::new())),
            bridge_token,
        })
    }

    pub fn spawn_background_loops(&self, app: AppHandle) {
        // 1. Bridge EngineEvent -> Tauri events + Windows Taskbar Progress + Native Toasts
        let mut rx = self.engine.subscribe();
        let app_ev = app.clone();
        let engine_ref = Arc::clone(&self.engine);

        tauri::async_runtime::spawn(async move {
            while let Ok(ev) = rx.recv().await {
                match ev {
                    EngineEvent::TaskAdded(task) => {
                        let _ = app_ev.emit("keyflow://task-added", &task);
                    }
                    EngineEvent::TaskUpdated(task) => {
                        let _ = app_ev.emit("keyflow://task-updated", &task);
                    }
                    EngineEvent::Progress(update) => {
                        let _ = app_ev.emit("keyflow://task-progress", &update);
                        // Update Windows taskbar progress bar
                        if let Some(main_win) = app_ev.get_webview_window("main") {
                            if let Ok(tasks) = engine_ref.list_downloads() {
                                let (done, total, active) = aggregate_active_progress(&tasks);
                                set_taskbar_progress(&main_win, done, total, active);
                            }
                        }
                    }
                    EngineEvent::TaskCompleted(mut task) => {
                        // Run Post-Download Pipelines (Smart Category Folder Routing + Auto-Extract Archives)
                        if let Ok(settings) = engine_ref.db().load_settings() {
                            if let Ok(new_path) = keyflow_core::run_post_download_pipelines(
                                &task.file_path,
                                task.category,
                                &settings,
                            )
                            .await
                            {
                                if new_path != task.file_path {
                                    task.file_path = new_path.clone();
                                    if let Some(p) = std::path::Path::new(&new_path).parent() {
                                        task.save_dir = p.to_string_lossy().to_string();
                                    }
                                    let _ = engine_ref.db().upsert_download(&task);
                                }
                            }
                        }
                        let _ = app_ev.emit("keyflow://task-completed", &task);
                        if let Some(main_win) = app_ev.get_webview_window("main") {
                            if let Ok(tasks) = engine_ref.list_downloads() {
                                let (done, total, active) = aggregate_active_progress(&tasks);
                                set_taskbar_progress(&main_win, done, total, active);

                                // Check if all items in this task's queue are now finished -> trigger queue completion action!
                                let remaining_in_queue = tasks.iter().any(|t| {
                                    t.queue_name == task.queue_name
                                        && matches!(
                                            t.status,
                                            keyflow_core::DownloadStatus::Downloading
                                                | keyflow_core::DownloadStatus::Probing
                                                | keyflow_core::DownloadStatus::Queued
                                        )
                                });
                                if !remaining_in_queue {
                                    if let Ok(queues) = engine_ref.db().list_queues() {
                                        if let Some(q) = queues.into_iter().find(|x| x.name == task.queue_name) {
                                            if q.completion_action != "none" {
                                                let _ = app_ev.emit(
                                                    "keyflow://queue-completed",
                                                    serde_json::json!({
                                                        "queueName": q.name,
                                                        "action": q.completion_action,
                                                        "customCommand": q.custom_command,
                                                        "folderPath": task.save_dir,
                                                    }),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        let _ = app_ev
                            .notification()
                            .builder()
                            .title("KeyFlow — Download Complete")
                            .body(format!("{} finished downloading.", task.filename))
                            .show();
                    }
                    EngineEvent::TaskFailed { id, error } => {
                        let _ = app_ev.emit(
                            "keyflow://task-failed",
                            serde_json::json!({ "id": id, "error": error }),
                        );
                    }
                    EngineEvent::TaskRemoved(id) => {
                        let _ = app_ev.emit("keyflow://task-removed", &id);
                    }
                }
            }
        });

        // 2. Live Network Speed Telemetry Loop (Win32 GetIfTable2 + KeyFlow App Speed + Ping)
        let app_net = app.clone();
        let net_mon = Arc::clone(&self.net_monitor);
        let engine_net = Arc::clone(&self.engine);

        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(500));
            let mut tick: u64 = 0;
            let mut last_ping: Option<u32> = None;

            loop {
                interval.tick().await;
                tick += 1;

                // Measure TCP ping every 3 seconds (6 ticks * 500ms) in background without stalling
                if tick % 6 == 1 {
                    if let Ok(p) = tokio::time::timeout(
                        Duration::from_millis(450),
                        measure_tcp_ping_ms(),
                    )
                    .await
                    {
                        if p.is_some() {
                            last_ping = p;
                        }
                    }
                }

                let (sys_dl, sys_ul) = net_mon.lock().sample_bps();
                let (app_dl, active_count) = engine_net.total_app_download_speed_bps();
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0);

                let snapshot = NetworkSpeedSnapshot {
                    timestamp_ms: ts,
                    system_download_bps: sys_dl,
                    system_upload_bps: sys_ul,
                    app_download_bps: app_dl,
                    app_upload_bps: 0,
                    ping_ms: last_ping,
                    active_downloads: active_count,
                };

                let _ = app_net.emit("keyflow://net-speed", &snapshot);
            }
        });

        // 3. Background Queue & Download-Later Scheduler Loop (checks every 5 seconds)
        let db_sched = Arc::clone(&self.db);
        let eng_sched = Arc::clone(&self.engine);
        let app_sched = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            loop {
                interval.tick().await;
                let now_utc = chrono::Utc::now();
                let now_local_hm = chrono::Local::now().format("%H:%M").to_string();

                let Ok(tasks) = eng_sched.list_downloads() else {
                    continue;
                };
                let Some(st) = app_sched.try_state::<AppState>() else {
                    continue;
                };

                // A) Individual scheduled_at tasks
                for task in &tasks {
                    if matches!(
                        task.status,
                        keyflow_core::DownloadStatus::Paused | keyflow_core::DownloadStatus::Queued
                    ) {
                        if let Some(due) = task.scheduled_at {
                            if due <= now_utc {
                                let _ = crate::commands::start_task_internal(&app_sched, &st, &task.id).await;
                            }
                        }
                    }
                }

                // B) Queue-level schedules (start_time / stop_time)
                if let Ok(queues) = db_sched.list_queues() {
                    for q in queues {
                        if !q.schedule_enabled {
                            continue;
                        }
                        if q.start_time.as_deref() == Some(now_local_hm.as_str()) {
                            let active_in_q = tasks
                                .iter()
                                .filter(|t| {
                                    t.queue_name == q.name
                                        && matches!(
                                            t.status,
                                            keyflow_core::DownloadStatus::Downloading
                                                | keyflow_core::DownloadStatus::Probing
                                        )
                                })
                                .count() as u32;
                            let mut slots = q.max_concurrent.saturating_sub(active_in_q);
                            for t in tasks.iter().filter(|t| {
                                t.queue_name == q.name
                                    && matches!(
                                        t.status,
                                        keyflow_core::DownloadStatus::Paused
                                            | keyflow_core::DownloadStatus::Queued
                                    )
                            }) {
                                if slots == 0 {
                                    break;
                                }
                                let _ = crate::commands::start_task_internal(&app_sched, &st, &t.id).await;
                                slots -= 1;
                            }
                        }
                        if q.stop_time.as_deref() == Some(now_local_hm.as_str()) {
                            for t in tasks.iter().filter(|t| {
                                t.queue_name == q.name
                                    && matches!(
                                        t.status,
                                        keyflow_core::DownloadStatus::Downloading
                                            | keyflow_core::DownloadStatus::Probing
                                            | keyflow_core::DownloadStatus::Queued
                                    )
                            }) {
                                let _ = crate::commands::pause_task_internal(&app_sched, &st, &t.id).await;
                            }
                        }
                    }
                }
            }
        });

        // 4. Background Missing-File Watcher (detects if any completed file was deleted/moved externally)
        let db_watch = Arc::clone(&self.db);
        let app_watch = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(3));
            let mut known_missing: std::collections::HashSet<String> =
                std::collections::HashSet::new();

            // Seed initial state so we only alert on newly deleted files during this session
            if let Ok(initial) = db_watch.list_downloads() {
                for t in initial {
                    if t.status == keyflow_core::DownloadStatus::Completed && t.file_missing {
                        known_missing.insert(t.id);
                    }
                }
            }

            loop {
                interval.tick().await;
                let Ok(tasks) = db_watch.list_downloads() else {
                    continue;
                };
                for t in tasks {
                    if t.status != keyflow_core::DownloadStatus::Completed {
                        continue;
                    }
                    if t.file_missing {
                        if known_missing.insert(t.id.clone()) {
                            let _ = app_watch.emit(
                                "keyflow://file-missing",
                                serde_json::json!({
                                    "id": t.id,
                                    "filename": t.filename,
                                    "filePath": t.file_path,
                                }),
                            );
                            let _ = app_watch.emit("keyflow://task-updated", &t);
                            let _ = app_watch
                                .notification()
                                .builder()
                                .title("KeyFlow — File Deleted from Disk")
                                .body(format!(
                                    "{} was removed or moved from its download folder.",
                                    t.filename
                                ))
                                .show();
                        }
                    } else if known_missing.remove(&t.id) {
                        // File reappeared!
                        let _ = app_watch.emit("keyflow://task-updated", &t);
                    }
                }
            }
        });

        // 5. Auto Gaming / Call Mode Loop (monitors fullscreen games & Zoom/Teams/OBS every 4s)
        let db_game = Arc::clone(&self.db);
        let eng_game = Arc::clone(&self.engine);
        let app_game = app.clone();
        tauri::async_runtime::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(4));
            let mut last_active = false;
            loop {
                interval.tick().await;
                let Ok(settings) = db_game.load_settings() else {
                    continue;
                };
                if !settings.auto_gaming_mode {
                    if last_active {
                        last_active = false;
                        eng_game.set_global_speed_limit(settings.global_speed_limit_bps);
                        let _ = app_game.emit(
                            "keyflow://gaming-mode",
                            keyflow_core::GamingModeStatus {
                                active: false,
                                reason: None,
                            },
                        );
                    }
                    continue;
                }

                let status = keyflow_core::detect_gaming_or_call_activity();
                if status.active != last_active {
                    last_active = status.active;
                    if status.active {
                        eng_game.set_global_speed_limit(settings.gaming_mode_speed_limit_bps);
                    } else {
                        eng_game.set_global_speed_limit(settings.global_speed_limit_bps);
                    }
                    let _ = app_game.emit("keyflow://gaming-mode", &status);
                }
            }
        });
    }
}

fn aggregate_active_progress(tasks: &[keyflow_core::DownloadTask]) -> (u64, u64, bool) {
    let mut done = 0u64;
    let mut total = 0u64;
    let mut active = false;
    for t in tasks {
        if t.status == keyflow_core::DownloadStatus::Downloading {
            active = true;
            if let Some(tot) = t.total_bytes {
                done = done.saturating_add(t.downloaded_bytes);
                total = total.saturating_add(tot);
            }
        }
    }
    (done, total, active)
}
