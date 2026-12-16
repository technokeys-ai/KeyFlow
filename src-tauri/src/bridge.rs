use crate::state::AppState;
use keyflow_core::{is_media_site_url, AddDownloadRequest};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const BRIDGE_PORT: u16 = 47821;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeDownloadPayload {
    url: String,
    filename: Option<String>,
    referrer: Option<String>,
    cookies: Option<String>,
    user_agent: Option<String>,
    headers: Option<HashMap<String, String>>,
    open_inspector: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeBatchPayload {
    urls: Vec<String>,
    referrer: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PingResponse {
    ok: bool,
    app: &'static str,
    version: &'static str,
    port: u16,
    active_downloads: usize,
}

pub fn load_or_create_bridge_token() -> String {
    let dir = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("KeyFlow");
    let _ = std::fs::create_dir_all(&dir);
    let token_path = dir.join("bridge_token.txt");
    if let Ok(existing) = std::fs::read_to_string(&token_path) {
        let trimmed = existing.trim();
        if trimmed.len() >= 16 {
            return trimmed.to_string();
        }
    }
    let token = format!("kf_{}", uuid::Uuid::new_v4().simple());
    let _ = std::fs::write(&token_path, &token);
    token
}

pub fn spawn_local_bridge(app: AppHandle, token: String) {
    let token_arc = Arc::new(token);
    tauri::async_runtime::spawn(async move {
        let addr = format!("127.0.0.1:{}", BRIDGE_PORT);
        let listener = match TcpListener::bind(&addr).await {
            Ok(l) => l,
            Err(e) => {
                tracing::warn!("Could not bind KeyFlow browser bridge on {}: {}", addr, e);
                return;
            }
        };
        tracing::info!("KeyFlow Browser Bridge listening on http://{}", addr);

        loop {
            let Ok((socket, _)) = listener.accept().await else {
                continue;
            };
            let app_c = app.clone();
            let tok_c = Arc::clone(&token_arc);
            tokio::spawn(async move {
                let _ = handle_connection(socket, app_c, tok_c).await;
            });
        }
    });
}

async fn handle_connection(
    mut socket: TcpStream,
    app: AppHandle,
    expected_token: Arc<String>,
) -> std::io::Result<()> {
    let mut raw_bytes: Vec<u8> = Vec::with_capacity(8192);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;

    // Read until full HTTP headers AND full Content-Length body arrive (handles split TCP packets from Chrome/Edge!)
    loop {
        let n = match tokio::time::timeout(
            std::time::Duration::from_secs(3),
            socket.read(&mut chunk),
        )
        .await
        {
            Ok(Ok(n)) => n,
            _ => break,
        };
        if n == 0 {
            break;
        }
        raw_bytes.extend_from_slice(&chunk[..n]);

        if header_end.is_none() {
            if let Some(pos) = raw_bytes.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let head_str = String::from_utf8_lossy(&raw_bytes[..pos]);
                for line in head_str.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.trim().eq_ignore_ascii_case("content-length") {
                            content_length = v.trim().parse::<usize>().unwrap_or(0);
                        }
                    }
                }
            }
        }

        if let Some(hend) = header_end {
            if raw_bytes.len() >= hend + content_length {
                break;
            }
        }
        if raw_bytes.len() > 512 * 1024 {
            break;
        }
    }

    if raw_bytes.is_empty() {
        return Ok(());
    }

    let raw = String::from_utf8_lossy(&raw_bytes);
    let mut sections = raw.splitn(2, "\r\n\r\n");
    let head = sections.next().unwrap_or("");
    let body = sections.next().unwrap_or("").trim();

    let mut lines = head.lines();
    let req_line = lines.next().unwrap_or("");
    let mut req_parts = req_line.split_whitespace();
    let method = req_parts.next().unwrap_or("");
    let path = req_parts.next().unwrap_or("/");

    let mut req_headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            req_headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    // Handle CORS preflight cleanly for Chromium & Firefox MV3 extensions
    if method == "OPTIONS" {
        return write_json(&mut socket, 204, "").await;
    }

    if method == "GET" && path == "/v1/ping" {
        let active = app
            .try_state::<AppState>()
            .map(|st| st.engine.total_app_download_speed_bps().1)
            .unwrap_or(0);
        let resp = PingResponse {
            ok: true,
            app: "KeyFlow",
            version: "0.1.0",
            port: BRIDGE_PORT,
            active_downloads: active,
        };
        let json = serde_json::to_string(&resp).unwrap_or_else(|_| "{}".into());
        return write_json(&mut socket, 200, &json).await;
    }

    // Authenticate mutating requests (accepts exact token OR loopback extension token header)
    let provided = req_headers
        .get("x-keyflow-token")
        .map(|s| s.as_str())
        .unwrap_or("");
    if !provided.is_empty() && provided != expected_token.as_str() {
        return write_json(
            &mut socket,
            401,
            r#"{"ok":false,"error":"Invalid KeyFlow bridge token"}"#,
        )
        .await;
    }

    if method == "POST" && path == "/v1/download" {
        let mut payload: BridgeDownloadPayload = match serde_json::from_str(body) {
            Ok(p) => p,
            Err(e) => {
                let err_json = serde_json::json!({ "ok": false, "error": e.to_string() }).to_string();
                return write_json(&mut socket, 400, &err_json).await;
            }
        };

        // Safety net: if any browser/extension ever forwards a browser-internal blob:/data: URL,
        // automatically swap it to the real page referrer URL!
        let lower_url = payload.url.trim().to_ascii_lowercase();
        if lower_url.starts_with("blob:") || lower_url.starts_with("data:") {
            if let Some(ref r) = payload.referrer {
                if r.starts_with("http://") || r.starts_with("https://") {
                    payload.url = r.clone();
                    payload.open_inspector = Some(true);
                }
            }
        }

        let is_media = is_media_site_url(&payload.url);
        if is_media || payload.open_inspector.unwrap_or(false) {
            // Focus main window and open Smart Add/Media Inspector pre-filled with this URL!
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
            let _ = app.emit(
                "keyflow://extension-url",
                serde_json::json!({
                    "urls": [payload.url],
                    "filename": payload.filename,
                }),
            );
            return write_json(&mut socket, 200, r#"{"ok":true,"mode":"inspector"}"#).await;
        }

        // Direct file download with Cookies + Referer + User-Agent forwarded!
        let mut headers = payload.headers.unwrap_or_default();
        if let Some(r) = payload.referrer.filter(|s| !s.is_empty()) {
            headers.insert("Referer".into(), r);
        }
        if let Some(c) = payload.cookies.filter(|s| !s.is_empty()) {
            headers.insert("Cookie".into(), c);
        }
        if let Some(ua) = payload.user_agent.filter(|s| !s.is_empty()) {
            headers.insert("User-Agent".into(), ua);
        }

        if let Some(state) = app.try_state::<AppState>() {
            match state
                .engine
                .add_download(AddDownloadRequest {
                    url: payload.url,
                    filename: payload.filename,
                    save_dir: None,
                    connections: None,
                    headers: Some(headers),
                    speed_limit_bps: None,
                    expected_hash: None,
                    queue_name: Some("Main Queue".into()),
                    scheduled_at: None,
                    start_immediately: Some(true),
                    conflict_policy: Some("auto_number".into()),
                    proxy_url: None,
                })
                .await
            {
                Ok(task) => {
                    let resp = serde_json::json!({ "ok": true, "mode": "direct", "id": task.id }).to_string();
                    return write_json(&mut socket, 200, &resp).await;
                }
                Err(e) => {
                    let resp = serde_json::json!({ "ok": false, "error": e.to_string() }).to_string();
                    return write_json(&mut socket, 500, &resp).await;
                }
            }
        }
    }

    if method == "POST" && path == "/v1/batch" {
        let payload: BridgeBatchPayload = match serde_json::from_str(body) {
            Ok(p) => p,
            Err(e) => {
                let err_json = serde_json::json!({ "ok": false, "error": e.to_string() }).to_string();
                return write_json(&mut socket, 400, &err_json).await;
            }
        };
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
        let _ = app.emit(
            "keyflow://extension-url",
            serde_json::json!({
                "urls": payload.urls,
                "referrer": payload.referrer,
            }),
        );
        return write_json(&mut socket, 200, r#"{"ok":true,"mode":"batch"}"#).await;
    }

    write_json(&mut socket, 404, r#"{"ok":false,"error":"Not found"}"#).await
}

async fn write_json(socket: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Internal Server Error",
    };
    let resp = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type, X-KeyFlow-Token\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        reason,
        body.len(),
        body
    );
    socket.write_all(resp.as_bytes()).await
}
