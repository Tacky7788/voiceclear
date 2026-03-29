# VoiceClear

**馬鹿でも簡単にいい声になる** - 配信者向けAI音声強化アプリ

プリセットを選ぶだけで、安いUSBマイクでもプロっぽい声に。GPU不要、リアルタイム処理。

## 特徴

- **ワンクリック声質補正** - プリセット選ぶだけ（雑談/ゲーム/歌/ASMR/会議）
- **GPU不要** - CPU処理のみ。RTXグラボ不要
- **全アプリ対応** - OBS、Discord、Zoom、ゲーム内VC全部で使える
- **リアルタイム** - 遅延約50ms。配信に十分
- **AI対応予定** - v0.2でAIノイズ除去+残響除去を追加

## 仕組み

```
マイク → VoiceClear → VB-CABLE → OBS/Discord/Zoom
```

VoiceClearが声をリアルタイムで補正して、VB-CABLEの仮想マイクに出力します。

### DSP処理チェーン
1. **HPF** (80Hz) - ポップノイズ除去
2. **3バンドEQ** - 声の帯域バランス調整
3. **エキスパンダー** - 無音時のノイズを自然に減衰
4. **コンプレッサー** - 音量差を均一化
5. **デエッサー** - サ行のシャリシャリを抑制（高域のみ）
6. **リミッター** - 1.5ms先読みで絶対に音割れしない

## セットアップ

### 必要なもの
- Windows 10/11
- [VB-CABLE](https://vb-audio.com/Cable/) (無料)

### 手順
1. [VB-CABLE](https://vb-audio.com/Cable/) をインストール
2. VoiceClear を起動
3. 入力マイクを選択
4. 出力先に「CABLE Input」を選択
5. OBS/Discordで「CABLE Output」をマイクに設定
6. プリセットを選んで「開始」

## 開発

### 技術スタック
- **フロントエンド**: React + TypeScript + Tailwind CSS
- **バックエンド**: Rust (Tauri v2)
- **音声処理**: cpal (WASAPI) + 自前DSP
- **AI (v0.2)**: GTCRN via ONNX Runtime

### ビルド

```bash
# 開発
npm install
npm run tauri dev

# リリースビルド
npm run tauri build
```

### 必要な開発環境
- Node.js 18+
- Rust 1.70+
- Visual Studio 2022 (C++ workload)

## ロードマップ

- [x] v0.1 - DSP処理 + VB-CABLE連携 + 基本UI
- [ ] v0.2 - AIノイズ除去 (GTCRN)
- [ ] v0.3 - 軽量AIモード + マイク自動検出
- [ ] v1.0 - 自前仮想デバイスドライバー (VB-CABLE不要に)

## ライセンス

MIT
