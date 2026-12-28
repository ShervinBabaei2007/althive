import type { AccountSummary } from "./types";

export function displayNameOf(account: AccountSummary): string {
  return account.alias.trim() || account.username || account.displayName || `#${account.userId}`;
}

export function initialsOf(account: AccountSummary): string {
  const source = displayNameOf(account).trim();
  if (!source) {
    return "?";
  }
  const parts = source.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0]?.[0] ?? ""}${parts[1]?.[0] ?? ""}`.toUpperCase();
  }
  return source.slice(0, 2).toUpperCase();
}

export function formatNumber(value: number, language: string): string {
  try {
    return new Intl.NumberFormat(language).format(value);
  } catch {
    return String(value);
  }
}

export function formatMemory(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    return "—";
  }
  const mebibytes = bytes / (1024 * 1024);
  if (mebibytes >= 1024) {
    return `${(mebibytes / 1024).toFixed(2)} GiB`;
  }
  return `${mebibytes.toFixed(1)} MiB`;
}

export function formatCpu(percent: number | null): string {
  if (percent === null || !Number.isFinite(percent)) {
    return "—";
  }
  return `${percent.toFixed(1)}%`;
}

export function formatDateTime(value: string | null | undefined, language: string): string {
  if (!value) {
    return "—";
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return "—";
  }
  try {
    return new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" }).format(date);
  } catch {
    return date.toISOString();
  }
}

/** Renders a past timestamp as "24 days ago" / "vor 24 Tagen", or "today". */
export function formatRelative(value: string | null | undefined, language: string): string | null {
  if (!value) {
    return null;
  }
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return null;
  }
  const diffMs = Date.now() - date.getTime();
  try {
    const relative = new Intl.RelativeTimeFormat(language, { numeric: "auto" });
    const diffDays = Math.floor(diffMs / 86_400_000);
    if (diffDays >= 1) {
      return relative.format(-diffDays, "day");
    }
    const diffHours = Math.floor(diffMs / 3_600_000);
    if (diffHours >= 1) {
      return relative.format(-diffHours, "hour");
    }
    return relative.format(0, "day");
  } catch {
    return formatDateTime(value, language);
  }
}

export function formatTime(date: Date, language: string): string {
  try {
    return new Intl.DateTimeFormat(language, { timeStyle: "medium" }).format(date);
  } catch {
    return date.toLocaleTimeString();
  }
}

export function formatDecimal(value: number, language: string, digits = 1): string {
  try {
    return new Intl.NumberFormat(language, {
      minimumFractionDigits: digits,
      maximumFractionDigits: digits,
    }).format(value);
  } catch {
    return value.toFixed(digits);
  }
}

export function shortId(value: string, length = 10): string {
  return value.length > length ? `${value.slice(0, length)}…` : value;
}
