# VoiceClear 深夜作業レポート (2026-03-28 03:56 - 08:00)

## 一晩で完成したもの

### 設計書
- `ARCHITECTURE.md` — 全体設計（音声パイプライン、AI統合、競合分析、レイテンシバジェット）
- `UI-DESIGN.md` — UI設計（カラーパレット、レイアウト、コンポーネント仕様）

### Rustバックエンド (15ファイル)
- DSP 5モジュール: biquad, compressor, limiter(lookahead), deesser(splitband), gate(expander)
- 音声パイプライン: capture, playback, processor, ring_buffer
- AI推論コード: ai_denoise.rs（GTCRN用、現在無効化）
- Tauri IPCコマンド: 8コマンド
- プリセット: 5種（Codex+プロ音響推奨値）

### React UI (7コンポーネント)
- DeviceSelector, LevelMeter, PresetSelector, IntensitySlider, AIToggle, ControlButtons, StatusBar
- ダークUI、380x560px固定

### AIモデル
- GTCRN: `models/gtcrn_simple.onnx` (524KB) ダウンロード済み
- DeepFilterNet3: `models/enc.onnx + erb_dec.onnx + df_dec.onnx` (8.3MB) ダウンロード済み

### Codexレビュー（合計8回実行）
- OBSプラグイン版: C+ → C → A-
- Tauriアプリ版: C+ → 指摘4件修正
- Go/NoGo判定 → 最重要問題修正済み
- プリセット値の音質評価+プロ推奨値への修正

### ビルド
- `voice-clear.exe` (11MB) リリースビルド済み
- warning 0
- Git初期化済み（54ファイル staged）

## rippyがやること

### 1. VB-CABLEインストール
https://vb-audio.com/Cable/ からダウンロード → インストール → PC再起動

### 2. テスト実行
```
voice-clear.exe を起動
→ 入力: 自分のマイク選択
→ 出力: CABLE Input (VB-Audio Virtual Cable) 選択
→ プリセット選んで「開始」
→ OBS or Discordで「CABLE Output」をマイクに設定
→ 声を出して効果確認
```

### 3. 確認ポイント
- [ ] 音が出るか
- [ ] ピッチ/速度がおかしくないか
- [ ] プリセット切り替えで音が変わるか
- [ ] 強度スライダーで効き具合が変わるか
- [ ] バイパスON/OFFで差がわかるか
- [ ] 遅延が気になるレベルか

## 技術的な注意
- 48kHz/mono/f32で動く。マイクが対応してなければデフォルトフォールバック
- リングバッファ100ms（4800サンプル）。遅延蓄積は50ms超でカット
- AI統合はv0.2。今はDSPのみ
