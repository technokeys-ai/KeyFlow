import React, { useEffect, useState } from "react";
import { ArrowDown, ArrowUp, Radio, UploadCloud } from "lucide-react";
import { api, DEFAULT_SETTINGS } from "../lib/tauri";
import { formatSpeed } from "../lib/format";
import type { AppSettings, NetworkSpeedSnapshot } from "../types/keyflow";

export const SpeedWidgetApp: React.FC = () => {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [net, setNet] = useState<NetworkSpeedSnapshot | null>(null);
  const [history, setHistory] = useState<number[]>(Array(24).fill(0));
  const [dragOver, setDragOver] = useState(false);

  useEffect(() => {
    api.getSettings().then(setSettings);

    const unlisteners: Array<() => void> = [];
    const setup = async () => {
      unlisteners.push(
        await api.listenEvent<NetworkSpeedSnapshot>("keyflow://net-speed", (snap) => {
          setNet(snap);
          setHistory((prev) => {
            const val =
              settings.widgetMode === "app"
                ? snap.appDownloadBps
                : snap.systemDownloadBps;
            return [...prev.slice(-23), val];
          });
        })
      );
      unlisteners.push(
        await api.listenEvent<AppSettings>("keyflow://settings-changed", (cfg) => {
          setSettings(cfg);
        })
      );
    };
    setup();
    return () => unlisteners.forEach((fn) => fn());
  }, [settings.widgetMode]);

  const dlBps =
    settings.widgetMode === "app"
      ? net?.appDownloadBps || 0
      : net?.systemDownloadBps || 0;
  const ulBps =
    settings.widgetMode === "app"
      ? net?.appUploadBps || 0
      : net?.systemUploadBps || 0;

  const maxVal = Math.max(...history, 1024);
  const sparkW = 48;
  const sparkH = 22;
  const sparkPoints = history
    .map((v, i) => {
      const x = (i / Math.max(history.length - 1, 1)) * sparkW;
      const y = sparkH - (v / maxVal) * (sparkH - 4) - 2;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  const toggleMode = async (e: React.MouseEvent) => {
    e.stopPropagation();
    const next: AppSettings = {
      ...settings,
      widgetMode: settings.widgetMode === "system" ? "app" : "system",
    };
    setSettings(next);
    await api.updateSettings(next);
  };

  const handleDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    setDragOver(false);
    const text =
      e.dataTransfer.getData("text/uri-list") ||
      e.dataTransfer.getData("text/plain") ||
      "";
    const urls = text
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter((s) => s.startsWith("http://") || s.startsWith("https://"));

    if (urls.length === 1) {
      await api.addDownload({ url: urls[0], startImmediately: true });
    } else if (urls.length > 1) {
      await api.addBatchDownloads(urls);
    }
  };

  const isCompact = settings.widgetSize === "compact";

  return (
    <div
      data-tauri-drag-region
      onContextMenu={(e) => {
        e.preventDefault();
        api.showMainWindow();
      }}
      onDoubleClick={() => api.showMainWindow()}
      onDragOver={(e) => {
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={handleDrop}
      className="h-screen w-screen p-1.5 flex items-center justify-center select-none"
    >
      <div
        data-tauri-drag-region
        className="w-full h-full rounded-full px-2.5 flex items-center justify-between gap-2 transition-all duration-100"
        style={{
          background: dragOver
            ? "rgba(0, 229, 255, 0.28)"
            : `rgba(11, 14, 20, ${settings.widgetOpacity})`,
          backdropFilter: `blur(${Math.round(6 + settings.widgetOpacity * 16)}px)`,
          WebkitBackdropFilter: `blur(${Math.round(6 + settings.widgetOpacity * 16)}px)`,
          border: dragOver
            ? "1.5px solid #00E5FF"
            : `1px solid rgba(0, 229, 255, ${(0.18 + settings.widgetOpacity * 0.28).toFixed(2)})`,
          boxShadow: `0 8px 28px rgba(0, 0, 0, ${(0.15 + settings.widgetOpacity * 0.45).toFixed(2)}), inset 0 1px 0 rgba(255, 255, 255, 0.08)`,
        }}
      >
        {dragOver ? (
          <div className="w-full flex items-center justify-center gap-2 text-xs font-semibold text-cyan-300">
            <UploadCloud className="w-4 h-4 animate-bounce" />
            <span>Drop URL to Download</span>
          </div>
        ) : (
          <>
            {/* Mode Pill */}
            <div className="flex items-center shrink-0" data-tauri-drag-region>
              <button
                onClick={toggleMode}
                className="text-[9px] font-mono font-bold px-2 py-1 rounded-full uppercase cursor-pointer transition-colors"
                style={{
                  background:
                    settings.widgetMode === "app"
                      ? "rgba(0, 229, 255, 0.18)"
                      : "rgba(168, 85, 247, 0.18)",
                  color: settings.widgetMode === "app" ? "#00E5FF" : "#C084FC",
                  border: "1px solid rgba(255,255,255,0.1)",
                }}
                title="Click to switch System / KeyFlow speed • Right-click to open KeyFlow"
              >
                {settings.widgetMode === "app" ? "APP" : "SYS"}
              </button>
            </div>

            {/* Live ↓ Download & ↑ Upload Speeds */}
            <div
              className="flex flex-col justify-center font-mono leading-tight min-w-0"
              data-tauri-drag-region
            >
              <div
                className="flex items-center gap-1 font-bold truncate"
                style={{
                  color: "#00E5FF",
                  fontSize: isCompact ? "11px" : "12px",
                }}
              >
                <ArrowDown className="w-3 h-3 shrink-0" />
                <span>{formatSpeed(dlBps)}</span>
              </div>
              <div
                className="flex items-center gap-1 font-semibold truncate"
                style={{
                  color: "#A855F7",
                  fontSize: isCompact ? "10px" : "11px",
                }}
              >
                <ArrowUp className="w-3 h-3 shrink-0" />
                <span>{formatSpeed(ulBps)}</span>
              </div>
            </div>

            {/* Mini Live Sparkline + Optional Ping */}
            {!isCompact && (
              <div className="flex flex-col items-end justify-center shrink-0" data-tauri-drag-region>
                <svg width={sparkW} height={sparkH} className="overflow-visible">
                  <polyline
                    fill="none"
                    stroke="#00E5FF"
                    strokeWidth="1.75"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                    points={sparkPoints}
                  />
                </svg>
                {settings.widgetShowPing && (
                  <div className="flex items-center gap-1 text-[9px] font-mono text-emerald-400">
                    <Radio className="w-2.5 h-2.5" />
                    <span>{net?.pingMs != null ? `${net.pingMs}ms` : "--"}</span>
                  </div>
                )}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
};
