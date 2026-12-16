import React from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ArrowDown, ArrowUp, Minus, Search, Square, X } from "lucide-react";
import { KeyFlowLogo } from "./KeyFlowLogo";
import { KeycapBadge } from "./KeycapBadge";
import { formatSpeed } from "../lib/format";
import { isTauriEnv } from "../lib/tauri";
import type { NetworkSpeedSnapshot } from "../types/keyflow";

interface Props {
  net: NetworkSpeedSnapshot | null;
  searchQuery: string;
  searchInputRef: React.RefObject<HTMLInputElement | null>;
  onSearchChange: (q: string) => void;
  onOpenPalette: () => void;
  t: Record<string, string>;
}

export const Titlebar: React.FC<Props> = ({
  net,
  searchQuery,
  searchInputRef,
  onSearchChange,
  onOpenPalette,
  t,
}) => {
  const minimize = () => {
    if (isTauriEnv()) getCurrentWindow().minimize();
  };
  const toggleMax = () => {
    if (isTauriEnv()) getCurrentWindow().toggleMaximize();
  };
  const closeWin = () => {
    if (isTauriEnv()) getCurrentWindow().close();
  };

  return (
    <header
      data-tauri-drag-region
      className="h-13 shrink-0 flex items-center justify-between px-3.5 border-b select-none"
      style={{
        borderColor: "var(--kf-border)",
        background: "var(--kf-bg-elevated)",
      }}
    >
      {/* Left: Brand */}
      <div className="flex items-center gap-2.5" data-tauri-drag-region>
        <KeyFlowLogo size={28} />
        <div className="leading-tight" data-tauri-drag-region>
          <div className="flex items-center gap-1.5">
            <span className="font-bold tracking-tight text-sm">KeyFlow</span>
            <span
              className="text-[10px] font-semibold px-1.5 py-0.5 rounded-full"
              style={{
                background: "rgba(0, 229, 255, 0.12)",
                color: "var(--kf-cyan)",
                border: "1px solid rgba(0, 229, 255, 0.25)",
              }}
            >
              v0.1
            </span>
          </div>
          <div className="text-[10px]" style={{ color: "var(--kf-text-muted)" }}>
            {t.brandSub}
          </div>
        </div>
      </div>

      {/* Center: Search / Command Palette Trigger */}
      <div className="flex items-center gap-2 flex-1 max-w-md mx-4">
        <div className="kf-input flex items-center gap-2 w-full px-3 py-1.5 rounded-xl">
          <Search className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--kf-text-muted)" }} />
          <input
            ref={searchInputRef}
            type="text"
            value={searchQuery}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder={t.searchPlaceholder}
            className="bg-transparent outline-none text-xs w-full"
          />
          {searchQuery && (
            <button
              onClick={() => onSearchChange("")}
              className="p-0.5 rounded hover:bg-white/10 cursor-pointer"
              title="Clear search"
            >
              <X className="w-3 h-3" style={{ color: "var(--kf-text-muted)" }} />
            </button>
          )}
          <button
            onClick={onOpenPalette}
            className="shrink-0 hover:opacity-100 opacity-80 transition-opacity cursor-pointer"
            title="Command Palette (Ctrl+K)"
          >
            <KeycapBadge keys={["Ctrl", "K"]} />
          </button>
        </div>
      </div>

      {/* Right: Live Telemetry + Primary New Download + Window Controls */}
      <div className="flex items-center gap-2">
        <div
          className="hidden lg:flex items-center gap-3 px-2.5 py-1 rounded-lg text-[11px] font-mono"
          style={{
            background: "var(--kf-input-bg)",
            border: "1px solid var(--kf-border)",
          }}
        >
          <span className="flex items-center gap-1" style={{ color: "var(--kf-cyan)" }}>
            <ArrowDown className="w-3 h-3" />
            {formatSpeed(net?.appDownloadBps || net?.systemDownloadBps || 0)}
          </span>
          <span className="flex items-center gap-1" style={{ color: "var(--kf-purple)" }}>
            <ArrowUp className="w-3 h-3" />
            {formatSpeed(net?.systemUploadBps || 0)}
          </span>
        </div>

        {/* Window Controls */}
        <div
          className="flex items-center gap-0.5 ps-2 border-s"
          style={{ borderColor: "var(--kf-border)" }}
        >
          <button
            onClick={minimize}
            className="p-1.5 rounded-md hover:bg-white/10 transition-colors cursor-pointer"
            aria-label="Minimize"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={toggleMax}
            className="p-1.5 rounded-md hover:bg-white/10 transition-colors cursor-pointer"
            aria-label="Maximize"
          >
            <Square className="w-3 h-3" />
          </button>
          <button
            onClick={closeWin}
            className="p-1.5 rounded-md hover:bg-rose-500/80 hover:text-white transition-colors cursor-pointer"
            aria-label="Close"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>
    </header>
  );
};
