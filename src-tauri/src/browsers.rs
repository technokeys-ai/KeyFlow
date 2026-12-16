use serde::Serialize;
use std::path::{Path, PathBuf};

const HOST_NAME: &str = "com.technokeys.keyflow";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedBrowser {
    pub id: String,
    pub name: String,
    pub engine: String, // "chromium" | "firefox"
    pub installed: bool,
    pub native_host_registered: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserIntegrationInfo {
    pub bridge_url: String,
    pub bridge_token: String,
    pub chromium_extension_dir: String,
    pub firefox_extension_dir: String,
    pub browsers: Vec<DetectedBrowser>,
}

struct BrowserSpec {
    id: &'static str,
    name: &'static str,
    engine: &'static str,
    reg_subkey: &'static str,
    detect_paths: &'static [&'static str],
}

const BROWSER_SPECS: &[BrowserSpec] = &[
    BrowserSpec {
        id: "chrome",
        name: "Google Chrome",
        engine: "chromium",
        reg_subkey: r"Software\Google\Chrome\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
            r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
            r"%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe",
        ],
    },
    BrowserSpec {
        id: "edge",
        name: "Microsoft Edge",
        engine: "chromium",
        reg_subkey: r"Software\Microsoft\Edge\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[
            r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
            r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        ],
    },
    BrowserSpec {
        id: "brave",
        name: "Brave Browser",
        engine: "chromium",
        reg_subkey: r"Software\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[
            r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe",
            r"%LOCALAPPDATA%\BraveSoftware\Brave-Browser\Application\brave.exe",
        ],
    },
    BrowserSpec {
        id: "opera",
        name: "Opera",
        engine: "chromium",
        reg_subkey: r"Software\Google\Chrome\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"%LOCALAPPDATA%\Programs\Opera\opera.exe"],
    },
    BrowserSpec {
        id: "opera_gx",
        name: "Opera GX",
        engine: "chromium",
        reg_subkey: r"Software\Google\Chrome\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"%LOCALAPPDATA%\Programs\Opera GX\opera.exe"],
    },
    BrowserSpec {
        id: "vivaldi",
        name: "Vivaldi",
        engine: "chromium",
        reg_subkey: r"Software\Vivaldi\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[
            r"%LOCALAPPDATA%\Vivaldi\Application\vivaldi.exe",
            r"C:\Program Files\Vivaldi\Application\vivaldi.exe",
        ],
    },
    BrowserSpec {
        id: "arc",
        name: "Arc Browser",
        engine: "chromium",
        reg_subkey: r"Software\Google\Chrome\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"%LOCALAPPDATA%\Packages\TheBrowserCompany.Arc_ttt1ap7aakyb4"],
    },
    BrowserSpec {
        id: "yandex",
        name: "Yandex Browser",
        engine: "chromium",
        reg_subkey: r"Software\Yandex\YandexBrowser\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"%LOCALAPPDATA%\Yandex\YandexBrowser\Application\browser.exe"],
    },
    BrowserSpec {
        id: "thorium",
        name: "Thorium",
        engine: "chromium",
        reg_subkey: r"Software\Chromium\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"%LOCALAPPDATA%\Thorium\Application\thorium.exe"],
    },
    BrowserSpec {
        id: "firefox",
        name: "Mozilla Firefox",
        engine: "firefox",
        reg_subkey: r"Software\Mozilla\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[
            r"C:\Program Files\Mozilla Firefox\firefox.exe",
            r"C:\Program Files (x86)\Mozilla Firefox\firefox.exe",
        ],
    },
    BrowserSpec {
        id: "zen",
        name: "Zen Browser",
        engine: "firefox",
        reg_subkey: r"Software\Mozilla\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[
            r"C:\Program Files\Zen Browser\zen.exe",
            r"%LOCALAPPDATA%\Zen Browser\zen.exe",
        ],
    },
    BrowserSpec {
        id: "floorp",
        name: "Floorp",
        engine: "firefox",
        reg_subkey: r"Software\Mozilla\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"C:\Program Files\Ablaze Floorp\floorp.exe"],
    },
    BrowserSpec {
        id: "librewolf",
        name: "LibreWolf",
        engine: "firefox",
        reg_subkey: r"Software\LibreWolf\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"C:\Program Files\LibreWolf\librewolf.exe"],
    },
    BrowserSpec {
        id: "waterfox",
        name: "Waterfox",
        engine: "firefox",
        reg_subkey: r"Software\Waterfox\NativeMessagingHosts\com.technokeys.keyflow",
        detect_paths: &[r"C:\Program Files\Waterfox\waterfox.exe"],
    },
];

