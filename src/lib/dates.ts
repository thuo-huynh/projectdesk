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
