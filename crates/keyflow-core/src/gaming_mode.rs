use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GamingModeStatus {
    pub active: bool,
    pub reason: Option<String>, // e.g. "Fullscreen App" or "Discord / Zoom Call"
}

/// Detects whether a fullscreen game or active voice/video call app (Discord, Zoom, Teams) is running.
/// Uses native Win32 APIs with near-zero CPU overhead and zero console windows.
#[cfg(windows)]
pub fn detect_gaming_or_call_activity() -> GamingModeStatus {
    if let Some(app_name) = detect_fullscreen_foreground_app() {
        return GamingModeStatus {
            active: true,
            reason: Some(format!("Fullscreen: {}", app_name)),
        };
    }
    if let Some(call_app) = detect_active_call_process() {
        return GamingModeStatus {
            active: true,
            reason: Some(format!("Active App: {}", call_app)),
        };
    }
    GamingModeStatus {
        active: false,
        reason: None,
    }
}

#[cfg(not(windows))]
pub fn detect_gaming_or_call_activity() -> GamingModeStatus {
    GamingModeStatus {
        active: false,
        reason: None,
    }
}

#[cfg(windows)]
fn detect_fullscreen_foreground_app() -> Option<String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowTextW, SM_CXSCREEN,
        SM_CYSCREEN,
    };

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut rect = RECT::default();
        if GetWindowRect(hwnd, &mut rect).is_err() {
            return None;
        }
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;

        if w < sw || h < sh || sw == 0 || sh == 0 {
            return None;
        }

        let mut title_buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, &mut title_buf);
        let title = String::from_utf16_lossy(&title_buf[..len as usize]);
        let lower = title.to_ascii_lowercase();

        // Ignore desktop shell, KeyFlow itself, and common browsers
        if title.trim().is_empty()
            || lower.contains("program manager")
            || lower.contains("keyflow")
            || lower.contains("microsoft edge")
            || lower.contains("google chrome")
            || lower.contains("firefox")
            || lower.contains("brave")
            || lower.contains("visual studio")
        {
            return None;
        }

        Some(title)
    }
}

#[cfg(windows)]
fn detect_active_call_process() -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    const TARGETS: &[(&str, &str)] = &[
        ("zoom.exe", "Zoom"),
        ("ms-teams.exe", "Microsoft Teams"),
        ("teams.exe", "Microsoft Teams"),
        ("obs64.exe", "OBS Studio"),
    ];

    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return None;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_ascii_lowercase();
                for (exe, label) in TARGETS {
                    if name == *exe {
                        found = Some((*label).to_string());
                        break;
                    }
                }
                if found.is_some() || Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        found
    }
}
