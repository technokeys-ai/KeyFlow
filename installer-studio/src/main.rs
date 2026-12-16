#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

const EMBEDDED_PAYLOAD: &[u8] = include_bytes!(env!("KEYFLOW_PAYLOAD_RESOLVED"));
const APP_NAME: &str = "KeyFlow";
const APP_VERSION: &str = "0.1.0";
const PUBLISHER: &str = "TechnoKeys";
const DEFAULT_INSTALL_DIR: &str = r"C:\Program Files\KeyFlow";
const UNINSTALL_REG_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\KeyFlow";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallerBootstrap {
    mode: String, // "install" | "update" | "uninstall"
    version: String,
    default_dir: String,
    existing_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProgressEvent {
    pct: u32,
    message: String,
}

fn run_hidden(prog: &str, args: &[&str]) -> bool {
    let mut cmd = std::process::Command::new(prog);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.status().map(|s| s.success()).unwrap_or(false)
}

fn query_reg_install_location(hive: &str) -> Option<String> {
    let mut cmd = std::process::Command::new("reg");
    cmd.args([
        "query",
        &format!("{}\\{}", hive, UNINSTALL_REG_KEY),
        "/v",
        "InstallLocation",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if line.contains("InstallLocation") && line.contains("REG_SZ") {
            let val = line.split("REG_SZ").nth(1)?.trim();
            if !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

fn detect_existing_install() -> Option<String> {
    query_reg_install_location("HKLM")
        .or_else(|| query_reg_install_location("HKCU"))
        .or_else(|| {
            if Path::new(DEFAULT_INSTALL_DIR).join("KeyFlow.exe").exists() {
                Some(DEFAULT_INSTALL_DIR.to_string())
            } else {
                None
            }
        })
}

fn stop_running_keyflow() {
    let _ = run_hidden("taskkill", &["/F", "/T", "/IM", "KeyFlow.exe"]);
    std::thread::sleep(std::time::Duration::from_millis(250));
}

fn create_shortcut(shortcut_path: &Path, target_exe: &Path, work_dir: &Path) {
    let ps = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{}'); \
         $s.TargetPath = '{}'; \
         $s.WorkingDirectory = '{}'; \
         $s.IconLocation = '{},0'; \
         $s.Description = 'KeyFlow — Crafted by TechnoKeys'; \
         $s.Save()",
        shortcut_path.to_string_lossy().replace('\'', "''"),
        target_exe.to_string_lossy().replace('\'', "''"),
        work_dir.to_string_lossy().replace('\'', "''"),
        target_exe.to_string_lossy().replace('\'', "''"),
    );
    let _ = run_hidden(
        "powershell",
        &["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps],
    );
}

fn remove_shortcuts() {
    if let Some(desktop) = dirs::desktop_dir() {
        let _ = std::fs::remove_file(desktop.join("KeyFlow.lnk"));
    }
    let pub_desktop = PathBuf::from(r"C:\Users\Public\Desktop\KeyFlow.lnk");
    let _ = std::fs::remove_file(pub_desktop);

    let start_menu = PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\KeyFlow");
    let _ = std::fs::remove_dir_all(start_menu);
    if let Some(roaming) = dirs::config_dir() {
        let _ = std::fs::remove_dir_all(
            roaming
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("KeyFlow"),
        );
    }
}

fn register_uninstall_hklm(install_dir: &Path) {
    let key = format!("HKLM\\{}", UNINSTALL_REG_KEY);
    let exe = install_dir.join("KeyFlow.exe");
    let uninst = install_dir.join("uninstall.exe");
    let uninst_cmd = format!("\"{}\" --uninstall", uninst.to_string_lossy());

    let pairs: &[(&str, &str, &str)] = &[
        ("DisplayName", "REG_SZ", APP_NAME),
        ("DisplayVersion", "REG_SZ", APP_VERSION),
        ("Publisher", "REG_SZ", PUBLISHER),
        ("InstallLocation", "REG_SZ", &install_dir.to_string_lossy()),
        ("DisplayIcon", "REG_SZ", &exe.to_string_lossy()),
        ("UninstallString", "REG_SZ", &uninst_cmd),
        ("QuietUninstallString", "REG_SZ", &uninst_cmd),
        ("NoModify", "REG_DWORD", "1"),
        ("NoRepair", "REG_DWORD", "1"),
    ];

    for (name, kind, val) in pairs {
        let _ = run_hidden("reg", &["add", &key, "/v", name, "/t", kind, "/d", val, "/f"]);
    }
}

fn remove_registry_keys() {
    let _ = run_hidden(
        "reg",
        &["delete", &format!("HKLM\\{}", UNINSTALL_REG_KEY), "/f"],
    );
    let _ = run_hidden(
        "reg",
        &["delete", &format!("HKCU\\{}", UNINSTALL_REG_KEY), "/f"],
    );
}

#[tauri::command]
fn get_bootstrap() -> InstallerBootstrap {
    let is_uninstall = std::env::args().any(|a| a == "--uninstall");
    let existing = detect_existing_install();
    let mode = if is_uninstall {
        "uninstall"
    } else if existing.is_some() {
        "update"
    } else {
        "install"
    };
    InstallerBootstrap {
        mode: mode.to_string(),
        version: APP_VERSION.to_string(),
        default_dir: existing
            .clone()
            .unwrap_or_else(|| DEFAULT_INSTALL_DIR.to_string()),
        existing_dir: existing,
    }
}

#[tauri::command]
async fn run_install(
    app: AppHandle,
    install_dir: String,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    language: String,
    widget_enabled: bool,
    smart_category_folders: bool,
) -> Result<String, String> {
    let target = PathBuf::from(install_dir.trim());
    let emit_prog = |pct: u32, msg: &str| {
        let _ = app.emit(
            "installer://progress",
            ProgressEvent {
                pct,
                message: msg.to_string(),
            },
        );
    };

    emit_prog(10, "Stopping any running KeyFlow processes...");
    stop_running_keyflow();

    emit_prog(22, "Preparing installation directory...");
    if let Some(prev) = detect_existing_install() {
        let prev_path = PathBuf::from(&prev);
        if prev_path != target && prev_path.exists() {
            let _ = std::fs::remove_file(prev_path.join("KeyFlow.exe"));
        }
    }
    std::fs::create_dir_all(&target).map_err(|e| format!("Failed creating install dir: {}", e))?;

    emit_prog(42, "Decompressing Zstd KeyFlow payload...");
    let decoder = zstd::stream::read::Decoder::new(Cursor::new(EMBEDDED_PAYLOAD))
        .map_err(|e| format!("Failed initializing Zstd decoder: {}", e))?;
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(&target)
        .map_err(|e| format!("Failed extracting KeyFlow payload: {}", e))?;

    emit_prog(66, "Saving initial language & widget preferences...");
    let prefs_json = serde_json::json!({
        "language": language,
        "widgetEnabled": widget_enabled,
        "smartCategoryFolders": smart_category_folders,
    });
    let _ = std::fs::write(
        target.join("installer_prefs.json"),
        serde_json::to_string_pretty(&prefs_json).unwrap(),
    );

    emit_prog(76, "Installing branded KeyFlow Uninstaller...");
    if let Ok(self_exe) = std::env::current_exe() {
        let uninst_dest = target.join("uninstall.exe");
        if self_exe != uninst_dest {
            let _ = std::fs::copy(&self_exe, &uninst_dest);
        }
    }

    emit_prog(84, "Creating shortcuts & registering Windows Apps entry...");
    let exe_path = target.join("KeyFlow.exe");
    if desktop_shortcut {
        let pub_desktop = PathBuf::from(r"C:\Users\Public\Desktop\KeyFlow.lnk");
        create_shortcut(&pub_desktop, &exe_path, &target);
    }
    if start_menu_shortcut {
        let sm_dir = PathBuf::from(r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\KeyFlow");
        let _ = std::fs::create_dir_all(&sm_dir);
        create_shortcut(&sm_dir.join("KeyFlow.lnk"), &exe_path, &target);
    }

    remove_registry_keys();
    register_uninstall_hklm(&target);

    emit_prog(100, "KeyFlow installed successfully!");
    Ok(exe_path.to_string_lossy().to_string())
}

#[tauri::command]
async fn launch_de_elevated(exe_path: String) -> Result<(), String> {
    // Launch via explorer.exe so KeyFlow runs de-elevated (standard user token -> Drag & Drop works!)
    let mut cmd = std::process::Command::new("explorer.exe");
    cmd.arg(&exe_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn run_uninstall(app: AppHandle) -> Result<(), String> {
    let emit_prog = |pct: u32, msg: &str| {
        let _ = app.emit(
            "installer://progress",
            ProgressEvent {
                pct,
                message: msg.to_string(),
            },
        );
    };

    emit_prog(15, "Stopping running KeyFlow processes...");
    stop_running_keyflow();

    emit_prog(40, "Removing Desktop & Start Menu shortcuts...");
    remove_shortcuts();

    emit_prog(62, "Cleaning Windows Registry & WebView2 cache...");
    let install_dir = detect_existing_install()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_INSTALL_DIR));
    remove_registry_keys();

    if let Some(local) = dirs::data_local_dir() {
        let _ = std::fs::remove_dir_all(local.join("com.technokeys.keyflow"));
        let _ = std::fs::remove_dir_all(local.join("com.technokeys.keyflow.setup"));
    }

    emit_prog(85, "Removing KeyFlow binaries & installation folder...");
    let _ = std::fs::remove_file(install_dir.join("KeyFlow.exe"));
    let _ = std::fs::remove_dir_all(install_dir.join("browser-extension"));

    // Spawn hidden background retry loop to delete uninstall.exe & the entire install folder after exit
    let dir_str = install_dir.to_string_lossy().replace('\'', "''");
    let cleanup_ps = format!(
        "Start-Sleep -Milliseconds 900; \
         for ($i=0; $i -lt 15; $i++) {{ \
           if (Test-Path '{}') {{ Remove-Item -LiteralPath '{}' -Recurse -Force -ErrorAction SilentlyContinue }} else {{ break }}; \
           Start-Sleep -Milliseconds 400 \
         }}",
        dir_str, dir_str
    );
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &cleanup_ps]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = cmd.spawn();

    emit_prog(100, "KeyFlow completely removed from your system.");
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            if let Some(win) = app.get_webview_window("installer") {
                let _ = win.show();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            run_install,
            launch_de_elevated,
            run_uninstall,
        ])
        .run(tauri::generate_context!())
        .expect("error running KeyFlow Installer");
}
