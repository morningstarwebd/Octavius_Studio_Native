"use client";
import React from "react";

type IconProps = { className?: string; size?: number };

const base = (size?: number, cls?: string) =>
  ({ width: size, height: size, className: cls } as any);

// ── Shared solid geometric language: 24 viewBox, rounded, consistent weight ──

export function AgentXMarkIcon({ className, size = 24 }: IconProps) {
  // Premium X mark — non-star geometric identity
  // X formed by two thick rounded bars, no sparkle
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="2.5" y="2.5" width="19" height="19" rx="6" fill="currentColor" opacity={0.14} />
      <rect x="6.5" y="6.5" width="11" height="11" rx="3.2" fill="currentColor" />
      <path d="M9.2 9.2 L14.8 14.8 M14.8 9.2 L9.2 14.8" stroke="#0D0D11" strokeWidth={1.7} strokeLinecap="round" />
    </svg>
  );
}

export function SettingsGearIcon({ className, size = 20 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path
        fill="currentColor"
        d="M12 8.5A3.5 3.5 0 1 0 12 15.5A3.5 3.5 0 0 0 12 8.5ZM9.2 12a2.8 2.8 0 1 1 5.6 0a2.8 2.8 0 0 1-5.6 0Z"
      />
      <path
        fill="currentColor"
        fillRule="evenodd"
        clipRule="evenodd"
        d="M12 6.2c.38 0 .72.22.88.56l.36.78c.38.1.74.25 1.07.45l.78-.36c.35-.16.76-.08 1.02.2l.75.75c.28.28.36.69.2 1.02l-.36.78c.2.33.35.69.45 1.07l.78.36c.34.16.56.5.56.88v1.06c0 .38-.22.72-.56.88l-.78.36a4.9 4.9 0 0 1-.45 1.07l.36.78c.16.35.08.76-.2 1.02l-.75.75a.93.93 0 0 1-1.02.2l-.78-.36a4.9 4.9 0 0 1-1.07.45l-.36.78a.93.93 0 0 1-.88.56h-1.06a.93.93 0 0 1-.88-.56l-.36-.78a4.9 4.9 0 0 1-1.07-.45l-.78.36a.93.93 0 0 1-1.02-.2l-.75-.75a.93.93 0 0 1-.2-1.02l.36-.78A4.9 4.9 0 0 1 6.6 13.7l-.78-.36A.93.93 0 0 1 5.26 12.5V11.44c0-.38.22-.72.56-.88l.78-.36c.1-.38.25-.74.45-1.07l-.36-.78a.93.93 0 0 1 .2-1.02l.75-.75c.28-.28.69-.36 1.02-.2l.78.36c.33-.2.69-.35 1.07-.45l.36-.78c.16-.34.5-.56.88-.56H12ZM11.5 7.6h1v1.05c.52.15 1 .38 1.45.68l.75-.35.71.71-.35.75c.3.45.53.93.68 1.45H15.8v1h-1.05c-.15.52-.38 1-.68 1.45l.35.75-.71.71-.75-.35a4.2 4.2 0 0 1-1.45.68V16.4h-1v-1.05a4.2 4.2 0 0 1-1.45-.68l-.75.35-.71-.71.35-.75a4.2 4.2 0 0 1-.68-1.45H8.2v-1h1.05c.15-.52.38-1 .68-1.45l-.35-.75.71-.71.75.35c.45-.3.93-.53 1.45-.68V7.6Z"
      />
    </svg>
  );
}

export function ProviderPlugIcon({ className, size = 28 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3" y="9.5" width="18" height="8.2" rx="2.6" fill="currentColor" />
      <rect x="6" y="5.2" width="3.2" height="5.4" rx="1.1" fill="currentColor" />
      <rect x="14.8" y="5.2" width="3.2" height="5.4" rx="1.1" fill="currentColor" />
      <rect x="9.6" y="12.2" width="4.8" height="2.2" rx="1" fill="#0D0D11" opacity={0.9} />
      <rect x="5.2" y="16.5" width="13.6" height="2" rx="1" fill="currentColor" opacity={0.85} />
    </svg>
  );
}

export function CloseXIcon({ className, size = 16 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M7 7L17 17M17 7L7 17" stroke="currentColor" strokeWidth={1.9} strokeLinecap="round" />
    </svg>
  );
}

export function CheckIcon({ className, size = 14 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M6 12.5L10.2 16.7L18 8.3" stroke="currentColor" strokeWidth={2.1} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function LightningIcon({ className, size = 20 }: IconProps) {
  // Solid bolt for Suggested Actions header — not a star
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M13.2 2.2L4.8 13.4H11.1L10.2 21.8L19.2 10.6H12.6L13.2 2.2Z" fill="currentColor" stroke="currentColor" strokeWidth={1} strokeLinejoin="round" />
    </svg>
  );
}

