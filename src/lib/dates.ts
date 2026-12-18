// Dates are stored as ISO `yyyy-mm-dd` strings with no time (SPEC section 3).
// Parse them as calendar dates in UTC so no time zone can shift the day.

function parseIsoDate(iso: string): Date {
  const [y, m, d] = iso.split("-").map(Number);
  return new Date(Date.UTC(y ?? 1970, (m ?? 1) - 1, d ?? 1));
}

const fmt = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });

/** "Dec 1, 2026 – Jan 8, 2027" */
export function formatDateRange(start: string, end: string): string {
  return `${fmt.format(parseIsoDate(start))} – ${fmt.format(parseIsoDate(end))}`;
}

const short = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", timeZone: "UTC" });
const long = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", year: "numeric", timeZone: "UTC" });
const weekday = new Intl.DateTimeFormat("en-US", { weekday: "narrow", timeZone: "UTC" });
const monthYear = new Intl.DateTimeFormat("en-US", { month: "short", year: "numeric", timeZone: "UTC" });

/** "Dec 16" */
export function formatDate(iso: string | null): string {
  return iso ? short.format(parseIsoDate(iso)) : "";
}

/** "Dec 16, 2026" */
export function formatLongDate(iso: string | null): string {
  return iso ? long.format(parseIsoDate(iso)) : "";
}

const weekdayName = new Intl.DateTimeFormat("en-US", { weekday: "short", timeZone: "UTC" });

/** "Mon", "Tue"… */
export function weekdayShort(iso: string): string {
  return weekdayName.format(parseIsoDate(iso));
}

const stamp = new Intl.DateTimeFormat("en-US", { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit", hour12: false });

/** "Dec 16, 10:42" from a stored RFC 3339 timestamp, in the machine's time zone. */
export function formatTimestamp(at: string | null): string {
  if (!at) return "";
  const d = new Date(at);
  return Number.isNaN(d.getTime()) ? at : stamp.format(d);
}


/** "M", "T"… */
export function weekdayLetter(iso: string): string {
  return weekday.format(parseIsoDate(iso));
}

/** "Dec 2026" */
export function formatMonth(iso: string): string {
  return monthYear.format(parseIsoDate(iso));
}

export function toIso(date: Date): string {
  return date.toISOString().slice(0, 10);
}

export function addDays(iso: string, days: number): string {
  const d = parseIsoDate(iso);
  d.setUTCDate(d.getUTCDate() + days);
  return toIso(d);
}

export function daysBetween(from: string, to: string): number {
  return Math.round((parseIsoDate(to).getTime() - parseIsoDate(from).getTime()) / 86_400_000);
}

/** The Monday on or before `iso`. */
export function mondayOf(iso: string): string {
  const day = parseIsoDate(iso).getUTCDay();
  return addDays(iso, -((day + 6) % 7));
}

export function isWeekend(iso: string): boolean {
  const day = parseIsoDate(iso).getUTCDay();
  return day === 0 || day === 6;
}

export function dayOfMonth(iso: string): number {
  return parseIsoDate(iso).getUTCDate();
}
