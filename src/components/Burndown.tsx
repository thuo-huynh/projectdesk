// Burndown: actual remaining (accent) against the ideal line (gray, dashed). Scope added mid-sprint
// shows as a step up in the actual line. The compact form (Overview) has no axes.
import { t } from "../i18n";
import type { BurndownDay } from "../lib/api";
import { formatDate } from "../lib/dates";

export function Burndown({
  days,
  height = 180,
  compact = false,
  today,
}: {
  days: BurndownDay[];
  height?: number;
  compact?: boolean;
  today?: string | null;
}) {
  if (days.length === 0) return null;
  const width = 640;
  const left = compact ? 4 : 36;
  const right = compact ? 4 : 28;
  const top = compact ? 4 : 10;
  const bottom = compact ? 4 : 24;
  const max = Math.max(1, ...days.map((d) => Math.max(d.ideal, d.remaining ?? 0, d.total ?? 0)));
  const x = (i: number) => left + (i * (width - left - right)) / Math.max(1, days.length - 1);
  const y = (v: number) => top + (1 - v / max) * (height - top - bottom);
  const ideal = days.map((d, i) => `${x(i)},${y(d.ideal)}`).join(" ");
  const known = days.map((d, i) => ({ d, i })).filter(({ d }) => d.remaining !== null);
  const actual = known.map(({ d, i }) => `${x(i)},${y(d.remaining!)}`).join(" ");
  const last = known.at(-1);
  const todayIndex = today ? days.findIndex((d) => d.day === today) : -1;
  const ticks = [0, Math.round(max / 2), max];

  return (
    <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={t("burndown.label")} className="w-full">
      {!compact && (
        <>
          <line x1={left} x2={width - right} y1={y(0)} y2={y(0)} stroke="var(--border)" />
          {ticks.map((v) => (
            <text key={v} x={left - 8} y={y(v) + 3} textAnchor="end" fontSize="11" fill="var(--text-muted)">
              {v}
            </text>
          ))}
          <text x={x(0)} y={height - 4} textAnchor="start" fontSize="11" fill="var(--text-muted)">
            {formatDate(days[0]!.day)}
          </text>
          <text x={x(days.length - 1)} y={height - 4} textAnchor="end" fontSize="11" fill="var(--text-muted)">
            {formatDate(days.at(-1)!.day)}
          </text>
          {todayIndex > 0 && todayIndex < days.length - 1 && (
            <text x={x(todayIndex)} y={height - 4} textAnchor="middle" fontSize="11" fill="var(--accent)">
              {t("burndown.today")}
            </text>
          )}
        </>
      )}
      <polyline points={ideal} fill="none" stroke="var(--border-strong)" strokeWidth="1.5" strokeDasharray="4 3" />
      <polyline points={actual} fill="none" stroke="var(--accent)" strokeWidth="2" />
      {!compact && last && (
        <>
          <circle cx={x(last.i)} cy={y(last.d.remaining!)} r="3.5" fill="var(--accent)" />
          <text x={x(last.i) + 8} y={y(last.d.remaining!) - 6} fontSize="12" fontWeight="600" fill="var(--text)">
            {last.d.remaining}
          </text>
        </>
      )}
    </svg>
  );
}
