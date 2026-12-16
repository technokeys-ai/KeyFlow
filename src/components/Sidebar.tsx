import React, { useState } from "react";
import {
  Archive,
  CalendarClock,
  CheckCircle2,
  Clock,
  Download,
  FileText,
  Film,
  Gauge,
  Layers,
  Music,
  Package,
  PanelLeftClose,
  PanelLeftOpen,
  PauseCircle,
  Settings,
  Sparkles,
} from "lucide-react";
import type { DownloadCategory, DownloadTask } from "../types/keyflow";

export type FilterKey =
  | "all"
  | "active"
  | "completed"
  | "paused"
  | "later"
  | `cat:${DownloadCategory}`;

interface Props {
  tasks: DownloadTask[];
  activeFilter: FilterKey;
  onSelectFilter: (f: FilterKey) => void;
  onOpenScheduler: () => void;
  onOpenSpeedTest: () => void;
  onOpenSettings: () => void;
  onPauseAll: () => void;
  t: Record<string, string>;
}

export const Sidebar: React.FC<Props> = ({
  tasks,
  activeFilter,
  onSelectFilter,
  onOpenScheduler,
  onOpenSpeedTest,
  onOpenSettings,
  onPauseAll,
  t,
}) => {
  const [collapsed, setCollapsed] = useState(false);

  const activeCount = tasks.filter(
    (x) => x.status === "downloading" || x.status === "probing" || x.status === "queued"
  ).length;
  const completedCount = tasks.filter((x) => x.status === "completed").length;
  const pausedCount = tasks.filter(
    (x) => x.status === "paused" || x.status === "failed"
  ).length;
  const laterCount = tasks.filter(
    (x) =>
      x.status !== "completed" &&
      (x.queueName === "Download Later" || x.scheduledAt != null)
  ).length;

  const catCount = (cat: DownloadCategory) =>
    tasks.filter((x) => x.category === cat).length;

  const navItem = (
    key: FilterKey,
    label: string,
    icon: React.ReactNode,
    count: number
  ) => {
    const isActive = activeFilter === key;
    return (
      <button
        key={key}
        onClick={() => onSelectFilter(key)}
        title={label}
        className={`w-full flex items-center ${
          collapsed ? "justify-center px-2" : "justify-between px-3"
        } py-2 rounded-xl text-xs font-medium transition-all cursor-pointer relative`}
        style={{
          background: isActive ? "rgba(0, 229, 255, 0.12)" : "transparent",
          color: isActive ? "var(--kf-cyan)" : "var(--kf-text)",
          border: isActive
            ? "1px solid rgba(0, 229, 255, 0.25)"
            : "1px solid transparent",
        }}
      >
        <span className="flex items-center gap-2.5 truncate">
          {icon}
          {!collapsed && <span className="truncate">{label}</span>}
        </span>
        {!collapsed && count > 0 && (
          <span
            className="text-[10px] font-mono px-1.5 py-0.5 rounded-full"
            style={{
              background: isActive ? "rgba(0, 229, 255, 0.2)" : "var(--kf-input-bg)",
              color: isActive ? "var(--kf-cyan)" : "var(--kf-text-muted)",
            }}
          >
            {count}
          </span>
        )}
        {collapsed && count > 0 && (
          <span
            className="absolute top-1 end-1 w-1.5 h-1.5 rounded-full"
            style={{ background: "var(--kf-cyan)" }}
          />
        )}
      </button>
    );
  };

  return (
    <aside
      className={`${
        collapsed ? "w-16" : "w-56"
      } shrink-0 flex flex-col justify-between p-2.5 border-e select-none transition-all duration-200`}
      style={{
        borderColor: "var(--kf-border)",
        background: "var(--kf-bg-elevated)",
      }}
    >
      <div className="space-y-3 overflow-y-auto overflow-x-hidden">
        {/* Collapse / Expand Sidebar Toggle */}
        <div className={`flex items-center ${collapsed ? "justify-center" : "justify-end"}`}>
          <button
            onClick={() => setCollapsed((v) => !v)}
            className="p-1.5 rounded-lg border hover:bg-white/10 transition-colors cursor-pointer"
            style={{ borderColor: "var(--kf-border)", color: "var(--kf-text-muted)" }}
            title={collapsed ? "Expand Sidebar" : "Collapse Sidebar"}
          >
            {collapsed ? (
              <PanelLeftOpen className="w-4 h-4" style={{ color: "var(--kf-cyan)" }} />
            ) : (
              <PanelLeftClose className="w-4 h-4" />
            )}
          </button>
        </div>

        {/* Status Filters */}
        <div className="space-y-1">
          {navItem("all", t.allDownloads, <Layers className="w-4 h-4 shrink-0" />, tasks.length)}
          {navItem("active", t.active, <Download className="w-4 h-4 shrink-0" />, activeCount)}
          {navItem(
            "completed",
            t.completed,
            <CheckCircle2 className="w-4 h-4 shrink-0" />,
            completedCount
          )}
          {navItem("paused", t.paused, <PauseCircle className="w-4 h-4 shrink-0" />, pausedCount)}
          {navItem("later", t.downloadLater, <Clock className="w-4 h-4 shrink-0" />, laterCount)}
        </div>

        {/* Categories */}
        <div>
          {!collapsed && (
            <div
              className="px-3 mb-1.5 text-[10px] font-semibold uppercase tracking-wider"
              style={{ color: "var(--kf-text-muted)" }}
            >
              {t.categories}
            </div>
          )}
          <div className="space-y-0.5">
            {navItem("cat:video", t.video, <Film className="w-4 h-4 shrink-0" />, catCount("video"))}
            {navItem("cat:audio", t.audio, <Music className="w-4 h-4 shrink-0" />, catCount("audio"))}
            {navItem("cat:apps", t.apps, <Package className="w-4 h-4 shrink-0" />, catCount("apps"))}
            {navItem(
              "cat:archives",
              t.archives,
              <Archive className="w-4 h-4 shrink-0" />,
              catCount("archives")
            )}
            {navItem(
              "cat:documents",
              t.documents,
              <FileText className="w-4 h-4 shrink-0" />,
              catCount("documents")
            )}
          </div>
        </div>
      </div>

      {/* Bottom Tools + TechnoKeys Studio Signature */}
      <div className="space-y-2 pt-3 border-t" style={{ borderColor: "var(--kf-border)" }}>
        <button
          onClick={onOpenScheduler}
          title={t.scheduler}
          className={`w-full flex items-center justify-center gap-1.5 py-2 ${
            collapsed ? "px-0" : "px-2.5"
          } rounded-xl text-[11px] font-semibold border hover:opacity-95 transition-all cursor-pointer`}
          style={{
            background: "rgba(0, 229, 255, 0.1)",
            borderColor: "var(--kf-border-strong)",
            color: "var(--kf-cyan)",
          }}
        >
          <CalendarClock className="w-4 h-4 shrink-0" />
          {!collapsed && <span className="truncate">{t.scheduler}</span>}
        </button>

        <div className={collapsed ? "flex flex-col gap-1.5" : "grid grid-cols-2 gap-1.5"}>
          <button
            onClick={onOpenSpeedTest}
            title={t.speedTest}
            className="flex items-center justify-center gap-1.5 py-2 px-2 rounded-xl text-[11px] font-medium border hover:border-cyan-400/40 transition-colors cursor-pointer"
            style={{
              background: "rgba(168, 85, 247, 0.1)",
              borderColor: "rgba(168, 85, 247, 0.25)",
              color: "var(--kf-purple)",
            }}
          >
            <Gauge className="w-4 h-4 shrink-0" />
            {!collapsed && <span className="truncate">{t.speedTest}</span>}
          </button>
          <button
            onClick={onOpenSettings}
            title={t.settings}
            className="flex items-center justify-center gap-1.5 py-2 px-2 rounded-xl text-[11px] font-medium border hover:bg-white/5 transition-colors cursor-pointer"
            style={{ borderColor: "var(--kf-border)", color: "var(--kf-text)" }}
          >
            <Settings className="w-4 h-4 shrink-0" />
            {!collapsed && <span className="truncate">{t.settings}</span>}
          </button>
        </div>

        {activeCount > 0 && !collapsed && (
          <button
            onClick={onPauseAll}
            className="w-full py-1.5 rounded-lg text-[11px] font-medium border hover:bg-amber-500/10 transition-colors cursor-pointer"
            style={{ borderColor: "rgba(245, 158, 11, 0.3)", color: "var(--kf-amber)" }}
          >
            {t.pauseAll}
          </button>
        )}

        {/* Subtle TechnoKeys Studio Signature */}
        <div
          className={`flex items-center ${
            collapsed ? "justify-center px-1" : "justify-between px-2.5"
          } py-2 rounded-xl text-[10px]`}
          style={{
            background: "var(--kf-input-bg)",
            border: "1px solid var(--kf-border)",
          }}
          title="Crafted by TechnoKeys Studio"
        >
          {!collapsed && (
            <span className="flex items-center gap-1.5" style={{ color: "var(--kf-text-muted)" }}>
              <Sparkles className="w-3 h-3" style={{ color: "var(--kf-purple)" }} />
              <span>TechnoKeys Studio</span>
            </span>
          )}
          <span className="font-mono font-bold" style={{ color: "var(--kf-cyan)" }}>
            TK
          </span>
        </div>
      </div>
    </aside>
  );
};
