import { cn } from '../lib/cn'

interface Props { inputLevel: number; outputLevel: number }

function dbToPercent(db: number): number {
  return Math.max(0, Math.min(100, ((Math.max(-60, Math.min(0, db)) + 60) / 60) * 100))
}

function dbColor(db: number): string {
  if (db >= -6) return 'var(--color-red)'
  if (db >= -18) return 'var(--color-amber)'
  return 'var(--color-green)'
}

function MeterRow({ db, label }: { db: number; label: string }) {
  const pct = dbToPercent(db)
  return (
    <div className="flex items-center gap-2">
      <span className="text-[8px] text-[var(--color-text-faint)] font-bold uppercase tracking-widest w-7">{label}</span>
      <div className="flex-1 h-2.5 bg-[var(--color-bg)] rounded-full overflow-hidden border border-[var(--color-border)]">
        <div className="h-full w-full origin-left rounded-full" style={{
          transform: `scaleX(${pct / 100})`, backgroundColor: dbColor(db), transition: 'transform 80ms linear'
        }} />
      </div>
      <span className={cn('text-[9px] font-mono tabular-nums w-9 text-right', db > -18 ? 'text-[var(--color-text-dim)]' : 'text-[var(--color-text-faint)]')}>
        {db <= -60 ? '−∞' : `${db.toFixed(0)}`}
      </span>
    </div>
  )
}

export function Meters({ inputLevel, outputLevel }: Props) {
  return (
    <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-2.5 space-y-1.5">
      <MeterRow db={inputLevel} label="IN" />
      <MeterRow db={outputLevel} label="OUT" />
    </div>
  )
}