fn expand_env_path(template: &str) -> PathBuf {
    let local = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .to_string_lossy()
        .to_string();
    PathBuf::from(template.replace("%LOCALAPPDATA%", &local))
}

fn extension_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        // Check alongside KeyFlow.exe (e.g. release/browser-extension or ../browser-extension)
        if let Some(dir) = exe.parent() {
            let direct = dir.join("browser-extension");
            if direct.exists() {
                return direct;
            }
            if let Some(parent) = dir.parent() {
                let up = parent.join("browser-extension");
                if up.exists() {
                    return up;
                }
            }
        }
    }
    PathBuf::from(r"F:\AI\IDEA\KeyFlow\browser-extension")
}

pub fn get_browser_integration_info(bridge_token: &str) -> BrowserIntegrationInfo {
    let ext_root = extension_root_dir();
    let browsers = BROWSER_SPECS
        .iter()
        .map(|spec| {
            let installed = spec
                .detect_paths
                .iter()
                .any(|p| expand_env_path(p).exists());
            let native_host_registered = is_reg_key_present(spec.reg_subkey);
            DetectedBrowser {
                id: spec.id.into(),
                name: spec.name.into(),
                engine: spec.engine.into(),
                installed,
                native_host_registered,
            }
        })
        .collect();

    BrowserIntegrationInfo {
        bridge_url: format!("http://127.0.0.1:{}", crate::bridge::BRIDGE_PORT),
        bridge_token: bridge_token.to_string(),
        chromium_extension_dir: ext_root.join("chromium").to_string_lossy().to_string(),
        firefox_extension_dir: ext_root.join("firefox").to_string_lossy().to_string(),
        browsers,
    }
}

/// Writes Native Messaging manifests for Chromium & Firefox and registers them in HKCU (no Admin needed).
pub fn register_all_native_hosts() -> Result<usize, String> {
    let host_dir = dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("KeyFlow")
        .join("native-host");
    std::fs::create_dir_all(&host_dir).map_err(|e| e.to_string())?;

    let exe_path = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .to_string();

    let chromium_manifest = serde_json::json!({
        "name": HOST_NAME,
        "description": "KeyFlow Native Messaging Host — Crafted by TechnoKeys",
        "path": exe_path,
        "type": "stdio",
        "allowed_origins": [
            "chrome-extension://keyflowtechnokeyscompanionext001/"
        ]
    });

    let firefox_manifest = serde_json::json!({
        "name": HOST_NAME,
        "description": "KeyFlow Native Messaging Host — Crafted by TechnoKeys",
        "path": exe_path,
        "type": "stdio",
        "allowed_extensions": [
            "keyflow@technokeys.dev"
        ]
    });

    let chromium_path = host_dir.join("com.technokeys.keyflow.chromium.json");
    let firefox_path = host_dir.join("com.technokeys.keyflow.firefox.json");
    std::fs::write(
        &chromium_path,
        serde_json::to_string_pretty(&chromium_manifest).unwrap(),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        &firefox_path,
        serde_json::to_string_pretty(&firefox_manifest).unwrap(),
    )
    .map_err(|e| e.to_string())?;

    let mut count = 0usize;
    let mut seen_keys = std::collections::HashSet::new();
    for spec in BROWSER_SPECS {
        if !seen_keys.insert(spec.reg_subkey) {
            continue;
        }
        let manifest_path = if spec.engine == "firefox" {
            &firefox_path
        } else {
            &chromium_path
        };
        if write_hkcu_default_value(spec.reg_subkey, manifest_path).is_ok() {
            count += 1;
        }
    }

    Ok(count)
}

#[cfg(windows)]
fn is_reg_key_present(subkey: &str) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("reg")
        .args(["query", &format!("HKCU\\{}", subkey)])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn is_reg_key_present(_subkey: &str) -> bool {
    false
}

#[cfg(windows)]
fn write_hkcu_default_value(subkey: &str, manifest_path: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let status = std::process::Command::new("reg")
        .args([
            "add",
            &format!("HKCU\\{}", subkey),
            "/ve",
            "/t",
            "REG_SZ",
            "/d",
            &manifest_path.to_string_lossy(),
            "/f",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("reg add failed for {}", subkey))
    }
}

#[cfg(not(windows))]
fn write_hkcu_default_value(_subkey: &str, _manifest_path: &Path) -> Result<(), String> {
    Ok(())
}
