import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  CalendarClock,
  Download,
  Film,
  Folder,
  FolderOpen,
  Image as ImageIcon,
  ListVideo,
  Loader2,
  Music,
  Scissors,
  Sparkles,
  Subtitles,
  X,
} from "lucide-react";
import type {
  AddDownloadRequest,
  DownloadTask,
  MediaDownloadRequest,
  MediaInspectResult,
  QueueConfig,
} from "../types/keyflow";
import { api } from "../lib/tauri";
import { formatBytes, formatEta } from "../lib/format";
import { KeyFlowSelect } from "./ui/KeyFlowSelect";
import { KeyFlowDateTimePicker } from "./ui/KeyFlowTimePicker";
import { KeyFlowToggle } from "./ui/KeyFlowToggle";

interface Props {
  initialUrl?: string;
  initialHash?: string;
  defaultSaveDir: string;
  defaultConnections: number;
  queues: QueueConfig[];
  onClose: () => void;
  onSubmitSingle: (req: AddDownloadRequest) => Promise<void>;
  onSubmitBatch: (
    urls: string[],
    saveDir: string,
    connections: number,
    queueName: string
  ) => Promise<void>;
  onSubmitMedia: (req: MediaDownloadRequest) => Promise<void>;
  t: Record<string, string>;
}

