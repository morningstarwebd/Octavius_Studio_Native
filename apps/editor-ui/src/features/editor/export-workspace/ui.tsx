/**
 * export-workspace/ui.tsx — compact studio controls.
 *
 * Plain elements with the repo's dark tokens: 4px radii, 1px dividers, no
 * decorative cards or gradients. A disabled option always carries a `title`
 * with the capability reason so the user knows why it cannot be chosen.
 */

"use client";

import { useState, type ReactNode } from "react";
import { ChevronRight } from "lucide-react";

const CONTROL =
  "h-8 w-full rounded-[4px] border border-[#303039] bg-[#22222A] px-2.5 text-[12px] text-[#E6E8ED] outline-none transition-colors hover:border-[#4A4A55] focus:border-[#8B78D6] disabled:cursor-not-allowed disabled:opacity-40 appearance-none";

export function Section({ title, children, right }: { title: string; children: ReactNode; right?: ReactNode }) {
  return (
    <section className="border-b border-[#26262E] px-5 py-4">
      <div className="mb-3 flex h-4 items-center justify-between">
        <h3 className="text-[13px] font-semibold tracking-[0.01em] text-[#EEEef4]">{title}</h3>
        {right}
      </div>
      <div className="flex flex-col gap-2.5">{children}</div>
    </section>
  );
}

export function Field({
  label,
  children,
  hint,
  reason,
}: {
  label: string;
  children: ReactNode;
  hint?: string;
  reason?: string;
}) {
  return (
    <div className="grid grid-cols-[128px_minmax(0,1fr)] items-center gap-3">
      <div className="min-w-0">
        <div className="truncate text-[12px] text-[#A1A6B0]" title={reason ?? hint ?? label}>
          {label}
        </div>
        {hint ? <div className="truncate text-[10px] text-[#77757F]">{hint}</div> : null}
      </div>
      <div className="min-w-0" title={reason}>
        {children}
      </div>
    </div>
  );
}

export interface Option {
  value: string;
  label: string;
  disabled?: boolean;
  reason?: string;
}

export function Select({
  value,
  options,
  onChange,
  disabled = false,
  reason,
  ariaLabel,
}: {
  value: string;
  options: readonly Option[];
  onChange: (value: string) => void;
  disabled?: boolean;
  reason?: string;
  ariaLabel?: string;
}) {
  return (
    <select
      aria-label={ariaLabel}
      className={CONTROL}
      value={options.some((o) => o.value === value) ? value : ""}
      disabled={disabled || options.length === 0}
      title={reason ?? (disabled ? "No options available for this shell." : undefined)}
      onChange={(event) => onChange(event.target.value)}
    >
      {!options.some((o) => o.value === value) ? <option value="">{value || "—"}</option> : null}
      {options.map((option) => (
        <option
          key={option.value}
          value={option.value}
          disabled={option.disabled}
          title={option.reason}
        >
          {option.label}
        </option>
      ))}
    </select>
  );
}

export function NumberInput({
  value,
  onChange,
  min = 0,
  max = Number.MAX_SAFE_INTEGER,
  step = 1,
  disabled = false,
  reason,
  suffix,
  ariaLabel,
}: {
  value: number;
  onChange: (value: number) => void;
  min?: number;
  max?: number;
  step?: number;
  disabled?: boolean;
  reason?: string;
  suffix?: string;
  ariaLabel?: string;
}) {
  return (
    <div className="flex items-center gap-1.5">
      <input
        aria-label={ariaLabel}
        className={CONTROL}
        type="number"
        inputMode="numeric"
        min={min}
        max={max}
        step={step}
        disabled={disabled}
        title={reason}
        value={Number.isFinite(value) ? value : ""}
        onChange={(event) => {
          const next = Number(event.target.value);
          if (Number.isFinite(next)) onChange(Math.min(max, Math.max(min, next)));
        }}
      />
      {suffix ? <span className="w-8 shrink-0 text-[11px] text-[#A1A6B0]">{suffix}</span> : null}
    </div>
  );
}

