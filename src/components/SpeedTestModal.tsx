import React, { useEffect, useState } from "react";
import { ArrowDown, ArrowUp, Check, Gauge, Sparkles, X } from "lucide-react";
import { api } from "../lib/tauri";
import { formatSpeed } from "../lib/format";
import type { SpeedTestProgress, SpeedTestResult } from "../types/keyflow";

interface Props {
  onClose: () => void;
  onApplySpeedCap: (capBps: number) => Promise<void>;
  t: Record<string, string>;
}

export const SpeedTestModal: React.FC<Props> = ({
  onClose,
  onApplySpeedCap,
  t,
}) => {
  const [running, setRunning] = useState(false);
  const [progress, setProgress] = useState<SpeedTestProgress | null>(null);
  const [result, setResult] = useState<SpeedTestResult | null>(null);
  const [calibrated, setCalibrated] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    api
      .listenEvent<SpeedTestProgress>("keyflow://speedtest-progress", (p) => {
        setProgress(p);
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleRun = async () => {
    setRunning(true);
    setError(null);
    setCalibrated(false);
    setResult(null);
    setProgress(null);
    try {
      const res = await api.runSpeedTest();
      setResult(res);
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  };

  const handleCalibrate = async () => {
    if (!result) return;
    await onApplySpeedCap(result.recommendedCapBps);
    setCalibrated(true);
  };

  const displayDl = result
    ? result.downloadMbps
    : progress?.downloadMbps ?? null;
  const displayUl = result
    ? result.uploadMbps
    : progress?.uploadMbps ?? null;
  const displayPing = result
    ? result.pingMs
    : progress?.pingMs ?? null;
  const displayJitter = result
    ? result.jitterMs
    : progress?.jitterMs ?? null;

  const mainGaugeMbps = running
    ? progress?.liveMbps ?? 0
    : result?.downloadMbps ?? 0;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4">
      <div
        className="kf-glass-elevated w-full max-w-md rounded-2xl p-5 shadow-2xl space-y-4"
        style={{ borderColor: "var(--kf-border-strong)" }}
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Gauge className="w-4 h-4" style={{ color: "var(--kf-purple)" }} />
            <h2 className="text-sm font-bold">{t.speedTestTitle}</h2>
          </div>
          <button onClick={onClose} className="p-1 rounded-lg hover:bg-white/10 cursor-pointer">
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Live Gauge Display */}
        <div className="kf-glass rounded-2xl p-4 text-center space-y-3">
          <div
            className="text-3xl font-mono font-bold tracking-tight"
            style={{
              color:
                running && progress?.phase === "upload"
                  ? "var(--kf-purple)"
                  : "var(--kf-cyan)",
            }}
          >
            {mainGaugeMbps.toFixed(1)} Mbps
          </div>
          <div
            className="text-[11px] uppercase tracking-wider font-medium"
            style={{ color: "var(--kf-text-muted)" }}
          >
            {running
              ? `${progress?.phase || "connecting"} • ${progress?.serverName || "Edge"}`
              : result
              ? `${result.serverName} • 4-Stream Real Test`
              : "Multi-Stream Edge Test • Zero Ads"}
          </div>

          <div
            className="h-2 w-full rounded-full overflow-hidden"
            style={{ background: "var(--kf-input-bg)" }}
          >
            <div
              className="h-full rounded-full transition-all duration-150"
              style={{
                width: `${running ? Math.max(4, progress?.progressPct || 4) : result ? 100 : 0}%`,
                background: "linear-gradient(90deg, #00E5FF 0%, #A855F7 100%)",
              }}
            />
          </div>

          <div className="grid grid-cols-3 gap-2 pt-2 text-xs font-mono">
            <div className="p-2.5 rounded-xl" style={{ background: "var(--kf-input-bg)" }}>
              <div
                className="text-[10px] flex items-center justify-center gap-1"
                style={{ color: "var(--kf-cyan)" }}
              >
                <ArrowDown className="w-3 h-3" /> DL
              </div>
              <div className="font-bold mt-0.5">
                {displayDl != null ? `${displayDl.toFixed(1)}` : "—"}
              </div>
            </div>
            <div className="p-2.5 rounded-xl" style={{ background: "var(--kf-input-bg)" }}>
              <div
                className="text-[10px] flex items-center justify-center gap-1"
                style={{ color: "var(--kf-purple)" }}
              >
                <ArrowUp className="w-3 h-3" /> UL
              </div>
              <div className="font-bold mt-0.5">
                {displayUl != null ? `${displayUl.toFixed(1)}` : "—"}
              </div>
            </div>
            <div className="p-2.5 rounded-xl" style={{ background: "var(--kf-input-bg)" }}>
              <div className="text-[10px]" style={{ color: "var(--kf-emerald)" }}>
                PING / JITTER
              </div>
              <div className="font-bold mt-0.5">
                {displayPing != null
                  ? `${displayPing.toFixed(0)}ms${
                      displayJitter != null ? ` / ${displayJitter.toFixed(0)}` : ""
                    }`
                  : "—"}
              </div>
            </div>
          </div>
        </div>

        {error && (
          <div className="text-xs text-rose-400 bg-rose-500/10 border border-rose-500/30 rounded-lg px-3 py-2">
            {error}
          </div>
        )}

        <div className="flex flex-col gap-2">
          <button
            onClick={handleRun}
            disabled={running}
            className="w-full py-2.5 rounded-xl text-xs font-semibold text-slate-950 disabled:opacity-50 cursor-pointer"
            style={{
              background: "linear-gradient(135deg, #00E5FF 0%, #A855F7 100%)",
            }}
          >
            {running ? t.testing : t.startSpeedTest}
          </button>

          {result && result.recommendedCapBps > 0 && (
            <button
              onClick={handleCalibrate}
              className="w-full py-2 rounded-xl text-xs font-medium border flex items-center justify-center gap-1.5 hover:bg-white/5 cursor-pointer"
              style={{
                borderColor: "rgba(16, 185, 129, 0.4)",
                color: "var(--kf-emerald)",
              }}
            >
              {calibrated ? (
                <>
                  <Check className="w-3.5 h-3.5" /> {t.calibrated}
                </>
              ) : (
                <>
                  <Sparkles className="w-3.5 h-3.5" /> {t.autoCalibrate} (
                  {formatSpeed(result.recommendedCapBps)})
                </>
              )}
            </button>
          )}
        </div>
      </div>
    </div>
  );
};
