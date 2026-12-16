<div align="center">
  <img src="public/keyflow-icon.png" width="110" height="110" alt="KeyFlow Logo" />
  <h1>⚡ KeyFlow — Crafted by TechnoKeys</h1>
  <p>
    <strong>Ultra-Fast, Next-Generation Download Manager built with 100% Rust + Tauri v2</strong><br />
    Designed to outperform IDM, JDownloader, and bloated Electron apps in speed, reliability, and visual craft.
  </p>

  <p>
    <a href="https://github.com/sponsors/technokeys-ai"><img src="https://img.shields.io/badge/Sponsor-%E2%9D%A4-ea4aaa?style=for-the-badge&logo=github-sponsors&logoColor=white" alt="Sponsor on GitHub" /></a>
    <a href="https://github.com/technokeys-ai/KeyFlow/releases/latest"><img src="https://img.shields.io/github/v/release/technokeys-ai/KeyFlow?style=for-the-badge&color=00E5FF&label=Download" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/Engine-100%25%20Rust-orange?style=for-the-badge&logo=rust" alt="100% Rust" />
    <img src="https://img.shields.io/badge/Shell-Tauri%20v2-A855F7?style=for-the-badge&logo=tauri" alt="Tauri v2" />
  </p>
  <p>
    <a href="https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Setup-v0.1.0-x64.exe"><img src="https://img.shields.io/badge/Windows-Download%20x64-0078D6?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows" /></a>
    <a href="https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow_0.1.0_aarch64.dmg"><img src="https://img.shields.io/badge/macOS-Download%20DMG-10B981?style=for-the-badge&logo=apple&logoColor=white" alt="Download for macOS" /></a>
    <a href="https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow_0.1.0_amd64.AppImage"><img src="https://img.shields.io/badge/Linux-Download%20AppImage-F59E0B?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux" /></a>
  </p>
</div>

---

## ✨ Visual Showcase

### 🖥️ Obsidian Glass Main Dashboard
<p align="center">
  <img src="docs/assets/keyflow-main-dashboard.png" alt="KeyFlow Main Dashboard" width="820" />
</p>

### 📅 Scheduler, Queues & 10 On-Completion Power Actions
<p align="center">
  <img src="docs/assets/scheduler-automation-actions.png" alt="KeyFlow Scheduler & Automation Actions" width="760" />
</p>

<p align="center">
  <img src="docs/assets/scheduler-queues-files.png" alt="KeyFlow Queues & Download Later" width="760" />
</p>

### 🧩 Universal Browser Companion (Chromium & Firefox)
<p align="center">
  <img src="docs/assets/browser-extension-popup.png" alt="KeyFlow Browser Extension Popup" width="280" />
  &nbsp;&nbsp;&nbsp;
  <img src="docs/assets/browser-video-capture-button.png" alt="Floating Download with KeyFlow Capture Button" width="240" />
</p>

### 🎬 Live Video Demos

#### YouTube Media Pro Inspector & Live Download Demo
<p align="center">
  <img src="docs/assets/youtube-download-demo.webp" alt="YouTube Media Pro Inspector & Live Download Demo" width="820" />
</p>
<p align="center">
  <a href="https://github.com/technokeys-ai/KeyFlow/raw/main/docs/assets/youtube-download-demo.mp4">▶ Download Full HD MP4</a>
</p>

#### Command Palette (`Ctrl+K`) & UI Walkthrough
<p align="center">
  <img src="docs/assets/command-palette-and-ui-tour.webp" alt="Command Palette & UI Tour" width="820" />
</p>
<p align="center">
  <a href="https://github.com/technokeys-ai/KeyFlow/raw/main/docs/assets/command-palette-and-ui-tour.mp4">▶ Download Full HD MP4</a>
</p>

- **Smart Pre-Download Inspector:** Preview thumbnail, channel, duration, and every real resolution (`8K / 4K UHD`, `2K QHD`, `1080p`, `720p`) or **Audio Only** (`MP3 / M4A / FLAC`).
- **Real Per-Video Subtitles (`.srt`) & Native Chapters:** Automatically detects only the real subtitles available in each video, embeds/splits chapters (visible in **PotPlayer**, **VLC**, **MPV**), and saves/embeds thumbnails.
- **Zero 99% Stalls:** Up to **32 parallel connections** with dynamic work-stealing, crash-proof SQLite WAL persistence, **Refresh Expired Link**, and **SHA-256 / MD5 Integrity Gate**.

---

## 🚀 Complete Feature Set

