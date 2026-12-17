// Small shared building blocks. Kept minimal on purpose (SPEC 7): text, rules and one accent.
import { useEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";

import { t, type MessageKey } from "../i18n";
import type { Health, StateGroup } from "../lib/api";

export function Button({
  variant = "outline",
  className = "",
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { variant?: "primary" | "outline" | "ghost" }) {
  const look = {
    primary: "bg-text text-bg hover:opacity-90",
    outline: "border border-border-strong bg-bg text-text hover:bg-hover",
    ghost: "text-text-secondary hover:bg-hover hover:text-text",
  }[variant];
  return (
    <button
      type="button"
      className={`inline-flex h-8 items-center gap-2 rounded-md px-3 text-[13px] font-medium disabled:opacity-50 ${look} ${className}`}
      {...props}
    />
  );
}

/** Initials in a gray circle; every avatar shares one background (SPEC 7.2). */
export function Avatar({ name, size = 20 }: { name: string | null; size?: number }) {
  if (!name) return <span style={{ width: size, height: size }} className="inline-block rounded-full border border-dashed border-border-strong" />;
  const initials = name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase())
    .join("");
  return (
    <span
      title={name}
      style={{ width: size, height: size, fontSize: size * 0.42 }}
      className="inline-flex shrink-0 items-center justify-center rounded-full bg-hover font-semibold text-text-secondary"
    >
      {initials}
    </span>
  );
}

/** 12 px status icon: dashed = Backlog, empty = Todo, half = In progress, filled = Done. */
export function StatusIcon({ group, label }: { group: StateGroup; label?: string }) {
  const common = { width: 12, height: 12, viewBox: "0 0 12 12", role: "img", "aria-label": label ?? group } as const;
  const color = group === "completed" ? "var(--accent)" : group === "started" ? "var(--warning)" : "var(--text-muted)";
  return (
    <svg {...common} className="shrink-0">
      {group === "backlog" && <circle cx="6" cy="6" r="5" fill="none" stroke={color} strokeWidth="1.2" strokeDasharray="2 1.6" />}
      {group === "unstarted" && <circle cx="6" cy="6" r="5" fill="none" stroke={color} strokeWidth="1.2" />}
      {group === "started" && (
        <>
          <circle cx="6" cy="6" r="5" fill="none" stroke={color} strokeWidth="1.2" />
          <path d="M6 2.5 A3.5 3.5 0 0 1 6 9.5 Z" fill={color} />
        </>
      )}
      {group === "completed" && (
        <>
          <circle cx="6" cy="6" r="5.5" fill={color} />
          <path d="M3.6 6.2 5.2 7.7 8.4 4.5" fill="none" stroke="var(--bg)" strokeWidth="1.3" />
        </>
      )}
      {group === "cancelled" && (
        <>
          <circle cx="6" cy="6" r="5" fill="none" stroke={color} strokeWidth="1.2" />
          <path d="M4 4 8 8M8 4 4 8" stroke={color} strokeWidth="1.2" />
        </>
      )}
    </svg>
  );
}

export function Diamond({ size = 10 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 10 10" aria-label={t("type.milestone")} role="img" className="shrink-0">
      <path d="M5 0 10 5 5 10 0 5Z" fill="var(--text)" />
    </svg>
  );
}

/** Text color for a due date: red when overdue, amber for late start or over estimate (SPEC 5). */
export function dueClass(health: Health): string {
  if (health === "overdue") return "text-danger";
  if (health === "late_start" || health === "over_estimate") return "text-warning";
  return "text-text-muted";
}

/** A segmented control (one choice of a few). */
export function Segmented<T extends string>({
  label,
  options,
  value,
  onChange,
}: {
  label: string;
  options: { value: T; label: string }[];
  value: T;
  onChange: (value: T) => void;
}) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex gap-0.5 rounded-lg bg-hover p-0.5">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          onClick={() => onChange(o.value)}
          className={`rounded-md px-3 py-1 text-[13px] font-medium ${value === o.value ? "bg-bg text-text shadow-sm" : "text-text-muted"}`}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** A modal dialog. Escape and the backdrop close it. */
export function Dialog({
  title,
  onClose,
  children,
  width = 480,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  width?: number;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="fixed inset-0 z-50 flex items-start justify-center bg-black/20 pt-[12vh]" onMouseDown={onClose}>
      <div
        role="dialog"
        aria-modal="true"
        aria-label={title}
        style={{ width }}
        className="max-h-[76vh] overflow-auto rounded-lg border border-border bg-bg p-6 shadow-xl"
        onMouseDown={(e) => e.stopPropagation()}
      >
        <h2 className="m-0 mb-4 text-base font-semibold">{title}</h2>
        {children}
      </div>
    </div>
  );
}

export const inputClass =
  "h-8 w-full rounded-md border border-border-strong bg-bg px-2 text-[13px] text-text outline-none focus:border-accent";

export function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="mb-3 block">
      <span className="mb-1 block text-xs text-text-muted">{label}</span>
      {children}
    </label>
  );
}

/**
 * Shows a value; click (or Enter) to edit in place. Enter or blur saves, Escape cancels.
 * `parse` turns the typed text into the value to save, or throws a message key for bad input.
 */
export function InlineEdit({
  label,
  value,
  display,
  onSave,
  type = "text",
  className = "",
  placeholder = "—",
}: {
  label: string;
  value: string;
  display?: ReactNode;
  onSave: (text: string) => void;
  type?: "text" | "number" | "date";
  className?: string;
  placeholder?: string;
}) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(value);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (editing) ref.current?.select();
  }, [editing]);
  if (!editing) {
    return (
      <button
        type="button"
        aria-label={label}
        onClick={() => {
          setDraft(value);
          setEditing(true);
        }}
        className={`min-w-0 truncate rounded px-1 text-left hover:bg-hover ${className}`}
      >
        {display ?? (value || <span className="text-text-muted">{placeholder}</span>)}
      </button>
    );
  }
  const commit = () => {
    setEditing(false);
    if (draft.trim() !== value) onSave(draft.trim());
  };
  return (
    <input
      ref={ref}
      aria-label={label}
      type={type}
      value={draft}
      step={type === "number" ? "any" : undefined}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setEditing(false);
      }}
      className={`${inputClass} h-7 ${className}`}
    />
  );
}

/** A select that saves on change; "" means none. */
export function InlineSelect({
  label,
  value,
  options,
  onSave,
  none,
  className = "",
}: {
  label: string;
  value: string | null;
  options: { value: string; label: string }[];
  onSave: (value: string | null) => void;
  none?: string;
  className?: string;
}) {
  return (
    <select
      aria-label={label}
      value={value ?? ""}
      onChange={(e) => onSave(e.target.value || null)}
      className={`h-7 min-w-0 cursor-pointer rounded border-0 bg-transparent px-1 text-[13px] text-text hover:bg-hover ${className}`}
    >
      {none !== undefined && <option value="">{none}</option>}
      {options.map((o) => (
        <option key={o.value} value={o.value}>
          {o.label}
        </option>
      ))}
    </select>
  );
}

export function Empty({ message }: { message: MessageKey }) {
  return <p className="py-8 text-sm text-text-muted">{t(message)}</p>;
}

export function Num({ value, unit = "" }: { value: number | null; unit?: string }) {
  if (value === null) return <span className="text-text-muted">—</span>;
  return (
    <span>
      {Number.isInteger(value) ? value : value.toFixed(1)}
      {unit}
    </span>
  );
}
