<p align="center">
  <img src="assets/logo/banner.png" alt="FeatherOverlay — A lightweight desktop overlay for SteamVR" width="760">
</p>

# FeatherOverlay (vr-overlay)

[English](README.md) | 日本語

Pure Rust（`OpenVR` + `Windows Graphics Capture` + `Direct3D 11`）で実装した、Windows 向け超軽量・低遅延 SteamVR デスクトップオーバーレイです。ゲームエンジンや GC のオーバーヘッドを排除し、90 Hz インタラクションループをゼロアロケーションで動作させます。

---

## 主な機能（Phase 1 MVP）

- **ゼロコピー複数ウィンドウ GPU キャプチャ**: 起動時は 0 枚スタート（GPU/WGC 負荷ゼロ）。最大 8 枚のデスクトップウィンドウ間で同一モニター（`HMONITOR`）の WGC セッション＋D3D11 `BGRA8` トリプルバッファを `MonitorCaptureHub` によりゼロコピー共有し、参照中ウィンドウの最大 FPS で同期稼働・削除時の個別 FPS 自動復帰・全削除時の WGC 自動解放を行います。
- **超低遅延・0 アロケーション入力ループ**: 高分解能タイマーによる 90 Hz（アクティブ時）/ 15 Hz（待機時）制御。Pure Rust コア `domain::AppState::tick` は **1 µs 未満 / tick・ヒープ確保 0 回**。Win32 `SendInput` のアトミックバッチ送信、ダブルクリックスナップ、非表示・`VREvent_Quit`・`Ctrl+C`・パニック時の押しっぱなし入力自動解放を実装。
- **マルチモニター・混在 DPI 対応**: プロセス起動最優先処理およびマニフェストでの Per-Monitor DPI Awareness V2（`asInvoker`）、負座標を含む仮想デスクトップ正規化、3 フレーム遅延解放付きの動的解像度変更追従、WGC `Closed` 切断復旧、ハイブリッド GPU ノート PC 向けの OpenVR 同一 DXGI アダプタ自動選択に対応。
- **デスクトップ操作バー（固定 `640×480`）**: 各ウィンドウ直下に配置される 3 ボタン操作バー。**個別操作ロック**（VR ゲーム操作を阻害しない入力透過モード、バーの解除・削除は継続操作可能）、**統合ウィンドウ設定ポップオーバー**（モニター選択・FPS 30/60/90・透過度 10%〜100% 1% 刻みスライダー〔ドラッグ中即時反映・ドロップ時原子的保存〕）、**ウィンドウ削除**を搭載。
- **手首ウォッチ UI（`512×620` 2 枚分離プレート）**: 自然な腕時計確認姿勢での自動表示／非表示（50°/65° ヒステリシス）、分更新のみ部分転送する時計表示（`Sora` + 公式フル版 `IBM Plex Sans JP`）、透明隙間パススルー、非表示中保持→視認時 6 秒表示の低バッテリートースト（20%/25% ヒステリシス）、最大 8 デバイスバッテリー一覧、5 ボタン独立ピルドック（`+ 追加`・`表示トグル`・`キーボード`・`正面リセット / 2 列グリッドピッカー`・`設定`）、1 画面 7 行の設定（**言語切替（`日本語` / `English`）** および **VR 入力ブロック**トグル〔既定 OFF〕を含む）を搭載。
- **VR ソフトウェアキーボード（3 サイズ対応）**: JIS / US 配列 × 3 サイズ（`minimum` / `compact` 既定 / `full-size`）、ハードウェアスキャンコード送信、Sticky 修飾キー（`Off → OneShot → Locked`）、`半/全`・`Alt+Grave` による IME 切替に対応。
- **設定・テーマのライブホットリロードと破損保護**: バックグラウンド 1 秒ポーリング + ロックフリー `ArcSwap` により、`config.toml`（`display.initial_monitor`・`ui.language` 等を含む）および `themes.toml`（初期 4 テーマ `charcoal` / `paper` / `stone` / `midnight`、`reduce_transparency`、テーマ連動レーザー色）を再起動なしで即時反映。不正・破損した `config.toml` は UI 操作による上書き保存前に `config.toml.bak` へ生バイト原子退避します。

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
# 推奨: リリースビルド＋assets/・THIRD_PARTY_NOTICES.md・openvr_api.dll を一括同期
powershell -ExecutionPolicy Bypass -File scripts/build_dist.ps1

