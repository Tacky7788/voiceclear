// Intensity is now auto-adjusted by adaptive LSNR. This component is kept for potential manual override.
import { invoke } from '@tauri-apps/api/core'
import { cn } from '../lib/cn'

interface Props { value: number; onChange: (v: number) => void }

export function IntensitySlider({ value, onChange }: Props) {
  const handleChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const next = Number(e.target.value)
    onChange(next)
    invoke('set_intensity', { intensity: next }).catch(() => {})
  }

  return (
    <div className="bg-[var(--color-surface)] rounded-lg px-3 py-2.5">
      <div className="flex justify-between items-baseline mb-2">
        <span className="text-[11px] text-[var(--color-text-dim)] font-medium">DSP 強度</span>
        <span className={cn('text-[12px] text-[var(--color-text)] font-mono tabular-nums font-semibold')}>{value}%</span>
      </div>
      <input
        type="range"
        min={0} max={100} value={value}
        onChange={handleChange}
        aria-label="DSP強度"
        style={{ background: `linear-gradient(to right, var(--color-green) ${value}%, var(--color-border) ${value}%)` }}
      />
    </div>
  )
}
