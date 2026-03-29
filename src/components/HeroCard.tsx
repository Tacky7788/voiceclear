import { invoke } from '@tauri-apps/api/core'
import { Zap, ZapOff, Cpu, ChevronDown } from 'lucide-react'
import { cn } from '../lib/cn'

export type AiMode = 0 | 1 | 2
export type Preset = '雑談' | 'ゲーム' | '歌' | 'ASMR' | '会議'
export const PRESETS: Preset[] = ['雑談', 'ゲーム', '歌', 'ASMR', '会議']

interface Props {
  aiMode: AiMode; onAiModeChange: (m: AiMode) => void
  preset: Preset; onPresetChange: (p: Preset) => void
  isProcessing: boolean
}

const AI_MODES: { value: AiMode; label: string; icon: typeof Zap }[] = [
  { value: 0, label: 'OFF', icon: ZapOff },
  { value: 1, label: 'DF3', icon: Zap },
  { value: 2, label: 'GTCRN', icon: Cpu },
]

export function HeroCard({ aiMode, onAiModeChange, preset, onPresetChange, isProcessing }: Props) {
  const isOn = aiMode > 0

  return (
    <div className={cn(
      'rounded-xl border p-3 transition-colors',
      isOn ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/15' : 'bg-[var(--color-card)] border-[var(--color-border)]'
    )}>
      {/* AI Mode selector */}
      <div className="flex gap-1 mb-3">
        {AI_MODES.map(m => {
          const sel = aiMode === m.value
          const Icon = m.icon
          return (
            <button key={m.value}
              onClick={() => { onAiModeChange(m.value); invoke('set_ai_mode', { mode: m.value }).catch(() => {}) }}
              className={cn(
                'flex-1 flex items-center justify-center gap-1.5 py-2.5 rounded-lg cursor-pointer border text-[11px] font-bold transition-colors',
                sel && m.value === 0 ? 'bg-[var(--color-surface-hover)] border-[var(--color-border-active)] text-[var(--color-text)]' :
                sel ? 'bg-[var(--color-green)] border-[var(--color-green)] text-white shadow-[0_0_16px_var(--color-green-glow)]' :
                'bg-transparent border-transparent text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)] hover:bg-[var(--color-surface-hover)]'
              )}>
              <Icon size={13} strokeWidth={sel ? 2.5 : 1.5} />
              {m.label}
            </button>
          )
        })}
      </div>

      {/* Preset + status row */}
      <div className="flex items-center justify-between">
        <div className="relative">
          <select value={preset}
            onChange={e => { const p = e.target.value as Preset; onPresetChange(p); invoke('set_preset', { index: PRESETS.indexOf(p) }).catch(() => {}) }}
            className="bg-[var(--color-bg)] border border-[var(--color-border)] rounded-md px-2.5 py-1 pr-7 text-[10px] text-[var(--color-text)] cursor-pointer outline-none appearance-none">
            {PRESETS.map(p => <option key={p} value={p}>{p}</option>)}
          </select>
          <ChevronDown size={9} className="absolute right-2 top-1/2 -translate-y-1/2 text-[var(--color-text-faint)] pointer-events-none" />
        </div>
        <div className="flex items-center gap-1.5">
          <div className={cn('size-1.5 rounded-full', isProcessing && isOn ? 'bg-[var(--color-green)] animate-pulse' : 'bg-[var(--color-text-faint)]')} />
          <span className="text-[9px] text-[var(--color-text-faint)] font-semibold uppercase tracking-wider">
            {!isOn ? 'DSPのみ' : aiMode === 1 ? 'DeepFilterNet3' : 'GTCRN 軽量'}
          </span>
        </div>
      </div>
    </div>
  )
}
