import { Zap, ZapOff, Cpu } from 'lucide-react'
import { invoke } from '@tauri-apps/api/core'
import { cn } from '../lib/cn'

export type AiMode = 0 | 1 | 2

interface Props { mode: AiMode; onChange: (mode: AiMode) => void }

const MODES: { value: AiMode; label: string; sub: string; icon: typeof Zap }[] = [
  { value: 0, label: 'オフ', sub: 'DSPのみ', icon: ZapOff },
  { value: 1, label: 'クリア', sub: '声の品質重視', icon: Zap },
  { value: 2, label: 'しっかり', sub: 'ノイズ除去重視', icon: Cpu },
]

export function AIToggle({ mode, onChange }: Props) {
  const isOn = mode > 0

  return (
    <div className={cn(
      'rounded-xl px-3 py-3 border transition-colors',
      isOn ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/20' : 'bg-[var(--color-card)] border-[var(--color-border)]'
    )}>
      <span className="text-[13px] text-[var(--color-text-dim)] font-semibold">AIノイズ除去</span>
      <div className="flex gap-1.5 mt-2">
        {MODES.map(m => {
          const sel = mode === m.value
          const Icon = m.icon
          return (
            <button key={m.value} onClick={() => { onChange(m.value); invoke('set_ai_mode', { mode: m.value }).catch(() => {}) }}
              className={cn(
                'flex-1 flex flex-col items-center gap-1 py-2.5 rounded-lg cursor-pointer border transition-colors',
                sel && m.value === 0 ? 'bg-[var(--color-surface-hover)] border-[var(--color-border-active)] text-[var(--color-text)]' :
                sel ? 'bg-[var(--color-green)] border-[var(--color-green)] text-white shadow-[0_0_12px_var(--color-green-glow)]' :
                'bg-[var(--color-surface)] border-[var(--color-border)] text-[var(--color-text-dim)] hover:text-[var(--color-text)] hover:border-[var(--color-border-active)]'
              )}>
              <Icon size={16} strokeWidth={sel ? 2.2 : 1.5} />
              <span className="text-[13px] font-bold">{m.label}</span>
              <span className={cn('text-[10px]', sel && m.value > 0 ? 'text-white/70' : 'text-[var(--color-text-faint)]')}>{m.sub}</span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
