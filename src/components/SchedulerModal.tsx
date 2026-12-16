import React, { useMemo, useState } from "react";
import {
  ArrowDown,
  ArrowUp,
  CalendarClock,
  ChevronsDown,
  ChevronsUp,
  FolderClock,
  Play,
  Plus,
  Power,
  Square,
  Trash2,
  X,
} from "lucide-react";
import type { DownloadTask, QueueConfig } from "../types/keyflow";
import { calcProgressPct, formatBytes, formatEta } from "../lib/format";
import { KeyFlowToggle } from "./ui/KeyFlowToggle";
import { KeyFlowSelect } from "./ui/KeyFlowSelect";
import { KeyFlowTimePicker } from "./ui/KeyFlowTimePicker";

interface Props {
  queues: QueueConfig[];
  tasks: DownloadTask[];
  onClose: () => void;
  onSaveQueue: (q: QueueConfig) => Promise<void>;
  onDeleteQueue: (name: string) => Promise<void>;
  onMoveInQueue: (id: string, delta: number) => Promise<void>;
  onRemoveTask: (id: string) => Promise<void>;
  onStartQueue: (name: string) => Promise<void>;
  onStopQueue: (name: string) => Promise<void>;
  t: Record<string, string>;
}

export const SchedulerModal: React.FC<Props> = ({
  queues,
  tasks,
  onClose,
  onSaveQueue,
  onDeleteQueue,
  onMoveInQueue,
  onRemoveTask,
  onStartQueue,
  onStopQueue,
  t,
}) => {
  const [selectedName, setSelectedName] = useState<string>(
    queues.find((q) => q.name === "Download Later")?.name ||
      queues[0]?.name ||
      "Main Queue"
  );
  const [tab, setTab] = useState<"files" | "schedule">("files");
  const [newQueueName, setNewQueueName] = useState("");
  const [addingQueue, setAddingQueue] = useState(false);

  const selectedQueue = useMemo(
    () =>
      queues.find((q) => q.name === selectedName) ||
      queues[0] || {
        name: "Download Later",
        maxConcurrent: 2,
        scheduleEnabled: false,
        startTime: "02:00",
        stopTime: "07:00",
        autoShutdown: false,
        completionAction: "none",
        customCommand: null,
      },
    [queues, selectedName]
  );

  const [draft, setDraft] = useState<QueueConfig>(selectedQueue);

  const selectQueue = (q: QueueConfig) => {
    setSelectedName(q.name);
    setDraft(q);
  };

  const queueFiles = useMemo(
    () =>
      tasks
        .filter((x) => x.queueName === selectedQueue.name && x.status !== "completed")
        .sort((a, b) => a.queuePosition - b.queuePosition),
    [tasks, selectedQueue.name]
  );

  const handleCreateQueue = async () => {
    const clean = newQueueName.trim();
    if (!clean) return;
    const created: QueueConfig = {
      name: clean,
      maxConcurrent: 2,
      scheduleEnabled: false,
      startTime: "02:00",
      stopTime: "07:00",
      autoShutdown: false,
      completionAction: "none",
      customCommand: null,
    };
    await onSaveQueue(created);
    setNewQueueName("");
    setAddingQueue(false);
    selectQueue(created);
  };

  const handleSaveDraft = async (next: QueueConfig) => {
    setDraft(next);
    await onSaveQueue(next);
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4">
      <div
        className="kf-glass-elevated w-full max-w-3xl h-[540px] rounded-2xl shadow-2xl flex flex-col overflow-hidden"
        style={{ borderColor: "var(--kf-border-strong)" }}
      >
        {/* Header */}
        <div
          className="flex items-center justify-between px-5 py-3.5 border-b"
          style={{ borderColor: "var(--kf-border)" }}
        >
          <div className="flex items-center gap-2">
            <CalendarClock className="w-4 h-4" style={{ color: "var(--kf-cyan)" }} />
            <h2 className="text-sm font-bold">{t.scheduler}</h2>
          </div>
          <button onClick={onClose} className="p-1 rounded-lg hover:bg-white/10 cursor-pointer">
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Body: Left Queues list + Right Tabs */}
        <div className="flex-1 flex min-h-0">
          {/* Left Queues Column */}
          <div
            className="w-56 shrink-0 border-e p-3 flex flex-col justify-between gap-2"
            style={{ borderColor: "var(--kf-border)" }}
          >
            <div className="space-y-1 overflow-y-auto">
              <div
                className="px-2 pb-1 text-[10px] font-semibold uppercase tracking-wider"
                style={{ color: "var(--kf-text-muted)" }}
              >
                {t.queuesTitle}
              </div>
              {queues.map((q) => {
                const isSel = q.name === selectedQueue.name;
                const count = tasks.filter(
                  (x) => x.queueName === q.name && x.status !== "completed"
                ).length;
                return (
                  <button
                    key={q.name}
                    onClick={() => selectQueue(q)}
                    className="w-full flex items-center justify-between px-2.5 py-2 rounded-xl text-xs font-medium transition-all cursor-pointer"
                    style={{
                      background: isSel ? "rgba(0, 229, 255, 0.14)" : "transparent",
                      color: isSel ? "var(--kf-cyan)" : "var(--kf-text)",
                      border: isSel
                        ? "1px solid var(--kf-border-strong)"
                        : "1px solid transparent",
                    }}
                  >
                    <span className="flex items-center gap-2 truncate">
                      <FolderClock className="w-3.5 h-3.5 shrink-0" />
                      <span className="truncate">{q.name}</span>
                    </span>
                    <span
                      className="text-[10px] font-mono px-1.5 py-0.5 rounded-full"
                      style={{
                        background: "var(--kf-input-bg)",
                        color: q.scheduleEnabled ? "var(--kf-emerald)" : "var(--kf-text-muted)",
                      }}
                    >
                      {count}
                    </span>
                  </button>
                );
              })}
            </div>

            <div className="space-y-1.5 pt-2 border-t" style={{ borderColor: "var(--kf-border)" }}>
              {addingQueue ? (
                <div className="flex gap-1">
                  <input
                    type="text"
                    autoFocus
                    value={newQueueName}
                    onChange={(e) => setNewQueueName(e.target.value)}
                    onKeyDown={(e) => e.key === "Enter" && handleCreateQueue()}
                    placeholder="Queue name..."
                    className="kf-input flex-1 rounded-lg px-2 py-1 text-xs outline-none"
                  />
                  <button
                    onClick={handleCreateQueue}
                    className="px-2 py-1 rounded-lg text-xs font-semibold text-slate-950 cursor-pointer"
                    style={{ background: "var(--kf-cyan)" }}
                  >
                    OK
                  </button>
                </div>
              ) : (
                <div className="grid grid-cols-2 gap-1.5">
                  <button
                    onClick={() => setAddingQueue(true)}
                    className="flex items-center justify-center gap-1 py-1.5 rounded-lg text-[11px] font-medium border hover:bg-white/5 cursor-pointer"
                    style={{ borderColor: "var(--kf-border)" }}
                  >
                    <Plus className="w-3 h-3" /> {t.newQueue}
                  </button>
                  <button
                    disabled={
                      selectedQueue.name === "Main Queue" ||
                      selectedQueue.name === "Download Later"
                    }
                    onClick={async () => {
                      await onDeleteQueue(selectedQueue.name);
                      setSelectedName("Main Queue");
                    }}
                    className="flex items-center justify-center gap-1 py-1.5 rounded-lg text-[11px] font-medium border hover:bg-rose-500/15 disabled:opacity-35 cursor-pointer text-rose-400"
                    style={{ borderColor: "var(--kf-border)" }}
                  >
                    <Trash2 className="w-3 h-3" /> {t.remove}
                  </button>
                </div>
              )}
            </div>
          </div>

          {/* Right Pane */}
          <div className="flex-1 flex flex-col min-w-0 p-4 gap-3">
            {/* Queue Title + Tabs */}
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-1 p-1 rounded-xl" style={{ background: "var(--kf-input-bg)" }}>
                <button
                  onClick={() => setTab("files")}
                  className="px-3 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer"
                  style={{
                    background: tab === "files" ? "rgba(0, 229, 255, 0.16)" : "transparent",
                    color: tab === "files" ? "var(--kf-cyan)" : "var(--kf-text-muted)",
                  }}
                >
                  {t.filesInQueue} ({queueFiles.length})
                </button>
                <button
                  onClick={() => setTab("schedule")}
                  className="px-3 py-1.5 rounded-lg text-xs font-semibold transition-all cursor-pointer"
                  style={{
                    background: tab === "schedule" ? "rgba(168, 85, 247, 0.18)" : "transparent",
                    color: tab === "schedule" ? "var(--kf-purple)" : "var(--kf-text-muted)",
                  }}
                >
                  {t.scheduleTab}
                </button>
              </div>

              <div className="flex items-center gap-1.5">
                <button
                  onClick={() => onStartQueue(selectedQueue.name)}
                  className="flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-semibold text-slate-950 cursor-pointer"
                  style={{ background: "linear-gradient(135deg, #00E5FF 0%, #38BDF8 100%)" }}
                >
                  <Play className="w-3 h-3" /> {t.startQueueNow}
                </button>
                <button
                  onClick={() => onStopQueue(selectedQueue.name)}
                  className="flex items-center gap-1 px-3 py-1.5 rounded-lg text-xs font-medium border hover:bg-amber-500/15 cursor-pointer"
                  style={{ borderColor: "var(--kf-border)", color: "var(--kf-amber)" }}
                >
                  <Square className="w-3 h-3" /> {t.stopQueue}
                </button>
              </div>
            </div>

            {tab === "files" ? (
              <div className="flex-1 flex flex-col gap-3 min-h-0">
                <div className="flex items-center justify-between text-xs">
                  <span style={{ color: "var(--kf-text-muted)" }}>{t.maxConcurrentFiles}</span>
                  <div className="flex items-center gap-2">
                    <input
                      type="range"
                      min={1}
                      max={8}
                      value={draft.maxConcurrent}
                      onChange={(e) =>
                        handleSaveDraft({ ...draft, maxConcurrent: Number(e.target.value) })
                      }
                      className="kf-range w-28"
                    />
                    <span className="font-mono font-bold w-5 text-center" style={{ color: "var(--kf-cyan)" }}>
                      {draft.maxConcurrent}
                    </span>
                  </div>
                </div>

                {/* Files Table */}
                <div
                  className="flex-1 overflow-y-auto rounded-xl border"
                  style={{ borderColor: "var(--kf-border)", background: "var(--kf-input-bg)" }}
                >
                  {queueFiles.length === 0 ? (
                    <div
                      className="h-full flex items-center justify-center text-xs p-6 text-center"
                      style={{ color: "var(--kf-text-muted)" }}
                    >
                      {t.emptyQueue}
                    </div>
                  ) : (
                    <div className="divide-y" style={{ borderColor: "var(--kf-border)" }}>
                      {queueFiles.map((file, idx) => {
                        const pct = calcProgressPct(file.downloadedBytes, file.totalBytes);
                        return (
                          <div
                            key={file.id}
                            className="flex items-center justify-between gap-2 px-3 py-2.5 text-xs"
                          >
                            <div className="flex items-center gap-2.5 min-w-0 flex-1">
                              <span
                                className="text-[10px] font-mono font-bold px-1.5 py-0.5 rounded-md shrink-0"
                                style={{
                                  background: "rgba(0, 229, 255, 0.14)",
                                  color: "var(--kf-cyan)",
                                }}
                              >
                                #{idx + 1}
                              </span>
                              <div className="min-w-0 flex-1">
                                <div className="font-semibold truncate">{file.filename}</div>
                                <div
                                  className="text-[10px] flex items-center gap-2 mt-0.5"
                                  style={{ color: "var(--kf-text-muted)" }}
                                >
                                  <span>{formatBytes(file.totalBytes)}</span>
                                  <span>•</span>
                                  <span>{pct.toFixed(1)}%</span>
                                  <span>•</span>
                                  <span>{formatEta(file.etaSeconds)}</span>
                                  {file.scheduledAt && (
                                    <span style={{ color: "var(--kf-purple)" }}>
                                      • {new Date(file.scheduledAt).toLocaleString()}
                                    </span>
                                  )}
                                </div>
                              </div>
                            </div>

                            <div className="flex items-center gap-0.5 shrink-0">
                              <button
                                disabled={idx === 0}
                                onClick={() => onMoveInQueue(file.id, -idx)}
                                className="p-1 rounded-md hover:bg-white/10 disabled:opacity-25 cursor-pointer"
                                title="Top Priority"
                              >
                                <ChevronsUp className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
                              </button>
                              <button
                                disabled={idx === 0}
                                onClick={() => onMoveInQueue(file.id, -1)}
                                className="p-1 rounded-md hover:bg-white/10 disabled:opacity-25 cursor-pointer"
                                title="Move Up"
                              >
                                <ArrowUp className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                              </button>
                              <button
                                disabled={idx === queueFiles.length - 1}
                                onClick={() => onMoveInQueue(file.id, 1)}
                                className="p-1 rounded-md hover:bg-white/10 disabled:opacity-25 cursor-pointer"
                                title="Move Down"
                              >
                                <ArrowDown className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                              </button>
                              <button
                                disabled={idx === queueFiles.length - 1}
                                onClick={() => onMoveInQueue(file.id, queueFiles.length - 1 - idx)}
                                className="p-1 rounded-md hover:bg-white/10 disabled:opacity-25 cursor-pointer"
                                title="Lowest Priority"
                              >
                                <ChevronsDown className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
                              </button>
                              <button
                                onClick={() => onRemoveTask(file.id)}
                                className="p-1 rounded-md hover:bg-rose-500/20 cursor-pointer text-rose-400"
                                title={t.remove}
                              >
                                <Trash2 className="w-3.5 h-3.5" />
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  )}
                </div>
              </div>
            ) : (
              <div className="flex-1 flex flex-col gap-4 pt-2">
                <KeyFlowToggle
                  checked={draft.scheduleEnabled}
                  onChange={(v) => handleSaveDraft({ ...draft, scheduleEnabled: v })}
                  label={t.enableSchedule}
                />

                <div className="grid grid-cols-2 gap-3">
                  <div>
                    <label
                      className="block text-[11px] font-medium mb-1"
                      style={{ color: "var(--kf-text-muted)" }}
                    >
                      {t.startTimeLabel}
                    </label>
                    <KeyFlowTimePicker
                      value={draft.startTime || "02:00"}
                      onChange={(val) =>
                        handleSaveDraft({ ...draft, startTime: val || null })
                      }
                    />
                  </div>
                  <div>
                    <label
                      className="block text-[11px] font-medium mb-1"
                      style={{ color: "var(--kf-text-muted)" }}
                    >
                      {t.stopTimeLabel}
                    </label>
                    <KeyFlowTimePicker
                      value={draft.stopTime || "07:00"}
                      onChange={(val) =>
                        handleSaveDraft({ ...draft, stopTime: val || null })
                      }
                    />
                  </div>
                </div>

                {/* On Queue Completion Action (All 10 Power & Automation Options) */}
                <div className="pt-2 border-t space-y-2.5" style={{ borderColor: "var(--kf-border)" }}>
                  <label
                    className="flex items-center gap-1.5 text-xs font-semibold"
                    style={{ color: "var(--kf-purple)" }}
                  >
                    <Power className="w-3.5 h-3.5" /> On Queue Completion Action
                  </label>
                  <KeyFlowSelect
                    value={draft.completionAction || "none"}
                    onChange={(completionAction) =>
                      handleSaveDraft({
                        ...draft,
                        completionAction,
                        autoShutdown: completionAction === "shutdown",
                      })
                    }
                    options={[
                      { value: "none", label: "Do Nothing" },
                      { value: "shutdown", label: "Shutdown Computer", sublabel: "30s countdown" },
                      { value: "sleep", label: "Sleep Mode", sublabel: "30s countdown" },
                      { value: "hibernate", label: "Hibernate PC", sublabel: "30s countdown" },
                      { value: "restart", label: "Restart Computer", sublabel: "30s countdown" },
                      { value: "lock", label: "Lock Screen" },
                      { value: "exit_app", label: "Exit KeyFlow", sublabel: "30s countdown" },
                      { value: "notify_sound", label: "Play Sound & Notify" },
                      { value: "open_folder", label: "Open Download Folder" },
                      { value: "disconnect_net", label: "Disconnect Wi-Fi / Network", sublabel: "30s countdown" },
                      { value: "custom_command", label: "Run Custom Command / Script" },
                    ]}
                  />

                  {draft.completionAction === "custom_command" && (
                    <div>
                      <label
                        className="block text-[10px] font-medium mb-1"
                        style={{ color: "var(--kf-text-muted)" }}
                      >
                        Custom Windows Command (runs hidden with zero CMD flash)
                      </label>
                      <input
                        type="text"
                        value={draft.customCommand || ""}
                        onChange={(e) =>
                          handleSaveDraft({ ...draft, customCommand: e.target.value })
                        }
                        placeholder="e.g. powershell -File C:\Scripts\done.ps1"
                        className="kf-input w-full rounded-xl px-3 py-2 text-xs font-mono outline-none"
                      />
                    </div>
                  )}
                </div>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
