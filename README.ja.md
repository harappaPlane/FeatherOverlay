# vr-overlay

[English](README.md) | 日本語

Pure Rust（`OpenVR` + `Windows Graphics Capture` + `Direct3D 11`）で実装した、Windows 向け超軽量・低遅延 SteamVR デスクトップオーバーレイです。ゲームエンジンや GC のオーバーヘッドを排除し、90 Hz インタラクションループをゼロアロケーションで動作させます。

---

## 主な機能（Phase 1 MVP）

- **ゼロコピー GPU キャプチャ**: Windows Graphics Capture (WGC) → Direct3D 11 `BGRA8` トリプルバッファ → OpenVR `IVROverlay` へ直接転送。`capture_fps`（既定 30 FPS）スロットリングおよび非表示時の自動キャプチャ一時停止に対応。
- **超低遅延・0 アロケーション入力ループ**: 高分解能タイマーによる 90 Hz（アクティブ時）/ 15 Hz（待機時）制御。Pure Rust コア `domain::AppState::tick` は **約 0.16 µs / tick・ヒープ確保 0 回**。Win32 `SendInput` のアトミックバッチ送信、ダブルクリックスナップ、非表示・`VREvent_Quit`・`Ctrl+C`・パニック時の押しっぱなし入力自動解放を実装。
- **マルチモニター・混在 DPI 対応**: プロセス起動最優先処理およびマニフェストでの Per-Monitor DPI Awareness V2（`asInvoker`）、負座標を含む仮想デスクトップ正規化、動的解像度変更追従、WGC `Closed` 切断復旧、ハイブリッド GPU ノート PC 向けの OpenVR 同一 DXGI アダプタ自動選択に対応。
- **デスクトップ操作バー**: デスクトップ直下に配置されるコンパクトなアイコンバー。**操作ロック**（VR ゲーム操作を阻害しない入力透過モード）と**出力モニター選択ドロップダウン**を搭載。
- **手首ウォッチ UI**: 自然な腕時計確認姿勢での自動表示／非表示、壁時計表示、最大 8 デバイス（HMD・左右コントローラー・FBT トラッカー最大 5 台）のバッテリー表示、簡易設定パネルと `config.toml` へのアトミック自動保存に対応。
- **VR ソフトウェアキーボード**: JIS 109 / US 104 配列、ハードウェアスキャンコード送信、Sticky 修飾キー（`Off → OneShot → Locked`）、`半/全`・`Alt+Grave` による IME 切替に対応。
- **設定のライブホットリロード**: バックグラウンド 1 秒ポーリング + ロックフリー `ArcSwap` により、`config.toml` 編集を再起動なしで即時反映。

---

## 動作要件

- **OS**: Windows 10 (1803 以降) または Windows 11 (x64)
- **VR ランタイム**: SteamVR (OpenVR)
- **ビルド環境**: Rust (stable, Edition 2024) + Visual Studio 2022 C++ Build Tools (MSVC `x64`)
- **ランタイム DLL**: 64-bit 版 `openvr_api.dll`（[OpenVR SDK](https://github.com/ValveSoftware/openvr) より入手）

---

## ビルド手順

**Visual Studio x64 Native Tools Command Prompt**（または `vcvars64.bat` を読み込み、Git for Windows の `/usr/bin/link.exe` より先に MSVC `link.exe` が解決される環境）で実行してください：

```powershell
cargo build --release
```

ビルド完了後、`target\release\vr-overlay.exe` が生成されます。

### 品質ゲート・ベンチマーク実行

```powershell
# 全品質ゲート（fmt / clippy -D warnings / 全テスト / zero_alloc / ファイル行数上限）
powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1

# ホットパス計測ベンチマーク（domain::AppState::tick）
cargo bench -p domain --bench tick_bench
```

---

## 配布ディレクトリ構成とセットアップ

`assets/manifest.vrmanifest` は `assets/` からの相対パス（`../vr-overlay.exe`）で実行ファイルを参照します。以下のディレクトリ構成で配置してください：

```text
vr-overlay/
├── vr-overlay.exe
├── openvr_api.dll          # 64-bit OpenVR ランタイム DLL（必須）
├── config.toml             # 初回起動時にコメント付きテンプレートから自動生成
├── THIRD_PARTY_NOTICES.md
└── assets/
    ├── manifest.vrmanifest
    ├── actions.json
    ├── bindings_knuckles.json
    ├── bindings_oculus_touch.json
    └── bindings_vive_controller.json
```

### SteamVR 自動起動の登録（任意）

SteamVR を起動した状態で以下を実行します：

```powershell
.\vr-overlay.exe --register-manifest
```

`assets\manifest.vrmanifest` が SteamVR へ登録され、`vr_overlay.desktop_overlay` の自動起動が有効になります。

---

## CLI オプション

| フラグ | 説明 |
| :--- | :--- |
| `--config <path>` | `config.toml` のパスを指定（既定: 実行ファイルと同ディレクトリの `config.toml`） |
| `--register-manifest` | SteamVR マニフェストを登録して自動起動を有効化し終了 |
| `--manifest <path>` | `.vrmanifest` のパスを指定（既定: `assets/manifest.vrmanifest`） |
| `--actions <path>` | `actions.json` のパスを指定（既定: `assets/actions.json`） |
| `--perf-log` | 1,024 ティックごとに処理レイテンシ統計（P50 / P95 / P99 / max）を出力 |
| `-h`, `--help` | ヘルプを表示して終了コード `0` で終了 |
| `-V`, `--version` | バージョンを表示して終了コード `0` で終了 |

---

## 既定のコントローラー操作

| アクション | Oculus Touch | Valve Index Knuckles | HTC Vive Wand |
| :--- | :--- | :--- | :--- |
| **オーバーレイ表示切替** | `X` / `A`（2 回押し） | `A`（2 回押し） | アプリメニュー（2 回押し） |
| **クリック / ドラッグ** | トリガー | トリガー | トリガー |
| **右クリック修飾** | `Y` / `B`（長押し） | `B`（長押し） | トラックパッド押下（長押し） |
| **オーバーレイを掴む** | グリップ（ホバー中） | グリップ握り（ホバー中） | グリップ（ホバー中） |
| **スクロール / 奥行き調整** | サムスティック | サムスティック | トラックパッド位置 |

SteamVR のコントローラーバインド UI（日本語／英語対応）から自由にカスタマイズ可能です。

---

## Phase 1 MVP の既知の制限事項

- **UIPI（管理者権限ウィンドウ）**: `asInvoker`（`uiAccess="false"`）で動作するため、タスクマネージャーや UAC 画面など管理者権限で動作するウィンドウへの `SendInput` は Windows の UIPI によりブロックされます。
- **HDR ディスプレイ**: キャプチャ形式は `BGRA8`（`B8G8R8A8UIntNormalized`）固定のため、HDR 有効モニターでは白飛び等が発生する場合があります。
- **レガシー入力方式のゲーム**: 標準の Win32 カーソル／スキャンコード入力を経由しない一部の排他フルスクリーンゲームでは入力が反応しない場合があります。
- **平面表示のみ**: 曲面オーバーレイ表示および P2P ネットワーク配信（Phase 2）は Phase 1 MVP の対象外です。

---

## ライセンス

**Apache License, Version 2.0** のもとで公開されています。OpenVR SDK（3-Clause BSD）および利用クレートのライセンス表記は [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) を参照してください。

本ソフトウェアは Apache License 2.0 に基づき無保証（AS IS）で提供されます。不具合報告・要望は GitHub Issues にて受け付けます（実装には AI コーディング支援を活用しています）。