# 任意の配布ディレクトリへまとめて出力する場合
powershell -ExecutionPolicy Bypass -File scripts/build_dist.ps1 -OutDir dist\FeatherOverlay

# バイナリのみビルドする場合（assets/ や openvr_api.dll は同期されません）
cargo build --release
```

`scripts/build_dist.ps1` は最新の `assets/`・`THIRD_PARTY_NOTICES.md` を `target\release\`（または `-OutDir`）へ同期し、`openvr_api.dll` も自動配置します（`-OpenVrDll`・環境変数 `OPENVR_API_DLL`・リポジトリ直下・`target/` にあるローカル DLL を優先利用し、無ければ固定タグの OpenVR SDK 公式 GitHub から SHA256 検証付きで 64-bit 版を自動取得します）。主なオプション: `-Profile debug`, `-SkipBuild`, `-SkipDownload`。

### 品質ゲート・ベンチマーク実行

```powershell
# 全品質ゲート（fmt / clippy -D warnings / 全テスト / zero_alloc / ファイル行数上限）
powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1

# ホットパス計測ベンチマーク（domain::AppState::tick）
cargo bench -p domain --bench tick_bench
```

---

## 配布ディレクトリ構成とセットアップ

`assets/manifest.vrmanifest` は `assets/` からの相対パス（`../FeatherOverlay.exe`）で実行ファイルを参照します。以下のディレクトリ構成で配置してください：

```text
FeatherOverlay/
├── FeatherOverlay.exe
├── openvr_api.dll          # 64-bit OpenVR ランタイム DLL（必須）
├── config.toml             # 初回起動時にコメント付きテンプレートから自動生成
├── themes.toml             # 初回起動時に自動生成される 4 テーマ定義（1 秒ホットリロード）
├── LICENSE
├── THIRD_PARTY_NOTICES.md
└── assets/
    ├── manifest.vrmanifest
    ├── actions.json
    ├── bindings_knuckles.json
    ├── bindings_oculus_touch.json
    ├── bindings_vive_controller.json
    └── fonts/
        ├── OFL-Sora.txt
        └── OFL-IBMPlexSansJP.txt
```

### SteamVR 自動起動の登録（任意）

SteamVR を起動した状態で以下を実行します：

```powershell
.\FeatherOverlay.exe --register-manifest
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
| **右クリック修飾** | `Y` / `B`（タッチ） | `B`（タッチ） | アプリメニュー（長押し） |
| **オーバーレイを掴む** | グリップ（ホバー中） | グリップ握り（ホバー中） | グリップ（ホバー中） |
| **スクロール / 奥行き調整** | サムスティック | サムスティック | トラックパッド位置 |

- **明示的な操作手切替・誤操作抑止**: 反対の手を向けただけでは操作手は切り替わりません。反対の手でトリガーを押すと 1 回目は操作手の切替のみ（クリック誤発火なし、2 回目でクリック）、グリップは切替と同時に即掴みします。トリガー／グリップ押しっぱなしのままオーバーレイへ進入した場合やトラッキング瞬断復帰時も誤操作を抑止します。
- 既定では `input.block_vr_input = false` のため、ウィンドウや時計にレーザーが当たっていても VR アプリへの入力をブロックしません。
- 手首 UI の **設定** 画面または `config.toml` で **VR 入力ブロック** を有効にすると、操作中の手のトリガー・グリップ・右クリック修飾および掴み中の奥行き調整のみ VR アプリへの入力を遮断します（ホバー中のスクロールと反対の手の入力は引き続き VR アプリへ届きます）。
- SteamVR のコントローラーバインド UI（日本語／英語対応）から自由にカスタマイズ可能です。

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
