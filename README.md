# VoiceClear

AI-powered real-time voice enhancement for streamers.

**ノイズ除去 + 声質改善 + ワンクリック。RTX不要。**

## Features

- **AI Noise Reduction** — DeepFilterNet3 (高品質) / GTCRN (軽量・キーボード音に強い) 切替
- **Pro Broadcast DSP Chain** — EQ, Compressor, De-esser, Gate/Expander, Exciter, Limiter
- **Voice Calibration** — 15秒の録音で声を分析し、DSPを自動最適化
- **Silero VAD** — AIで「今声が出てるか」を判定。スマートなゲーティング
- **AGC** — 入出力音量の自動マッチング
- **Transient Ducker** — キーボード打鍵音のパルスノイズを検出・抑制
- **Monitor** — 処理後の音声をリアルタイムでヘッドホンで確認
- **Auto-start** — アプリ起動と同時に処理開始

## How it works

```
マイク → VoiceClear → VB-CABLE → OBS/Discord/Zoom
```

VB-CABLE（無料の仮想オーディオデバイス）を経由して、すべてのアプリで使えます。

## Requirements

- Windows 10/11
- [VB-CABLE](https://vb-audio.com/Cable/) (無料)
- CPU only（GPU不要）

## Build

```bash
npm install
npx tauri build
```

## Dev

```bash
npx tauri dev
```

## Tech Stack

- **Frontend**: React + TypeScript + Tailwind CSS
- **Desktop**: Tauri v2
- **Audio Capture/Playback**: cpal (WASAPI)
- **AI Noise Reduction**: DeepFilterNet3 (tract), GTCRN (ort/ONNX Runtime)
- **Voice Activity Detection**: Silero VAD (ONNX)
- **DSP**: Custom Rust implementation

## AI Models

| Model | Size | Use |
|-------|------|-----|
| DeepFilterNet3 | 8.3MB | High-quality noise reduction |
| GTCRN | 524KB | Lightweight, keyboard noise |
| Silero VAD | 2.2MB | Voice activity detection |

## License

MIT
