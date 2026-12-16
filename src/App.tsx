import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  CalendarClock,
  Copy,
  ExternalLink,
  FolderInput,
  FolderOpen,
  Gauge,
  Pause,
  Play,
  Plus,
  Power,
  Search,
  Settings,
  Trash2,
  X,
} from "lucide-react";
import { Titlebar } from "./components/Titlebar";
import { Sidebar, type FilterKey } from "./components/Sidebar";
import { DownloadList } from "./components/DownloadList";
import { DownloadInspector } from "./components/DownloadInspector";
import { AddDownloadModal } from "./components/AddDownloadModal";
import { CommandPalette } from "./components/CommandPalette";
import { SpeedTestModal } from "./components/SpeedTestModal";
import { SettingsModal } from "./components/SettingsModal";
import { SchedulerModal } from "./components/SchedulerModal";
import { api, DEFAULT_SETTINGS } from "./lib/tauri";
import { getTranslations, isRtlLanguage } from "./i18n/translations";
import type {
  AppSettings,
  DownloadProgressUpdate,
  DownloadTask,
  NetworkSpeedSnapshot,
  QueueConfig,
} from "./types/keyflow";

export const App: React.FC = () => {
  const [tasks, setTasks] = useState<DownloadTask[]>([]);
  const [queues, setQueues] = useState<QueueConfig[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [net, setNet] = useState<NetworkSpeedSnapshot | null>(null);
  const [filter, setFilter] = useState<FilterKey>("all");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [speedHistoryMap, setSpeedHistoryMap] = useState<Record<string, number[]>>({});

  // Modals
  const [addModalOpen, setAddModalOpen] = useState(false);
  const [prefillUrl, setPrefillUrl] = useState("");
  const [prefillHash, setPrefillHash] = useState("");
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [schedulerOpen, setSchedulerOpen] = useState(false);
  const [speedTestOpen, setSpeedTestOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<DownloadTask | null>(null);
  const [pendingPowerAction, setPendingPowerAction] = useState<{
    queueName: string;
    action: string;
    customCommand?: string | null;
    folderPath?: string | null;
    secondsLeft: number;
  } | null>(null);
  const [toastMsg, setToastMsg] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    task: DownloadTask | null;
    inputEl: HTMLInputElement | HTMLTextAreaElement | null;
  } | null>(null);
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const showToast = useCallback((msg: string) => {
    setToastMsg(msg);
    setTimeout(() => {
      setToastMsg((cur) => (cur === msg ? null : cur));
    }, 5500);
  }, []);

  const t = useMemo(() => getTranslations(settings.language), [settings.language]);

  // Apply theme & RTL/LTR direction immediately
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", settings.theme);
    document.documentElement.setAttribute(
      "dir",
      isRtlLanguage(settings.language) ? "rtl" : "ltr"
    );
    document.documentElement.setAttribute("lang", settings.language);
  }, [settings.theme, settings.language]);

  // Initial load + Tauri live event listeners
  useEffect(() => {
    let active = true;
    Promise.all([api.listDownloads(), api.getSettings(), api.listQueues()]).then(
      ([list, cfg, qList]) => {
        if (!active) return;
        setTasks(list);
        setSettings(cfg);
        setQueues(qList);
      }
    );

    const unlisteners: Array<() => void> = [];

    const setup = async () => {
      unlisteners.push(
        await api.listenEvent<DownloadTask>("keyflow://task-added", (task) => {
          setTasks((prev) => [task, ...prev.filter((x) => x.id !== task.id)]);
          setSelectedId(task.id);
        })
      );

      unlisteners.push(
        await api.listenEvent<DownloadTask>("keyflow://task-updated", (task) => {
          setTasks((prev) => prev.map((x) => (x.id === task.id ? task : x)));
        })
      );

      unlisteners.push(
        await api.listenEvent<DownloadTask>("keyflow://task-completed", (task) => {
          setTasks((prev) => prev.map((x) => (x.id === task.id ? task : x)));
        })
      );

      unlisteners.push(
        await api.listenEvent<{ id: string; error: string }>(
          "keyflow://task-failed",
          ({ id, error }) => {
            setTasks((prev) =>
              prev.map((x) =>
                x.id === id ? { ...x, status: "failed", errorMessage: error, speedBps: 0 } : x
              )
            );
          }
        )
      );

      unlisteners.push(
        await api.listenEvent<string>("keyflow://task-removed", (id) => {
          setTasks((prev) => prev.filter((x) => x.id !== id));
          setSelectedId((cur) => (cur === id ? null : cur));
        })
      );

      unlisteners.push(
        await api.listenEvent<DownloadProgressUpdate>(
          "keyflow://task-progress",
          (upd) => {
            setTasks((prev) =>
              prev.map((x) =>
                x.id === upd.id
                  ? {
                      ...x,
                      status: upd.status,
                      downloadedBytes: upd.downloadedBytes,
                      totalBytes: upd.totalBytes ?? x.totalBytes,
                      speedBps: upd.speedBps,
                      etaSeconds: upd.etaSeconds,
                      segments: upd.segments,
                    }
                  : x
              )
            );
            setSpeedHistoryMap((prev) => {
              const arr = prev[upd.id] || [];
              const next = [...arr.slice(-39), upd.speedBps];
              return { ...prev, [upd.id]: next };
            });
          }
        )
      );

      unlisteners.push(
        await api.listenEvent<NetworkSpeedSnapshot>("keyflow://net-speed", (snap) => {
          setNet(snap);
        })
      );

      unlisteners.push(
        await api.listenEvent<AppSettings>("keyflow://settings-changed", (cfg) => {
          setSettings(cfg);
        })
      );

      unlisteners.push(
        await api.listenEvent<{ id: string; filename: string; filePath: string }>(
          "keyflow://file-missing",
          ({ filename }) => {
            showToast(`File deleted from disk: ${filename}`);
          }
        )
      );

      unlisteners.push(
        await api.listenEvent<{ urls: string[] }>(
          "keyflow://extension-url",
          ({ urls }) => {
            if (urls && urls.length > 0) {
              setPrefillUrl(urls.join("\n"));
              setPrefillHash("");
              setAddModalOpen(true);
            }
          }
        )
      );

      unlisteners.push(
        await api.listenEvent<{
          queueName: string;
          action: string;
          customCommand?: string | null;
          folderPath?: string | null;
        }>("keyflow://queue-completed", (ev) => {
          const needsCountdown = [
            "shutdown",
            "sleep",
            "hibernate",
            "restart",
            "exit_app",
            "disconnect_net",
          ].includes(ev.action);
          if (needsCountdown) {
            setPendingPowerAction({ ...ev, secondsLeft: 30 });
          } else {
            api.executeCompletionAction(ev.action, ev.customCommand, ev.folderPath);
            showToast(`Queue "${ev.queueName}" finished (${ev.action})`);
          }
        })
      );
    };

    setup();

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
    };
  }, []);

  // 30-second cancellable countdown for Queue Power Actions
  useEffect(() => {
    if (!pendingPowerAction) return;
    if (pendingPowerAction.secondsLeft <= 0) {
      const act = pendingPowerAction;
      setPendingPowerAction(null);
      api.executeCompletionAction(act.action, act.customCommand, act.folderPath);
      return;
    }
    const timer = setTimeout(() => {
      setPendingPowerAction((cur) =>
        cur ? { ...cur, secondsLeft: cur.secondsLeft - 1 } : null
      );
    }, 1000);
    return () => clearTimeout(timer);
  }, [pendingPowerAction]);

  const openAddWithClipboard = useCallback(async () => {
    try {
      const clip = await api.detectClipboard();
      setPrefillUrl(clip.urls.join("\n"));
      setPrefillHash(clip.checksum || "");
    } catch {
      setPrefillUrl("");
      setPrefillHash("");
    }
    setAddModalOpen(true);
  }, []);

  // Global in-app shortcuts (Ctrl+F -> Search box, Ctrl+K -> Palette, Ctrl+V -> New Download)
  // + Block all browser-like shortcuts (Ctrl+R, F5, Ctrl+P, Ctrl+S, Ctrl+U, Ctrl+G, F3, Alt+Arrows)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName;
      const inInput = tag === "INPUT" || tag === "TEXTAREA";
      const code = e.code;

      if ((e.ctrlKey || e.metaKey) && code === "KeyF") {
        e.preventDefault();
        e.stopPropagation();
        searchInputRef.current?.focus();
        searchInputRef.current?.select();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && code === "KeyK") {
        e.preventDefault();
        e.stopPropagation();
        setPaletteOpen((v) => !v);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && code === "KeyV" && !inInput) {
        e.preventDefault();
        e.stopPropagation();
        openAddWithClipboard();
        return;
      }
      // Block browser default shortcuts regardless of keyboard layout (Arabic, English, etc.)
      if (
        code === "F5" ||
        code === "F3" ||
        code === "F7" ||
        ((e.ctrlKey || e.metaKey) &&
          ["KeyR", "KeyP", "KeyS", "KeyU", "KeyG", "KeyJ"].includes(code)) ||
        (e.altKey && (code === "ArrowLeft" || code === "ArrowRight"))
      ) {
        e.preventDefault();
        e.stopPropagation();
      }
    };

    const onGlobalClick = () => setContextMenu(null);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("click", onGlobalClick);
    return () => {
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("click", onGlobalClick);
    };
  }, [openAddWithClipboard]);

  const handleToggleWidget = async () => {
    const nextEnabled = await api.toggleSpeedWidget();
    setSettings((s) => ({ ...s, widgetEnabled: nextEnabled }));
  };

  const handleToggleLang = async () => {
    const next: AppSettings = {
      ...settings,
      language: settings.language === "en" ? "ar" : "en",
    };
    setSettings(next);
    await api.updateSettings(next);
  };

  const handleSaveSettings = async (next: AppSettings) => {
    const saved = await api.updateSettings(next);
    setSettings(saved);
  };

  const handleMoveFile = async (id: string) => {
    const task = tasks.find((x) => x.id === id);
    const dest = await api.pickFolder(task?.saveDir || settings.defaultSaveDir);
    if (!dest) return;
    try {
      const updated = await api.moveDownloadFile(id, dest);
      setTasks((prev) => prev.map((x) => (x.id === id ? updated : x)));
      showToast(`Moved "${updated.filename}" to ${dest}`);
    } catch (e) {
      showToast(`Move failed: ${String(e)}`);
    }
  };

  const filteredTasks = useMemo(() => {
    return tasks.filter((task) => {
      if (searchQuery.trim()) {
        const q = searchQuery.toLowerCase();
        if (
          !task.filename.toLowerCase().includes(q) &&
          !task.url.toLowerCase().includes(q)
        ) {
          return false;
        }
      }
      if (filter === "active") {
        return (
          task.status === "downloading" ||
          task.status === "probing" ||
          task.status === "queued"
        );
      }
      if (filter === "completed") return task.status === "completed";
      if (filter === "paused") {
        return task.status === "paused" || task.status === "failed";
      }
      if (filter === "later") {
        return (
          task.status !== "completed" &&
          (task.queueName === "Download Later" || task.scheduledAt != null)
        );
      }
      if (filter.startsWith("cat:")) {
        return task.category === filter.slice(4);
      }
      return true;
    });
  }, [tasks, filter, searchQuery]);

  const selectedTask = useMemo(
    () => tasks.find((x) => x.id === selectedId) || null,
    [tasks, selectedId]
  );

  const openCustomContextMenu = (e: React.MouseEvent, task: DownloadTask | null) => {
    e.preventDefault();
    e.stopPropagation();
    const targetEl = e.target as HTMLElement | null;
    const isInput =
      targetEl && (targetEl.tagName === "INPUT" || targetEl.tagName === "TEXTAREA");
    const x = Math.min(e.clientX, window.innerWidth - 210);
    const y = Math.min(e.clientY, window.innerHeight - 230);
    setContextMenu({
      x: Math.max(8, x),
      y: Math.max(8, y),
      task: isInput ? null : task,
      inputEl: isInput ? (targetEl as HTMLInputElement | HTMLTextAreaElement) : null,
    });
  };

  return (
    <div
      onContextMenu={(e) => openCustomContextMenu(e, null)}
      className="h-screen w-screen flex flex-col overflow-hidden relative"
      style={{
        background:
          settings.theme === "obsidian" || settings.theme === "midnight"
            ? "radial-gradient(circle at 12% 0%, rgba(0, 229, 255, 0.08), transparent 40%), radial-gradient(circle at 88% 100%, rgba(168, 85, 247, 0.09), transparent 42%), var(--kf-bg)"
            : "var(--kf-bg)",
      }}
    >
      <Titlebar
        net={net}
        searchQuery={searchQuery}
        searchInputRef={searchInputRef}
        onSearchChange={setSearchQuery}
        onOpenPalette={() => setPaletteOpen(true)}
        t={t}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <Sidebar
          tasks={tasks}
          activeFilter={filter}
          onSelectFilter={setFilter}
          onOpenScheduler={() => setSchedulerOpen(true)}
          onOpenSpeedTest={() => setSpeedTestOpen(true)}
          onOpenSettings={() => setSettingsOpen(true)}
          onPauseAll={() => api.pauseAllDownloads()}
          t={t}
        />

        <main className="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden">
          <DownloadList
            tasks={filteredTasks}
            selectedId={selectedId}
            onSelect={setSelectedId}
            onStart={(id) => api.startDownload(id)}
            onPause={(id) => api.pauseDownload(id)}
            onRemove={(task) => {
              const isActive =
                task.status === "downloading" ||
                task.status === "probing" ||
                task.status === "queued";
              if (isActive) {
                // Active download: immediately cancel process, delete partial files & remove from list
                api.removeDownload(task.id, true);
              } else {
                setDeleteTarget(task);
              }
            }}
            onClearCompleted={() => {
              api.clearCompletedDownloads(false);
            }}
            onOpenFolder={(p) => api.revealInFolder(p)}
            onMoveFile={handleMoveFile}
            onTaskContextMenu={(e, task) => openCustomContextMenu(e, task)}
            onNewDownload={openAddWithClipboard}
            t={t}
          />

          {selectedTask && (
            <DownloadInspector
              task={selectedTask}
              speedHistory={speedHistoryMap[selectedTask.id] || [selectedTask.speedBps]}
              onClose={() => setSelectedId(null)}
              onVerifyHash={async (id, exp) => {
                await api.verifyDownloadHash(id, exp);
              }}
              onRefreshUrl={async (id, url) => {
                await api.refreshDownloadUrl(id, url, true);
              }}
              onOpenFile={(p) => api.openFile(p)}
              onOpenFolder={(p) => api.revealInFolder(p)}
              onMoveFile={handleMoveFile}
              t={t}
            />
          )}
        </main>
      </div>

      {/* Modals */}
      {addModalOpen && (
        <AddDownloadModal
          initialUrl={prefillUrl}
          initialHash={prefillHash}
          defaultSaveDir={settings.defaultSaveDir}
          defaultConnections={settings.defaultConnections}
          queues={queues}
          onClose={() => setAddModalOpen(false)}
          onSubmitSingle={async (req) => {
            await api.addDownload(req);
          }}
          onSubmitBatch={async (urls, dir, conns, qName) => {
            await api.addBatchDownloads(urls, dir, conns, qName);
          }}
          onSubmitMedia={async (req) => {
            await api.startMediaDownload(req);
          }}
          t={t}
        />
      )}

      {paletteOpen && (
        <CommandPalette
          onClose={() => setPaletteOpen(false)}
          onNewDownload={openAddWithClipboard}
          onOpenScheduler={() => setSchedulerOpen(true)}
          onOpenSpeedTest={() => setSpeedTestOpen(true)}
          onOpenSettings={() => setSettingsOpen(true)}
          onPauseAll={() => api.pauseAllDownloads()}
          t={t}
        />
      )}

      {schedulerOpen && (
        <SchedulerModal
          queues={queues}
          tasks={tasks}
          onClose={() => setSchedulerOpen(false)}
          onSaveQueue={async (q) => {
            const updated = await api.saveQueue(q);
            setQueues(updated);
          }}
          onDeleteQueue={async (name) => {
            const updated = await api.deleteQueue(name);
            setQueues(updated);
          }}
          onMoveInQueue={async (id, delta) => {
            const updatedTasks = await api.moveDownloadInQueue(id, delta);
            setTasks(updatedTasks);
          }}
          onRemoveTask={async (id) => {
            await api.removeDownload(id, false);
          }}
          onStartQueue={async (name) => {
            await api.startQueueNow(name);
          }}
          onStopQueue={async (name) => {
            await api.stopQueueNow(name);
          }}
          t={t}
        />
      )}

      {speedTestOpen && (
        <SpeedTestModal
          onClose={() => setSpeedTestOpen(false)}
          onApplySpeedCap={async (capBps) => {
            await handleSaveSettings({
              ...settings,
              globalSpeedLimitBps: capBps,
            });
          }}
          t={t}
        />
      )}

      {settingsOpen && (
        <SettingsModal
          settings={settings}
          onPreview={(draft) => {
            setSettings(draft);
            api.previewSettings(draft);
          }}
          onCancel={(original) => {
            setSettings(original);
            api.previewSettings(original);
            setSettingsOpen(false);
          }}
          onSave={async (next) => {
            await handleSaveSettings(next);
            setSettingsOpen(false);
          }}
          t={t}
        />
      )}

      {/* Per-File Delete Confirmation Modal: List Only vs List & Disk */}
      {deleteTarget && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4"
          onClick={() => setDeleteTarget(null)}
        >
          <div
            className="kf-glass-elevated w-full max-w-md rounded-2xl p-5 shadow-2xl space-y-4"
            style={{ borderColor: "rgba(244, 63, 94, 0.4)" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-rose-400">
                <Trash2 className="w-4 h-4" />
                <h3 className="text-sm font-bold">Delete Download</h3>
              </div>
              <button
                onClick={() => setDeleteTarget(null)}
                className="p-1 rounded-lg hover:bg-white/10 cursor-pointer"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <p className="text-xs leading-relaxed" style={{ color: "var(--kf-text-muted)" }}>
              Choose how to delete <strong>"{deleteTarget.filename}"</strong>:
            </p>

            <div className="flex flex-col gap-2">
              <button
                onClick={async () => {
                  await api.removeDownload(deleteTarget.id, false);
                  setDeleteTarget(null);
                }}
                className="w-full py-2.5 px-3 rounded-xl text-xs font-semibold border hover:bg-white/10 transition-colors cursor-pointer"
                style={{ borderColor: "var(--kf-border-strong)", color: "var(--kf-cyan)" }}
              >
                Remove from List Only (Keep File on Disk)
              </button>
              <button
                onClick={async () => {
                  await api.removeDownload(deleteTarget.id, true);
                  setDeleteTarget(null);
                }}
                className="w-full py-2.5 px-3 rounded-xl text-xs font-semibold border hover:bg-rose-500/25 transition-colors cursor-pointer text-rose-400"
                style={{
                  background: "rgba(244, 63, 94, 0.12)",
                  borderColor: "rgba(244, 63, 94, 0.45)",
                }}
              >
                Delete from List & Disk Permanently
              </button>
            </div>
          </div>
        </div>
      )}

      {/* 30-Second Cancellable Countdown Modal for Queue Power Actions */}
      {pendingPowerAction && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
          <div
            className="kf-glass-elevated w-full max-w-sm rounded-2xl p-5 shadow-2xl space-y-4 text-center"
            style={{ borderColor: "rgba(168, 85, 247, 0.45)" }}
          >
            <div className="flex items-center justify-center gap-2" style={{ color: "var(--kf-purple)" }}>
              <Power className="w-5 h-5" />
              <h3 className="text-sm font-bold">Queue Completed</h3>
            </div>
            <p className="text-xs" style={{ color: "var(--kf-text-muted)" }}>
              Queue <strong>{pendingPowerAction.queueName}</strong> finished. Executing{" "}
              <strong className="uppercase">{pendingPowerAction.action.replace("_", " ")}</strong> in:
            </p>
            <div className="text-4xl font-mono font-bold" style={{ color: "var(--kf-cyan)" }}>
              {pendingPowerAction.secondsLeft}s
            </div>
            <div className="grid grid-cols-2 gap-2">
              <button
                onClick={() => setPendingPowerAction(null)}
                className="py-2 rounded-xl text-xs font-semibold border hover:bg-white/10 cursor-pointer"
                style={{ borderColor: "var(--kf-border)" }}
              >
                Cancel
              </button>
              <button
                onClick={() => {
                  const act = pendingPowerAction;
                  setPendingPowerAction(null);
                  api.executeCompletionAction(act.action, act.customCommand, act.folderPath);
                }}
                className="py-2 rounded-xl text-xs font-semibold text-slate-950 cursor-pointer"
                style={{ background: "linear-gradient(135deg, #00E5FF 0%, #A855F7 100%)" }}
              >
                Run Now
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Native KeyFlow Custom Context Menu (Zero Browser Menu!) */}
      {contextMenu && (
        <div
          className="fixed z-50 w-52 rounded-xl p-1.5 shadow-2xl border text-xs space-y-0.5"
          style={{
            left: contextMenu.x,
            top: contextMenu.y,
            background: "var(--kf-dropdown-bg)",
            borderColor: "var(--kf-border-strong)",
          }}
          onClick={(e) => e.stopPropagation()}
        >
          {contextMenu.inputEl ? (
            <>
              <button
                onClick={async () => {
                  const el = contextMenu.inputEl!;
                  setContextMenu(null);
                  el.focus();
                  try {
                    const text = await navigator.clipboard.readText();
                    const start = el.selectionStart ?? el.value.length;
                    const end = el.selectionEnd ?? el.value.length;
                    const next = el.value.slice(0, start) + text + el.value.slice(end);
                    const proto =
                      el.tagName === "TEXTAREA"
                        ? HTMLTextAreaElement.prototype
                        : HTMLInputElement.prototype;
                    const setter = Object.getOwnPropertyDescriptor(proto, "value")?.set;
                    setter?.call(el, next);
                    el.dispatchEvent(new Event("input", { bubbles: true }));
                  } catch {
                    document.execCommand("paste");
                  }
                }}
                className="w-full flex items-center justify-between px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <span>Paste</span>
                <span className="text-[10px] font-mono opacity-60">Ctrl+V</span>
              </button>
              <button
                onClick={() => {
                  const el = contextMenu.inputEl!;
                  setContextMenu(null);
                  const sel = el.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0) || el.value;
                  navigator.clipboard?.writeText(sel);
                }}
                className="w-full flex items-center justify-between px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <span>Copy</span>
                <span className="text-[10px] font-mono opacity-60">Ctrl+C</span>
              </button>
              <button
                onClick={() => {
                  const el = contextMenu.inputEl!;
                  setContextMenu(null);
                  el.focus();
                  el.select();
                }}
                className="w-full flex items-center justify-between px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <span>Select All</span>
                <span className="text-[10px] font-mono opacity-60">Ctrl+A</span>
              </button>
              <div className="my-1 border-t" style={{ borderColor: "var(--kf-border)" }} />
              <button
                onClick={() => {
                  const el = contextMenu.inputEl!;
                  setContextMenu(null);
                  const proto =
                    el.tagName === "TEXTAREA"
                      ? HTMLTextAreaElement.prototype
                      : HTMLInputElement.prototype;
                  const setter = Object.getOwnPropertyDescriptor(proto, "value")?.set;
                  setter?.call(el, "");
                  el.dispatchEvent(new Event("input", { bubbles: true }));
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-rose-500/20 cursor-pointer text-start text-rose-400"
              >
                <X className="w-3.5 h-3.5" />
                Clear
              </button>
            </>
          ) : contextMenu.task ? (
            <>
              {contextMenu.task.status === "completed" && !contextMenu.task.fileMissing && (
                <button
                  onClick={() => {
                    api.openFile(contextMenu.task!.filePath);
                    setContextMenu(null);
                  }}
                  className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
                >
                  <ExternalLink className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                  {t.openFile}
                </button>
              )}
              <button
                onClick={() => {
                  api.revealInFolder(contextMenu.task!.filePath);
                  setContextMenu(null);
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <FolderOpen className="w-3.5 h-3.5" style={{ color: "var(--kf-emerald)" }} />
                {t.openFolder}
              </button>
              {contextMenu.task.status === "completed" && !contextMenu.task.fileMissing && (
                <button
                  onClick={() => {
                    handleMoveFile(contextMenu.task!.id);
                    setContextMenu(null);
                  }}
                  className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
                >
                  <FolderInput className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
                  Move to Folder
                </button>
              )}
              {contextMenu.task.status === "downloading" ? (
                <button
                  onClick={() => {
                    api.pauseDownload(contextMenu.task!.id);
                    setContextMenu(null);
                  }}
                  className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
                >
                  <Pause className="w-3.5 h-3.5" style={{ color: "var(--kf-amber)" }} />
                  {t.pause}
                </button>
              ) : contextMenu.task.status !== "completed" ? (
                <button
                  onClick={() => {
                    api.startDownload(contextMenu.task!.id);
                    setContextMenu(null);
                  }}
                  className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
                >
                  <Play className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                  {t.resume}
                </button>
              ) : null}
              <button
                onClick={() => {
                  navigator.clipboard?.writeText(contextMenu.task!.url);
                  showToast("Download URL copied to clipboard");
                  setContextMenu(null);
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <Copy className="w-3.5 h-3.5" style={{ color: "var(--kf-text-muted)" }} />
                Copy URL
              </button>
              <div className="my-1 border-t" style={{ borderColor: "var(--kf-border)" }} />
              <button
                onClick={() => {
                  const target = contextMenu.task!;
                  setContextMenu(null);
                  const isActive =
                    target.status === "downloading" ||
                    target.status === "probing" ||
                    target.status === "queued";
                  if (isActive) {
                    api.removeDownload(target.id, true);
                  } else {
                    setDeleteTarget(target);
                  }
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-rose-500/20 cursor-pointer text-start text-rose-400"
              >
                <Trash2 className="w-3.5 h-3.5" />
                {t.remove}
              </button>
            </>
          ) : (
            <>
              <button
                onClick={() => {
                  setContextMenu(null);
                  openAddWithClipboard();
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <Plus className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                {t.newDownload}
              </button>
              <button
                onClick={() => {
                  setContextMenu(null);
                  searchInputRef.current?.focus();
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <Search className="w-3.5 h-3.5" style={{ color: "var(--kf-text-muted)" }} />
                Search (Ctrl+F)
              </button>
              <button
                onClick={() => {
                  setContextMenu(null);
                  setSchedulerOpen(true);
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <CalendarClock className="w-3.5 h-3.5" style={{ color: "var(--kf-cyan)" }} />
                {t.scheduler}
              </button>
              <button
                onClick={() => {
                  setContextMenu(null);
                  setSpeedTestOpen(true);
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <Gauge className="w-3.5 h-3.5" style={{ color: "var(--kf-purple)" }} />
                {t.speedTest}
              </button>
              <button
                onClick={() => {
                  setContextMenu(null);
                  setSettingsOpen(true);
                }}
                className="w-full flex items-center gap-2 px-2.5 py-2 rounded-lg hover:bg-white/10 cursor-pointer text-start"
              >
                <Settings className="w-3.5 h-3.5" style={{ color: "var(--kf-text-muted)" }} />
                {t.settings}
              </button>
            </>
          )}
        </div>
      )}

      {/* In-app Glass Toast Alert (Deleted file / Moved file feedback) */}
      {toastMsg && (
        <div
          className="fixed bottom-4 end-4 z-50 kf-glass-elevated rounded-xl px-4 py-3 shadow-2xl flex items-center gap-2.5 text-xs max-w-md"
          style={{ borderColor: "var(--kf-border-strong)" }}
        >
          <AlertTriangle className="w-4 h-4 shrink-0" style={{ color: "var(--kf-amber)" }} />
          <span className="font-medium flex-1">{toastMsg}</span>
          <button
            onClick={() => setToastMsg(null)}
            className="p-0.5 rounded hover:bg-white/10 cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
    </div>
  );
};