export function TextInput({
  value,
  onChange,
  placeholder,
  ariaLabel,
}: {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  ariaLabel?: string;
}) {
  return (
    <input
      aria-label={ariaLabel}
      className={CONTROL}
      type="text"
      value={value}
      placeholder={placeholder}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}

export function Segmented<T extends string>({
  value,
  options,
  onChange,
}: {
  value: T;
  options: readonly { value: T; label: string; reason?: string }[];
  onChange: (value: T) => void;
}) {
  return (
    <div className="flex h-8 w-full gap-1 rounded-[4px] border border-[#303039] bg-[#1C1F24] p-0.5">
      {options.map((option) => {
        const active = option.value === value;
        return (
          <button
            key={option.value}
            type="button"
            title={option.reason}
            disabled={Boolean(option.reason)}
            aria-pressed={active}
            className={`flex-1 rounded-[3px] text-[11px] transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
              active ? "bg-[#383846] text-[#F4F3F8]" : "text-[#A1A6B0] hover:bg-[#282832]"
            }`}
            onClick={() => onChange(option.value)}
          >
            {option.label}
          </button>
        );
      })}
    </div>
  );
}

export function Toggle({
  checked,
  onChange,
  label,
  reason,
}: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label?: string;
  reason?: string;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      title={reason}
      disabled={Boolean(reason)}
      className={`relative h-[18px] w-8 shrink-0 rounded-full transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
        checked ? "bg-[#8B78D6]" : "bg-[#3A3A45]"
      }`}
      onClick={() => onChange(!checked)}
    >
      <span
        className={`absolute top-[2px] h-[14px] w-[14px] rounded-full bg-[#101114] transition-[left] ${
          checked ? "left-[16px]" : "left-[2px]"
        }`}
      />
    </button>
  );
}

export function Range({
  value,
  min,
  max,
  step = 1,
  onChange,
  disabled = false,
  reason,
  ariaLabel,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (value: number) => void;
  disabled?: boolean;
  reason?: string;
  ariaLabel?: string;
}) {
  return (
    <input
      aria-label={ariaLabel}
      className="h-1 w-full cursor-pointer accent-[#8B78D6] disabled:cursor-not-allowed disabled:opacity-40"
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      disabled={disabled}
      title={reason}
      onChange={(event) => onChange(Number(event.target.value))}
    />
  );
}

export function Expandable({
  title,
  children,
  subtitle,
}: {
  title: string;
  children: ReactNode;
  subtitle?: string;
}) {
  const [open, setOpen] = useState(false);
  return (
    <div className="border-b border-[#26262E] last:border-b-0">
      <button
        type="button"
        aria-expanded={open}
        className="flex h-11 w-full items-center justify-between px-5 text-left text-[12px] text-[#DAD9E1] hover:bg-[#1A1A20]"
        onClick={() => setOpen(!open)}
      >
        <span>
          {title}
          {subtitle ? <span className="ml-2 text-[10px] text-[#77757F]">{subtitle}</span> : null}
        </span>
        <ChevronRight
          className={`h-3.5 w-3.5 text-[#A1A6B0] transition-transform ${open ? "rotate-90" : ""}`}
        />
      </button>
      {open ? <div className="flex flex-col gap-2.5 px-5 pb-4">{children}</div> : null}
    </div>
  );
}

export function UnsupportedRow({ label, reason }: { label: string; reason: string }) {
  return (
    <div className="grid grid-cols-[128px_minmax(0,1fr)] items-center gap-3">
      <span className="truncate text-[12px] text-[#77757F]">{label}</span>
      <div
        title={reason}
        className="h-8 cursor-not-allowed rounded-[4px] border border-[#303039] bg-[#18181E] px-2.5 text-[11px] leading-8 text-[#77757F]"
      >
        Unsupported · hover for reason
      </div>
    </div>
  );
}
