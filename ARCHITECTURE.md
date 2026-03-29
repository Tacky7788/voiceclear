# VoiceClear — アーキテクチャ設計書

## 概要
「馬鹿でも簡単にいい声になる」配信向けAI音声強化スタンドアロンアプリ。
Tauriデスクトップアプリ。VB-CABLE経由で全アプリ（OBS/Discord/Zoom）に対応。

## 競合ポジション
「無料 × AI声質改善 × GPU不要 × リアルタイム × 全アプリ対応」= **競合ゼロ**

---

## 技術スタック

| レイヤー | 技術 |
|---------|------|
| UI | React + TypeScript + Tailwind CSS |
| デスクトップフレーム | Tauri v2 |
| 音声キャプチャ/出力 | cpal crate (WASAPI backend) |
| AI音声強化 | deep_filter crate (DeepFilterNet3, Tract推論) |
| DSP処理 | 自前Rust実装（OBSプラグイン版からポート） |
| 仮想デバイス | VB-CABLE（ユーザーインストール） |

---

## 音声パイプライン

```
[マイク] ──cpal capture──→ [Ring Buffer (入力)]
                                │
                          [AI Thread]
                                │
                    ┌───────────┴───────────┐
                    │                       │
              [DeepFilterNet3]        (bypass時スキップ)
              ノイズ除去+残響除去
                    │
              [DSP Chain]
              HPF 80Hz
              → EQ (3バンド)
              → コンプレッサー
              → デエッサー（スプリットバンド）
              → リミッター（ルックアヘッド）
                    │
                    ▼
            [Ring Buffer (出力)]
                    │
                    ▼
        [VB-CABLE Input] ──cpal playback──→ OBS/Discord/Zoom
```

### 処理フロー詳細

1. **cpal入力ストリーム**: マイクから48kHz/mono/f32でキャプチャ
2. **入力リングバッファ**: lock-freeリングバッファ（crossbeamまたはrb crate）
3. **AIスレッド（専用）**:
   - リングバッファから480サンプル（10ms）ずつ読み出し
   - DeepFilterNet3で処理（フレームサイズ480サンプル、48kHz）
   - DSPチェーンで後処理
   - 出力リングバッファに書き込み
4. **cpal出力ストリーム**: VB-CABLEデバイスに48kHz/mono/f32で出力

### レイテンシバジェット

| 処理 | レイテンシ |
|------|----------|
| cpal入力バッファ | ~5ms |
| DeepFilterNet3 | 40ms（アルゴリズム遅延） |
| DSPチェーン | <1ms |
| cpal出力バッファ | ~5ms |
| VB-CABLE通過 | ~1ms |
| **合計** | **~52ms** |

配信用途では問題なし（OBS自体が数百msのエンコード遅延がある）。

---

## DeepFilterNet3 統合

### 使用方法: deep_filter crate（公式推奨）

```toml
# Cargo.toml
[dependencies]
deep_filter = { git = "https://github.com/Rikorose/DeepFilterNet", subdirectory = "libDF", features = ["tract", "default-model"] }
```

- `default-model` featureでONNXモデルがバイナリに埋め込まれる（配布が楽）
- 内部はTract（純Rust ONNX実装）。ONNX Runtimeは不要
- GPU不要。CPUのみでRTF 0.19（i5-8250Uでも余裕）

### APIの使い方

```rust
use deep_filter::{DfParams, DfTract, RuntimeParams};

let params = DfParams::default();
let runtime_params = RuntimeParams::default_with_ch(1); // mono
let mut model = DfTract::new(params, &runtime_params).unwrap();

// 480サンプルずつ処理（in-place）
let mut frame = vec![0f32; 480];
let lsnr = model.process(&mut frame).unwrap();
// frameが強化された音声に上書きされる
```

### AI統合の現実的ルート（2026-03-28更新）

**deep_filter crateはmainブランチがtract互換性問題でビルド不可。**
代替: **GTCRN (48.2Kパラメータ) via ort crate**

モデルファイル: `models/gtcrn_simple.onnx` (524KB)

#### GTCRNテンソル仕様
| テンソル | 形状 | 説明 |
|---------|------|------|
| `mix` (入力) | `[1, 257, 1, 2]` | STFT 257ビン × 1フレーム × Re/Im |
| `conv_cache` (入力) | `[2, 1, 16, 16, 33]` | 畳み込みキャッシュ |
| `tra_cache` (入力) | `[2, 3, 1, 1, 16]` | Transformerキャッシュ |
| `inter_cache` (入力) | `[2, 1, 33, 16]` | 中間キャッシュ |
| `enh` (出力) | `[1, 257, 1, 2]` | 強化STFT Re/Im |
| `*_cache_out` (出力) | 入力と同形 | 次フレームのキャッシュ |

