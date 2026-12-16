import React, { useEffect, useRef, useState } from "react";
import { Check, ChevronDown } from "lucide-react";

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
  sublabel?: string;
}

interface Props<T extends string> {
  value: T;
  options: SelectOption<T>[];
  onChange: (val: T) => void;
  className?: string;
}

export function KeyFlowSelect<T extends string>({
  value,
  options,
  onChange,
  className = "",
}: Props<T>) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  const selected = options.find((o) => o.value === value) || options[0];

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    if (open) document.addEventListener("mousedown", onDocClick);
    return () => document.removeEventListener("mousedown", onDocClick);
  }, [open]);

  return (
    <div ref={ref} className={`relative ${className}`}>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="kf-input w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-xs font-medium cursor-pointer"
      >
        <span className="truncate">{selected?.label}</span>
        <ChevronDown
          className={`w-3.5 h-3.5 shrink-0 transition-transform duration-150 ${
            open ? "rotate-180" : ""
          }`}
          style={{ color: "var(--kf-cyan)" }}
        />
      </button>

      {open && (
        <div
          className="absolute z-50 mt-1.5 w-full rounded-xl p-1 shadow-2xl max-h-60 overflow-y-auto border"
          style={{
            background: "var(--kf-dropdown-bg)",
            borderColor: "var(--kf-border-strong)",
          }}
        >
          {options.map((opt) => {
            const isSel = opt.value === value;
            return (
              <button
                key={opt.value}
                type="button"
                onClick={() => {
                  onChange(opt.value);
                  setOpen(false);
                }}
                className="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-lg text-xs text-start transition-colors cursor-pointer"
                style={{
                  background: isSel ? "rgba(0, 229, 255, 0.15)" : "transparent",
                  color: isSel ? "var(--kf-cyan)" : "var(--kf-text)",
                }}
              >
                <span className="truncate flex items-center gap-2">
                  <span className="font-medium">{opt.label}</span>
                  {opt.sublabel && (
                    <span className="text-[10px]" style={{ color: "var(--kf-text-muted)" }}>
                      {opt.sublabel}
                    </span>
                  )}
                </span>
                {isSel && <Check className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--kf-cyan)" }} />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