export function ScissorsIcon({ className, size = 26 }: IconProps) {
  // Geometric scissors — waveform cut concept simplified to solid scissors
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <circle cx="7.2" cy="7.2" r="3.1" fill="none" stroke="currentColor" strokeWidth={1.7} />
      <circle cx="7.2" cy="16.8" r="3.1" fill="none" stroke="currentColor" strokeWidth={1.7} />
      <circle cx="7.2" cy="7.2" r="1" fill="currentColor" />
      <circle cx="7.2" cy="16.8" r="1" fill="currentColor" />
      <path d="M10.2 8.6L16.8 14.2M10.2 15.4L16.8 9.8" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" />
      <path d="M17.2 7.5H20.2V9.2H17.2ZM17.2 14.8H20.2V16.5H17.2Z" fill="currentColor" opacity={0.0} />
      <rect x="16.2" y="11.1" width="4.2" height="1.8" rx="0.9" fill="currentColor" opacity={0.95} />
    </svg>
  );
}

export function CaptionIcon({ className, size = 26 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3" y="5.5" width="18" height="13" rx="2.8" fill="none" stroke="currentColor" strokeWidth={1.7} />
      <rect x="5.2" y="8" width="13.6" height="2.2" rx="1" fill="currentColor" />
      <rect x="5.2" y="11.8" width="9.2" height="2.2" rx="1" fill="currentColor" opacity={0.7} />
      <rect x="5.2" y="15.3" width="6.2" height="1.4" rx="0.7" fill="currentColor" opacity={0.45} />
      <circle cx="17.2" cy="13.1" r="1" fill="currentColor" opacity={0.0} />
    </svg>
  );
}

export function WaveformIcon({ className, size = 26 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3.5" y="10.2" width="2.2" height="3.6" rx="1.1" fill="currentColor" opacity={0.55} />
      <rect x="7" y="7.2" width="2.2" height="9.6" rx="1.1" fill="currentColor" opacity={0.75} />
      <rect x="10.9" y="4.2" width="2.2" height="15.6" rx="1.1" fill="currentColor" />
      <rect x="14.8" y="7.2" width="2.2" height="9.6" rx="1.1" fill="currentColor" opacity={0.75} />
      <rect x="18.3" y="10.2" width="2.2" height="3.6" rx="1.1" fill="currentColor" opacity={0.55} />
    </svg>
  );
}

export function OrganizeMediaIcon({ className, size = 26 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3" y="4.5" width="9.5" height="9.5" rx="2.2" fill="none" stroke="currentColor" strokeWidth={1.6} />
      <rect x="5" y="6.6" width="5.5" height="3.2" rx="0.8" fill="currentColor" opacity={0.9} />
      <rect x="5" y="10.8" width="3.2" height="1.4" rx="0.7" fill="currentColor" opacity={0.5} />
      <circle cx="15.8" cy="7.2" r="2.1" fill="currentColor" />
      <circle cx="19.2" cy="12.2" r="2.1" fill="currentColor" opacity={0.7} />
      <circle cx="15.8" cy="17.2" r="2.1" fill="currentColor" opacity={0.5} />
      <path d="M15.8 9.3V10.1M15.8 14.3V15.1M17.6 8.7L16.9 9.2M18.1 12.2H17.1M17.6 15.7L16.9 15.2" stroke="#0D0D11" strokeWidth={0.9} strokeLinecap="round" opacity={0.9} />
      <path d="M13.7 7.2H13 M17.9 12.2H17 M13.7 17.2H13" stroke="currentColor" strokeWidth={1.2} strokeLinecap="round" opacity={0.35} />
    </svg>
  );
}

export function FilmstripIcon({ className, size = 26 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="2.8" y="5" width="18.4" height="14" rx="2.6" fill="none" stroke="currentColor" strokeWidth={1.6} />
      <rect x="2.8" y="5" width="4.2" height="14" rx="1.2" fill="currentColor" opacity={0.12} />
      <rect x="16.9" y="5" width="4.3" height="14" rx="1.2" fill="currentColor" opacity={0.12} />
      <rect x="4.1" y="7.2" width="1.6" height="2.4" rx="0.5" fill="currentColor" />
      <rect x="4.1" y="11" width="1.6" height="2.4" rx="0.5" fill="currentColor" />
      <rect x="4.1" y="14.8" width="1.6" height="2.4" rx="0.5" fill="currentColor" />
      <rect x="18.3" y="7.2" width="1.6" height="2.4" rx="0.5" fill="currentColor" />
      <rect x="18.3" y="11" width="1.6" height="2.4" rx="0.5" fill="currentColor" />
      <rect x="18.3" y="14.8" width="1.6" height="2.4" rx="0.5" fill="currentColor" />
      <rect x="8.4" y="8.6" width="7.2" height="1.8" rx="0.9" fill="currentColor" />
      <rect x="8.4" y="11.6" width="5.2" height="1.8" rx="0.9" fill="currentColor" opacity={0.6} />
      <rect x="8.4" y="14.2" width="3.4" height="1.2" rx="0.6" fill="currentColor" opacity={0.35} />
    </svg>
  );
}

