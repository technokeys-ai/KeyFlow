import React, { useEffect, useRef, useState } from "react";
import { Activity, CheckCircle2, FolderOpen, Gamepad2, Globe, Palette, RefreshCw, Sliders, Sparkles, X } from "lucide-react";
import type { AppSettings, BrowserIntegrationInfo } from "../types/keyflow";
import { SUPPORTED_LANGUAGES } from "../i18n/translations";
import { api } from "../lib/tauri";
import { KeyFlowSelect } from "./ui/KeyFlowSelect";
import { KeyFlowToggle } from "./ui/KeyFlowToggle";

interface Props {
  settings: AppSettings;
  onPreview: (draft: AppSettings) => void;
  onCancel: (original: AppSettings) => void;
  onSave: (next: AppSettings) => Promise<void>;
  t: Record<string, string>;
}

export const SettingsModal: React.FC<Props> = ({
  settings,
  onPreview,
  onCancel,
  onSave,
  t,
}) => {
  const originalRef = useRef<AppSettings>({ ...settings });
  const [draft, setDraft] = useState<AppSettings>({ ...settings });
  const [saving, setSaving] = useState(false);
  const [browserInfo, setBrowserInfo] = useState<BrowserIntegrationInfo | null>(null);
  const [registering, setRegistering] = useState(false);

  useEffect(() => {
    api.getBrowserIntegration().then(setBrowserInfo);
  }, []);

  const updateDraft = (patch: Partial<AppSettings>) => {
    const next = { ...draft, ...patch };
    setDraft(next);
    onPreview(next);
  };

  const handleCancel = () => {
    onCancel(originalRef.current);
  };

  const handleSave = async () => {
    setSaving(true);
    try {
      await onSave(draft);
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-xs p-4">
      <div
        className="kf-glass-elevated w-full max-w-xl rounded-2xl p-5 shadow-2xl max-h-[86vh] flex flex-col"
        style={{ borderColor: "var(--kf-border-strong)" }}
      >
        <div
          className="flex items-center justify-between pb-3 border-b"
          style={{ borderColor: "var(--kf-border)" }}
        >
          <h2 className="text-sm font-bold">{t.settingsTitle}</h2>
          <button onClick={handleCancel} className="p-1 rounded-lg hover:bg-white/10 cursor-pointer">
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="overflow-y-auto py-4 space-y-5 text-xs">
          {/* Appearance & 25 Languages */}
          <div className="space-y-2.5">
            <div className="flex items-center gap-1.5 font-semibold" style={{ color: "var(--kf-cyan)" }}>
              <Palette className="w-3.5 h-3.5" /> {t.appearance}
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-[11px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  {t.theme}
                </label>
                <KeyFlowSelect
                  value={draft.theme}
                  onChange={(theme) => updateDraft({ theme })}
                  options={[
                    { value: "obsidian", label: "Obsidian Glass", sublabel: "Signature" },
                    { value: "simple_dark", label: "Simple Dark", sublabel: "Clean & Calm" },
                    { value: "graphite", label: "Warm Charcoal", sublabel: "Soft Dark" },
                    { value: "midnight", label: "Midnight", sublabel: "Deep Dark" },
                    { value: "simple_light", label: "Simple Light", sublabel: "Crisp White" },
                    { value: "paper", label: "Soft Paper", sublabel: "Warm Light" },
                  ]}
                />
              </div>
              <div>
                <label className="block text-[11px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  {t.language}
                </label>
                <KeyFlowSelect
                  value={draft.language}
                  onChange={(language) => updateDraft({ language })}
                  options={SUPPORTED_LANGUAGES.map((l) => ({
                    value: l.code,
                    label: l.nativeName,
                    sublabel: l.englishName !== l.nativeName ? l.englishName : undefined,
                  }))}
                />
              </div>
            </div>
          </div>

          {/* Floating Speed Pill Widget */}
          <div className="space-y-2.5 pt-2 border-t" style={{ borderColor: "var(--kf-border)" }}>
            <div className="flex items-center gap-1.5 font-semibold" style={{ color: "var(--kf-purple)" }}>
              <Activity className="w-3.5 h-3.5" /> {t.widgetSettings}
            </div>

            <KeyFlowToggle
              checked={draft.widgetEnabled}
              onChange={(widgetEnabled) => updateDraft({ widgetEnabled })}
              label={t.enableWidget}
            />

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-[11px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  {t.widgetMode}
                </label>
                <KeyFlowSelect
                  value={draft.widgetMode}
                  onChange={(widgetMode) => updateDraft({ widgetMode })}
                  options={[
                    { value: "system", label: "Total System Speed (Win32)" },
                    { value: "app", label: "KeyFlow App Speed" },
                  ]}
                />
              </div>
              <div>
                <label className="block text-[11px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  {t.widgetSize}
                </label>
                <KeyFlowSelect
                  value={draft.widgetSize}
                  onChange={(widgetSize) => updateDraft({ widgetSize })}
                  options={[
                    { value: "compact", label: "Compact" },
                    { value: "normal", label: "Normal" },
                    { value: "expanded", label: "Expanded" },
                  ]}
                />
              </div>
            </div>

            <div className="grid grid-cols-2 gap-3 items-center">
              <div>
                <label className="block text-[11px] mb-1.5" style={{ color: "var(--kf-text-muted)" }}>
                  {t.widgetOpacity}:{" "}
                  <span className="font-mono font-bold" style={{ color: "var(--kf-purple)" }}>
                    {Math.round(draft.widgetOpacity * 100)}%
                  </span>
                </label>
                <input
                  type="range"
                  min={0.15}
                  max={1}
                  step={0.05}
                  value={draft.widgetOpacity}
                  onChange={(e) =>
                    updateDraft({ widgetOpacity: Number(e.target.value) })
                  }
                  className="kf-range w-full"
                />
              </div>
              <div className="space-y-2">
                <KeyFlowToggle
                  checked={draft.widgetShowPing}
                  onChange={(widgetShowPing) => updateDraft({ widgetShowPing })}
                  label={t.showPing}
                />
                <KeyFlowToggle
                  checked={draft.widgetAlwaysOnTop}
                  onChange={(widgetAlwaysOnTop) => updateDraft({ widgetAlwaysOnTop })}
                  label="Always on Top"
                />
              </div>
            </div>
          </div>

          {/* Engine Tuning */}
          <div className="space-y-2.5 pt-2 border-t" style={{ borderColor: "var(--kf-border)" }}>
            <div className="flex items-center gap-1.5 font-semibold" style={{ color: "var(--kf-emerald)" }}>
              <Sliders className="w-3.5 h-3.5" /> {t.engineTitle}
            </div>

            <div>
              <label className="block text-[11px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                {t.defaultSaveDir}
              </label>
              <input
                type="text"
                value={draft.defaultSaveDir}
                onChange={(e) => updateDraft({ defaultSaveDir: e.target.value })}
                className="kf-input w-full rounded-xl px-3 py-2 outline-none"
              />
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div>
                <label className="block text-[11px] mb-1.5" style={{ color: "var(--kf-text-muted)" }}>
                  {t.defaultConns}:{" "}
                  <span className="font-mono font-bold" style={{ color: "var(--kf-cyan)" }}>
                    {draft.defaultConnections}
                  </span>
                </label>
                <input
                  type="range"
                  min={1}
                  max={32}
                  value={draft.defaultConnections}
                  onChange={(e) =>
                    updateDraft({ defaultConnections: Number(e.target.value) })
                  }
                  className="kf-range w-full"
                />
              </div>
              <div>
                <label className="block text-[11px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  {t.globalSpeedCap}
                </label>
                <input
                  type="number"
                  min={0}
                  step={1}
                  value={Math.round(draft.globalSpeedLimitBps / (1024 * 1024))}
                  onChange={(e) =>
                    updateDraft({
                      globalSpeedLimitBps: Math.max(0, Number(e.target.value)) * 1024 * 1024,
                    })
                  }
                  className="kf-input w-full rounded-xl px-3 py-2 font-mono outline-none"
                />
              </div>
            </div>
          </div>

          {/* Auto Gaming / Call Mode & Post-Download Pipelines */}
          <div className="space-y-2.5 pt-2 border-t" style={{ borderColor: "var(--kf-border)" }}>
            <div className="flex items-center gap-1.5 font-semibold" style={{ color: "var(--kf-amber)" }}>
              <Gamepad2 className="w-3.5 h-3.5" /> Smart Automation & Gaming Mode
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 items-center">
              <KeyFlowToggle
                checked={draft.autoGamingMode}
                onChange={(autoGamingMode) => updateDraft({ autoGamingMode })}
                label="Auto Gaming / Call Mode"
              />
              <div>
                <label className="block text-[10px] mb-1" style={{ color: "var(--kf-text-muted)" }}>
                  Gaming Speed Cap (MB/s)
                </label>
                <input
                  type="number"
                  min={1}
                  max={50}
                  value={Math.max(1, Math.round((draft.gamingModeSpeedLimitBps || 2 * 1024 * 1024) / (1024 * 1024)))}
                  onChange={(e) =>
                    updateDraft({
                      gamingModeSpeedLimitBps: Math.max(1, Number(e.target.value)) * 1024 * 1024,
                    })
                  }
                  className="kf-input w-full rounded-xl px-3 py-1.5 font-mono outline-none"
                />
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              <KeyFlowToggle
                checked={draft.autoExtractArchives}
                onChange={(autoExtractArchives) => updateDraft({ autoExtractArchives })}
                label="Auto-Extract ZIP / 7z / RAR"
              />
              <KeyFlowToggle
                checked={draft.smartCategoryFolders}
                onChange={(smartCategoryFolders) => updateDraft({ smartCategoryFolders })}
                label="Smart Category Subfolders"
              />
            </div>
          </div>

          {/* Universal Browser Extension Integration */}
          {browserInfo && (
            <div className="space-y-2.5 pt-2 border-t" style={{ borderColor: "var(--kf-border)" }}>
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-1.5 font-semibold" style={{ color: "var(--kf-cyan)" }}>
                  <Globe className="w-3.5 h-3.5" /> Universal Browser Extension
                </div>
                <span
                  className="text-[10px] font-mono px-2 py-0.5 rounded-full"
                  style={{ background: "rgba(16,185,129,0.14)", color: "var(--kf-emerald)" }}
                >
                  Bridge Online ({browserInfo.bridgeUrl})
                </span>
              </div>

              <div className="flex flex-wrap gap-1.5">
                {browserInfo.browsers
                  .filter((b) => b.installed)
                  .map((b) => (
                    <span
                      key={b.id}
                      className="inline-flex items-center gap-1 px-2 py-1 rounded-lg text-[11px] border"
                      style={{
                        background: "var(--kf-input-bg)",
                        borderColor: b.nativeHostRegistered
                          ? "rgba(16,185,129,0.35)"
                          : "var(--kf-border)",
                      }}
                    >
                      <CheckCircle2
                        className="w-3 h-3"
                        style={{
                          color: b.nativeHostRegistered
                            ? "var(--kf-emerald)"
                            : "var(--kf-text-muted)",
                        }}
                      />
                      {b.name}
                    </span>
                  ))}
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                <button
                  type="button"
                  disabled={registering}
                  onClick={async () => {
                    setRegistering(true);
                    try {
                      const updated = await api.registerBrowsers();
                      if (updated) setBrowserInfo(updated);
                    } finally {
                      setRegistering(false);
                    }
                  }}
                  className="flex items-center justify-center gap-1.5 py-2 px-2.5 rounded-xl text-[11px] font-semibold border hover:bg-white/10 cursor-pointer"
                  style={{ borderColor: "var(--kf-border-strong)", color: "var(--kf-cyan)" }}
                >
                  <RefreshCw className={`w-3.5 h-3.5 ${registering ? "animate-spin" : ""}`} />
                  Register Browsers
                </button>
                <button
                  type="button"
                  onClick={() => api.openFile("https://github.com/technokeys-ai/KeyFlow/releases/latest")}
                  className="flex items-center justify-center gap-1.5 py-2 px-2.5 rounded-xl text-[11px] font-semibold border hover:bg-white/10 cursor-pointer"
                  style={{ borderColor: "rgba(168,85,247,0.45)", color: "var(--kf-purple)" }}
                >
                  <Globe className="w-3.5 h-3.5" />
                  Get Extension (GitHub)
                </button>
                <button
                  type="button"
                  onClick={() => api.openFile(browserInfo.chromiumExtensionDir)}
                  className="flex items-center justify-center gap-1.5 py-2 px-2.5 rounded-xl text-[11px] font-medium border hover:bg-white/10 cursor-pointer"
                  style={{ borderColor: "var(--kf-border)" }}
                >
                  <FolderOpen className="w-3.5 h-3.5" style={{ color: "var(--kf-amber)" }} />
                  Local Ext Folder
                </button>
              </div>
            </div>
          )}
        </div>

        <div
          className="flex items-center justify-end gap-2 pt-3 border-t"
          style={{ borderColor: "var(--kf-border)" }}
        >
          <button
            type="button"
            onClick={handleCancel}
            className="px-3.5 py-1.5 rounded-xl text-xs font-medium border hover:bg-white/5 cursor-pointer"
            style={{ borderColor: "var(--kf-border)" }}
          >
            {t.cancel}
          </button>
          <button
            type="button"
            onClick={handleSave}
            disabled={saving}
            className="px-4 py-1.5 rounded-xl text-xs font-semibold text-slate-950 cursor-pointer"
            style={{ background: "linear-gradient(135deg, #00E5FF 0%, #38BDF8 100%)" }}
          >
            {saving ? "..." : t.saveSettings}
          </button>
        </div>
      </div>
    </div>
  );
};