- **ステートフル**: キャッシュを毎フレームフィードバック
- **STFT**: 512点FFT（257ビン）、16kHz
- 初期キャッシュ: 全ゼロ

#### 実装方針
```rust
// Cargo.toml
ort = { version = "2.0", features = ["copy-dylibs"] }

// processor.rs での使い方
// 1. 48kHz→16kHzリサンプリング
// 2. 512点STFTでスペクトル化
// 3. GTCRN推論（キャッシュ保持）
// 4. iSTFTで波形に戻す
// 5. 16kHz→48kHzリサンプリング
```

DeepFilterNet3モデル（enc/erb_dec/df_dec）も`models/`に配置済み（8.3MB）。
deep_filter crateが修正されたらそちらに切り替え可能。

#### GTCRN AI統合の実装手順
1. `ort` crateをCargo.tomlに追加
2. `src/audio/ai_denoise.rs` を新規作成
   - ort::Sessionでgtcrn_simple.onnxをロード
   - STFT（512点FFT、ホップ256、16kHz）でスペクトル化
   - GTCRN推論（キャッシュをフレーム間で保持）
   - iSTFTで波形に戻す
3. processor.rsでAIモード時にai_denoise経由で処理
4. 48kHz→16kHzリサンプリング → GTCRN → 16kHz→48kHzリサンプリング

#### Codex評価（2026-03-28）
- GTCRN via ortが最もシンプル（1モデル、MIT、16kHz）
- DeepFilterNet3のONNX直接使用は3モデル+STFT+ERB+状態管理で複雑すぎる
- v0.1はDSPのみ、v0.2でGTCRN統合が現実的

### AIモード時のDSPチェーン変更
- **ゲート/エキスパンダーを無効化**（AIがノイズ消すから不要）
- HPFは維持（超低域のDCオフセット対策）
- EQ/コンプ/デエッサー/リミッターは維持（声の整形はAIの領域外）

---

## DSPチェーン（OBSプラグイン版からポート）

Codex A-評価済みのCコードをRustに移植:

| モジュール | 機能 | 元ファイル |
|-----------|------|-----------|
| `biquad.rs` | パラメトリックEQ（HPF/LS/Peak/HS） | dsp/biquad.c |
| `compressor.rs` | コンプ（ステレオリンク対応） | dsp/compressor.c |
| `limiter.rs` | ルックアヘッドブリックウォールリミッター | dsp/limiter.c |
| `deesser.rs` | スプリットバンドデエッサー | dsp/deesser.c |
| `gate.rs` | エキスパンダー（ヒステリシス+ホールド） | dsp/gate.c |

### プリセット（Codex+プロ推奨値に修正済み）

| プリセット | Low EQ | Mid EQ | High EQ | Comp |
|-----------|--------|--------|---------|------|
| 雑談配信 | 250Hz -2.5dB | 3kHz +2.5dB | 8.5kHz +0.5dB | -20dB 3:1 |
| ゲーム実況 | 220Hz -3dB | 3.5kHz +3dB | 8.5kHz +1dB | -18dB 4:1 |
| 歌配信 | 200Hz -1.5dB | 2.5kHz +1.5dB | 10kHz +1dB | -22dB 2.5:1 |
| ASMR | 140Hz +1dB | 1.5kHz +0.5dB | 6kHz -1.5dB | -28dB 2:1 |
| 会議 | 300Hz -3dB | 2.5kHz +3dB | 7kHz +0.5dB | -18dB 4:1 |

---

## VB-CABLE連携

### デバイス列挙と選択（cpal）

```rust
use cpal::traits::{DeviceTrait, HostTrait};

let host = cpal::default_host();

// 入力デバイス（マイク）一覧
for device in host.input_devices().unwrap() {
    println!("Input: {}", device.name().unwrap());
}

// 出力デバイス（VB-CABLE含む）一覧
for device in host.output_devices().unwrap() {
    let name = device.name().unwrap();
    if name.contains("CABLE Input") {
        // VB-CABLE発見！ここに出力する
    }
}
```

### VB-CABLEの仕組み
- ユーザーがVB-CABLEをインストールすると2つのデバイスが追加される:
  - **CABLE Input** (再生デバイス): ここに音を流す
  - **CABLE Output** (録音デバイス): OBS/DiscordがここからVoiceClearの音を取る
- VoiceClearは「CABLE Input」に出力するだけ

### 初回セットアップフロー
1. VoiceClearを起動
2. VB-CABLEが未インストールなら案内表示（ダウンロードリンク）
3. 入力マイクを選択
4. 出力先に「CABLE Input」を選択（自動検出）
5. OBS/Discordで「CABLE Output」をマイクに設定

---

## ファイル構成

