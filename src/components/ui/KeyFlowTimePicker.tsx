import React, { useEffect, useRef, useState } from "react";
import { Calendar, Clock, X } from "lucide-react";

interface TimePickerProps {
  value: string; // "HH:MM" in 24-hour format
  onChange: (val: string) => void;
  className?: string;
}

function parse24h(val: string): { hour12: number; minute: number; period: "AM" | "PM" } {
  const [hStr, mStr] = (val || "02:00").split(":");
  const h24 = Math.min(23, Math.max(0, parseInt(hStr || "0", 10) || 0));
  const minute = Math.min(59, Math.max(0, parseInt(mStr || "0", 10) || 0));
  const period: "AM" | "PM" = h24 >= 12 ? "PM" : "AM";
  const hour12 = h24 % 12 === 0 ? 12 : h24 % 12;
  return { hour12, minute, period };
}

function to24h(hour12: number, minute: number, period: "AM" | "PM"): string {
  let h24 = hour12 % 12;
  if (period === "PM") h24 += 12;
  return `${String(h24).padStart(2, "0")}:${String(minute).padStart(2, "0")}`;
}

export const KeyFlowTimePicker: React.FC<TimePickerProps> = ({
  value,
  onChange,
  className = "",
}) => {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const { hour12, minute, period } = parse24h(value);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    if (open) document.addEventListener("mousedown", onDocClick);
    return () => document.removeEventListener("mousedown", onDocClick);
  }, [open]);

  const hours = Array.from({ length: 12 }, (_, i) => i + 1);
  const minutes = Array.from({ length: 60 }, (_, i) => i);

  return (
    <div ref={ref} className={`relative ${className}`}>
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="kf-input w-full flex items-center justify-between gap-2 rounded-xl px-3 py-2 text-xs font-mono cursor-pointer"
        style={{
          borderColor: open ? "var(--kf-cyan)" : undefined,
        }}
      >
        <span className="font-semibold tracking-wide">
          {String(hour12).padStart(2, "0")}:{String(minute).padStart(2, "0")}{" "}
          <span style={{ color: "var(--kf-cyan)" }}>{period}</span>
        </span>
        <Clock className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--kf-cyan)" }} />
      </button>

      {open && (
        <div
          className="absolute z-50 mt-1.5 w-56 rounded-xl p-2 shadow-2xl border"
          style={{
            background: "var(--kf-dropdown-bg)",
            borderColor: "var(--kf-border-strong)",
          }}
        >
          <div className="grid grid-cols-3 gap-1.5 text-center text-[10px] font-semibold uppercase tracking-wider mb-1.5">
            <span style={{ color: "var(--kf-text-muted)" }}>Hr</span>
            <span style={{ color: "var(--kf-text-muted)" }}>Min</span>
            <span style={{ color: "var(--kf-text-muted)" }}>AM/PM</span>
          </div>

          <div className="grid grid-cols-3 gap-1.5">
            {/* Hours column */}
            <div className="max-h-44 overflow-y-auto space-y-0.5 pe-0.5">
              {hours.map((h) => {
                const active = h === hour12;
                return (
                  <button
                    key={h}
                    type="button"
                    onClick={() => onChange(to24h(h, minute, period))}
                    className="w-full py-1.5 rounded-lg text-xs font-mono font-semibold transition-colors cursor-pointer"
                    style={{
                      background: active ? "rgba(0, 229, 255, 0.18)" : "transparent",
                      color: active ? "var(--kf-cyan)" : "var(--kf-text)",
                      border: active ? "1px solid rgba(0, 229, 255, 0.45)" : "1px solid transparent",
                    }}
                  >
                    {String(h).padStart(2, "0")}
                  </button>
                );
              })}
            </div>

            {/* Minutes column */}
            <div className="max-h-44 overflow-y-auto space-y-0.5 pe-0.5">
              {minutes.map((m) => {
                const active = m === minute;
                return (
                  <button
                    key={m}
                    type="button"
                    onClick={() => onChange(to24h(hour12, m, period))}
                    className="w-full py-1.5 rounded-lg text-xs font-mono font-semibold transition-colors cursor-pointer"
                    style={{
                      background: active ? "rgba(0, 229, 255, 0.18)" : "transparent",
                      color: active ? "var(--kf-cyan)" : "var(--kf-text)",
                      border: active ? "1px solid rgba(0, 229, 255, 0.45)" : "1px solid transparent",
                    }}
                  >
                    {String(m).padStart(2, "0")}
                  </button>
                );
              })}
            </div>

            {/* AM/PM column */}
            <div className="space-y-1">
              {(["AM", "PM"] as const).map((p) => {
                const active = p === period;
                return (
                  <button
                    key={p}
                    type="button"
                    onClick={() => onChange(to24h(hour12, minute, p))}
                    className="w-full py-2 rounded-lg text-xs font-mono font-bold transition-colors cursor-pointer"
                    style={{
                      background: active ? "rgba(168, 85, 247, 0.2)" : "transparent",
                      color: active ? "var(--kf-purple)" : "var(--kf-text)",
                      border: active ? "1px solid rgba(168, 85, 247, 0.5)" : "1px solid transparent",
                    }}
                  >
                    {p}
                  </button>
                );
              })}
              <button
                type="button"
                onClick={() => setOpen(false)}
                className="w-full mt-2 py-1.5 rounded-lg text-[11px] font-semibold text-slate-950 cursor-pointer"
                style={{
                  background: "linear-gradient(135deg, #00E5FF 0%, #38BDF8 100%)",
                }}
              >
                OK
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};

interface DateTimePickerProps {
  value: string; // "YYYY-MM-DDTHH:MM" or ""
  onChange: (val: string) => void;
  placeholder?: string;
}

export const KeyFlowDateTimePicker: React.FC<DateTimePickerProps> = ({
  value,
  onChange,
  placeholder = "Schedule date & time...",
}) => {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    if (open) document.addEventListener("mousedown", onDocClick);
    return () => document.removeEventListener("mousedown", onDocClick);
  }, [open]);

  const now = new Date();
  const defaultDate = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(
    now.getDate()
  ).padStart(2, "0")}`;
  const [datePart, timePart] = value ? value.split("T") : [defaultDate, "02:00"];
  const safeDate = datePart || defaultDate;
  const safeTime = (timePart || "02:00").slice(0, 5);
  const { hour12, minute, period } = parse24h(safeTime);

  const applyPreset = (offsetMinutes: number) => {
    const d = new Date(Date.now() + offsetMinutes * 60_000);
    const str = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(
      d.getDate()
    ).padStart(2, "0")}T${String(d.getHours()).padStart(2, "0")}:${String(
      d.getMinutes()
    ).padStart(2, "0")}`;
    onChange(str);
  };

  return (
    <div ref={ref} className="relative">
      <div className="kf-input w-full flex items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-xs font-mono">
        <button
          type="button"
          onClick={() => setOpen((v) => !v)}
          className="flex-1 flex items-center gap-2 text-start truncate cursor-pointer"
        >
          <Calendar className="w-3.5 h-3.5 shrink-0" style={{ color: "var(--kf-cyan)" }} />
          {value ? (
            <span className="truncate font-medium">
              {safeDate} • {String(hour12).padStart(2, "0")}:{String(minute).padStart(2, "0")} {period}
            </span>
          ) : (
            <span className="truncate" style={{ color: "var(--kf-text-muted)" }}>
              {placeholder}
            </span>
          )}
        </button>
        {value && (
          <button
            type="button"
            onClick={() => onChange("")}
            className="p-0.5 rounded hover:bg-white/10 cursor-pointer"
            title="Clear"
          >
            <X className="w-3 h-3" style={{ color: "var(--kf-text-muted)" }} />
          </button>
        )}
      </div>

      {open && (
        <div
          className="absolute z-50 mt-1.5 right-0 w-64 rounded-xl p-3 shadow-2xl border space-y-2.5"
          style={{
            background: "var(--kf-dropdown-bg)",
            borderColor: "var(--kf-border-strong)",
          }}
        >
          <div className="flex flex-wrap gap-1.5">
            {[
              { label: "+30m", mins: 30 },
              { label: "+1h", mins: 60 },
              { label: "+3h", mins: 180 },
              { label: "Tonight 2AM", mins: -1 },
            ].map((p) => (
              <button
                key={p.label}
                type="button"
                onClick={() => {
                  if (p.mins === -1) {
                    const tmr = new Date();
                    tmr.setDate(tmr.getDate() + 1);
                    onChange(
                      `${tmr.getFullYear()}-${String(tmr.getMonth() + 1).padStart(2, "0")}-${String(
                        tmr.getDate()
                      ).padStart(2, "0")}T02:00`
                    );
                  } else {
                    applyPreset(p.mins);
                  }
                }}
                className="px-2 py-1 rounded-lg text-[10px] font-semibold border cursor-pointer hover:bg-white/10"
                style={{ borderColor: "var(--kf-border)", color: "var(--kf-cyan)" }}
              >
                {p.label}
              </button>
            ))}
          </div>

          <div className="space-y-1.5">
            <label className="block text-[10px] font-medium" style={{ color: "var(--kf-text-muted)" }}>
              Date (YYYY-MM-DD)
            </label>
            <input
              type="text"
              value={safeDate}
              onChange={(e) => onChange(`${e.target.value}T${safeTime}`)}
              placeholder="2026-12-17"
              className="kf-input w-full rounded-lg px-2.5 py-1.5 text-xs font-mono outline-none"
            />
          </div>

          <div className="space-y-1.5">
            <label className="block text-[10px] font-medium" style={{ color: "var(--kf-text-muted)" }}>
              Time
            </label>
            <KeyFlowTimePicker
              value={safeTime}
              onChange={(tStr) => onChange(`${safeDate}T${tStr}`)}
            />
          </div>

          <button
            type="button"
            onClick={() => setOpen(false)}
            className="w-full py-1.5 rounded-lg text-xs font-semibold text-slate-950 cursor-pointer"
            style={{ background: "linear-gradient(135deg, #00E5FF 0%, #38BDF8 100%)" }}
          >
            Done
          </button>
        </div>
      )}
    </div>
  );
};
