import { useEffect, useState } from 'react'
import { listen } from '@tauri-apps/api/event'

interface Props { inputLevel: number; outputLevel: number }

function dbToPercent(db: number): number {
  return Math.max(0, Math.min(100, ((Math.max(-60, Math.min(0, db)) + 60) / 60) * 100))
}

function dbColor(db: number): string {
  if (db >= -6) return 'var(--color-red)'
  if (db >= -18) return 'var(--color-amber)'
  return 'var(--color-green)'
}

function Bar({ db, label }: { db: number; label: string }) {
  const pct = dbToPercent(db)
  return (
    <div className="flex-1">
      <div className="flex justify-between items-baseline mb-1">
        <span className="text-[9px] text-[var(--color-text-faint)] font-semibold uppercase tracking-wider">{label}</span>
        <span className="text-[10px] text-[var(--color-text-dim)] font-mono tabular-nums">
          {db <= -60 ? '−∞' : `${db.toFixed(0)}`}<span className="text-[var(--color-text-faint)]">dB</span>
        </span>
      </div>
      <div className="h-2 bg-[var(--color-bg)] rounded-full overflow-hidden border border-[var(--color-border)]">
        <div
          className="h-full w-full origin-left rounded-full"
          style={{ transform: `scaleX(${pct / 100})`, backgroundColor: dbColor(db), transition: 'transform 80ms linear' }}
        />
      </div>
    </div>
  )
}

export function LevelMeter({ inputLevel, outputLevel }: Props) {
  return (
    <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-2.5">
      <div className="flex gap-3">
        <Bar db={inputLevel} label="IN" />
        <Bar db={outputLevel} label="OUT" />
      </div>
    </div>
  )
}

export function useLevelMeter() {
  const [inputLevel, setInputLevel] = useState(-60)
  const [outputLevel, setOutputLevel] = useState(-60)
  useEffect(() => {
    const unlisten = listen<{ input: number; output: number }>('audio-levels', e => {
      setInputLevel(e.payload.input); setOutputLevel(e.payload.output)
    })
    return () => { unlisten.then(fn => fn()) }
  }, [])
  return { inputLevel, outputLevel }
}
