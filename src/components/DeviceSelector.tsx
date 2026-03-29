import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { Mic, Speaker, ChevronDown, AlertTriangle } from 'lucide-react'
import { cn } from '../lib/cn'

interface Props {
  inputDevice: string; outputDevice: string
  onInputChange: (d: string) => void; onOutputChange: (d: string) => void
}

function Select({ value, items, onChange }: { value: string; items: string[]; onChange: (v: string) => void }) {
  return (
    <div className="relative group">
      <select value={value} onChange={e => onChange(e.target.value)}
        className={cn(
          'w-full bg-[var(--color-bg)] border border-[var(--color-border)] rounded-md',
          'px-3 py-2 pr-8 text-[11px] text-[var(--color-text)] truncate cursor-pointer outline-none',
          'hover:border-[var(--color-border-active)] focus:border-[var(--color-green)]/40'
        )}>
        {items.map(d => <option key={d} value={d}>{d}</option>)}
      </select>
      <ChevronDown size={10} className="absolute right-2.5 top-1/2 -translate-y-1/2 text-[var(--color-text-faint)] pointer-events-none" />
    </div>
  )
}

export function DeviceSelector({ inputDevice, outputDevice, onInputChange, onOutputChange }: Props) {
  const [inputs, setInputs] = useState<string[]>([])
  const [outputs, setOutputs] = useState<string[]>([])
  const [hasCable, setHasCable] = useState(true)

  useEffect(() => {
    invoke<string[]>('list_input_devices').then(d => {
      setInputs(d); if (d.length > 0 && !inputDevice) onInputChange(d[0])
    }).catch(() => setInputs(['マイク (デフォルト)']))
    invoke<string[]>('list_output_devices').then(d => {
      setOutputs(d)
      const cable = d.find(x => x.toLowerCase().includes('cable input'))
      if (cable) { onOutputChange(cable); setHasCable(true) }
      else { setHasCable(false); if (d.length > 0) onOutputChange(d[0]) }
    }).catch(() => { setOutputs([]); setHasCable(false) })
  }, [])

  return (
    <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] p-3 space-y-3">
      <div>
        <div className="flex items-center gap-1.5 mb-1.5">
          <Mic size={10} className="text-[var(--color-green)]" />
          <span className="text-[10px] text-[var(--color-text-dim)] font-semibold uppercase tracking-wider">入力</span>
        </div>
        <Select value={inputDevice} items={inputs} onChange={onInputChange} />
      </div>
      <div className="h-px bg-[var(--color-border)]" />
      <div>
        <div className="flex items-center gap-1.5 mb-1.5">
          <Speaker size={10} className="text-[var(--color-indigo)]" />
          <span className="text-[10px] text-[var(--color-text-dim)] font-semibold uppercase tracking-wider">出力</span>
        </div>
        {hasCable ? (
          <Select value={outputDevice} items={outputs} onChange={onOutputChange} />
        ) : (
          <div className="flex items-center gap-2 py-1">
            <AlertTriangle size={11} className="text-[var(--color-amber)] shrink-0" />
            <a href="https://vb-audio.com/Cable/" target="_blank" rel="noopener noreferrer"
              className="text-[10px] text-[var(--color-amber)] cursor-pointer">VB-CABLEをインストール →</a>
          </div>
        )}
      </div>
    </div>
  )
}
