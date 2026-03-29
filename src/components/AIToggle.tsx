import { Zap, ZapOff, Cpu } from 'lucide-react'
import { invoke } from '@tauri-apps/api/core'
import { cn } from '../lib/cn'

export type AiMode = 0 | 1 | 2

interface Props { mode: AiMode; onChange: (mode: AiMode) => void }

const MODES: { value: AiMode; label: string; sub: string; icon: typeof Zap }[] = [
  { value: 0, label: 'OFF', sub: 'DSPのみ', icon: ZapOff },
  { value: 1, label: 'DF3', sub: '高品質', icon: Zap },
  { value: 2, label: 'GTCRN', sub: '軽量・キーボード◎', icon: Cpu },
]

export function AIToggle({ mode, onChange }: Props) {
  const handleSelect = (m: AiMode) => {
    onChange(m)
    invoke('set_ai_mode', { mode: m }).catch(() => {})
  }

  const isOn = mode > 0

  return (
    <div className={cn(
      'rounded-xl px-3 py-2.5 border transition-colors',
      isOn ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/20' : 'bg-[var(--color-card)] border-[var(--color-border)]'
    )}>
      <span className="text-[9px] text-[var(--color-text-faint)] font-semibold uppercase tracking-wider">AIノイズ除去</span>
      <div className="flex gap-1 mt-2">
        {MODES.map(m => {
          const sel = mode === m.value
          const Icon = m.icon
          return (
            <button key={m.value} onClick={() => handleSelect(m.value)}
              className={cn(
                'flex-1 flex flex-col items-center gap-0.5 py-2 rounded-lg cursor-pointer border transition-colors',
                sel && m.value === 0 ? 'bg-[var(--color-surface-hover)] border-[var(--color-border-active)] text-[var(--color-text)]' :
                sel ? 'bg-[var(--color-green)] border-[var(--color-green)] text-white shadow-[0_0_12px_var(--color-green-glow)]' :
                'bg-transparent border-transparent text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)] hover:bg-[var(--color-surface-hover)]'
              )}>
              <Icon size={14} strokeWidth={sel ? 2.2 : 1.5} />
              <span className="text-[10px] font-bold">{m.label}</span>
              <span className={cn('text-[8px]', sel && m.value > 0 ? 'text-white/70' : 'text-[var(--color-text-faint)]')}>{m.sub}</span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
