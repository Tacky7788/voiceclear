import { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { cn } from './lib/cn'
import { SkipForward, Headphones, Mic, Speaker, ChevronDown } from 'lucide-react'
import { AIToggle, type AiMode } from './components/AIToggle'

// Presets: 3 only
type Preset = 'natural' | 'strong' | 'soft'
const PRESET_MAP: Record<Preset, { label: string; desc: string; index: number }> = {
  natural: { label: 'バランス', desc: '雑談・配信', index: 0 },
  strong: { label: 'タイト', desc: 'ゲーム・通話', index: 1 },
  soft: { label: 'ウォーム', desc: '歌・ASMR', index: 2 },
}

// Settings persistence
const STORAGE_KEY = 'voiceclear-settings'
function loadSettings() {
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (raw) return JSON.parse(raw)
  } catch {}
  return {}
}
function saveSettings(s: Record<string, unknown>) {
  try {
    const prev = loadSettings()
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ ...prev, ...s }))
  } catch {}
}

function App() {
  const saved = loadSettings()
  const [inputDevice, setInputDevice] = useState('')
  const [outputDevice, setOutputDevice] = useState('')
  const [inputDevices, setInputDevices] = useState<string[]>([])
  const [outputDevices, setOutputDevices] = useState<string[]>([])
  const [preset, setPreset] = useState<Preset>(saved.preset ?? 'natural')
  const [aiMode, setAiMode] = useState<AiMode>(saved.aiMode ?? 2)
  const [isProcessing, setIsProcessing] = useState(false)
  const [isBypassed, setIsBypassed] = useState(false)
  const [monitoring, setMonitoring] = useState(false)
  const [enhance, setEnhance] = useState(saved.enhance ?? false)
  const [comfortNoise, setComfortNoise] = useState(saved.comfortNoise ?? false)
  const [calibrating, setCalibrating] = useState(false)
  const [calibDuration, setCalibDuration] = useState(15)
  const [calibResult, setCalibResult] = useState<string | null>(null)
  const [latencyMs, setLatencyMs] = useState(0)
  const [inputLevel, setInputLevel] = useState(-60)
  const [outputLevel, setOutputLevel] = useState(-60)
  const [showDf3, setShowDf3] = useState(false)
  const [attenLim, setAttenLim] = useState(saved.attenLim ?? 25)
  const [pfValue, setPfValue] = useState(saved.pfValue ?? 2)
  const [minThresh, setMinThresh] = useState(-10)

  // Load devices
  useEffect(() => {
    invoke<string[]>('list_input_devices').then(d => { setInputDevices(d); if (d.length > 0) setInputDevice(d[0]) }).catch(() => {})
    invoke<string[]>('list_output_devices').then(d => {
      setOutputDevices(d)
      const cable = d.find(x => x.toLowerCase().includes('cable input'))
      if (cable) setOutputDevice(cable)
      else if (d.length > 0) setOutputDevice(d[0])
    }).catch(() => {})
  }, [])

  // Auto-start
  useEffect(() => {
    const start = async () => {
      await new Promise(r => setTimeout(r, 600))
      try {
        await invoke('start_processing', { inputDevice: null, outputDevice: null })
        await invoke('set_preset', { index: PRESET_MAP[preset].index })
        await invoke('set_ai_mode', { mode: aiMode })
        setIsProcessing(true)
      } catch {}
    }
    start()
  }, [])

  // Stats polling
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

  const handleAiMode = (mode: AiMode) => { setAiMode(mode); saveSettings({ aiMode: mode }); invoke('set_ai_mode', { mode }).catch(() => {}) }
  const handlePreset = (p: Preset) => { setPreset(p); saveSettings({ preset: p }); invoke('set_preset', { index: PRESET_MAP[p].index }).catch(() => {}) }
  const handleBypass = () => { setIsBypassed(!isBypassed); invoke('set_bypass', { bypass: !isBypassed }).catch(() => {}) }
  const handleMonitor = () => { const n = !monitoring; setMonitoring(n); invoke('set_monitor', { enabled: n }).catch(() => {}) }
  const handleAttenLim = (v: number) => {
    setAttenLim(v); saveSettings({ attenLim: v })
    invoke('set_df3_params', { attenLim: v * 10, pfBeta: pfValue, minThresh: minThresh * 10, maxErb: 300, maxDf: 200 }).catch(() => {})
  }

  const dbPct = (db: number) => Math.max(0, Math.min(100, ((Math.max(-60, Math.min(0, db)) + 60) / 60) * 100))
  const dbCol = (db: number) => db >= -6 ? 'var(--color-red)' : db >= -18 ? 'var(--color-amber)' : 'var(--color-green)'

  return (
    <div className="flex flex-col h-dvh w-full bg-[var(--color-bg)] select-none overflow-hidden">
      {/* Title */}
      <div data-tauri-drag-region className="flex items-center justify-between px-4 h-8 shrink-0 bg-[var(--color-surface)] border-b border-[var(--color-border)]">
        <span className="text-[14px] font-bold text-[var(--color-text)] tracking-[0.1em]">VOICECLEAR</span>
        <div className="flex items-center gap-2">
          {latencyMs > 0 && <span className="text-[9px] text-[var(--color-text-faint)] font-mono tabular-nums">{latencyMs}ms</span>}
          {isProcessing && (
            <span className={cn(
              'text-[9px] font-bold px-2 py-0.5 rounded tracking-wider',
              isBypassed ? 'bg-[var(--color-amber)]/10 text-[var(--color-amber)]' : 'bg-[var(--color-green-dim)] text-[var(--color-green)]'
            )}>{isBypassed ? 'BYPASS' : 'LIVE'}</span>
          )}
        </div>
      </div>

      <div className="flex-1 flex overflow-hidden">
        {/* LEFT 35%: status */}
        <div className="w-[230px] shrink-0 flex flex-col gap-2 p-3 border-r border-[var(--color-border)]">
          {/* Devices */}
          <DeviceRow icon={Mic} label="入力" value={inputDevice} items={inputDevices} onChange={v => { setInputDevice(v) }} />
          <DeviceRow icon={Speaker} label="出力" value={outputDevice} items={outputDevices} onChange={v => { setOutputDevice(v) }} />

          {/* Meters */}
          <div className="space-y-1.5 mt-1">
            <Meter label="IN" db={inputLevel} pct={dbPct(inputLevel)} color={dbCol(inputLevel)} />
            <Meter label="OUT" db={outputLevel} pct={dbPct(outputLevel)} color={dbCol(outputLevel)} />
          </div>

          {/* Bypass + Monitor */}
          <div className="flex gap-1.5 mt-auto">
            <button onClick={handleBypass}
              className={cn(
                'flex-1 flex items-center justify-center gap-1.5 h-10 rounded-lg text-[12px] font-bold cursor-pointer border',
                isBypassed
                  ? 'border-[var(--color-amber)]/40 text-[var(--color-amber)] bg-[var(--color-amber)]/8'
                  : 'border-[var(--color-border)] text-[var(--color-text-dim)] hover:text-[var(--color-text)]'
              )}>
              <SkipForward size={13} /> 原音
            </button>
            <button onClick={handleMonitor}
              className={cn(
                'h-10 w-10 rounded-lg cursor-pointer border flex items-center justify-center',
                monitoring
                  ? 'border-[var(--color-green)]/40 text-[var(--color-green)] bg-[var(--color-green-dim)]'
                  : 'border-[var(--color-border)] text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)]'
              )}>
              <Headphones size={14} />
            </button>
          </div>
        </div>

        {/* RIGHT 65%: controls */}
        <div className="flex-1 flex flex-col gap-2 p-2.5 overflow-y-auto">
          {/* AI Mode */}
          <AIToggle mode={aiMode} onChange={handleAiMode} />

          {/* Strength slider */}
          <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-3">
            <div className="flex justify-between items-baseline mb-2">
              <span className="text-[14px] text-[var(--color-text-dim)] font-semibold">強度</span>
              <span className="text-[14px] text-[var(--color-text)] font-bold">{attenLim <= 15 ? '弱' : attenLim <= 30 ? '中' : '強'}</span>
            </div>
            <input type="range" min={5} max={50} value={attenLim} onChange={e => handleAttenLim(Number(e.target.value))}
              style={{ background: `linear-gradient(to right, var(--color-green) ${((attenLim - 5) / 45) * 100}%, var(--color-border) ${((attenLim - 5) / 45) * 100}%)` }} />
            <div className="flex justify-between mt-1">
              <span className="text-[9px] text-[var(--color-text-faint)]">自然</span>
              <span className="text-[9px] text-[var(--color-text-faint)]">除去優先</span>
            </div>
          </div>

          {/* Presets = EQ/DSP setting */}
          <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-2.5">
            <span className="text-[11px] text-[var(--color-text-faint)] font-semibold mb-2 block">声の調整</span>
            <div className="flex gap-1.5">
              {(Object.keys(PRESET_MAP) as Preset[]).map(p => {
                const sel = preset === p
                const m = PRESET_MAP[p]
                return (
                  <button key={p} onClick={() => handlePreset(p)}
                    className={cn(
                      'flex-1 py-2.5 rounded-lg text-center cursor-pointer border transition-colors',
                      sel ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/30 text-[var(--color-green)]' :
                      'bg-[var(--color-surface)] border-[var(--color-border)] text-[var(--color-text-dim)] hover:text-[var(--color-text)] hover:border-[var(--color-border-active)]'
                    )}>
                    <div className="text-[13px] font-bold">{m.label}</div>
                    <div className={cn('text-[10px] mt-0.5', sel ? 'text-[var(--color-green)]/70' : 'text-[var(--color-text-faint)]')}>{m.desc}</div>
                  </button>
                )
              })}
            </div>
          </div>

          {/* FlashSR toggle */}
          <div className={cn(
            'rounded-xl px-3 py-2.5 border flex items-center justify-between',
            enhance ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/20' : 'bg-[var(--color-card)] border-[var(--color-border)]'
          )}>
            <div>
              <div className="text-[12px] text-[var(--color-text-dim)] font-semibold">声の超解像</div>
              <div className="text-[9px] text-[var(--color-text-faint)] mt-0.5">AIで音質をアップグレード</div>
            </div>
            <button onClick={() => { const n = !enhance; setEnhance(n); saveSettings({ enhance: n }); invoke('set_enhance', { enabled: n }).catch(() => {}) }}
              className={cn('relative w-11 h-6 rounded-full shrink-0 cursor-pointer', enhance ? 'bg-[var(--color-green)]' : 'bg-[var(--color-border)]')}>
              <div className={cn('absolute top-1 left-1 size-4 bg-white rounded-full shadow transition-transform', enhance ? 'translate-x-5' : 'translate-x-0')} />
            </button>
          </div>

          {/* Comfort Noise toggle */}
          <div className={cn(
            'rounded-xl px-3 py-2.5 border flex items-center justify-between',
            comfortNoise ? 'bg-[var(--color-green-dim)] border-[var(--color-green)]/20' : 'bg-[var(--color-card)] border-[var(--color-border)]'
          )}>
            <div>
              <div className="text-[12px] text-[var(--color-text-dim)] font-semibold">自然な無音</div>
              <div className="text-[9px] text-[var(--color-text-faint)] mt-0.5">無音時に自然な部屋のトーンを生成</div>
            </div>
            <button onClick={() => { const n = !comfortNoise; setComfortNoise(n); saveSettings({ comfortNoise: n }); invoke('set_comfort_noise', { enabled: n }).catch(() => {}) }}
              className={cn('relative w-11 h-6 rounded-full shrink-0 cursor-pointer', comfortNoise ? 'bg-[var(--color-green)]' : 'bg-[var(--color-border)]')}>
              <div className={cn('absolute top-1 left-1 size-4 bg-white rounded-full shadow transition-transform', comfortNoise ? 'translate-x-5' : 'translate-x-0')} />
            </button>
          </div>

          {/* Voice Calibration */}
          <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-2.5">
            <div className="text-[12px] text-[var(--color-text-dim)] font-semibold mb-2">声の分析</div>
            <div className="flex items-center gap-2 mb-2">
              <select value={calibDuration} onChange={e => setCalibDuration(Number(e.target.value))}
                className="bg-[var(--color-bg)] border border-[var(--color-border)] rounded px-2 py-1 text-[11px] text-[var(--color-text)] cursor-pointer outline-none appearance-none">
                <option value={10}>10秒</option>
                <option value={15}>15秒</option>
                <option value={30}>30秒</option>
              </select>
              <button
                onClick={async () => {
                  setCalibrating(true); setCalibResult(null)
                  try {
                    const p = await invoke<any>('calibrate_voice', { durationSecs: calibDuration })
                    setCalibResult(`F0: ${p.f0_median.toFixed(0)}Hz / HPF: ${p.hpf_cutoff.toFixed(0)}Hz / Gate: ${p.gate_threshold.toFixed(0)}dB`)
                    saveSettings({ calibration: p })
                  } catch (e) { setCalibResult(`エラー: ${e}`) }
                  setCalibrating(false)
                }}
                disabled={calibrating}
                className={cn(
                  'flex-1 h-8 rounded-lg text-[11px] font-bold cursor-pointer',
                  calibrating ? 'bg-[var(--color-amber)] text-black' : 'bg-[var(--color-green-dim)] text-[var(--color-green)] border border-[var(--color-green)]/30'
                )}>
                {calibrating ? `分析中... ${calibDuration}秒` : '声を分析'}
              </button>
            </div>
            {calibResult && <div className="text-[9px] text-[var(--color-text-faint)]">{calibResult}</div>}
          </div>

          {/* DF3 advanced params (collapsible) */}
          {aiMode === 1 && (
            <>
              <button onClick={() => setShowDf3(!showDf3)}
                className="flex items-center gap-1.5 px-1 text-[11px] text-[var(--color-text-faint)] hover:text-[var(--color-text-dim)] cursor-pointer">
                <span className={cn('transition-transform text-[10px]', showDf3 && 'rotate-90')}>▸</span>
                詳細設定
              </button>
              {showDf3 && (
                <div className="bg-[var(--color-card)] rounded-xl border border-[var(--color-border)] px-3 py-3 space-y-3">
                  <div className="flex justify-between items-center">
                    <span className="text-[12px] text-[var(--color-text-dim)] font-semibold">クリア モード</span>
                    <button onClick={() => {
                      setAttenLim(25); setPfValue(2); setMinThresh(-10)
                      invoke('set_df3_params', { attenLim: 250, pfBeta: 2, minThresh: -100, maxErb: 300, maxDf: 200 }).catch(() => {})
                    }} className="text-[10px] text-[var(--color-text-faint)] hover:text-[var(--color-green)] cursor-pointer">リセット</button>
                  </div>
                  <ParamSlider label="残留ノイズ除去" value={pfValue} min={0} max={10} unit="" left="OFF" right="強め"
                    onChange={v => { setPfValue(v); invoke('set_df3_params', { attenLim: attenLim * 10, pfBeta: v, minThresh: minThresh * 10, maxErb: 300, maxDf: 200 }).catch(() => {}) }} />
                  <ParamSlider label="ノイズ判定" value={minThresh} min={-30} max={0} unit="dB" left="厳しく" right="緩く"
                    onChange={v => { setMinThresh(v); invoke('set_df3_params', { attenLim: attenLim * 10, pfBeta: pfValue, minThresh: v * 10, maxErb: 300, maxDf: 200 }).catch(() => {}) }} />
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  )
}

// Sub-components inline
function DeviceRow({ icon: Icon, label, value, items, onChange }: {
  icon: typeof Mic; label: string; value: string; items: string[]; onChange: (v: string) => void
}) {
  return (
    <div>
      <div className="flex items-center gap-1.5 mb-1.5">
        <Icon size={13} className="text-[var(--color-text-dim)]" />
        <span className="text-[12px] text-[var(--color-text-dim)] font-semibold">{label}</span>
      </div>
      <div className="relative">
        <select value={value} onChange={e => onChange(e.target.value)}
          className="w-full bg-[var(--color-bg)] border border-[var(--color-border)] rounded-lg px-3 py-2.5 pr-8 text-[13px] text-[var(--color-text)] truncate cursor-pointer outline-none appearance-none">
          {items.map(d => <option key={d} value={d}>{d}</option>)}
        </select>
        <ChevronDown size={9} className="absolute right-2 top-1/2 -translate-y-1/2 text-[var(--color-text-faint)] pointer-events-none" />
      </div>
    </div>
  )
}

function Meter({ label, db, pct, color }: { label: string; db: number; pct: number; color: string }) {
  return (
    <div className="flex items-center gap-2">
      <span className="text-[11px] text-[var(--color-text-dim)] font-bold w-8">{label}</span>
      <div className="flex-1 h-5 bg-[var(--color-bg)] rounded-full overflow-hidden border border-[var(--color-border)]">
        <div className="h-full w-full origin-left rounded-full" style={{
          transform: `scaleX(${pct / 100})`, backgroundColor: color, transition: 'transform 80ms linear'
        }} />
      </div>
      <span className="text-[11px] text-[var(--color-text-dim)] font-mono tabular-nums w-9 text-right">
        {db <= -60 ? '−∞' : db.toFixed(0)}
      </span>
    </div>
  )
}

function ParamSlider({ label, value, min, max, unit, left, right, onChange }: {
  label: string; value: number; min: number; max: number; unit: string; left: string; right: string; onChange: (v: number) => void
}) {
  const pct = ((value - min) / (max - min)) * 100
  return (
    <div>
      <div className="flex justify-between items-baseline mb-1">
        <span className="text-[12px] text-[var(--color-text-dim)]">{label}</span>
        <span className="text-[13px] text-[var(--color-text)] font-mono tabular-nums font-bold">{value}{unit}</span>
      </div>
      <input type="range" min={min} max={max} value={value} onChange={e => onChange(Number(e.target.value))}
        style={{ background: `linear-gradient(to right, var(--color-green) ${pct}%, var(--color-border) ${pct}%)` }} />
      <div className="flex justify-between mt-0.5">
        <span className="text-[10px] text-[var(--color-text-faint)]">{left}</span>
        <span className="text-[10px] text-[var(--color-text-faint)]">{right}</span>
      </div>
    </div>
  )
}

export default App