```
voice-clear/
├── src-tauri/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs              — Tauriエントリーポイント
│   │   ├── audio/
│   │   │   ├── mod.rs           — 音声パイプライン管理
│   │   │   ├── capture.rs       — cpal入力ストリーム
│   │   │   ├── playback.rs      — cpal出力ストリーム（VB-CABLE）
│   │   │   ├── processor.rs     — AIスレッド（DF3 + DSP）
│   │   │   └── ring_buffer.rs   — lock-freeリングバッファ
│   │   ├── dsp/
│   │   │   ├── mod.rs
│   │   │   ├── biquad.rs        — パラメトリックEQ
│   │   │   ├── compressor.rs    — コンプレッサー
│   │   │   ├── limiter.rs       — ルックアヘッドリミッター
│   │   │   ├── deesser.rs       — スプリットバンドデエッサー
│   │   │   └── gate.rs          — エキスパンダー
│   │   ├── preset.rs            — プリセット定義
│   │   └── commands.rs          — Tauri IPC コマンド
│   └── tauri.conf.json
├── src/                          — React UI
│   ├── App.tsx
│   ├── components/
│   │   ├── DeviceSelector.tsx    — マイク/出力デバイス選択
│   │   ├── PresetSelector.tsx    — プリセット選択
│   │   ├── IntensitySlider.tsx   — 強度スライダー
│   │   ├── LevelMeter.tsx        — 入力/出力レベルメーター
│   │   ├── AIToggle.tsx          — AI ON/OFF
│   │   └── SetupGuide.tsx        — VB-CABLEセットアップガイド
│   ├── hooks/
│   │   └── useAudioState.ts     — Tauri IPC経由の状態管理
│   └── index.css
├── package.json
├── vite.config.ts
├── ARCHITECTURE.md               — この文書
├── UI-DESIGN.md                  — UI設計書
└── PRD-VoiceClear.md             — 製品要件
```

---

## Tauri IPC コマンド

| コマンド | 方向 | 内容 |
|---------|------|------|
| `list_input_devices` | Rust→JS | 入力デバイス一覧 |
| `list_output_devices` | Rust→JS | 出力デバイス一覧 |
| `start_processing` | JS→Rust | 音声処理開始 |
| `stop_processing` | JS→Rust | 音声処理停止 |
| `set_preset` | JS→Rust | プリセット変更 |
| `set_intensity` | JS→Rust | 強度変更 |
| `set_ai_enabled` | JS→Rust | AI ON/OFF |
| `set_bypass` | JS→Rust | バイパス |
| `get_levels` | Rust→JS | 入力/出力レベル（イベント） |

---

## ビルド・配布

### 開発
```bash
cd voice-clear
npm install
npm run tauri dev
```

### ビルド
```bash
npm run tauri build
# → src-tauri/target/release/bundle/ にインストーラー生成
```

### 配布
- GitHub Releases（.msi / .exe）
- deep_filterのdefault-modelでモデル埋め込み済み → 追加DL不要
- VB-CABLEは別途インストール案内

---

## 競合の仮想オーディオ技術分析（Codex調査結果）

### 各社のアプローチ
| 製品 | 仮想デバイス方式 | 詳細 |
|------|----------------|------|
| NVIDIA Broadcast | **自前署名WDMドライバー** | 独自の仮想マイク/スピーカーエンドポイント |
| Krisp | **自前署名WDMドライバー** | 独自仮想デバイス。60分/日制限で課金 |
| SteelSeries Sonar | **自前署名WDMドライバー** | 4ストリーム分離用の複数仮想デバイス |
| VB-CABLE | **WDMドライバー** | 明示的にドライバーベース。3バッファのパイプ |

### 結論: 自前ドライバーなしの方法
- **仮想マイクを全アプリに公開するには署名済みWDMドライバーが必須**
- ユーザースペースだけではWASAPIループバックキャプチャ等に限定される
- **VB-CABLE前提が現実的な最適解**（MVPレベル）

### レイテンシ実測予測（Codex分析）
| 構成 | レイテンシ |
|------|----------|
| チューニング済み小バッファ | 20-45ms（DSP前） |
| 一般的なWASAPI共有モード | 40-80ms（DSP前） |
| + DeepFilterNet3 | +40ms |
| **実用合計** | **60-100ms** |

VB-CABLEのデフォルト設定で3バッファ分の遅延。受信アプリのキャプチャホップも加わる。
配信用途（OBS自体が数百msエンコード遅延）では問題なし。Discord通話では若干気になる可能性。

---

## 今後のロードマップ

| Phase | 内容 |
|-------|------|
| v0.1 | DSPのみ（AI無し）。VB-CABLE連携。基本UI |
| v0.2 | DeepFilterNet3 AI統合 |
| v0.3 | GTCRN軽量モード追加。マイク自動検出 |
| v1.0 | 自前仮想デバイスドライバー（VB-CABLE不要に） |
| v1.x | マイクプロファイル（特定マイクに最適化EQ） |
