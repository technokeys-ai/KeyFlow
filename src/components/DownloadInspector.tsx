import React, { useState } from "react";
import {
  ExternalLink,
  FolderInput,
  FolderOpen,
  Link2,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import type { DownloadTask } from "../types/keyflow";
import { extractMediaBadges, formatBytes, formatEta, formatSpeed } from "../lib/format";

interface Props {
  task: DownloadTask;
  speedHistory: number[];
  onClose: () => void;
  onVerifyHash: (id: string, expected?: string) => Promise<void>;
  onRefreshUrl: (id: string, newUrl: string) => Promise<void>;
  onOpenFile: (path: string) => void;
  onOpenFolder: (path: string) => void;
  onMoveFile: (id: string) => void;
  t: Record<string, string>;
}

export const DownloadInspector: React.FC<Props> = ({
  task,
  speedHistory,
  onClose,
  onVerifyHash,
  onRefreshUrl,
  onOpenFile,
  onOpenFolder,
  onMoveFile,
  t,
}) => {
  const [hashInput, setHashInput] = useState(task.expectedHash || "");
  const [verifying, setVerifying] = useState(false);
  const [refreshUrl, setRefreshUrl] = useState("");
  const [refreshing, setRefreshing] = useState(false);

  const totalBytes = task.totalBytes || 1;
  const maxSpeed = Math.max(...speedHistory, 1024);

  // Build SVG polyline points for 60fps real-time speed chart
  const chartW = 320;
  const chartH = 58;
  const pts = speedHistory.map((v, i) => {
    const x = (i / Math.max(speedHistory.length - 1, 1)) * chartW;
    const y = chartH - (v / maxSpeed) * (chartH - 8) - 4;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });
  const linePath = pts.length > 1 ? `M ${pts.join(" L ")}` : "";
  const areaPath =
    pts.length > 1 ? `M 0,${chartH} L ${pts.join(" L ")} L ${chartW},${chartH} Z` : "";

  const handleVerify = async () => {
    setVerifying(true);
    try {
      await onVerifyHash(task.id, hashInput.trim() || undefined);
    } finally {
      setVerifying(false);
    }
  };

  const handleRefresh = async () => {
    if (!refreshUrl.trim()) return;
    setRefreshing(true);
    try {
      await onRefreshUrl(task.id, refreshUrl.trim());
      setRefreshUrl("");
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <section
      className="shrink-0 border-t p-4 space-y-3.5"
      style={{
        borderColor: "var(--kf-border)",
        background: "var(--kf-bg-elevated)",
      }}
    >
      {/* Header */}
      <div className="flex items-center justify-between gap-2">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-1.5">
            <h3 className="text-xs font-bold truncate">{task.filename}</h3>
            <span
              className="text-[10px] font-mono px-1.5 py-0.5 rounded"
              style={{ background: "rgba(255,255,255,0.06)", color: "var(--kf-text-muted)" }}
            >
              {task.segments.length} {t.segments}
            </span>
            {extractMediaBadges(task.headers).map((b, i) => (
              <span
                key={i}
                className="text-[10px] font-semibold px-1.5 py-0.5 rounded-md leading-none"
                style={{ background: b.bg, color: b.color }}
              >
                {b.label}
              </span>
            ))}
          </div>
          <p className="text-[10px] truncate mt-0.5" style={{ color: "var(--kf-text-muted)" }}>
            {task.finalUrl || task.url}
          </p>
        </div>

        <div className="flex items-center gap-1.5 shrink-0">
          {task.status === "completed" && !task.fileMissing && (
            <>
              <button
                onClick={() => onMoveFile(task.id)}
                className="flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] font-medium border hover:bg-white/5 cursor-pointer"
                style={{ borderColor: "var(--kf-border)" }}
              >
                <FolderInput className="w-3 h-3" style={{ color: "var(--kf-purple)" }} />
                Move
              </button>
              <button
                onClick={() => onOpenFile(task.filePath)}
                className="flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] font-medium border hover:bg-white/5 cursor-pointer"
                style={{ borderColor: "var(--kf-border)" }}
              >
                <ExternalLink className="w-3 h-3" style={{ color: "var(--kf-cyan)" }} />
                {t.openFile}
              </button>
              <button
                onClick={() => onOpenFolder(task.filePath)}
                className="flex items-center gap-1 px-2.5 py-1 rounded-lg text-[11px] font-medium border hover:bg-white/5 cursor-pointer"
                style={{ borderColor: "var(--kf-border)" }}
              >
                <FolderOpen className="w-3 h-3" style={{ color: "var(--kf-emerald)" }} />
                {t.openFolder}
              </button>
            </>
          )}
          <button
            onClick={onClose}
            className="p-1 rounded-lg hover:bg-white/10 cursor-pointer"
            aria-label="Close Inspector"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Live Chunk Map + Speed Graph */}
      <div className="grid grid-cols-1 lg:grid-cols-12 gap-3">
        {/* Live Work-Stealing Chunk Map */}
        <div className="lg:col-span-7 kf-glass rounded-xl p-3 space-y-2">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold">{t.liveChunkMap}</span>
            <span className="font-mono" style={{ color: "var(--kf-cyan)" }}>
              {formatBytes(task.downloadedBytes)} / {formatBytes(task.totalBytes)}
            </span>
          </div>

          <div
            className="relative h-6 w-full rounded-lg overflow-hidden"
            style={{
              background: "rgba(0, 0, 0, 0.35)",
              border: "1px solid var(--kf-border)",
            }}
          >
            {task.segments.length > 0 ? (
              task.segments.map((seg) => {
                const segLen = Math.max(seg.endByte - seg.startByte + 1, 1);
                const leftPct = (seg.startByte / totalBytes) * 100;
                const widthPct = Math.min(100 - leftPct, (segLen / totalBytes) * 100);
                const fillPct = Math.min(100, (seg.downloadedBytes / segLen) * 100);
                const segColor =
                  seg.status === "completed"
                    ? "#10B981"
                    : seg.status === "error"
                    ? "#F43F5E"
                    : seg.index >= task.connections
                    ? "#A855F7"
                    : "#00E5FF";

                return (
                  <div
                    key={seg.index}
                    className="absolute top-0 bottom-0 border-r border-black/40 overflow-hidden"
                    style={{
                      left: `${leftPct}%`,
                      width: `${Math.max(widthPct, 0.6)}%`,
                    }}
                    title={`Chunk #${seg.index}: ${formatBytes(seg.downloadedBytes)} / ${formatBytes(
                      segLen
                    )} (${seg.status})`}
                  >
                    <div
                      className="h-full transition-all duration-150"
                      style={{
                        width: `${fillPct}%`,
                        background: segColor,
                        opacity: seg.status === "active" ? 0.95 : 0.8,
                      }}
                    />
                  </div>
                );
              })
            ) : (
              /* Media/yt-dlp 16-fragment live synchronized chunk map */
              Array.from({ length: 16 }).map((_, idx) => {
                const hasKnownTotal = Boolean(task.totalBytes && task.totalBytes > 0);
                let segFill = 0;
                if (task.status === "completed") {
                  segFill = 100;
                } else if (hasKnownTotal) {
                  const overallRatio = Math.min(1, Math.max(0, task.downloadedBytes / totalBytes));
                  const segStart = idx / 16;
                  const segEnd = (idx + 1) / 16;
                  segFill =
                    overallRatio >= segEnd
                      ? 100
                      : overallRatio <= segStart
                      ? 0
                      : ((overallRatio - segStart) / (segEnd - segStart)) * 100;
                } else if (task.status === "downloading" && task.downloadedBytes > 0) {
                  // Unknown total size (e.g. HLS m3u8 / Trim Clip): animate active fragments smoothly
                  const activeCount = Math.min(14, Math.max(2, Math.floor((task.downloadedBytes / (1024 * 1024)) % 14) + 2));
                  segFill = idx < activeCount ? 100 : idx === activeCount ? 55 : 0;
                }
                const segStart = idx / 16;
                const isDone = task.status === "completed" || (hasKnownTotal && segFill >= 99.9);
                const isFailed = task.status === "failed";
                const color = isFailed ? "#F43F5E" : isDone ? "#10B981" : "#00E5FF";
                return (
                  <div
                    key={idx}
                    className="absolute top-0 bottom-0 border-r border-black/40 overflow-hidden"
                    style={{
                      left: `${segStart * 100}%`,
                      width: `${100 / 16}%`,
                    }}
                    title={`Fragment #${idx + 1}: ${segFill.toFixed(0)}%`}
                  >
                    <div
                      className="h-full transition-all duration-150"
                      style={{
                        width: `${segFill}%`,
                        background: color,
                        opacity: isDone ? 0.85 : 0.95,
                      }}
                    />
                  </div>
                );
              })
            )}
          </div>

          <div className="flex items-center gap-4 text-[10px]" style={{ color: "var(--kf-text-muted)" }}>
            <span className="flex items-center gap-1">
              <span className="w-2 h-2 rounded-full bg-[#00E5FF]" /> Active
            </span>
            <span className="flex items-center gap-1">
              <span className="w-2 h-2 rounded-full bg-[#A855F7]" /> Work-Stolen
            </span>
            <span className="flex items-center gap-1">
              <span className="w-2 h-2 rounded-full bg-[#10B981]" /> Completed
            </span>
            <span className="ms-auto font-mono">
              {t.eta}: {formatEta(task.etaSeconds)}
            </span>
          </div>
        </div>

        {/* Live Speed Graph */}
        <div className="lg:col-span-5 kf-glass rounded-xl p-3 flex flex-col justify-between">
          <div className="flex items-center justify-between text-[11px] mb-1">
            <span className="font-semibold">{t.speed}</span>
            <span className="font-mono font-bold" style={{ color: "var(--kf-cyan)" }}>
              {formatSpeed(task.speedBps)}
            </span>
          </div>
          <svg
            viewBox={`0 0 ${chartW} ${chartH}`}
            className="w-full h-14 overflow-visible"
            preserveAspectRatio="none"
          >
            <defs>
              <linearGradient id="kf-chart-fill" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stopColor="#00E5FF" stopOpacity="0.35" />
                <stop offset="100%" stopColor="#00E5FF" stopOpacity="0.0" />
              </linearGradient>
            </defs>
            {areaPath && <path d={areaPath} fill="url(#kf-chart-fill)" />}
            {linePath && (
              <path
                d={linePath}
                fill="none"
                stroke="#00E5FF"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            )}
          </svg>
        </div>
      </div>

      {/* Integrity Gate + Refresh Expired Link */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-3">
        {/* SHA-256 / MD5 Integrity Gate */}
        <div className="kf-glass rounded-xl p-2.5 flex flex-col gap-2">
          <div className="flex items-center justify-between text-[11px]">
            <span className="font-semibold flex items-center gap-1.5">
              <ShieldCheck className="w-3.5 h-3.5" style={{ color: "var(--kf-emerald)" }} />
              {t.integrityGate}
            </span>
            {task.hashVerified === true && (
              <span className="text-[10px] font-semibold text-emerald-400">{t.hashMatch}</span>
            )}
            {task.hashVerified === false && (
              <span className="text-[10px] font-semibold text-rose-400 flex items-center gap-1">
                <ShieldAlert className="w-3 h-3" /> {t.hashMismatch}
              </span>
            )}
          </div>
          <div className="flex items-center gap-1.5">
            <input
              type="text"
              value={hashInput}
              onChange={(e) => setHashInput(e.target.value)}
              placeholder="SHA-256 or MD5..."
              className="kf-input flex-1 rounded-lg px-2.5 py-1 text-[11px] font-mono outline-none"
            />
            <button
              onClick={handleVerify}
              disabled={verifying}
              className="px-2.5 py-1 rounded-lg text-[11px] font-medium border hover:bg-white/10 disabled:opacity-50 cursor-pointer"
              style={{ borderColor: "var(--kf-border)", color: "var(--kf-emerald)" }}
            >
              {verifying ? "..." : t.verifyHash}
            </button>
          </div>
          {task.computedSha256 && (
            <div className="text-[10px] font-mono truncate" style={{ color: "var(--kf-text-muted)" }}>
              SHA256: {task.computedSha256}
            </div>
          )}
        </div>

        {/* Auto-Refresh Expired Link */}
        <div className="kf-glass rounded-xl p-2.5 flex flex-col gap-2">
          <div className="flex items-center gap-1.5 text-[11px] font-semibold">
            <Link2 className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
            {t.refreshLink}
          </div>
          <div className="flex items-center gap-1.5">
            <input
              type="url"
              value={refreshUrl}
              onChange={(e) => setRefreshUrl(e.target.value)}
              placeholder={t.refreshLinkPlaceholder}
              className="kf-input flex-1 rounded-lg px-2.5 py-1 text-[11px] outline-none"
            />
            <button
              onClick={handleRefresh}
              disabled={refreshing || !refreshUrl.trim()}
              className="px-2.5 py-1 rounded-lg text-[11px] font-medium border hover:bg-white/10 disabled:opacity-40 cursor-pointer"
              style={{ borderColor: "rgba(168,85,247,0.35)", color: "var(--kf-purple)" }}
            >
              {refreshing ? "..." : t.applyResume}
            </button>
          </div>
        </div>
      </div>
    </section>
  );
};
