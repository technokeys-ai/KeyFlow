import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type {
  AddDownloadRequest,
  AppSettings,
  BrowserIntegrationInfo,
  ClipboardDetection,
  DownloadTask,
  MediaDownloadRequest,
  MediaInspectResult,
  QueueConfig,
  SpeedTestResult,
} from "../types/keyflow";

export const isTauriEnv = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export const DEFAULT_SETTINGS: AppSettings = {
  defaultSaveDir: "C:\\Users\\Downloads\\KeyFlow",
  defaultConnections: 16,
  maxConcurrentDownloads: 4,
  globalSpeedLimitBps: 0,
  theme: "obsidian",
  language: "en",
  clipboardSnifferEnabled: true,
  widgetEnabled: true,
  widgetMode: "system",
  widgetOpacity: 0.92,
  widgetSize: "normal",
  widgetShowPing: true,
  widgetAlwaysOnTop: true,
  autoVerifyClipboardHash: true,
  minimizeToTray: true,
  autoGamingMode: false,
  gamingModeSpeedLimitBps: 2 * 1024 * 1024,
  autoExtractArchives: false,
  smartCategoryFolders: true,
};

export const api = {
  listDownloads: async (): Promise<DownloadTask[]> => {
    if (!isTauriEnv()) return [];
    return invoke<DownloadTask[]>("list_downloads");
  },

  addDownload: async (req: AddDownloadRequest): Promise<DownloadTask> => {
    return invoke<DownloadTask>("add_download", { req });
  },

  addBatchDownloads: async (
    urls: string[],
    saveDir?: string,
    connections?: number,
    queueName?: string
  ): Promise<DownloadTask[]> => {
    return invoke<DownloadTask[]>("add_batch_downloads", {
      urls,
      saveDir,
      connections,
      queueName,
    });
  },

  startDownload: async (id: string): Promise<void> => {
    return invoke("start_download", { id });
  },

  pauseDownload: async (id: string): Promise<void> => {
    return invoke("pause_download", { id });
  },

  pauseAllDownloads: async (): Promise<void> => {
    return invoke("pause_all_downloads");
  },

  removeDownload: async (id: string, deleteFile: boolean): Promise<void> => {
    return invoke("remove_download", { id, deleteFile });
  },

  refreshDownloadUrl: async (
    id: string,
    newUrl: string,
    autoResume = true
  ): Promise<DownloadTask> => {
    return invoke<DownloadTask>("refresh_download_url", {
      id,
      newUrl,
      autoResume,
    });
  },

  verifyDownloadHash: async (
    id: string,
    expectedHash?: string
  ): Promise<DownloadTask> => {
    return invoke<DownloadTask>("verify_download_hash", { id, expectedHash });
  },

  getSettings: async (): Promise<AppSettings> => {
    if (!isTauriEnv()) return DEFAULT_SETTINGS;
    return invoke<AppSettings>("get_settings");
  },

  previewSettings: async (settings: AppSettings): Promise<void> => {
    if (!isTauriEnv()) return;
    return invoke("preview_settings", { settings });
  },

  updateSettings: async (settings: AppSettings): Promise<AppSettings> => {
    if (!isTauriEnv()) return settings;
    return invoke<AppSettings>("update_settings", { settings });
  },

  toggleSpeedWidget: async (): Promise<boolean> => {
    if (!isTauriEnv()) return false;
    return invoke<boolean>("toggle_speed_widget");
  },

  runSpeedTest: async (): Promise<SpeedTestResult> => {
    return invoke<SpeedTestResult>("run_speed_test_cmd");
  },

  listSpeedTests: async (): Promise<SpeedTestResult[]> => {
    if (!isTauriEnv()) return [];
    return invoke<SpeedTestResult[]>("list_speed_tests");
  },

  openFile: async (path: string): Promise<void> => {
    return invoke("open_file_in_os", { path });
  },

  revealInFolder: async (path: string): Promise<void> => {
    return invoke("reveal_in_folder", { path });
  },

  detectClipboard: async (): Promise<ClipboardDetection> => {
    if (!isTauriEnv()) return { urls: [], checksum: null };
    return invoke<ClipboardDetection>("detect_clipboard_content");
  },

  showMainWindow: async (): Promise<void> => {
    if (!isTauriEnv()) return;
    return invoke("show_main_window");
  },

  listQueues: async (): Promise<QueueConfig[]> => {
    if (!isTauriEnv()) {
      return [
        {
          name: "Main Queue",
          maxConcurrent: 4,
          scheduleEnabled: false,
          startTime: null,
          stopTime: null,
          autoShutdown: false,
          completionAction: "none",
          customCommand: null,
        },
        {
          name: "Download Later",
          maxConcurrent: 2,
          scheduleEnabled: false,
          startTime: "02:00",
          stopTime: "07:00",
          autoShutdown: false,
          completionAction: "none",
          customCommand: null,
        },
      ];
    }
    return invoke<QueueConfig[]>("list_queues");
  },

  saveQueue: async (queue: QueueConfig): Promise<QueueConfig[]> => {
    return invoke<QueueConfig[]>("save_queue", { queue });
  },

  deleteQueue: async (name: string): Promise<QueueConfig[]> => {
    return invoke<QueueConfig[]>("delete_queue", { name });
  },

  moveDownloadInQueue: async (id: string, delta: number): Promise<DownloadTask[]> => {
    return invoke<DownloadTask[]>("move_download_in_queue", { id, delta });
  },

  startQueueNow: async (queueName: string): Promise<void> => {
    return invoke("start_queue_now", { queueName });
  },

  stopQueueNow: async (queueName: string): Promise<void> => {
    return invoke("stop_queue_now", { queueName });
  },

  checkIsMediaUrl: async (url: string): Promise<boolean> => {
    if (!isTauriEnv()) {
      return /(youtube\.com|youtu\.be|tiktok\.com|instagram\.com|x\.com|twitter\.com|facebook\.com|reddit\.com|twitch\.tv|vimeo\.com|soundcloud\.com|\.m3u8|\.mpd)/i.test(
        url
      );
    }
    return invoke<boolean>("check_is_media_url", { url });
  },

  inspectMediaUrl: async (url: string): Promise<MediaInspectResult> => {
    return invoke<MediaInspectResult>("inspect_media_url_cmd", { url });
  },

  startMediaDownload: async (req: MediaDownloadRequest): Promise<DownloadTask> => {
    return invoke<DownloadTask>("start_media_download_cmd", { req });
  },

  moveDownloadFile: async (id: string, newDir: string): Promise<DownloadTask> => {
    return invoke<DownloadTask>("move_download_file", { id, newDir });
  },

  pickFolder: async (defaultPath?: string): Promise<string | null> => {
    if (!isTauriEnv()) return null;
    const selected = await openDialog({
      directory: true,
      multiple: false,
      defaultPath,
    });
    return typeof selected === "string" ? selected : null;
  },

  findDuplicateUrl: async (url: string): Promise<DownloadTask | null> => {
    if (!isTauriEnv()) return null;
    return invoke<DownloadTask | null>("find_duplicate_url", { url });
  },

  clearCompletedDownloads: async (deleteFiles: boolean): Promise<number> => {
    if (!isTauriEnv()) return 0;
    return invoke<number>("clear_completed_downloads", { deleteFiles });
  },

  executeCompletionAction: async (
    action: string,
    customCommand?: string | null,
    folderPath?: string | null
  ): Promise<void> => {
    if (!isTauriEnv()) return;
    return invoke("execute_completion_action", {
      action,
      customCommand: customCommand ?? null,
      folderPath: folderPath ?? null,
    });
  },

  checkFileExists: async (saveDir: string, filename: string): Promise<string | null> => {
    if (!isTauriEnv()) return null;
    return invoke<string | null>("check_file_exists", { saveDir, filename });
  },

  getBrowserIntegration: async (): Promise<BrowserIntegrationInfo | null> => {
    if (!isTauriEnv()) return null;
    return invoke<BrowserIntegrationInfo>("get_browser_integration");
  },

  registerBrowsers: async (): Promise<BrowserIntegrationInfo | null> => {
    if (!isTauriEnv()) return null;
    return invoke<BrowserIntegrationInfo>("register_browsers_cmd");
  },

  listenEvent: async <T>(
    event: string,
    handler: (payload: T) => void
  ): Promise<UnlistenFn> => {
    if (!isTauriEnv()) return () => {};
    return listen<T>(event, (e) => handler(e.payload));
  },
};
