import { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { cn } from './lib/cn'
import { DeviceSelector } from './components/DeviceSelector'
import { LevelMeter } from './components/LevelMeter'
import { PresetSelector, type Preset } from './components/PresetSelector'
import { AIToggle, type AiMode } from './components/AIToggle'
import { ControlButtons } from './components/ControlButtons'
import { Df3Params, type Df3ParamsType } from './components/Df3Params'

function App() {
  const [inputDevice, setInputDevice] = useState('')
  const [outputDevice, setOutputDevice] = useState('')
  const [preset, setPreset] = useState<Preset>('雑談')
  const [aiMode, setAiMode] = useState<AiMode>(0)
  const [isProcessing, setIsProcessing] = useState(false)
  const [isBypassed, setIsBypassed] = useState(false)
  const [latencyMs, setLatencyMs] = useState(0)
  const [inputLevel, setInputLevel] = useState(-60)
  const [outputLevel, setOutputLevel] = useState(-60)
  const defaultDf3: Df3ParamsType = { attenLim: 25, pfBeta: 2, minThresh: -10, maxErb: 30, maxDf: 20 }
  const [df3Params, setDf3Params] = useState<Df3ParamsType>(defaultDf3)

  useEffect(() => {
    if (!isProcessing) { setLatencyMs(0); setInputLevel(-60); setOutputLevel(-60); return }
    const id = setInterval(async () => {
      try {
        const s = await invoke<{ processing_time_us: number; input_rms: number; output_rms: number }>('get_stats')
        setLatencyMs(Math.round(s.processing_time_us / 1000))
        const toDb = (rms: number) => rms > 1e-10 ? 20 * Math.log10(rms) : -60
        setInputLevel(toDb(s.input_rms))
        setOutputLevel(toDb(s.output_rms))
      } catch {}
    }, 100)
    return () => clearInterval(id)
  }, [isProcessing])

  const aiLabel = aiMode === 1 ? 'DF3' : aiMode === 2 ? 'GTCRN' : null

  return (
    <div className="flex flex-col h-dvh w-full bg-[var(--color-bg)] select-none overflow-hidden">
      {/* Title bar */}
      <div data-tauri-drag-region className={cn(
        'flex items-center justify-between px-4 h-11 shrink-0',
        'border-b border-[var(--color-border)]',
        'bg-[var(--color-surface)]'
      )}>
        <div className="flex items-center gap-2.5">
          <div className={cn('size-2 rounded-full', isProcessing ? 'bg-[var(--color-green)] shadow-[0_0_6px_var(--color-green-glow)]' : 'bg-[var(--color-text-faint)]')} />
          <span className="text-[13px] font-semibold text-[var(--color-text)] tracking-wide">VoiceClear</span>
        </div>
        <div className="flex items-center gap-2.5">
          {isProcessing && latencyMs > 0 && (
            <span className="text-[10px] text-[var(--color-text-faint)] font-mono tabular-nums">{latencyMs}ms</span>
          )}
          {aiLabel && isProcessing && (
            <span className={cn(
              'text-[9px] font-bold px-2 py-0.5 rounded-full tracking-wider',
              'bg-[var(--color-green-dim)] text-[var(--color-green)] border border-[var(--color-green)]/20'
            )}>{aiLabel}</span>
          )}
        </div>
      </div>

      {/* Content */}
      <div className="flex-1 flex flex-col gap-1.5 p-2.5 overflow-y-auto">
        <DeviceSelector inputDevice={inputDevice} outputDevice={outputDevice} onInputChange={setInputDevice} onOutputChange={setOutputDevice} />
        <LevelMeter inputLevel={inputLevel} outputLevel={outputLevel} />
        <PresetSelector selected={preset} onSelect={setPreset} />
        <AIToggle mode={aiMode} onChange={setAiMode} />
        {aiMode === 1 && <Df3Params params={df3Params} onChange={setDf3Params} />}
        <ControlButtons
          isProcessing={isProcessing} isBypassed={isBypassed}
          inputDevice={inputDevice} outputDevice={outputDevice}
          preset={preset} aiMode={aiMode}
          onProcessingChange={setIsProcessing} onBypassChange={setIsBypassed}
        />
      </div>
    </div>
  )
}

export default App
