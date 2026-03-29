import { useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Play, Square, SkipForward, Headphones } from 'lucide-react'
import { cn } from '../lib/cn'
import { PRESETS } from './PresetSelector'
import type { Preset } from './PresetSelector'
import type { AiMode } from './AIToggle'

interface Props {
  isProcessing: boolean; isBypassed: boolean
  inputDevice: string; outputDevice: string
  preset: Preset; aiMode: AiMode
  onProcessingChange: (v: boolean) => void; onBypassChange: (v: boolean) => void
}

export function ControlButtons({
  isProcessing, isBypassed, inputDevice, outputDevice, preset, aiMode,
  onProcessingChange, onBypassChange,
}: Props) {
  const [error, setError] = useState<string | null>(null)
  const [monitoring, setMonitoring] = useState(false)

  const handleMain = async () => {
    if (isProcessing) {
      try { await invoke('stop_processing') } catch {}
      onProcessingChange(false); setError(null); setMonitoring(false)
      invoke('set_monitor', { enabled: false }).catch(() => {})
    } else {
      setError(null)
      try {
        await invoke('start_processing', { inputDevice: inputDevice || null, outputDevice: outputDevice || null })
        await invoke('set_preset', { index: PRESETS.indexOf(preset) })
        await invoke('set_ai_mode', { mode: aiMode })
        onProcessingChange(true)
      } catch (e) { setError(`${e}`) }
    }
  }

  return (
    <div className="space-y-2 mt-auto">
      {error && <p className="text-[10px] text-[var(--color-red)] px-1 truncate">{error}</p>}
      <div className="flex gap-1.5">
        <button onClick={handleMain}
          className={cn(
            'flex-1 flex items-center justify-center gap-2 h-11 rounded-xl font-bold text-[13px] cursor-pointer transition-colors',
            isProcessing
              ? 'bg-[var(--color-red)] text-white'
              : 'bg-[var(--color-green)] text-white shadow-[0_2px_12px_var(--color-green-glow)]'
          )}>
          {isProcessing ? <><Square size={13} fill="#fff" /> 停止</> : <><Play size={13} fill="#fff" /> 開始</>}
        </button>
        <button
          onClick={() => { onBypassChange(!isBypassed); invoke('set_bypass', { bypass: !isBypassed }).catch(() => {}) }}
          aria-label="原音と比較"
          className={cn(
            'h-11 px-3.5 rounded-xl text-[11px] font-semibold cursor-pointer border flex items-center gap-1.5 transition-colors',
            isBypassed
              ? 'border-[var(--color-amber)]/40 text-[var(--color-amber)] bg-[var(--color-amber)]/8'
              : 'border-[var(--color-border)] text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)] hover:border-[var(--color-border-active)]'
          )}>
          <SkipForward size={12} /> 原音
        </button>
        <button
          onClick={() => { const n = !monitoring; setMonitoring(n); invoke('set_monitor', { enabled: n }).catch(() => {}) }}
          aria-label="モニター"
          className={cn(
            'h-11 w-11 rounded-xl cursor-pointer border flex items-center justify-center transition-colors',
            monitoring
              ? 'border-[var(--color-green)]/40 text-[var(--color-green)] bg-[var(--color-green-dim)]'
              : 'border-[var(--color-border)] text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)] hover:border-[var(--color-border-active)]'
          )}>
          <Headphones size={14} />
        </button>
      </div>
    </div>
  )
}
