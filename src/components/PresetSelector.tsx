import { invoke } from '@tauri-apps/api/core'
import { MessageCircle, Gamepad2, Music, Headphones, Users } from 'lucide-react'
import { cn } from '../lib/cn'
import type { LucideIcon } from 'lucide-react'

type Preset = '雑談' | 'ゲーム' | '歌' | 'ASMR' | '会議'
export const PRESETS: Preset[] = ['雑談', 'ゲーム', '歌', 'ASMR', '会議']

const ICONS: Record<Preset, LucideIcon> = {
  '雑談': MessageCircle, 'ゲーム': Gamepad2, '歌': Music, 'ASMR': Headphones, '会議': Users,
}

interface Props { selected: Preset; onSelect: (p: Preset) => void }

export function PresetSelector({ selected, onSelect }: Props) {
  const handleSelect = (p: Preset) => {
    onSelect(p)
    invoke('set_preset', { index: PRESETS.indexOf(p) }).catch(() => {})
  }

  return (
    <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-2.5">
      <span className="text-[9px] text-[var(--color-text-faint)] font-semibold uppercase tracking-wider">プリセット</span>
      <div className="flex gap-1 mt-2">
        {PRESETS.map(p => {
          const sel = selected === p
          const Icon = ICONS[p]
          return (
            <button key={p} onClick={() => handleSelect(p)}
              className={cn(
                'flex-1 flex flex-col items-center gap-1 py-2 rounded-lg text-[10px] cursor-pointer border transition-colors',
                sel
                  ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/30 text-[var(--color-green)]'
                  : 'bg-transparent border-transparent text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)] hover:bg-[var(--color-surface-hover)]'
              )}>
              <Icon size={15} strokeWidth={sel ? 2.2 : 1.5} />
              <span className="font-semibold">{p}</span>
            </button>
          )
        })}
      </div>
    </div>
  )
}

export type { Preset }
