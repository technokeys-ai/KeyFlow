import React, { useEffect, useState } from "react";
import {
  CalendarClock,
  Gauge,
  PauseCircle,
  Plus,
  Search,
  Settings,
} from "lucide-react";
import { KeycapBadge } from "./KeycapBadge";

interface ActionItem {
  id: string;
  label: string;
  keys?: string[];
  icon: React.ReactNode;
  run: () => void;
}

interface Props {
  onClose: () => void;
  onNewDownload: () => void;
  onOpenScheduler: () => void;
  onOpenSpeedTest: () => void;
  onOpenSettings: () => void;
  onPauseAll: () => void;
  t: Record<string, string>;
}

export const CommandPalette: React.FC<Props> = ({
  onClose,
  onNewDownload,
  onOpenScheduler,
  onOpenSpeedTest,
  onOpenSettings,
  onPauseAll,
  t,
}) => {
  const [query, setQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState(0);

  const actions: ActionItem[] = [
    {
      id: "new",
      label: t.newDownload,
      keys: ["Ctrl", "V"],
      icon: <Plus className="w-4 h-4" style={{ color: "var(--kf-cyan)" }} />,
      run: () => {
        onClose();
        onNewDownload();
      },
    },
    {
      id: "scheduler",
      label: t.scheduler,
      icon: <CalendarClock className="w-4 h-4" style={{ color: "var(--kf-cyan)" }} />,
      run: () => {
        onClose();
        onOpenScheduler();
      },
    },
    {
      id: "speedtest",
      label: t.speedTestTitle,
      icon: <Gauge className="w-4 h-4" style={{ color: "var(--kf-purple)" }} />,
      run: () => {
        onClose();
        onOpenSpeedTest();
      },
    },
    {
      id: "pauseall",
      label: t.pauseAll,
      icon: <PauseCircle className="w-4 h-4" style={{ color: "var(--kf-amber)" }} />,
      run: () => {
        onClose();
        onPauseAll();
      },
    },
    {
      id: "settings",
      label: t.settingsTitle,
      icon: <Settings className="w-4 h-4" style={{ color: "var(--kf-text-muted)" }} />,
      run: () => {
        onClose();
        onOpenSettings();
      },
    },
  ];

  const filtered = actions.filter((a) =>
    a.label.toLowerCase().includes(query.toLowerCase())
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelectedIdx((i) => Math.min(filtered.length - 1, i + 1));
      }
      if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelectedIdx((i) => Math.max(0, i - 1));
      }
      if (e.key === "Enter" && filtered[selectedIdx]) {
        e.preventDefault();
        filtered[selectedIdx].run();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [filtered, selectedIdx, onClose]);

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-24 bg-black/60 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="kf-glass-elevated w-full max-w-md rounded-2xl overflow-hidden shadow-2xl"
        style={{ borderColor: "var(--kf-border-strong)" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center gap-2.5 px-4 py-3 border-b"
          style={{ borderColor: "var(--kf-border)" }}
        >
          <Search className="w-4 h-4" style={{ color: "var(--kf-cyan)" }} />
          <input
            type="text"
            autoFocus
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setSelectedIdx(0);
            }}
            placeholder={t.commandPalettePlaceholder}
            className="bg-transparent outline-none text-xs w-full"
          />
          <KeycapBadge keys={["Esc"]} />
        </div>

        <div className="p-2 space-y-1 max-h-72 overflow-y-auto">
          {filtered.map((item, idx) => (
            <button
              key={item.id}
              onClick={item.run}
              onMouseEnter={() => setSelectedIdx(idx)}
              className="w-full flex items-center justify-between px-3 py-2.5 rounded-xl text-xs transition-colors cursor-pointer"
              style={{
                background:
                  idx === selectedIdx ? "rgba(0, 229, 255, 0.16)" : "transparent",
                color: "var(--kf-text)",
              }}
            >
              <span className="flex items-center gap-2.5">
                {item.icon}
                <span className="font-medium">{item.label}</span>
              </span>
              {item.keys && <KeycapBadge keys={item.keys} />}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