| Category | Features |
| :--- | :--- |
| **Core Rust Engine** | 1–32 parallel work-stealing threads • Disk pre-allocation + 256 KB RAM write buffers • Exponential backoff (`429/503/Timeout`) • Per-download **SOCKS5 / HTTP Proxy** • Conflict resolver (`Auto-Number (1)` / `Overwrite` / `Cancel`) |
| **Live Speed Pill (`Alt+S`)** | Always-on-top frameless glass pill • Native Win32 `GetIfTable2` system throughput + KeyFlow app speed • Live sparkline & Ping (`ms`) • Drag & drop URLs directly onto it • Adjustable opacity & size |
| **Built-in Ad-Free Speed Test** | Multi-stream real Download, Upload, Ping & Jitter test • One-click **85% Auto-Calibrate Speed Cap** |
| **Queues & Scheduler** | IDM-style **Download Later** & custom queues • Priority reordering (`#1`, Top / Up / Down / Bottom) • Scheduled Start/Stop times • **10 On-Completion Actions** (Shutdown, Sleep, Hibernate, Restart, Lock, Exit, Sound, Open Folder, Disconnect Wi-Fi, Custom Command) with a 30s cancellable countdown |
| **Smart Automation** | **Auto Gaming / Call Mode** (detects fullscreen games & Zoom/Teams/OBS and throttles automatically) • **Auto-Extract** (`ZIP / 7z / RAR`) • **Smart Category Subfolders** (`Video`, `Audio`, `Apps`, `Archives`, `Documents`) • External file-deletion watcher + **Move to Folder** |
| **Universal Browser Extension** | Manifest V3 for **Chrome, Edge, Brave, Opera, Opera GX, Vivaldi, Arc, Firefox, Zen, Floorp, LibreWolf** • Cookies/Referer/Headers forwarding • `Alt+Click` bypass • Video-anchored capture button & image hover download |
| **Design & Localization** | **6 Themes** (`Obsidian Glass`, `Midnight`, `Simple Dark`, `Warm Charcoal`, `Simple Light`, `Soft Paper`) with live interactive preview • **25 Languages** with first-class **Arabic (RTL)** & **English (LTR)** • Collapsible sidebar • Custom native context menu • `Ctrl+K` Command Palette & layout-independent `Ctrl+F` search |
| **Custom Windows Installer** | Branded frameless Obsidian Glass Rust + WebView2 Setup (`installer-studio/`, **zero NSIS**) • Embedded Zstd payload • UAC elevation + `PerMonitorV2` DPI • Language & Speed Pill setup options • De-elevated launch • Radical Uninstaller |

---

## 📥 Download & Installation

Grab the latest release directly for your OS (or browse all assets on [**GitHub Releases**](https://github.com/technokeys-ai/KeyFlow/releases/latest)):

| Platform | Direct Download (Latest Release) |
| :--- | :--- |
| **Windows (64-bit x64)** | [**KeyFlow Setup Installer (x64)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Setup-v0.1.0-x64.exe) • [**Portable (x64)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Portable-v0.1.0-x64.exe) |
| **Windows (32-bit x86)** | [**KeyFlow Setup Installer (x86)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Setup-v0.1.0-x86.exe) • [**Portable (x86)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Portable-v0.1.0-x86.exe) |
| **macOS (Apple Silicon)** | [**KeyFlow `.dmg` (arm64)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow_0.1.0_aarch64.dmg) |
| **macOS (Intel x64)** | [**KeyFlow `.dmg` (x64)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow_0.1.0_x64.dmg) |
| **Linux (x64)** | [**Debian / Ubuntu (`.deb`)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow_0.1.0_amd64.deb) • [**AppImage (`.AppImage`)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow_0.1.0_amd64.AppImage) |
| **Browser Extensions** | [**Chromium (`.zip`)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Extension-Chromium-v0.1.0.zip) • [**Firefox (`.xpi`)**](https://github.com/technokeys-ai/KeyFlow/releases/latest/download/KeyFlow-Extension-Firefox-v0.1.0.xpi) • [**Firefox Add-ons Store**](https://addons.mozilla.org/firefox/addon/keyflow-download-manager/) |

---

## 🛠️ Build From Source

```powershell
# 1. Install frontend dependencies
npm install

# 2. Run Rust core unit & integration tests
cargo test -p keyflow-core

# 3. Build frontend + KeyFlow binary
npm run build
cargo build --release -p keyflow-app

# 4. Build Custom Branded Windows Installer (Zstd, Zero NSIS)
New-Item -ItemType Directory -Force release | Out-Null
Copy-Item -Force target\release\keyflow-app.exe release\KeyFlow.exe
Copy-Item -Recurse -Force browser-extension release\browser-extension
cd installer-studio
cargo build --release --bin keyflow-installer
```

---

## 📄 License & Copyright

**KeyFlow** is distributed under the **[KeyFlow Source-Available License](LICENSE)** — Copyright © 2026 **Mohammad (TechnoKeys)**. All rights reserved.

- ✅ **Free** for personal, educational, and non-commercial use.
- ⚠️ **Modifications / Forks:** You must notify **TechnoKeys** before publishing or distributing any modified version or derivative work, and retain original copyright attribution.
- 🚫 **Commercial Use / Resale:** Strictly prohibited without explicit prior written permission from **Mohammad (TechnoKeys)**.

---

## ❤️ Support KeyFlow & TechnoKeys

If **KeyFlow** saves you time and replaces slow or bloated download managers, consider supporting ongoing development:

<p align="center">
  <a href="https://github.com/sponsors/technokeys-ai">
    <img src="https://img.shields.io/badge/Sponsor%20TechnoKeys-%E2%9D%A4-ea4aaa?style=for-the-badge&logo=github-sponsors&logoColor=white" alt="Sponsor TechnoKeys on GitHub" />
  </a>
</p>

<p align="center">
  Crafted with precision by <a href="https://github.com/technokeys-ai"><strong>Mohammad (TechnoKeys)</strong></a> · <a href="mailto:general-246@live.com">general-246@live.com</a>
</p>
