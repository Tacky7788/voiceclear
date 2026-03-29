import { invoke } from '@tauri-apps/api/core'
import { cn } from '../lib/cn'

interface Params { attenLim: number; pfBeta: number; minThresh: number; maxErb: number; maxDf: number }
interface Props { params: Params; onChange: (p: Params) => void }

const DEFAULTS: Params = { attenLim: 25, pfBeta: 2, minThresh: -10, maxErb: 30, maxDf: 20 }

function Slider({ label, desc, value, min, max, unit, onChange }: {
  label: string; desc: string; value: number; min: number; max: number; unit: string; onChange: (v: number) => void
}) {
  const pct = ((value - min) / (max - min)) * 100
  return (
    <div>
      <div className="flex items-center justify-between mb-1">
        <span className="text-[10px] text-[var(--color-text-dim)]">{label}</span>
        <span className={cn('text-[10px] text-[var(--color-text)] font-mono tabular-nums font-bold')}>{value}{unit}</span>
      </div>
      <input type="range" min={min} max={max} value={value} onChange={e => onChange(Number(e.target.value))} className="w-full"
        style={{ background: `linear-gradient(to right, var(--color-green) ${pct}%, var(--color-border) ${pct}%)` }} />
      <p className="text-[8px] text-[var(--color-text-faint)] mt-0.5">{desc}</p>
    </div>
  )
}

export function Df3Params({ params, onChange }: Props) {
  const send = (p: Params) => {
    onChange(p)
    invoke('set_df3_params', {
      attenLim: Math.round(p.attenLim * 10), pfBeta: Math.round(p.pfBeta),
      minThresh: Math.round(p.minThresh * 10), maxErb: Math.round(p.maxErb * 10), maxDf: Math.round(p.maxDf * 10),
    }).catch(() => {})
  }

  return (
    <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-2.5 space-y-2.5">
      <div className="flex items-center justify-between">
        <span className="text-[9px] text-[var(--color-text-faint)] font-semibold uppercase tracking-wider">DF3 調整</span>
        <button onClick={() => send(DEFAULTS)}
          className="text-[9px] text-[var(--color-text-faint)] hover:text-[var(--color-green)] cursor-pointer transition-colors">リセット</button>
      </div>
      <Slider label="🔊 ノイズ除去の強さ" desc="低い=声優先、高い=ノイズ除去優先（推奨25-50）"
        value={params.attenLim} min={5} max={60} unit="dB" onChange={v => send({ ...params, attenLim: v })} />
      <Slider label="🧹 残留ノイズ除去" desc="サーッという残りを消す（0=OFF、推奨0-3）"
        value={params.pfBeta} min={0} max={10} unit="" onChange={v => send({ ...params, pfBeta: v })} />
    </div>
  )
}

export type { Params as Df3ParamsType }
