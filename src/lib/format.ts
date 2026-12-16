export function formatBytes(bytes: number | null | undefined): string {
  if (bytes == null || bytes < 0 || Number.isNaN(bytes)) return "—";
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(val >= 10 ? 1 : 2)} ${units[idx]}`;
}

export function formatSpeed(bps: number | null | undefined): string {
  if (!bps || bps <= 0) return "0 B/s";
  return `${formatBytes(bps)}/s`;
}

export function formatEta(seconds: number | null | undefined): string {
  if (seconds == null || seconds <= 0 || !Number.isFinite(seconds)) return "—";
  const s = Math.floor(seconds % 60);
  const m = Math.floor((seconds / 60) % 60);
  const h = Math.floor(seconds / 3600);
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export function calcProgressPct(downloaded: number, total: number | null): number {
  if (!total || total <= 0) return 0;
  return Math.min(100, Math.max(0, (downloaded / total) * 100));
}

export interface MediaOptionBadge {
  label: string;
  color: string;
  bg: string;
}

export function extractMediaBadges(headers?: Record<string, string>): MediaOptionBadge[] {
  const raw = headers?.["X-KeyFlow-Media-Req"];
  if (!raw) return [];
  try {
    const req = JSON.parse(raw) as {
      mode?: string;
      formatId?: string;
      qualityLabel?: string;
      container?: string;
      subtitleLang?: string;
      embedThumbnail?: boolean;
      saveThumbnail?: boolean;
      chaptersMode?: string;
      sponsorblock?: boolean;
      trimStart?: string;
      trimEnd?: string;
    };
    const badges: MediaOptionBadge[] = [];
    const qual =
      req.qualityLabel ||
      (req.mode === "audio"
        ? "Audio"
        : req.formatId && req.formatId !== "best"
        ? `ID ${req.formatId}`
        : "Best");
    badges.push({
      label: qual,
      color: "var(--kf-cyan)",
      bg: "rgba(0, 229, 255, 0.13)",
    });
    if (req.container) {
      badges.push({
        label: req.container.toUpperCase(),
        color: "var(--kf-purple)",
        bg: "rgba(168, 85, 247, 0.13)",
      });
    }
    if (req.subtitleLang && req.subtitleLang !== "none") {
      badges.push({
        label: `CC: ${req.subtitleLang.toUpperCase()}`,
        color: "var(--kf-emerald)",
        bg: "rgba(16, 185, 129, 0.13)",
      });
    }
    if (req.chaptersMode === "embed") {
      badges.push({
        label: "Chapters",
        color: "var(--kf-amber)",
        bg: "rgba(245, 158, 11, 0.13)",
      });
    } else if (req.chaptersMode === "split") {
      badges.push({
        label: "Split Chapters",
        color: "var(--kf-amber)",
        bg: "rgba(245, 158, 11, 0.13)",
      });
    }
    if (req.embedThumbnail || req.saveThumbnail) {
      badges.push({
        label: req.embedThumbnail && req.saveThumbnail ? "Thumb + JPG" : req.saveThumbnail ? "JPG" : "Thumb",
        color: "var(--kf-cyan)",
        bg: "rgba(0, 229, 255, 0.1)",
      });
    }
    if (req.trimStart && req.trimEnd) {
      badges.push({
        label: `✂ ${req.trimStart}–${req.trimEnd}`,
        color: "var(--kf-purple)",
        bg: "rgba(168, 85, 247, 0.13)",
      });
    }
    if (req.sponsorblock) {
      badges.push({
        label: "No Ads",
        color: "var(--kf-emerald)",
        bg: "rgba(16, 185, 129, 0.12)",
      });
    }
    return badges;
  } catch {
    return [];
  }
}