export function ChevronRightIcon({ className, size = 20 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M9 6L15 12L9 18" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function ContextRadarIcon({ className, size = 20 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <circle cx="12" cy="12" r="7.2" fill="none" stroke="currentColor" strokeWidth={1.6} />
      <circle cx="12" cy="12" r="3.6" fill="none" stroke="currentColor" strokeWidth={1.4} opacity={0.7} />
      <circle cx="12" cy="12" r="1.4" fill="currentColor" />
      <path d="M12 4.8V7M12 17V19.2M4.8 12H7M17 12H19.2" stroke="currentColor" strokeWidth={1.2} strokeLinecap="round" opacity={0.45} />
    </svg>
  );
}

export function FilmEmptyIcon({ className, size = 40 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3" y="6" width="18" height="12" rx="2.4" fill="none" stroke="currentColor" strokeWidth={1.5} />
      <rect x="3" y="6" width="4" height="12" rx="1" fill="currentColor" opacity={0.1} />
      <rect x="17" y="6" width="4" height="12" rx="1" fill="currentColor" opacity={0.1} />
      <rect x="4.2" y="8" width="1.6" height="2" rx="0.4" fill="currentColor" opacity={0.8} />
      <rect x="4.2" y="11.2" width="1.6" height="2" rx="0.4" fill="currentColor" opacity={0.8} />
      <rect x="4.2" y="14.4" width="1.6" height="2" rx="0.4" fill="currentColor" opacity={0.8} />
      <rect x="18.2" y="8" width="1.6" height="2" rx="0.4" fill="currentColor" opacity={0.8} />
      <rect x="18.2" y="11.2" width="1.6" height="2" rx="0.4" fill="currentColor" opacity={0.8} />
      <rect x="18.2" y="14.4" width="1.6" height="2" rx="0.4" fill="currentColor" opacity={0.8} />
      <circle cx="12" cy="12" r="2.2" fill="none" stroke="currentColor" strokeWidth={1.4} opacity={0.9} />
      <path d="M11.1 10.6L13.4 12L11.1 13.4V10.6Z" fill="currentColor" />
    </svg>
  );
}

export function PlusIcon({ className, size = 22 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M12 6V18M6 12H18" stroke="currentColor" strokeWidth={1.9} strokeLinecap="round" />
    </svg>
  );
}

export function ImageIcon({ className, size = 22 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3.5" y="4.5" width="17" height="15" rx="2.4" fill="none" stroke="currentColor" strokeWidth={1.6} />
      <circle cx="8.2" cy="9.2" r="1.8" fill="currentColor" />
      <path d="M3.5 15.2L8.8 10.8L13.2 14.2L16 11.6L20.5 16.2V17.5C20.5 18.6 19.6 19.5 18.5 19.5H5.5C4.4 19.5 3.5 18.6 3.5 17.5V15.2Z" fill="currentColor" opacity={0.95} />
    </svg>
  );
}

export function VideoIcon({ className, size = 22 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <rect x="3" y="6" width="13.5" height="12" rx="2.2" fill="none" stroke="currentColor" strokeWidth={1.6} />
      <rect x="3" y="6" width="3.8" height="12" rx="1" fill="currentColor" opacity={0.1} />
      <rect x="4.2" y="7.8" width="1.4" height="1.8" rx="0.4" fill="currentColor" />
      <rect x="4.2" y="10.8" width="1.4" height="1.8" rx="0.4" fill="currentColor" />
      <rect x="4.2" y="13.8" width="1.4" height="1.8" rx="0.4" fill="currentColor" />
      <path d="M16.8 9.2L21.2 7V17L16.8 14.8V9.2Z" fill="currentColor" stroke="currentColor" strokeWidth={1.2} strokeLinejoin="round" />
    </svg>
  );
}

export function ChevronDownIcon({ className, size = 16 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M6 9L12 15L18 9" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function SendArrowIcon({ className, size = 22 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M5.2 12H18.2M12.8 6.6L18.2 12L12.8 17.4" stroke="currentColor" strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function SmallSparkIcon({ className, size = 14 }: IconProps) {
  return (
    <svg viewBox="0 0 24 24" fill="none" {...base(size, className)} aria-hidden>
      <path d="M12 2.5L13.9 9.1L20.5 11L13.9 12.9L12 19.5L10.1 12.9L3.5 11L10.1 9.1L12 2.5Z" fill="currentColor" opacity={0.95} />
      <circle cx="18.5" cy="5.5" r="1.2" fill="currentColor" opacity={0.7} />
      <circle cx="5.5" cy="17.5" r="0.9" fill="currentColor" opacity={0.5} />
    </svg>
  );
}
