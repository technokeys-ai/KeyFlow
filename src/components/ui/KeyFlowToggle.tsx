import React from "react";

interface Props {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
}

export const KeyFlowToggle: React.FC<Props> = ({ checked, onChange, label }) => (
  <button
    type="button"
    role="switch"
    aria-checked={checked}
    onClick={() => onChange(!checked)}
    className="w-full flex items-center justify-between gap-3 p-2.5 rounded-xl border transition-all cursor-pointer text-start"
    style={{
      background: "var(--kf-input-bg)",
      borderColor: checked ? "var(--kf-border-strong)" : "var(--kf-border)",
    }}
  >
    {label && <span className="text-xs font-medium">{label}</span>}
    <span
      className="relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors duration-200"
      style={{
        background: checked
          ? "linear-gradient(135deg, #00E5FF 0%, #A855F7 100%)"
          : "rgba(148, 163, 184, 0.3)",
      }}
    >
      <span
        className={`inline-block h-3.5 w-3.5 rounded-full bg-white shadow transition-transform duration-200 ${
          checked ? "translate-x-4.5 rtl:-translate-x-4.5" : "translate-x-1 rtl:-translate-x-1"
        }`}
      />
    </span>
  </button>
);