export const AddDownloadModal: React.FC<Props> = ({
  initialUrl = "",
  initialHash = "",
  defaultSaveDir,
  defaultConnections,
  queues,
  onClose,
  onSubmitSingle,
  onSubmitBatch,
  onSubmitMedia,
  t,
}) => {
  const [urlText, setUrlText] = useState(initialUrl);
  const [saveDir, setSaveDir] = useState(defaultSaveDir);
  const [connections, setConnections] = useState(defaultConnections);
  const [expectedHash, setExpectedHash] = useState(initialHash);
  const [proxyUrl, setProxyUrl] = useState("");
  const [queueName, setQueueName] = useState("Main Queue");
  const [scheduleAt, setScheduleAt] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Smart Media Inspector state (YouTube, TikTok, Instagram, X, Facebook, Twitch, HLS, etc.)
  const [isMediaUrl, setIsMediaUrl] = useState(false);
  const [inspecting, setInspecting] = useState(false);
  const [mediaInfo, setMediaInfo] = useState<MediaInspectResult | null>(null);
  const [mediaMode, setMediaMode] = useState<"video" | "audio">("video");
  const [selectedFormatId, setSelectedFormatId] = useState("best");
  const [container, setContainer] = useState("mp4");
  const [subtitleLang, setSubtitleLang] = useState("none");
  const [chaptersMode, setChaptersMode] = useState<"none" | "embed" | "split">("embed");
  const [embedThumbnail, setEmbedThumbnail] = useState(true);
  const [saveThumbnail, setSaveThumbnail] = useState(false);
  const [sponsorblock, setSponsorblock] = useState(false);
  const [trimStart, setTrimStart] = useState("");
  const [trimEnd, setTrimEnd] = useState("");
  const [duplicateTask, setDuplicateTask] = useState<DownloadTask | null>(null);
  const [conflictPrompt, setConflictPrompt] = useState<{
    existingPath: string;
    startImmediately: boolean;
  } | null>(null);

  // Auto-detect duplicate URL + media site URL & inspect formats/subtitles automatically
  useEffect(() => {
    const lines = urlText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter(Boolean);
    if (lines.length !== 1) {
      setIsMediaUrl(false);
      setMediaInfo(null);
      setDuplicateTask(null);
      return;
    }
    const singleUrl = lines[0];
    let cancelled = false;

    const timer = setTimeout(async () => {
      try {
        const dup = await api.findDuplicateUrl(singleUrl);
        if (!cancelled) setDuplicateTask(dup);

        const isMedia = await api.checkIsMediaUrl(singleUrl);
        if (cancelled) return;
        setIsMediaUrl(isMedia);
        if (isMedia) {
          setInspecting(true);
          setError(null);
          try {
            const info = await api.inspectMediaUrl(singleUrl);
            if (!cancelled) {
              setMediaInfo(info);
              setSelectedFormatId(info.formats[0]?.formatId || "best");
              setSubtitleLang("none");
              setChaptersMode(info.chapters.length > 0 ? "embed" : "none");
            }
          } catch (e) {
            if (!cancelled) {
              setMediaInfo(null);
              setError(String(e));
            }
          } finally {
            if (!cancelled) setInspecting(false);
          }
        } else {
          setMediaInfo(null);
        }
      } catch {
        // ignore
      }
    }, 350);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [urlText]);

  const inferExpectedFilename = (singleUrl: string): string | null => {
    if (isMediaUrl && mediaInfo?.title) {
      return `${mediaInfo.title}.${container}`;
    }
    try {
      const u = new URL(singleUrl);
      const last = u.pathname.split("/").filter(Boolean).pop();
      return last ? decodeURIComponent(last) : null;
    } catch {
      return null;
    }
  };

  const performSubmit = async (
    startImmediately: boolean,
    conflictPolicy?: "auto_number" | "overwrite"
  ) => {
    const lines = urlText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l.length > 0);
    if (lines.length === 0) return;

    const effectiveQueue = startImmediately
      ? queueName
      : queueName === "Main Queue"
      ? "Download Later"
      : queueName;

    setSubmitting(true);
    setError(null);
    try {
      const scheduledIso = scheduleAt ? new Date(scheduleAt).toISOString() : undefined;
      const shouldStartNow = startImmediately && queueName !== "Download Later" && !scheduledIso;

      if (lines.length === 1 && isMediaUrl) {
        const chosenSub = mediaInfo?.subtitles.find((s) => s.lang === subtitleLang);
        const chosenFmt = mediaInfo?.formats.find((f) => f.formatId === selectedFormatId);
        const qualityLabel =
          mediaMode === "audio"
            ? "Audio"
            : chosenFmt
            ? `${chosenFmt.resolution}${chosenFmt.fps && chosenFmt.fps >= 50 ? `${chosenFmt.fps}` : ""}`
            : selectedFormatId === "best"
            ? "Best"
            : selectedFormatId;
        await onSubmitMedia({
          url: lines[0],
          title: mediaInfo?.title,
          saveDir: saveDir.trim() || undefined,
          mode: mediaMode,
          formatId: mediaMode === "video" ? selectedFormatId : undefined,
          qualityLabel,
          container,
          subtitleLang: subtitleLang !== "none" ? subtitleLang : undefined,
          subtitleUrl: chosenSub?.url || undefined,
          thumbnailUrl: mediaInfo?.thumbnail || undefined,
          embedThumbnail,
          saveThumbnail,
          chaptersMode: mediaInfo && mediaInfo.chapters.length > 0 ? chaptersMode : "none",
          sponsorblock,
          trimStart: trimStart.trim() || undefined,
          trimEnd: trimEnd.trim() || undefined,
          queueName: effectiveQueue,
          scheduledAt: scheduledIso,
          startImmediately: shouldStartNow,
          conflictPolicy,
        });
      } else if (lines.length === 1) {
        await onSubmitSingle({
          url: lines[0],
          saveDir: saveDir.trim() || undefined,
          connections,
          expectedHash: expectedHash.trim() || undefined,
          queueName: effectiveQueue,
          scheduledAt: scheduledIso,
          startImmediately: shouldStartNow,
          conflictPolicy,
          proxyUrl: proxyUrl.trim() || undefined,
        });
      } else {
        await onSubmitBatch(lines, saveDir.trim(), connections, effectiveQueue);
      }
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSubmitting(false);
    }
  };

  const submitWithMode = async (startImmediately: boolean) => {
    const lines = urlText
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l.length > 0);
    if (lines.length === 0) return;

    // Check if a file with the same name already exists in the destination folder BEFORE downloading!
    if (lines.length === 1) {
      const expected = inferExpectedFilename(lines[0]);
      if (expected) {
        const existingPath = await api.checkFileExists(saveDir.trim() || defaultSaveDir, expected);
        if (existingPath) {
          setConflictPrompt({ existingPath, startImmediately });
          return;
        }
      }
    }

    await performSubmit(startImmediately, "auto_number");
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4">
      <div
        className="kf-glass-elevated w-full max-w-xl rounded-2xl p-5 shadow-2xl max-h-[88vh] flex flex-col"
        style={{ borderColor: "var(--kf-border-strong)" }}
      >
        <div className="flex items-center justify-between mb-3.5 shrink-0">
          <div className="flex items-center gap-2">
            <Download className="w-4 h-4" style={{ color: "var(--kf-cyan)" }} />
            <h2 className="text-sm font-bold">{t.addModalTitle}</h2>
            {isMediaUrl && (
              <span
                className="text-[10px] font-semibold px-2 py-0.5 rounded-full"
                style={{
                  background: "rgba(168, 85, 247, 0.16)",
                  color: "var(--kf-purple)",
                  border: "1px solid rgba(168, 85, 247, 0.35)",
                }}
              >
                {mediaInfo?.extractor || "Media"} Pro Engine
              </span>
            )}
          </div>
          <button onClick={onClose} className="p-1 rounded-lg hover:bg-white/10 cursor-pointer">
            <X className="w-4 h-4" />
          </button>
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            submitWithMode(true);
          }}
          className="space-y-3.5 overflow-y-auto pe-1"
        >
          <div>
            <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
              {t.urlLabel}
            </label>
            <textarea
              rows={2}
              value={urlText}
              onChange={(e) => setUrlText(e.target.value)}
              placeholder={t.urlPlaceholder}
              autoFocus
              className="kf-input w-full rounded-xl p-2.5 text-xs font-mono outline-none"
            />
          </div>

          {/* Duplicate Download Warning Banner */}
          {duplicateTask && (
            <div
              className="rounded-xl p-2.5 flex items-center justify-between gap-2 text-xs border"
              style={{
                background: "rgba(245, 158, 11, 0.12)",
                borderColor: "rgba(245, 158, 11, 0.4)",
                color: "var(--kf-amber)",
              }}
            >
              <div className="flex items-center gap-2 min-w-0">
                <AlertTriangle className="w-4 h-4 shrink-0" />
                <span className="truncate">
                  Already downloaded: <strong>{duplicateTask.filename}</strong> (new copy will be auto-numbered)
                </span>
              </div>
              <button
                type="button"
                onClick={() => api.revealInFolder(duplicateTask.filePath)}
                className="flex items-center gap-1 px-2 py-1 rounded-lg text-[11px] font-semibold border shrink-0 hover:bg-amber-500/20 cursor-pointer"
                style={{ borderColor: "rgba(245, 158, 11, 0.45)" }}
              >
                <FolderOpen className="w-3 h-3" /> Open
              </button>
            </div>
          )}

          {/* Smart Media Inspector Card (Auto-appears for YouTube, TikTok, Instagram, X, Facebook, etc.) */}
          {isMediaUrl && (
            <div
              className="kf-glass rounded-2xl p-3.5 space-y-3"
              style={{ borderColor: "rgba(168, 85, 247, 0.35)" }}
            >
              {inspecting ? (
                <div className="flex items-center gap-2.5 py-3 justify-center text-xs">
                  <Loader2 className="w-4 h-4 animate-spin" style={{ color: "var(--kf-cyan)" }} />
                  <span>Inspecting video formats, resolutions & subtitles...</span>
                </div>
              ) : mediaInfo ? (
                <>
                  {/* Thumbnail + Title + Duration */}
                  <div className="flex items-center gap-3">
                    {mediaInfo.thumbnail && (
                      <img
                        src={mediaInfo.thumbnail}
                        alt={mediaInfo.title}
                        className="w-24 h-14 object-cover rounded-lg border shrink-0"
                        style={{ borderColor: "var(--kf-border)" }}
                      />
                    )}
                    <div className="min-w-0 flex-1">
                      <div className="text-xs font-bold line-clamp-2">{mediaInfo.title}</div>
                      <div
                        className="text-[10px] flex items-center gap-2 mt-1"
                        style={{ color: "var(--kf-text-muted)" }}
                      >
                        {mediaInfo.uploader && <span>{mediaInfo.uploader}</span>}
                        {mediaInfo.durationSeconds != null && (
                          <>
                            <span>•</span>
                            <span className="font-mono">
                              {formatEta(mediaInfo.durationSeconds)}
                            </span>
                          </>
                        )}
                      </div>
                    </div>
                  </div>

                  {/* Mode Switcher: Video vs Audio Only */}
                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() => {
                        setMediaMode("video");
                        setContainer("mp4");
                      }}
                      className="flex items-center justify-center gap-1.5 py-2 rounded-xl text-xs font-semibold border transition-all cursor-pointer"
                      style={{
                        background:
                          mediaMode === "video" ? "rgba(0, 229, 255, 0.14)" : "var(--kf-input-bg)",
                        borderColor:
                          mediaMode === "video" ? "var(--kf-border-strong)" : "var(--kf-border)",
                        color: mediaMode === "video" ? "var(--kf-cyan)" : "var(--kf-text)",
                      }}
                    >
                      <Film className="w-3.5 h-3.5" /> Video + Audio
                    </button>
                    <button
                      type="button"
                      onClick={() => {
                        setMediaMode("audio");
                        setContainer("mp3");
                      }}
                      className="flex items-center justify-center gap-1.5 py-2 rounded-xl text-xs font-semibold border transition-all cursor-pointer"
                      style={{
                        background:
                          mediaMode === "audio" ? "rgba(168, 85, 247, 0.16)" : "var(--kf-input-bg)",
                        borderColor:
                          mediaMode === "audio" ? "rgba(168, 85, 247, 0.45)" : "var(--kf-border)",
                        color: mediaMode === "audio" ? "var(--kf-purple)" : "var(--kf-text)",
                      }}
                    >
                      <Music className="w-3.5 h-3.5" /> Audio Only
                    </button>
                  </div>

                  {/* Quality + Container + Subtitles */}
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
                    {mediaMode === "video" && (
                      <div>
                        <label
                          className="block text-[10px] font-medium mb-1"
                          style={{ color: "var(--kf-text-muted)" }}
                        >
                          Resolution / Quality
                        </label>
                        <KeyFlowSelect
                          value={selectedFormatId}
                          onChange={setSelectedFormatId}
                          options={mediaInfo.formats.map((f) => ({
                            value: f.formatId,
                            label: f.label,
                            sublabel: f.filesize ? formatBytes(f.filesize) : undefined,
                          }))}
                        />
                      </div>
                    )}

                    <div>
                      <label
                        className="block text-[10px] font-medium mb-1"
                        style={{ color: "var(--kf-text-muted)" }}
                      >
                        Format / Container
                      </label>
                      <KeyFlowSelect
                        value={container}
                        onChange={setContainer}
                        options={
                          mediaMode === "video"
                            ? [
                                { value: "mp4", label: "MP4 (Universal)" },
                                { value: "mkv", label: "MKV (High Quality)" },
                                { value: "webm", label: "WebM (VP9/AV1)" },
                              ]
                            : [
                                { value: "mp3", label: "MP3 (320kbps)" },
                                { value: "m4a", label: "M4A (AAC)" },
                                { value: "flac", label: "FLAC (Lossless)" },
                              ]
                        }
                      />
                    </div>

                    <div className={mediaMode === "audio" ? "" : "sm:col-span-2"}>
                      <label
                        className="flex items-center gap-1 text-[10px] font-medium mb-1"
                        style={{ color: "var(--kf-text-muted)" }}
                      >
                        <Subtitles className="w-3 h-3" />{" "}
                        {mediaInfo.subtitles.length > 0
                          ? `Subtitles (${mediaInfo.subtitles.length} available)`
                          : "Subtitles"}
                      </label>
                      {mediaInfo.subtitles.length > 0 ? (
                        <KeyFlowSelect
                          value={subtitleLang}
                          onChange={setSubtitleLang}
                          options={[
                            { value: "none", label: "Off (No Subtitles)" },
                            ...mediaInfo.subtitles.map((s) => ({
                              value: s.lang,
                              label: s.label,
                              sublabel: s.lang,
                            })),
                          ]}
                        />
                      ) : (
                        <div
                          className="kf-input rounded-xl px-3 py-2 text-xs"
                          style={{ color: "var(--kf-text-muted)" }}
                        >
                          No subtitles available for this video
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Chapters Section (Only when the video actually has Chapters!) */}
                  {mediaInfo.chapters.length > 0 && (
                    <div
                      className="rounded-xl p-2.5 space-y-2 border"
                      style={{ background: "var(--kf-input-bg)", borderColor: "var(--kf-border)" }}
                    >
                      <div className="flex items-center justify-between gap-2">
                        <span
                          className="flex items-center gap-1.5 text-[11px] font-semibold"
                          style={{ color: "var(--kf-cyan)" }}
                        >
                          <ListVideo className="w-3.5 h-3.5" />
                          Chapters ({mediaInfo.chapters.length} detected)
                        </span>
                        <div className="w-48">
                          <KeyFlowSelect
                            value={chaptersMode}
                            onChange={(v) => setChaptersMode(v as "none" | "embed" | "split")}
                            options={[
                              { value: "embed", label: "Embed Chapters in Video" },
                              { value: "split", label: "Split into Chapter Files" },
                              { value: "none", label: "Ignore Chapters" },
                            ]}
                          />
                        </div>
                      </div>
                      <div className="max-h-24 overflow-y-auto space-y-1 pe-1">
                        {mediaInfo.chapters.map((ch, idx) => {
                          const fmtTs = (sec: number) => {
                            const s = Math.floor(sec % 60)
                              .toString()
                              .padStart(2, "0");
                            const m = Math.floor((sec / 60) % 60)
                              .toString()
                              .padStart(2, "0");
                            const h = Math.floor(sec / 3600);
                            return h > 0 ? `${h}:${m}:${s}` : `${m}:${s}`;
                          };
                          return (
                            <button
                              key={idx}
                              type="button"
                              onClick={() => {
                                setTrimStart(fmtTs(ch.startTime));
                                setTrimEnd(fmtTs(ch.endTime));
                              }}
                              className="w-full flex items-center justify-between gap-2 px-2 py-1 rounded-lg text-[11px] hover:bg-white/10 transition-colors cursor-pointer text-start"
                              title="Click to trim & download this chapter only"
                            >
                              <span className="truncate">{ch.title}</span>
                              <span
                                className="font-mono text-[10px] shrink-0"
                                style={{ color: "var(--kf-cyan)" }}
                              >
                                {fmtTs(ch.startTime)} - {fmtTs(ch.endTime)}
                              </span>
                            </button>
                          );
                        })}
                      </div>
                    </div>
                  )}

                  {/* Thumbnail Options (Embed + Save Image) */}
                  {mediaInfo.thumbnail && (
                    <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
                      <KeyFlowToggle
                        checked={embedThumbnail}
                        onChange={setEmbedThumbnail}
                        label="Embed Thumbnail in Video"
                      />
                      <KeyFlowToggle
                        checked={saveThumbnail}
                        onChange={setSaveThumbnail}
                        label="Save Thumbnail Image (.jpg)"
                      />
                    </div>
                  )}

                  {/* Trim Start-End + SponsorBlock */}
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 items-end">
                    <div>
                      <label
                        className="flex items-center gap-1 text-[10px] font-medium mb-1"
                        style={{ color: "var(--kf-text-muted)" }}
                      >
                        <Scissors className="w-3 h-3" /> Trim Clip (Optional, e.g. 00:15 - 01:30)
                      </label>
                      <div className="grid grid-cols-2 gap-1.5">
                        <input
                          type="text"
                          value={trimStart}
                          onChange={(e) => setTrimStart(e.target.value)}
                          placeholder="00:00"
                          className="kf-input rounded-lg px-2 py-1.5 text-xs font-mono outline-none"
                        />
                        <input
                          type="text"
                          value={trimEnd}
                          onChange={(e) => setTrimEnd(e.target.value)}
                          placeholder="01:30"
                          className="kf-input rounded-lg px-2 py-1.5 text-xs font-mono outline-none"
                        />
                      </div>
                    </div>

                    <KeyFlowToggle
                      checked={sponsorblock}
                      onChange={setSponsorblock}
                      label="SponsorBlock (Skip Ads)"
                    />
                  </div>
                </>
              ) : (
                <div className="flex items-center gap-2 text-xs" style={{ color: "var(--kf-text-muted)" }}>
                  <Sparkles className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
                  <span>Media link detected — KeyFlow will download with yt-dlp engine.</span>
                </div>
              )}
            </div>
          )}

          {/* Save Dir + Connections (for direct HTTP downloads) */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                {t.saveDirLabel}
              </label>
              <div className="flex items-center gap-1.5">
                <div className="kf-input flex items-center gap-1.5 rounded-xl px-2.5 py-2 flex-1 min-w-0">
                  <Folder className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--kf-text-muted)" }} />
                  <input
                    type="text"
                    value={saveDir}
                    onChange={(e) => setSaveDir(e.target.value)}
                    className="bg-transparent outline-none text-xs w-full"
                  />
                </div>
                <button
                  type="button"
                  onClick={async () => {
                    const picked = await api.pickFolder(saveDir);
                    if (picked) setSaveDir(picked);
                  }}
                  className="px-2.5 py-2 rounded-xl text-[11px] font-semibold border hover:bg-white/10 cursor-pointer shrink-0"
                  style={{ borderColor: "var(--kf-border)", color: "var(--kf-cyan)" }}
                >
                  Browse
                </button>
              </div>
            </div>

            {!isMediaUrl ? (
              <div>
                <label className="block text-[11px] font-medium mb-1.5" style={{ color: "var(--kf-text-muted)" }}>
                  {t.connectionsLabel}:{" "}
                  <span className="font-mono font-bold" style={{ color: "var(--kf-cyan)" }}>
                    {connections}
                  </span>
                </label>
                <input
                  type="range"
                  min={1}
                  max={32}
                  value={connections}
                  onChange={(e) => setConnections(Number(e.target.value))}
                  className="kf-range w-full mt-1"
                />
              </div>
            ) : (
              <div>
                <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  {t.queueLabel}
                </label>
                <KeyFlowSelect
                  value={queueName}
                  onChange={setQueueName}
                  options={queues.map((q) => ({ value: q.name, label: q.name }))}
                />
              </div>
            )}
          </div>

          {isMediaUrl && queueName === "Download Later" && (
            <div>
              <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                {t.scheduleAtLabel} (Optional — leave empty to start manually later)
              </label>
              <KeyFlowDateTimePicker
                value={scheduleAt}
                onChange={setScheduleAt}
                placeholder="Optional: pick time or leave empty"
              />
            </div>
          )}

          {!isMediaUrl && (
            <>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                    {t.queueLabel}
                  </label>
                  <KeyFlowSelect
                    value={queueName}
                    onChange={setQueueName}
                    options={queues.map((q) => ({ value: q.name, label: q.name }))}
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                    {t.scheduleAtLabel}
                  </label>
                  <KeyFlowDateTimePicker
                    value={scheduleAt}
                    onChange={setScheduleAt}
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <div>
                  <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                    {t.expectedHashLabel}
                  </label>
                  <input
                    type="text"
                    value={expectedHash}
                    onChange={(e) => setExpectedHash(e.target.value)}
                    placeholder="sha256:... or md5:..."
                    className="kf-input w-full rounded-xl px-2.5 py-2 text-xs font-mono outline-none"
                  />
                </div>
                <div>
                  <label className="block text-[11px] font-medium mb-1" style={{ color: "var(--kf-text-muted)" }}>
                    Per-Download Proxy (SOCKS5 / HTTP)
                  </label>
                  <input
                    type="text"
                    value={proxyUrl}
                    onChange={(e) => setProxyUrl(e.target.value)}
                    placeholder="socks5://127.0.0.1:1080"
                    className="kf-input w-full rounded-xl px-2.5 py-2 text-xs font-mono outline-none"
                  />
                </div>
              </div>
            </>
          )}

          {error && (
            <div className="text-xs text-rose-400 bg-rose-500/10 border border-rose-500/30 rounded-lg px-3 py-2">
              {error}
            </div>
          )}

          <div className="flex items-center justify-between gap-2 pt-2">
            {queueName !== "Download Later" && !scheduleAt.trim() ? (
              <button
                type="button"
                disabled={submitting || inspecting || !urlText.trim()}
                onClick={() => submitWithMode(false)}
                className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl text-xs font-semibold border hover:bg-purple-500/15 disabled:opacity-45 cursor-pointer"
                style={{ borderColor: "rgba(168,85,247,0.4)", color: "var(--kf-purple)" }}
              >
                <CalendarClock className="w-3.5 h-3.5" />
                {t.downloadLaterBtn}
              </button>
            ) : (
              <div className="text-[11px]" style={{ color: "var(--kf-text-muted)" }}>
                {scheduleAt.trim() ? "Will auto-start at scheduled time" : "Will be queued in Download Later"}
              </div>
            )}

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={onClose}
                className="px-3.5 py-1.5 rounded-xl text-xs font-medium border hover:bg-white/5 cursor-pointer"
                style={{ borderColor: "var(--kf-border)" }}
              >
                {t.cancel}
              </button>
              {queueName === "Download Later" || scheduleAt.trim() ? (
                <button
                  type="button"
                  disabled={submitting || inspecting || !urlText.trim()}
                  onClick={() => submitWithMode(false)}
                  className="flex items-center gap-1.5 px-4 py-1.5 rounded-xl text-xs font-semibold text-white disabled:opacity-50 cursor-pointer"
                  style={{
                    background: "linear-gradient(135deg, #A855F7 0%, #6366F1 100%)",
                  }}
                >
                  <CalendarClock className="w-3.5 h-3.5" />
                  {submitting ? "..." : scheduleAt.trim() ? "Schedule Download" : "Add to Queue"}
                </button>
              ) : (
                <button
                  type="submit"
                  disabled={submitting || inspecting || !urlText.trim()}
                  className="px-4 py-1.5 rounded-xl text-xs font-semibold text-slate-950 disabled:opacity-50 cursor-pointer"
                  style={{
                    background: "linear-gradient(135deg, #00E5FF 0%, #38BDF8 100%)",
                  }}
                >
                  {submitting ? "..." : t.startNow}
                </button>
              )}
            </div>
          </div>
        </form>

        {/* File Already Exists Choice Overlay */}
        {conflictPrompt && (
          <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm p-4">
            <div
              className="kf-glass-elevated w-full max-w-md rounded-2xl p-5 shadow-2xl space-y-4"
              style={{ borderColor: "rgba(245, 158, 11, 0.45)" }}
            >
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2" style={{ color: "var(--kf-amber)" }}>
                  <AlertTriangle className="w-4 h-4" />
                  <h3 className="text-sm font-bold">File Already Exists</h3>
                </div>
                <button
                  onClick={() => setConflictPrompt(null)}
                  className="p-1 rounded-lg hover:bg-white/10 cursor-pointer"
                >
                  <X className="w-4 h-4" />
                </button>
              </div>

              <p className="text-xs leading-relaxed" style={{ color: "var(--kf-text-muted)" }}>
                A file with this name already exists in the folder:
                <span className="block mt-1.5 font-mono text-[11px] break-all" style={{ color: "var(--kf-text)" }}>
                  {conflictPrompt.existingPath}
                </span>
              </p>

              <div className="flex flex-col gap-2">
                <button
                  type="button"
                  onClick={async () => {
                    const st = conflictPrompt.startImmediately;
                    setConflictPrompt(null);
                    await performSubmit(st, "auto_number");
                  }}
                  className="w-full py-2.5 px-3 rounded-xl text-xs font-semibold text-slate-950 cursor-pointer"
                  style={{ background: "linear-gradient(135deg, #00E5FF 0%, #38BDF8 100%)" }}
                >
                  Save as Numbered Copy — e.g. (1)
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    const st = conflictPrompt.startImmediately;
                    setConflictPrompt(null);
                    await performSubmit(st, "overwrite");
                  }}
                  className="w-full py-2.5 px-3 rounded-xl text-xs font-semibold border hover:bg-amber-500/20 cursor-pointer"
                  style={{
                    borderColor: "rgba(245, 158, 11, 0.45)",
                    color: "var(--kf-amber)",
                  }}
                >
                  Overwrite Existing File
                </button>
                <div className="grid grid-cols-2 gap-2">
                  <button
                    type="button"
                    onClick={() => api.revealInFolder(conflictPrompt.existingPath)}
                    className="py-2 px-3 rounded-xl text-xs font-medium border hover:bg-white/10 cursor-pointer flex items-center justify-center gap-1.5"
                    style={{ borderColor: "var(--kf-border)" }}
                  >
                    <FolderOpen className="w-3.5 h-3.5" style={{ color: "var(--kf-emerald)" }} />
                    Open Folder
                  </button>
                  <button
                    type="button"
                    onClick={() => setConflictPrompt(null)}
                    className="py-2 px-3 rounded-xl text-xs font-medium border hover:bg-white/10 cursor-pointer"
                    style={{ borderColor: "var(--kf-border)" }}
                  >
                    Cancel Download
                  </button>
                </div>
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
