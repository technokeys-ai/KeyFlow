use crate::state::AppState;
use crate::widget::{apply_widget_settings, toggle_widget};
use keyflow_core::{
    execute_media_download, inspect_media_url, integrity::looks_like_checksum, is_media_site_url,
    run_speed_test, AddDownloadRequest, AppSettings, DownloadCategory, DownloadProgressUpdate,
    DownloadStatus, DownloadTask, MediaDownloadRequest, MediaInspectResult, QueueConfig,
    SpeedTestResult,
};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

const MEDIA_REQ_HEADER_KEY: &str = "X-KeyFlow-Media-Req";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardDetection {
    pub urls: Vec<String>,
    pub checksum: Option<String>,
}

#[tauri::command]
pub async fn list_downloads(state: State<'_, AppState>) -> Result<Vec<DownloadTask>, String> {
    state.engine.list_downloads().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_download(
    state: State<'_, AppState>,
    req: AddDownloadRequest,
) -> Result<DownloadTask, String> {
    state
        .engine
        .add_download(req)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_batch_downloads(
    state: State<'_, AppState>,
    urls: Vec<String>,
    save_dir: Option<String>,
    connections: Option<u32>,
    queue_name: Option<String>,
) -> Result<Vec<DownloadTask>, String> {
    let mut created = Vec::new();
    for raw in urls {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(task) = state
            .engine
            .add_download(AddDownloadRequest {
                url: trimmed.to_string(),
                filename: None,
                save_dir: save_dir.clone(),
                connections,
                headers: None,
                speed_limit_bps: None,
                expected_hash: None,
                queue_name: queue_name.clone(),
                scheduled_at: None,
                start_immediately: Some(true),
                conflict_policy: None,
                proxy_url: None,
            })
            .await
        {
            created.push(task);
        }
    }
    Ok(created)
}

pub async fn start_task_internal(
    app: &AppHandle,
    state: &AppState,
    id: &str,
) -> Result<(), String> {
    if let Ok(Some(task)) = state.db.get_download(id) {
        if is_media_site_url(&task.url) {
            // Avoid double-spawning if already active
            if state.active_media.lock().contains_key(id) {
                return Ok(());
            }
            // Resume media download via yt-dlp --continue using the EXACT original MediaDownloadRequest
            // (preserving selected quality/format_id, container, subtitles, chapters, thumbnails, trim, SponsorBlock)
            let mut req: MediaDownloadRequest = task
                .headers
                .get(MEDIA_REQ_HEADER_KEY)
                .and_then(|raw| serde_json::from_str::<MediaDownloadRequest>(raw).ok())
                .unwrap_or_else(|| {
                    let ext = std::path::Path::new(&task.filename)
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("mp4")
                        .to_ascii_lowercase();
                    let title_stem = std::path::Path::new(&task.filename)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .map(|s| s.to_string());
                    let mode = if task.category == DownloadCategory::Audio {
                        "audio".to_string()
                    } else {
                        "video".to_string()
                    };
                    MediaDownloadRequest {
                        url: task.url.clone(),
                        title: title_stem,
                        save_dir: Some(task.save_dir.clone()),
                        mode,
                        format_id: Some("best".to_string()),
                        quality_label: None,
                        container: Some(ext),
                        subtitle_lang: None,
                        subtitle_url: None,
                        thumbnail_url: None,
                        embed_thumbnail: false,
                        save_thumbnail: false,
                        chapters_mode: None,
                        sponsorblock: false,
                        trim_start: None,
                        trim_end: None,
                        queue_name: Some(task.queue_name.clone()),
                        scheduled_at: None,
                        start_immediately: Some(true),
                        conflict_policy: Some("resume".to_string()),
                    }
                });

            // Use "resume" policy so yt-dlp --continue resumes the existing .part file
            // without passing --force-overwrites (which would wipe .part and restart from 0%)
            req.save_dir = Some(task.save_dir.clone());
            req.conflict_policy = Some("resume".to_string());

            let mut resuming = task.clone();
            resuming.status = DownloadStatus::Downloading;
            resuming.error_message = None;
            resuming.updated_at = chrono::Utc::now();
            state.db.upsert_download(&resuming).map_err(|e| e.to_string())?;
            let _ = app.emit("keyflow://task-updated", &resuming);

            spawn_media_worker(app.clone(), state, id.to_string(), req, task.save_dir);
            return Ok(());
        }
    }

    state
        .engine
        .start_download(id)
        .await
        .map_err(|e| e.to_string())
}

pub async fn pause_task_internal(
    app: &AppHandle,
    state: &AppState,
    id: &str,
) -> Result<(), String> {
    if let Some((handle, pid_slot)) = state.active_media.lock().remove(id) {
        let pid = pid_slot.load(Ordering::SeqCst);
        handle.abort();
        kill_process_tree(pid);
        if let Ok(Some(mut task)) = state.db.get_download(id) {
            task.status = DownloadStatus::Paused;
            task.speed_bps = 0;
            task.updated_at = chrono::Utc::now();
            let _ = state.db.upsert_download(&task);
            let _ = app.emit("keyflow://task-updated", &task);
        }
        return Ok(());
    }

    state
        .engine
        .pause_download(id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_download(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    start_task_internal(&app, &state, &id).await
}

fn kill_process_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

fn cleanup_partial_files(save_dir: &str, file_path: &str) {
    let _ = std::fs::remove_file(file_path);
    let _ = std::fs::remove_file(format!("{}.part", file_path));
    let _ = std::fs::remove_file(format!("{}.ytdl", file_path));

    let stem = std::path::Path::new(file_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if stem.len() >= 4 {
        if let Ok(entries) = std::fs::read_dir(save_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with(stem)
                        && (name.ends_with(".part")
                            || name.ends_with(".ytdl")
                            || name.contains(".part-Frag"))
                    {
                        let _ = std::fs::remove_file(&p);
                    }
                }
            }
        }
    }
}

#[tauri::command]
pub async fn pause_download(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    pause_task_internal(&app, &state, &id).await
}

#[tauri::command]
pub async fn pause_all_downloads(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let media_entries: Vec<(String, (tokio::task::AbortHandle, Arc<AtomicU32>))> = {
        let mut guard = state.active_media.lock();
        guard.drain().collect()
    };
    for (id, (handle, pid_slot)) in media_entries {
        let pid = pid_slot.load(Ordering::SeqCst);
        handle.abort();
        kill_process_tree(pid);
        if let Ok(Some(mut task)) = state.db.get_download(&id) {
            task.status = DownloadStatus::Paused;
            task.speed_bps = 0;
            task.updated_at = chrono::Utc::now();
            let _ = state.db.upsert_download(&task);
            let _ = app.emit("keyflow://task-updated", &task);
        }
    }
    state.engine.pause_all().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_download(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    delete_file: bool,
) -> Result<(), String> {
    // 1. Immediately abort & kill active yt-dlp process tree if running
    let killed_media = if let Some((handle, pid_slot)) = state.active_media.lock().remove(&id) {
        let pid = pid_slot.load(Ordering::SeqCst);
        handle.abort();
        kill_process_tree(pid);
        true
    } else {
        false
    };

    let existing_task = state.db.get_download(&id).ok().flatten();
    let was_active = existing_task
        .as_ref()
        .map(|t| {
            matches!(
                t.status,
                DownloadStatus::Downloading | DownloadStatus::Probing | DownloadStatus::Queued
            )
        })
        .unwrap_or(false);

    if killed_media {
        // Brief pause so Windows releases file handles from killed yt-dlp/ffmpeg
        tokio::time::sleep(std::time::Duration::from_millis(180)).await;
    }

    let should_delete_disk = delete_file || was_active || killed_media;
    if should_delete_disk {
        if let Some(ref t) = existing_task {
            cleanup_partial_files(&t.save_dir, &t.file_path);
        }
    }

    state
        .engine
        .remove_download(&id, should_delete_disk)
        .await
        .map_err(|e| e.to_string())?;
    let _ = app.emit("keyflow://task-removed", &id);
    Ok(())
}

#[tauri::command]
pub async fn refresh_download_url(
    state: State<'_, AppState>,
    id: String,
    new_url: String,
    auto_resume: bool,
) -> Result<DownloadTask, String> {
    state
        .engine
        .refresh_download_url(&id, &new_url, auto_resume)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn verify_download_hash(
    state: State<'_, AppState>,
    id: String,
    expected_hash: Option<String>,
) -> Result<DownloadTask, String> {
    state
        .engine
        .verify_download_hash(&id, expected_hash)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.load_settings().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn preview_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<(), String> {
    state
        .engine
        .set_global_speed_limit(settings.global_speed_limit_bps);
    apply_widget_settings(&app, &settings);
    Ok(())
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state
        .db
        .save_settings(&settings)
        .map_err(|e| e.to_string())?;
    state
        .engine
        .set_global_speed_limit(settings.global_speed_limit_bps);
    apply_widget_settings(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub async fn toggle_speed_widget(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    toggle_widget(&app, &state)
}

#[tauri::command]
pub async fn run_speed_test_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SpeedTestResult, String> {
    if state
        .speedtest_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("A speed test is already running".to_string());
    }

    let app_clone = app.clone();
    let res = run_speed_test(move |progress| {
        let _ = app_clone.emit("keyflow://speedtest-progress", &progress);
    })
    .await;

    state.speedtest_running.store(false, Ordering::SeqCst);

    match res {
        Ok(result) => {
            let _ = state.db.save_speed_test(&result);
            let _ = app.emit("keyflow://speedtest-complete", &result);
            Ok(result)
        }
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn list_speed_tests(state: State<'_, AppState>) -> Result<Vec<SpeedTestResult>, String> {
    state.db.list_speed_tests(10).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_file_in_os(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reveal_in_folder(app: AppHandle, path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if p.exists() {
        app.opener()
            .reveal_item_in_dir(p)
            .map_err(|e| e.to_string())
    } else if let Some(parent) = p.parent().filter(|d| d.exists()) {
        app.opener()
            .open_path(parent.to_string_lossy().to_string(), None::<&str>)
            .map_err(|e| e.to_string())
    } else {
        Err("Folder does not exist on disk".to_string())
    }
}

#[tauri::command]
pub async fn detect_clipboard_content(app: AppHandle) -> Result<ClipboardDetection, String> {
    let text = app.clipboard().read_text().unwrap_or_default();
    let checksum = looks_like_checksum(&text);
    let urls: Vec<String> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| l.starts_with("http://") || l.starts_with("https://"))
        .map(|l| l.to_string())
        .collect();
    Ok(ClipboardDetection { urls, checksum })
}

#[tauri::command]
pub async fn show_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
    Ok(())
}

#[tauri::command]
pub async fn list_queues(state: State<'_, AppState>) -> Result<Vec<QueueConfig>, String> {
    state.db.list_queues().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_queue(
    state: State<'_, AppState>,
    queue: QueueConfig,
) -> Result<Vec<QueueConfig>, String> {
    state.db.upsert_queue(&queue).map_err(|e| e.to_string())?;
    state.db.list_queues().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_queue(
    state: State<'_, AppState>,
    name: String,
) -> Result<Vec<QueueConfig>, String> {
    state.db.delete_queue(&name).map_err(|e| e.to_string())?;
    state.db.list_queues().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn move_download_in_queue(
    state: State<'_, AppState>,
    id: String,
    delta: i64,
) -> Result<Vec<DownloadTask>, String> {
    state
        .db
        .move_download_in_queue(&id, delta)
        .map_err(|e| e.to_string())?;
    state.engine.list_downloads().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_queue_now(
    app: AppHandle,
    state: State<'_, AppState>,
    queue_name: String,
) -> Result<(), String> {
    let queues = state.db.list_queues().map_err(|e| e.to_string())?;
    let max_c = queues
        .iter()
        .find(|q| q.name == queue_name)
        .map(|q| q.max_concurrent)
        .unwrap_or(2);
    let tasks = state.engine.list_downloads().map_err(|e| e.to_string())?;
    let mut started = 0u32;
    for t in tasks {
        if t.queue_name == queue_name
            && matches!(
                t.status,
                keyflow_core::DownloadStatus::Paused
                    | keyflow_core::DownloadStatus::Queued
                    | keyflow_core::DownloadStatus::Failed
            )
        {
            if started >= max_c {
                break;
            }
            let _ = start_download(app.clone(), state.clone(), t.id.clone()).await;
            started += 1;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_queue_now(
    app: AppHandle,
    state: State<'_, AppState>,
    queue_name: String,
) -> Result<(), String> {
    let tasks = state.engine.list_downloads().map_err(|e| e.to_string())?;
    for t in tasks {
        if t.queue_name == queue_name
            && matches!(
                t.status,
                keyflow_core::DownloadStatus::Downloading
                    | keyflow_core::DownloadStatus::Probing
                    | keyflow_core::DownloadStatus::Queued
            )
        {
            let _ = pause_download(app.clone(), state.clone(), t.id.clone()).await;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn check_is_media_url(url: String) -> Result<bool, String> {
    Ok(is_media_site_url(&url))
}

#[tauri::command]
pub async fn inspect_media_url_cmd(url: String) -> Result<MediaInspectResult, String> {
    inspect_media_url(&url).await
}

#[tauri::command]
pub async fn start_media_download_cmd(
    app: AppHandle,
    state: State<'_, AppState>,
    req: MediaDownloadRequest,
) -> Result<DownloadTask, String> {
    let settings = state.db.load_settings().map_err(|e| e.to_string())?;
    let save_dir = req
        .save_dir
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| settings.default_save_dir.clone());
    std::fs::create_dir_all(&save_dir).map_err(|e| e.to_string())?;

    let container = req
        .container
        .clone()
        .unwrap_or_else(|| if req.mode == "audio" { "mp3".into() } else { "mp4".into() });
    let raw_title = req
        .title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Media Download".into());
    let base_title: String = raw_title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            _ => c,
        })
        .collect();
    let display_filename = format!("{}.{}", base_title.trim(), container);

    let mut headers = std::collections::HashMap::new();
    if let Ok(req_json) = serde_json::to_string(&req) {
        headers.insert(MEDIA_REQ_HEADER_KEY.to_string(), req_json);
    }

    let should_start = req.start_immediately.unwrap_or(true) && req.scheduled_at.is_none();

    let now = chrono::Utc::now();
    let task_id = uuid::Uuid::new_v4().to_string();
    let task = DownloadTask {
        id: task_id.clone(),
        url: req.url.clone(),
        final_url: None,
        filename: display_filename.clone(),
        save_dir: save_dir.clone(),
        file_path: std::path::Path::new(&save_dir)
            .join(&display_filename)
            .to_string_lossy()
            .to_string(),
        category: if req.mode == "audio" {
            DownloadCategory::Audio
        } else {
            DownloadCategory::Video
        },
        status: if should_start {
            DownloadStatus::Downloading
        } else {
            DownloadStatus::Queued
        },
        total_bytes: None,
        downloaded_bytes: 0,
        speed_bps: 0,
        eta_seconds: None,
        connections: 1,
        supports_range: true,
        etag: None,
        last_modified: None,
        mime_type: None,
        headers,
        speed_limit_bps: None,
        expected_hash: None,
        computed_sha256: None,
        computed_md5: None,
        hash_verified: None,
        error_message: None,
        queue_name: req.queue_name.clone().unwrap_or_else(|| "Main Queue".into()),
        queue_position: 0,
        scheduled_at: req.scheduled_at,
        created_at: now,
        updated_at: now,
        completed_at: None,
        file_missing: false,
        segments: Vec::new(),
    };

    state.db.upsert_download(&task).map_err(|e| e.to_string())?;
    let _ = app.emit("keyflow://task-added", &task);

    if should_start {
        spawn_media_worker(app, &state, task_id, req, save_dir);
    }

    Ok(task)
}

fn spawn_media_worker(
    app: AppHandle,
    state: &AppState,
    tid: String,
    req_bg: MediaDownloadRequest,
    save_dir: String,
) {
    let db = state.db.clone();
    let active_media = state.active_media.clone();
    let app_bg = app.clone();
    let save_path_buf = std::path::PathBuf::from(&save_dir);
    let tid_key = tid.clone();
    let pid_slot = Arc::new(AtomicU32::new(0));
    let pid_for_worker = Arc::clone(&pid_slot);

    let join = tokio::spawn(async move {
        let app_prog = app_bg.clone();
        let tid_prog = tid.clone();
        let db_prog = db.clone();
        let mut last_db_flush = std::time::Instant::now();
        let res = execute_media_download(&req_bg, &save_path_buf, Some(pid_for_worker), move |tick| {
            let upd = DownloadProgressUpdate {
                id: tid_prog.clone(),
                status: DownloadStatus::Downloading,
                downloaded_bytes: tick.downloaded_bytes,
                total_bytes: tick.total_bytes,
                speed_bps: tick.speed_bps,
                eta_seconds: tick.eta_seconds,
                segments: Vec::new(),
                error_message: None,
            };
            let _ = app_prog.emit("keyflow://task-progress", &upd);

            if last_db_flush.elapsed() >= std::time::Duration::from_secs(2) {
                last_db_flush = std::time::Instant::now();
                if let Ok(Some(mut cur)) = db_prog.get_download(&tid_prog) {
                    if cur.status == DownloadStatus::Downloading {
                        cur.downloaded_bytes = tick.downloaded_bytes;
                        if tick.total_bytes.is_some() {
                            cur.total_bytes = tick.total_bytes;
                        }
                        cur.updated_at = chrono::Utc::now();
                        let _ = db_prog.upsert_download(&cur);
                    }
                }
            }
        })
        .await;

        active_media.lock().remove(&tid);

        match res {
            Ok(final_path) => {
                if let Ok(Some(mut done)) = db.get_download(&tid) {
                    done.status = DownloadStatus::Completed;
                    done.file_path = final_path.clone();
                    if let Some(name) = std::path::Path::new(&final_path)
                        .file_name()
                        .and_then(|n| n.to_str())
                    {
                        done.filename = name.to_string();
                    }
                    if let Ok(meta) = std::fs::metadata(&final_path) {
                        done.total_bytes = Some(meta.len());
                        done.downloaded_bytes = meta.len();
                    }
                    done.file_missing = !std::path::Path::new(&final_path).exists();
                    done.speed_bps = 0;
                    done.eta_seconds = Some(0);
                    done.completed_at = Some(chrono::Utc::now());
                    done.updated_at = chrono::Utc::now();
                    let _ = db.upsert_download(&done);
                    let _ = app_bg.emit("keyflow://task-completed", &done);
                }
            }
            Err(err) => {
                if let Ok(Some(mut failed)) = db.get_download(&tid) {
                    if failed.status != DownloadStatus::Paused {
                        failed.status = DownloadStatus::Failed;
                        failed.error_message = Some(err.clone());
                        failed.updated_at = chrono::Utc::now();
                        let _ = db.upsert_download(&failed);
                        let _ = app_bg.emit(
                            "keyflow://task-failed",
                            serde_json::json!({ "id": tid, "error": err }),
                        );
                    }
                }
            }
        }
    });

    state
        .active_media
        .lock()
        .insert(tid_key, (join.abort_handle(), pid_slot));
}

#[tauri::command]
pub async fn find_duplicate_url(
    state: State<'_, AppState>,
    url: String,
) -> Result<Option<DownloadTask>, String> {
    let target = url.trim().to_ascii_lowercase();
    if target.is_empty() {
        return Ok(None);
    }
    let tasks = state.db.list_downloads().map_err(|e| e.to_string())?;
    Ok(tasks.into_iter().find(|t| {
        t.url.trim().to_ascii_lowercase() == target
            || t.final_url
                .as_deref()
                .map(|u| u.trim().to_ascii_lowercase() == target)
                .unwrap_or(false)
    }))
}

#[tauri::command]
pub async fn clear_completed_downloads(
    app: AppHandle,
    state: State<'_, AppState>,
    delete_files: bool,
) -> Result<usize, String> {
    let tasks = state.db.list_downloads().map_err(|e| e.to_string())?;
    let mut removed = 0usize;
    for t in tasks {
        if t.status == DownloadStatus::Completed {
            if delete_files {
                let _ = std::fs::remove_file(&t.file_path);
            }
            let _ = state.db.delete_download(&t.id);
            let _ = app.emit("keyflow://task-removed", &t.id);
            removed += 1;
        }
    }
    Ok(removed)
}

#[tauri::command]
pub async fn execute_completion_action(
    app: AppHandle,
    action: String,
    custom_command: Option<String>,
    folder_path: Option<String>,
) -> Result<(), String> {
    #[cfg(windows)]
    let run_hidden = |prog: &str, args: &[&str]| -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new(prog)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };

    #[cfg(not(windows))]
    let run_hidden = |prog: &str, args: &[&str]| -> Result<(), String> {
        std::process::Command::new(prog)
            .args(args)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    };

    match action.as_str() {
        "none" => Ok(()),
        "shutdown" => run_hidden("shutdown", &["/s", "/t", "0"]),
        "restart" => run_hidden("shutdown", &["/r", "/t", "0"]),
        "hibernate" => run_hidden("shutdown", &["/h"]),
        "sleep" => run_hidden(
            "powershell",
            &[
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
            ],
        ),
        "lock" => run_hidden("rundll32.exe", &["user32.dll,LockWorkStation"]),
        "exit_app" => {
            app.exit(0);
            Ok(())
        }
        "notify_sound" => {
            let _ = run_hidden(
                "powershell",
                &[
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    "[System.Media.SystemSounds]::Exclamation.Play()",
                ],
            );
            Ok(())
        }
        "open_folder" => {
            if let Some(dir) = folder_path.filter(|s| !s.trim().is_empty()) {
                let _ = app.opener().open_path(dir, None::<&str>);
            }
            Ok(())
        }
        "disconnect_net" => run_hidden("netsh", &["wlan", "disconnect"]),
        "custom_command" => {
            if let Some(cmd) = custom_command.filter(|s| !s.trim().is_empty()) {
                run_hidden("cmd", &["/C", &cmd])?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

#[tauri::command]
pub async fn check_file_exists(
    save_dir: String,
    filename: String,
) -> Result<Option<String>, String> {
    let dir = std::path::Path::new(save_dir.trim());
    if !dir.exists() {
        return Ok(None);
    }
    let clean: String = filename
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => ' ',
            _ => c,
        })
        .collect();
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let direct = dir.join(trimmed);
    if direct.is_file() {
        return Ok(Some(direct.to_string_lossy().to_string()));
    }
    // Also check stem across common media extensions in case yt-dlp saved with another container
    if let Some(stem) = std::path::Path::new(trimmed).file_stem().and_then(|s| s.to_str()) {
        for ext in ["mp4", "mkv", "webm", "mp3", "m4a", "flac"] {
            let p = dir.join(format!("{}.{}", stem, ext));
            if p.is_file() {
                return Ok(Some(p.to_string_lossy().to_string()));
            }
        }
    }
    Ok(None)
}

#[tauri::command]
pub async fn get_browser_integration(
    state: State<'_, AppState>,
) -> Result<crate::browsers::BrowserIntegrationInfo, String> {
    Ok(crate::browsers::get_browser_integration_info(
        &state.bridge_token,
    ))
}

#[tauri::command]
pub async fn register_browsers_cmd(
    state: State<'_, AppState>,
) -> Result<crate::browsers::BrowserIntegrationInfo, String> {
    crate::browsers::register_all_native_hosts()?;
    Ok(crate::browsers::get_browser_integration_info(
        &state.bridge_token,
    ))
}

#[tauri::command]
pub async fn move_download_file(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    new_dir: String,
) -> Result<DownloadTask, String> {
    let mut task = state
        .db
        .get_download(&id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Download not found".to_string())?;

    let src = std::path::PathBuf::from(&task.file_path);
    if !src.exists() {
        return Err("Source file no longer exists on disk".to_string());
    }

    let dest_dir = std::path::PathBuf::from(new_dir.trim());
    std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
    let file_name = src
        .file_name()
        .ok_or_else(|| "Invalid source filename".to_string())?;
    let mut dest = dest_dir.join(file_name);
    if dest == src {
        return Ok(task);
    }
    if dest.exists() {
        let stem = dest
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file");
        let ext = dest
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e))
            .unwrap_or_default();
        dest = dest_dir.join(format!("{}_moved{}", stem, ext));
    }

    // Try atomic rename first; fall back to copy + remove across different drives (e.g. C:\ -> F:\)
    if std::fs::rename(&src, &dest).is_err() {
        std::fs::copy(&src, &dest).map_err(|e| format!("Failed copying file: {}", e))?;
        std::fs::remove_file(&src).map_err(|e| format!("Failed removing old file: {}", e))?;
    }

    task.save_dir = dest_dir.to_string_lossy().to_string();
    task.file_path = dest.to_string_lossy().to_string();
    task.file_missing = false;
    task.updated_at = chrono::Utc::now();
    state.db.upsert_download(&task).map_err(|e| e.to_string())?;
    let _ = app.emit("keyflow://task-updated", &task);
    Ok(task)
}
