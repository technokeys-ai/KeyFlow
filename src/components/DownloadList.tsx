import React from "react";
import {
  AlertTriangle,
  Archive,
  File,
  FileText,
  FileWarning,
  Film,
  FolderInput,
  FolderOpen,
  Music,
  Package,
  Pause,
  Play,
  Plus,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import type { DownloadCategory, DownloadTask } from "../types/keyflow";
import {
  calcProgressPct,
  extractMediaBadges,
  formatBytes,
  formatEta,
  formatSpeed,
} from "../lib/format";
import { KeycapBadge } from "./KeycapBadge";

interface Props {
  tasks: DownloadTask[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  onStart: (id: string) => void;
  onPause: (id: string) => void;
  onRemove: (task: DownloadTask) => void;
  onClearCompleted: () => void;
  onOpenFolder: (path: string) => void;
  onMoveFile: (id: string) => void;
  onTaskContextMenu: (e: React.MouseEvent, task: DownloadTask) => void;
  onNewDownload: () => void;
  t: Record<string, string>;
}

const CategoryIcon: React.FC<{ category: DownloadCategory }> = ({ category }) => {
  const cls = "w-4 h-4";
  switch (category) {
    case "video":
      return <Film className={cls} style={{ color: "#38BDF8" }} />;
    case "audio":
      return <Music className={cls} style={{ color: "#A855F7" }} />;
    case "apps":
      return <Package className={cls} style={{ color: "#00E5FF" }} />;
    case "archives":
      return <Archive className={cls} style={{ color: "#F59E0B" }} />;
    case "documents":
      return <FileText className={cls} style={{ color: "#10B981" }} />;
    default:
      return <File className={cls} style={{ color: "#94A3B8" }} />;
  }
};

export const DownloadList: React.FC<Props> = ({
  tasks,
  selectedId,
  onSelect,
  onStart,
  onPause,
  onRemove,
  onClearCompleted,
  onOpenFolder,
  onMoveFile,
  onTaskContextMenu,
  onNewDownload,
  t,
}) => {
  const hasCompleted = tasks.some((x) => x.status === "completed");
  if (tasks.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-10 text-center">
        <div
          className="w-16 h-16 rounded-2xl flex items-center justify-center mb-4"
          style={{
            background:
              "radial-gradient(circle at 30% 30%, rgba(0,229,255,0.22), rgba(168,85,247,0.12))",
            border: "1px solid var(--kf-border-strong)",
          }}
        >
          <Play className="w-7 h-7" style={{ color: "var(--kf-cyan)" }} />
        </div>
        <h2 className="text-lg font-semibold mb-2">{t.emptyTitle}</h2>
        <p className="text-xs max-w-md mb-5 leading-relaxed" style={{ color: "var(--kf-text-muted)" }}>
          {t.emptyDesc}
        </p>
        <div className="flex items-center gap-3">
          <button
            onClick={onNewDownload}
            className="kf-btn-primary px-4 py-2 rounded-xl text-xs font-semibold cursor-pointer transition-transform active:scale-95"
          >
            {t.newDownload}
          </button>
          <div className="flex items-center gap-2 text-xs" style={{ color: "var(--kf-text-muted)" }}>
            <KeycapBadge keys={["Ctrl", "V"]} />
            <span>/</span>
            <KeycapBadge keys={["Ctrl", "K"]} />
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="flex-1 flex flex-col min-h-0">
      {/* Compact Action Toolbar */}
      <div
        className="shrink-0 flex items-center justify-between gap-2 px-3.5 py-2 border-b"
        style={{ borderColor: "var(--kf-border)" }}
      >
        <div className="flex items-center gap-2">
          <button
            onClick={onNewDownload}
            className="kf-btn-primary flex items-center gap-1.5 px-3 py-1.5 rounded-xl text-xs font-semibold transition-transform active:scale-95 cursor-pointer"
          >
            <Plus className="w-3.5 h-3.5 stroke-[2.5]" />
            <span>{t.newDownload}</span>
          </button>
          <span className="text-[11px] font-mono" style={{ color: "var(--kf-text-muted)" }}>
            {tasks.length} items
          </span>
        </div>

        {hasCompleted && (
          <button
            onClick={onClearCompleted}
            className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-xl text-[11px] font-medium border hover:bg-rose-500/15 transition-colors cursor-pointer text-rose-400"
            style={{ borderColor: "var(--kf-border)" }}
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>Clear Completed</span>
          </button>
        )}
      </div>

      <div className="flex-1 overflow-y-auto p-3 space-y-2">
      {tasks.map((task) => {
        const pct = calcProgressPct(task.downloadedBytes, task.totalBytes);
        const isSelected = task.id === selectedId;
        const isActive =
          task.status === "downloading" || task.status === "probing";

        const barColor =
          task.status === "completed"
            ? "var(--kf-emerald)"
            : task.status === "failed"
            ? "var(--kf-rose)"
            : task.status === "paused"
            ? "var(--kf-amber)"
            : "var(--kf-cyan)";

        return (
          <div
            key={task.id}
            onClick={() => onSelect(task.id)}
            onContextMenu={(e) => onTaskContextMenu(e, task)}
            className="kf-glass rounded-2xl p-3.5 transition-all cursor-pointer group"
            style={{
              borderColor: isSelected ? "var(--kf-border-strong)" : "var(--kf-border)",
            }}
          >
            <div className="flex items-center justify-between gap-3 mb-2">
              <div className="flex items-center gap-3 min-w-0">
                <div
                  className="w-9 h-9 rounded-xl flex items-center justify-center shrink-0"
                  style={{
                    background: "rgba(255,255,255,0.04)",
                    border: "1px solid var(--kf-border)",
                  }}
                >
                  <CategoryIcon category={task.category} />
                </div>
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-semibold text-xs truncate">{task.filename}</span>
                    {task.fileMissing && (
                      <span
                        className="inline-flex items-center gap-1 text-[10px] font-semibold px-1.5 py-0.5 rounded-full"
                        style={{
                          background: "rgba(244, 63, 94, 0.16)",
                          color: "var(--kf-rose)",
                          border: "1px solid rgba(244, 63, 94, 0.35)",
                        }}
                        title="File was deleted or moved from its folder"
                      >
                        <FileWarning className="w-3 h-3" />
                        Deleted from disk
                      </span>
                    )}
                    {task.hashVerified === true && (
                      <span
                        className="inline-flex items-center gap-0.5 text-[10px] px-1.5 py-0.5 rounded-full"
                        style={{
                          background: "rgba(16, 185, 129, 0.14)",
                          color: "var(--kf-emerald)",
                        }}
                      >
                        <ShieldCheck className="w-3 h-3" />
                        SHA
                      </span>
                    )}
                    {task.segments.length > 1 && isActive && (
                      <span
                        className="text-[10px] font-mono px-1.5 py-0.5 rounded-full"
                        style={{
                          background: "rgba(0, 229, 255, 0.12)",
                          color: "var(--kf-cyan)",
                        }}
                      >
                        {task.segments.length}x
                      </span>
                    )}
                  </div>
                  <div
                    className="text-[11px] flex flex-wrap items-center gap-1.5 mt-0.5"
                    style={{ color: "var(--kf-text-muted)" }}
                  >
                    <span>
                      {formatBytes(task.downloadedBytes)} / {formatBytes(task.totalBytes)}
                    </span>
                    <span>•</span>
                    <span className="capitalize">{task.status}</span>
                    {extractMediaBadges(task.headers).map((b, i) => (
                      <span
                        key={i}
                        className="text-[10px] font-semibold px-1.5 py-0.5 rounded-md leading-none"
                        style={{ background: b.bg, color: b.color }}
                      >
                        {b.label}
                      </span>
                    ))}
                    {task.errorMessage && (
                      <span className="inline-flex items-center gap-1 text-rose-400 truncate">
                        <AlertTriangle className="w-3 h-3 shrink-0" />
                        {task.errorMessage}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              {/* Right metrics + controls */}
              <div className="flex items-center gap-3 shrink-0">
                <div className="text-end font-mono text-[11px]">
                  <div
                    className="font-semibold"
                    style={{ color: isActive ? "var(--kf-cyan)" : "var(--kf-text-muted)" }}
                  >
                    {isActive ? formatSpeed(task.speedBps) : `${pct.toFixed(1)}%`}
                  </div>
                  <div className="text-[10px]" style={{ color: "var(--kf-text-muted)" }}>
                    {isActive
                      ? `${t.eta} ${formatEta(task.etaSeconds)}`
                      : task.status === "completed"
                      ? t.completed
                      : task.status}
                  </div>
                </div>

                <div
                  className="flex items-center gap-1"
                  onClick={(e) => e.stopPropagation()}
                >
                  {isActive ? (
                    <button
                      onClick={() => onPause(task.id)}
                      className="p-1.5 rounded-lg hover:bg-white/10 transition-colors cursor-pointer"
                      title={t.pause}
                    >
                      <Pause className="w-3.5 h-3.5" style={{ color: "var(--kf-amber)" }} />
                    </button>
                  ) : task.status !== "completed" ? (
                    <button
                      onClick={() => onStart(task.id)}
                      className="p-1.5 rounded-lg hover:bg-white/10 transition-colors cursor-pointer"
                      title={t.resume}
                    >
                      <Play className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                    </button>
                  ) : (
                    <>
                      {!task.fileMissing && (
                        <button
                          onClick={() => onMoveFile(task.id)}
                          className="p-1.5 rounded-lg hover:bg-white/10 transition-colors cursor-pointer"
                          title="Move File to Another Folder"
                        >
                          <FolderInput className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
                        </button>
                      )}
                      <button
                        onClick={() => onOpenFolder(task.filePath)}
                        className="p-1.5 rounded-lg hover:bg-white/10 transition-colors cursor-pointer"
                        title={t.openFolder}
                      >
                        <FolderOpen className="w-3.5 h-3.5" style={{ color: "var(--kf-emerald)" }} />
                      </button>
                    </>
                  )}

                  <button
                    onClick={() => onRemove(task)}
                    className="p-1.5 rounded-lg hover:bg-rose-500/20 transition-colors cursor-pointer"
                    title={t.remove}
                  >
                    <Trash2 className="w-3.5 h-3.5 text-rose-400" />
                  </button>
                </div>
              </div>
            </div>

            {/* Smooth Progress Bar */}
            <div className="h-1.5 w-full rounded-full overflow-hidden bg-white/6">
              <div
                className="h-full rounded-full transition-all duration-200"
                style={{
                  width: `${task.status === "completed" ? 100 : pct}%`,
                  background:
                    task.status === "downloading"
                      ? "linear-gradient(90deg, #00E5FF 0%, #A855F7 100%)"
                      : barColor,
                }}
              />
            </div>
          </div>
        );
      })}
      </div>
    </div>
  );
};
