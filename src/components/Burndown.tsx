// Burndown: actual remaining (accent) against the ideal line (gray). Scope added mid-sprint shows
// as a step up in the actual line.
import { t } from "../i18n";
import type { BurndownDay } from "../lib/api";
import { formatDate } from "../lib/dates";

export function Burndown({ days, height = 180, compact = false }: { days: BurndownDay[]; height?: number; compact?: boolean }) {
  if (days.length === 0) return null;
  const width = 640;
  const pad = compact ? 4 : 28;
  const max = Math.max(1, ...days.map((d) => Math.max(d.ideal, d.remaining ?? 0, d.total ?? 0)));
  const x = (i: number) => pad + (i * (width - pad * 2)) / Math.max(1, days.length - 1);
  const y = (v: number) => pad / 2 + (1 - v / max) * (height - pad * 1.5);
  const ideal = days.map((d, i) => `${x(i)},${y(d.ideal)}`).join(" ");
  const actual = days
    .map((d, i) => (d.remaining === null ? null : `${x(i)},${y(d.remaining)}`))
    .filter(Boolean)
    .join(" ");
  return (
    <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={t("burndown.label")} className="w-full">
      <polyline points={ideal} fill="none" stroke="var(--border-strong)" strokeWidth="1.5" strokeDasharray="4 3" />
      <polyline points={actual} fill="none" stroke="var(--accent)" strokeWidth="2" />
      {!compact &&
        days.map((d, i) =>
          i % Math.ceil(days.length / 7) === 0 || i === days.length - 1 ? (
            <text key={d.day} x={x(i)} y={height - 2} textAnchor="middle" fontSize="10" fill="var(--text-muted)">
              {formatDate(d.day)}
            </text>
          ) : null,
        )}
    </svg>
  );
}
