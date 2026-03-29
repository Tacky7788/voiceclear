import { useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Play, Square, SkipForward, Headphones } from 'lucide-react'
import { cn } from '../lib/cn'
import { PRESETS } from './HeroCard'
import type { Preset, AiMode } from './HeroCard'

interface Props {
  isProcessing: boolean; isBypassed: boolean
  inputDevice: string; outputDevice: string
  preset: Preset; aiMode: AiMode
  onProcessingChange: (v: boolean) => void; onBypassChange: (v: boolean) => void
}

export function TransportBar({
  isProcessing, isBypassed, inputDevice, outputDevice, preset, aiMode,
  onProcessingChange, onBypassChange,
}: Props) {
  const [monitoring, setMonitoring] = useState(false)

  const handleMain = async () => {
    if (isProcessing) {
      try { await invoke('stop_processing') } catch {}
      onProcessingChange(false); setMonitoring(false)
      invoke('set_monitor', { enabled: false }).catch(() => {})
    } else {
      try {
        await invoke('start_processing', { inputDevice: inputDevice || null, outputDevice: outputDevice || null })
        await invoke('set_preset', { index: PRESETS.indexOf(preset) })
        await invoke('set_ai_mode', { mode: aiMode })
        onProcessingChange(true)
      } catch {}
    }
  }

  return (
    <div className="shrink-0 px-2.5 py-2 border-t border-[var(--color-border)] bg-[var(--color-surface)]">
      <div className="flex gap-1.5">
        <button onClick={handleMain}
          className={cn(
            'flex-1 flex items-center justify-center gap-2 h-10 rounded-lg font-bold text-[12px] cursor-pointer',
            isProcessing
              ? 'bg-[var(--color-red)] text-white'
              : 'bg-[var(--color-green)] text-white shadow-[0_2px_12px_var(--color-green-glow)]'
          )}>
          {isProcessing ? <><Square size={12} fill="#fff" /> 停止</> : <><Play size={12} fill="#fff" /> 開始</>}
        </button>
        <button
          onClick={() => { onBypassChange(!isBypassed); invoke('set_bypass', { bypass: !isBypassed }).catch(() => {}) }}
          className={cn(
            'h-10 px-3 rounded-lg text-[10px] font-semibold cursor-pointer border flex items-center gap-1.5',
            isBypassed
              ? 'border-[var(--color-amber)]/30 text-[var(--color-amber)] bg-[var(--color-amber)]/5'
              : 'border-[var(--color-border)] text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)]'
          )}>
          <SkipForward size={11} /> 原音
        </button>
        <button
          onClick={() => { const n = !monitoring; setMonitoring(n); invoke('set_monitor', { enabled: n }).catch(() => {}) }}
          className={cn(
            'h-10 w-10 rounded-lg cursor-pointer border flex items-center justify-center',
            monitoring
              ? 'border-[var(--color-green)]/30 text-[var(--color-green)] bg-[var(--color-green-dim)]'
              : 'border-[var(--color-border)] text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)]'
          )}>
          <Headphones size={13} />
        </button>
      </div>
    </div>
  )
}
