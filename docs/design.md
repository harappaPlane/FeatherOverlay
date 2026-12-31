# 軽量VRデスクトップオーバーレイ詳細設計書（Rust / OpenVR）

- **作成日**: 2026-12-14（最終同期: 2026-12-20 — Phase 1 MVP 実装・品質ゲート全完了）
- **対象システム**: 軽量 VR デスクトップオーバーレイ（XSOverlay 代替・Rust / OpenVR）
- **参照仕様書**: `docs/spec.md`（Google ドキュメント正本：[軽量VRデスクトップオーバーレイ仕様書（Rust / OpenVR）](https://docs.google.com/document/d/1cLpdGObULo5NBFTBMDpFlbzvMf51zyuFcQ2SgdArJk8/edit)）
- **詳細設計書 Google ドキュメント**: [軽量VRデスクトップオーバーレイ詳細設計書（Rust / OpenVR）](https://docs.google.com/document/d/1JZJ-Knkrer6JIkwnPYkOwOoKMH_D_9czNYH_hYt3PXE/edit)
- **実装環境想定**: Windows 10/11 (x64) / Rust (stable, Edition 2024) / Antigravity IDE

## 1. 設計方針とアーキテクチャ原則

### 1.1 Clean Architecture（Functional Core / Imperative Shell）

本システムは、OS API・GPU・OpenVR・ネットワークの副作用を持つ層（Imperative Shell）と、純粋な数学計算・座標変換・状態遷移を担う層（Functional Core）を厳格に分離します。

- **Functional Core（`crates/domain`）**:
  - Windows API・OpenVR・非同期ランタイム・ファイル I/O への依存を一切持たない純粋 Rust クレート。
  - 入力スナップショット（`FrameInput`）と設定（`AppConfig`）を受け取り、起動時に事前確保した再利用コマンドバッファ（`&mut CommandBuffer`）へ副作用コマンド（`AppCommand`）を書き込む決定論的関数として実装する（スタックコピー削減・容量超過パニック防止・定常 0 アロケーション）。
  - これにより、HMD や Windows 実機なしで全コアロジックの単体テストおよびゼロアロケーション検証を可能にする。
- **Imperative Shell（`crates/platform-win`, `crates/vr-openvr`, `crates/net-p2p`, `crates/app`）**:
  - `domain` が出力した `AppCommand` を実際の Win32 `SendInput`・WGC・D3D11・OpenVR `IVROverlay` 呼び出しへ翻訳・実行する。
  - OpenVR 固有型（`HmdMatrix34_t` 等）や Win32 固有型（`RECT`, `HMONITOR` 等）はアダプタ境界で即座に `glam` / `domain` の標準型へ変換し、ドメイン層へ漏洩させない。

### 1.2 ファイルサイズ・モジュール分割規約

Antigravity IDE での保守性および差分ビルド速度を維持するため、全 `.rs` ファイルに以下の行数制限を設けます。

- **ソフト上限**: 200 行 / ファイル
- **ハード上限**: 250 行 / ファイル
- **適用除外**: 静的キー配列データテーブル（`domain/src/keyboard_layout/jis.rs`, `us.rs`）および OpenVR C-API 関数テーブル FFI 定義（`vr-openvr/src/openvr_capi.rs`）
- 責務が肥大化するモジュール（例：`state`, `keyboard_layout`, `capture`, `overlay`）はディレクトリモジュール（`mod.rs` + 機能別サブモジュール）へ分割する。

### 1.3 採用ライブラリ方針（車輪の再発明の回避）

| 用途 | 採用クレート | 適用クレート | 選定理由 |
| :--- | :--- | :--- | :--- |
| 3D 数学・行列・クォータニオン | `glam` | `domain`, `vr-openvr` | SIMD 最適化済み、ゼロアロケーション、`Affine3A` による高速な姿勢変換 |
| 固定長スタック配列 | `arrayvec` | `domain` | ホットパスでヒープ確保なしにモニター一覧等を保持 |
| ロックフリー設定共有 | `arc-swap` | `app`, `platform-win` | 設定ホットリロードおよびリサイズ時バッファ切替のロックフリー化 |
| Windows API / WGC / D3D11 | `windows` | `platform-win`, `app` | Microsoft 公式バインディング（WinRT WGC・D3D11・Win32 `SendInput` 統合） |
| OpenVR バインディング | `libloading`（自前薄型 FFI ラッパー） | `vr-openvr` | OpenVR SDK 公式 `openvr_capi.h` フラット関数テーブルを動的ロードする単一薄型 FFI（〜300 行）。`libclang` 非依存・ABI 衝突回避 |
| 2D UI 描画 | `tiny-skia` (+ `fontdue` 等) | `app`, `vr-openvr` | 軽量・純粋 Rust でのオフスクリーン描画と差分再描画（キーボード＆手首ウォッチ共通） |
| 設定パース・監視 | `serde`, `toml` | `app` | `config.toml` の型安全なデシリアライズ（バックグラウンド 1 秒ポーリング監視・`notify` 非依存で簡素化） |
| ログ・エラー処理 | `tracing`, `thiserror` | 全クレート（`domain` 除く/最小） | 構造化ログと明示的なエラー型定義 |
| テスト・ベンチマーク | `dhat`, `criterion` | `dev-dependencies` | ホットパス 0 アロケーション検証および P99 レイテンシ計測 |
| P2P / 非同期（Phase 2） | `webrtc` (`webrtc-rs`), `tokio`, `tokio-tungstenite` | `net-p2p` | 純粋 Rust WebRTC 実装による導入コスト削減、ワーカースレッド完全隔離 |

## 2. クレート構成・依存グラフ・ディレクトリ設計

### 2.1 クレート依存グラフ

```text
                +------------------+
                |    crates/app    |  (Composition Root / メインループ / 設定監視)
                +--------+---------+
                         |
       +-----------------+-----------------+------------------+
       v                 v                 v                  v
+--------------+  +--------------+  +--------------+   +---------------+
| platform-win |  |  vr-openvr   |  |   net-p2p    |   | crates/domain |
| (WGC/D3D11/  |  | (IVROverlay/ |  | (Phase 2:    |   | (Functional   |
|  SendInput)  |  |  IVRInput)   |  |  WebRTC/CF)  |   |  Core)        |
+------+-------+  +------+-------+  +------+-------+   +-------+-------+
       |                 |                 |                   ^
       +-----------------+-----------------+-------------------+
              (すべて crates/domain の型にのみ依存。app が具象型を仲介)
```

- **依存ルール**:
  - `domain` は `glam`, `arrayvec`, `serde`（任意）のみに依存し、他のワークスペースクレートへ依存しない。過剰な二重抽象化となるポートトレイト（`ports.rs`）は廃止し、`app` が `platform-win` および `vr-openvr` の具象アダプタを直接呼び出す。
  - `platform-win`, `vr-openvr`, `net-p2p` は互いに直接依存しない（D3D11 テクスチャポインタの受け渡しは `app` が仲介する）。

### 2.2 ファイル構成と責務・行数予算（ソフト 200 行 / ハード 250 行）

```text
vr-overlay/
├── Cargo.toml                          # Workspace 定義 (resolver = "2")
├── LICENSE                             # Apache License 2.0
├── THIRD_PARTY_NOTICES.md              # OpenVR SDK (3-Clause BSD) 等
├── config.example.toml                 # デフォルト設定テンプレート
├── assets/
│   ├── manifest.vrmanifest             # SteamVR 自動起動マニフェスト
│   ├── actions.json                    # SteamVR Input Action Manifest
│   ├── bindings_knuckles.json          # Valve Index コントローラー既定バインド
│   ├── bindings_oculus_touch.json      # Quest / Oculus Touch 既定バインド
│   └── bindings_vive_controller.json   # VIVE Wand 既定バインド
├── scripts/
│   └── check_quality.ps1               # fmt / clippy / test / 250行上限チェック
└── crates/
    ├── domain/src/
    │   ├── lib.rs                      # (~40行) 公開モジュール再エクスポート
    │   ├── types.rs                    # (~150行) OverlayId (Wrist追加), Hand, MouseBtn, DeviceBattery, FrameInput
    │   ├── commands.rs                 # (~120行) AppCommand, CommandBuffer (Vec再利用)
    │   ├── config.rs                   # (~180行) AppConfig (WristConfig追加), バリデーション
    │   ├── math.rs                     # (~150行) レイ交差、UV算出、対角サイズ換算、光線ビルボード姿勢
    │   ├── monitor.rs                  # (~150行) VirtualDesktopBounds, 負座標正規化・スケーリング
    │   ├── wrist.rs                    # (~190行) 装着腕相対姿勢、視界法線内積角度判定、UVヒットテスト、簡易設定状態
    │   ├── state/
    │   │   ├── mod.rs                  # (~150行) AppState, tick(), 姿勢復元・手首ウォッチ協調処理
    │   │   ├── pointer.rs              # (~190行) ホバー・ヒステリシス左/右クリック・ドラッグ・ダブルクリックスナップ
    │   │   ├── grab.rs                 # (~130行) グラブ開始/追従/終了・奥行きオフセット調整
    │   │   ├── keyboard.rs             # (~170行) Sticky 修飾キー状態遷移・安全解放ロジック
    │   │   └── remote_peers.rs         # (~140行) [Phase 2] リモート参加者・サブオーバーレイ配置状態
    │   └── keyboard_layout/
    │       ├── mod.rs                  # (~100行) KeyDef, KeyKind, KeyboardLayout 選択・ヒットテスト
    │       ├── jis.rs                  # (例外) JIS 106/109 配列静的定義
    │       └── us.rs                   # (例外) US 104 配列静的定義
    ├── platform-win/src/
    │   ├── lib.rs                      # (~40行) モジュール公開
    │   ├── error.rs                    # (~80行) PlatformError (DeviceLost, MonitorLost 等)
    │   ├── d3d.rs                      # (~150行) ID3D11Device 初期化・Multithread保護・デバイスロスト検知
    │   ├── monitor_enum.rs             # (~140行) EnumDisplayMonitors, HMONITOR/仮想デスクトップ矩形取得
    │   ├── capture/
    │   │   ├── mod.rs                  # (~140行) WgcCapturer 公開API・モニター切替・再構築
    │   │   ├── frame_pool.rs           # (~180行) FrameArrived コールバック・動的リサイズ・Recreate
    │   │   └── triple_buffer.rs        # (~160行) WGC書込/最新完了/表示中 3枚管理・ロックフリースワップ
    │   ├── input.rs                    # (~170行) Win32 SendInput (絶対座標マウス・ホイール・ScanCode バッチ送信)・Drop安全解放
    │   ├── timer.rs                    # (~90行) CreateWaitableTimerEx 高精度スリープ制御
    │   └── codec/                      # [Phase 2]
    │       ├── mod.rs                  # (~80行) HW エンコーダ/デコーダ共通管理
    │       ├── encoder.rs              # (~190行) Media Foundation 1パス HW エンコード (D3D11共有)
    │       ├── decoder.rs              # (~190行) D3D11VA デコード
    │       └── color_convert.rs        # (~150行) ID3D11VideoProcessor 双方向色変換 (BGRA8↔NV12) ゼロコピー
    ├── vr-openvr/src/
    │   ├── lib.rs                      # (~40行) モジュール公開
    │   ├── openvr_capi.rs              # (例外) openvr_capi.h 動的ローダー・フラット関数テーブル
    │   ├── context.rs                  # (~150行) VR_Init リトライ・VREvent_Quit・VR_Shutdown
    │   ├── battery.rs                  # (~120行) 低頻度 (10〜30s) バッテリー/充電取得・固定長配列化
    │   ├── overlay/
    │   │   ├── mod.rs                  # (~180行) OverlayManager (デスクトップ/キーボード/手首ウォッチ/リモート管理)
    │   │   ├── texture.rs              # (~120行) SetOverlayTexture / Bounds / ColorSpace 転送
    │   │   └── laser.rs                # (~120行) 固定長剛体クワッド＋UVクロップ方式による光線描画
    │   ├── input/
    │   │   ├── mod.rs                  # (~160行) VrInputAdapter (ActionSet 切替・UpdateActionState)
    │   │   └── pose.rs                 # (~130行) HmdMatrix34_t → glam::Affine3A 変換・コントローラー姿勢取得
    │   └── keyboard_renderer.rs        # (~180行) tiny-skia ベーステクスチャ生成・キー単位差分更新
    ├── net-p2p/src/                    # [Phase 2]
    │   ├── lib.rs                      # (~50行) Tokio ワーカースレッド起動・チャネル境界・Web UI 起動
    │   ├── signaling.rs                # (~180行) Cloudflare Workers/DO WebSocket クライアント
    │   ├── turn_auth.rs                # (~110行) 短寿命 TURN クレデンシャル取得・更新
    │   ├── peer_mesh.rs                # (~190行) webrtc-rs フルメッシュ (最大6名) 接続管理
    │   ├── bandwidth.rs                # (~140行) 全ピア最小帯域算出・PLI スロットリング (1〜2s)
    │   ├── media_bridge.rs             # (~160行) エンコード済みNAL複製送信・受信ストリーム引き渡し
    │   └── web_server.rs               # (~130行) ローカル Web UI (127.0.0.1:0) ルーム作成/参加 API
    └── app/src/
        ├── main.rs                     # (~120行) 初期化 (Per-Monitor DPI V2 宣言)・パニックフック・トップレベル実行
        ├── runtime.rs                  # (~180行) メインループ (遅延解放キュー・入力/描画協調)
        ├── config_watcher.rs           # (~140行) バックグラウンド1秒ポーリング・原子的書き戻し・自己リロード抑止
        ├── wrist_ui.rs                 # (~190行) tiny-skia ベース手首ウォッチ (時計/残量/ランチャー/簡易設定) 差分描画
        └── command_executor.rs         # (~180行) AppCommand → platform-win / vr-openvr / wrist_ui ディスパッチ
```

### 2.3 アーキテクチャ結合方式（過剰抽象化の排除）

設計シンプル化のため、二重抽象化となっていた `domain/src/ports.rs` トレイトを廃止します。純粋計算層（`crates/domain`）は入出力データ構造（`FrameInput`, `AppCommand`）のみを定義し、Composition Root である `crates/app` が `platform-win` および `vr-openvr` の具象アダプタを直接呼び出してコマンド列を実行します。

## 3. ドメインモデル・座標系・コマンド列設計（`crates/domain`）

### 3.1 座標系規約

- **OpenVR ワールド空間**: 右手座標系（`+X`: 右、`+Y`: 上、`-Z`: 前方）、単位はメートル。基準空間は `TrackingUniverseStanding`。
- **オーバーレイローカル平面**: ローカル原点 `(0, 0, 0)` を中心とし、法線は `+Z`（ユーザー向き）。幅 `W`（m）、高さ `H = W / aspect`（m）。
  - UV 座標 `(u, v)` は D3D11 上原点に一致させ、`u ∈ [0.0, 1.0]`（左→右）、`v ∈ [0.0, 1.0]`（上→下）とする。
  - ローカル交点 `(lx, ly, 0)` から UV への変換:
    - `u = (lx / W) + 0.5`
    - `v = 0.5 - (ly / H)`
  - 交差成立条件: レイ進行係数 `t > 0.0` かつ `0.0 <= u <= 1.0` かつ `0.0 <= v <= 1.0`。

### 3.2 主要データ構造（ゼロアロケーション対応）

```rust
use glam::{Affine3A, Vec2, Vec3};

pub const MAX_MONITORS: usize = 8;
pub const MAX_TRACKED_DEVICES: usize = 8;
pub const INITIAL_COMMAND_CAPACITY: usize = 64;

/// 起動時に 1 回確保し毎ティック clear() して再利用するコマンドバッファ（0 アロケーション・容量超過パニック防止）
pub type CommandBuffer = Vec<AppCommand>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverlayId {
    Desktop(WindowId),
    DesktopBar(WindowId),
    Keyboard,
    Wrist,
    WristMedia,
    WristBattery,
    WristToast,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseBtn {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceRole {
    Hmd,
    LeftController,
    RightController,
    Tracker(u8),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DeviceBattery {
    pub present: bool,
    pub level: f32,       // 0.0 ..= 1.0
    pub is_charging: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ControllerSample {
    pub valid: bool,
    pub pose: Affine3A,           // ワールド空間でのコントローラー姿勢
    pub trigger_value: f32,       // 0.0 ..= 1.0
    pub right_click_mod: bool,    // A/X タッチ等
    pub grab_pressed: bool,       // グリップ押下
    pub stick: Vec2,              // サムスティック (-1.0 ..= 1.0)
    pub toggle_overlay: bool,     // 立ち上がりエッジ検知用
    pub toggle_keyboard: bool,
    pub switch_monitor: bool,     // B/Y ボタン長押し等
    pub reset_overlay_pose: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct FrameInput {
    pub now_ms: u64,
    pub dt_secs: f32,
    pub hmd_pose: Affine3A,
    pub left: ControllerSample,
    pub right: ControllerSample,
    pub batteries: [DeviceBattery; MAX_TRACKED_DEVICES],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WristButtonAction {
    AddWindow,
    ToggleDesktop,
    ToggleKeyboard,
    ResetPose,
    ToggleMediaPlayer,
    ToggleSettings,
    ToggleBatteryDetail,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppCommand {
    MoveMouseAbs { x: i32, y: i32 },
    MouseButton { button: MouseBtn, pressed: bool },
    MouseWheel { delta: i32 },
    KeyScanCode { scancode: u16, extended: bool, pressed: bool },
    ReleaseAllInputs,
    SetOverlayTransform { target: OverlayId, transform: Affine3A },
    SetOverlayTransformTrackedDevice { target: OverlayId, role: DeviceRole, transform: Affine3A },
    SetOverlayVisible { target: OverlayId, visible: bool },
    SetOverlayWidth { target: OverlayId, width_meters: f32 },
    SetOverlayAlpha { target: OverlayId, alpha: f32 },
    UpdateLaser { hand: Hand, visual: LaserVisual },
    SetHighPriorityActionSet { active: bool },
    AttachWindowMonitor { window_id: WindowId, monitor_idx: usize, fps: u32 },
    DetachWindow { window_id: WindowId },
    SetWindowFps { window_id: WindowId, fps: u32 },
    SetKeyboardLayout { kind: KeyboardLayoutKind, size: KeyboardSize },
    RedrawKeyboardKey { key_idx: u8, state: KeyVisualState },
    RedrawKeyboardFull,
    RedrawWristUi,
    RedrawWristMedia,
    RedrawWristBattery,
    RedrawWristToast,
    RedrawDesktopBar(WindowId),
    RedrawSettings,
    SelectTheme { index: usize },
    UnblockNotificationApp { index: usize },
    MediaControl(MediaControlCmd),
    SaveConfigAsync,
    CycleTheme,
    TriggerHaptic { hand: Hand, kind: HapticKind },
    DismissOsNotification { os_id: u32 },
}
```

### 3.3 マルチモニター仮想デスクトップ座標正規化（`domain::monitor`）

Windows の仮想スクリーンは、プライマリモニターの左や上にサブモニターがある場合、`SM_XVIRTUALSCREEN` や `SM_YVIRTUALSCREEN` が負値になります。また、混在 DPI 環境で仮想画面ピクセルサイズが歪むのを防止するため、プロセスの起動最優先処理およびアプリケーションマニフェストにて **`SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` を必須適用** します。`SendInput` の `MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK` は仮想スクリーン全体を `[0, 65535]` にマッピングするため、以下の式で正規化します。同一ティック内で移動とクリックが同時に発生した場合は 1 回の `SendInput(&inputs)` バッチとしてアトミック送信します。

```rust
#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub is_primary: bool,
}

#[derive(Debug, Clone)]
pub struct MonitorLayout {
    pub virtual_x: i32,      // SM_XVIRTUALSCREEN
    pub virtual_y: i32,      // SM_YVIRTUALSCREEN
    pub virtual_width: i32,  // SM_CXVIRTUALSCREEN
    pub virtual_height: i32, // SM_CYVIRTUALSCREEN
    pub monitors: ArrayVec<MonitorRect, MAX_MONITORS>,
}

impl MonitorLayout {
    pub fn uv_to_sendinput_abs(&self, monitor_idx: usize, uv: Vec2) -> Option<(i32, i32)> {
        let mon = self.monitors.get(monitor_idx)?;
        let u = uv.x.clamp(0.0, 1.0);
        let v = uv.y.clamp(0.0, 1.0);

        // 1. 仮想デスクトップ上のピクセル座標 (負値になり得る)
        let px_x = mon.left as f64 + u as f64 * (mon.width - 1).max(1) as f64;
        let px_y = mon.top as f64 + v as f64 * (mon.height - 1).max(1) as f64;

        // 2. 仮想デスクトップ原点オフセットを差し引き [0, 65535] へスケーリング
        let denom_x = (self.virtual_width - 1).max(1) as f64;
        let denom_y = (self.virtual_height - 1).max(1) as f64;
        let abs_x = (((px_x - self.virtual_x as f64) * 65535.0) / denom_x).round() as i32;
        let abs_y = (((px_y - self.virtual_y as f64) * 65535.0) / denom_y).round() as i32;

        Some((abs_x.clamp(0, 65535), abs_y.clamp(0, 65535)))
    }
}
```

## 4. 映像キャプチャ・D3D11 トリプルバッファリング・OpenVR パイプライン

### 4.1 D3D11 デバイス初期化とスレッド安全性

1. `D3D11CreateDevice` を `D3D11_CREATE_DEVICE_BGRA_SUPPORT` フラグ付きで初期化（ハードウェアドライバ、`D3D_FEATURE_LEVEL_11_1` / `11_0`）。
2. 取得した `ID3D11Device` から `ID3D10Multithread` を `cast()` し、`SetMultithreadProtected(true)` を **必須実行** する。これにより、WGC ワーカースレッドの `CopyResource` / `Flush` とメインスレッドの `IVROverlay::SetOverlayTexture` / `UpdateSubresource` 間の即時コンテキスト競合を防止する。
3. WinRT `IDirect3DDevice` は `CreateDirect3D11DeviceFromDXGIDevice` でラップし、WGC の `Direct3D11CaptureFramePool::CreateFreeThreaded` に渡す。

### 4.2 WGC セッション初期化

- 対象 `HMONITOR` から `IGraphicsCaptureItemInterop::CreateForMonitor` で `GraphicsCaptureItem` を生成。
- `Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt_device, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, item.Size()?)` でプール生成（BGRA8 固定、HDR トーンマッピングは MVP 対象外）。
- セッションオプション設定:
  - `session.SetIsCursorCaptureEnabled(true)`（OS カーソルを映像に含め、二重カーソルを防止）。
  - `let _ = session.SetIsBorderRequired(false);`（Windows 11 以降で黄色枠を非表示。非対応の Windows 10 ビルドで返るエラーは無視して継続）。

### 4.3 ロックフリー・トリプルバッファリング同期と遅延解放シーケンス

ダブルバッファリングでは OpenVR が現在表示参照中のテクスチャに対して WGC が次回書き込みを行う競合リスクが生じるため、3 枚のテクスチャ（スロット 0: WGC 書込中 / スロット 1: 最新完了 / スロット 2: OpenVR 表示中）を持つ `TripleBufferSlot` を `ArcSwap<TripleBufferSlot>` で保持します。また、CPU/GPU 負荷低減のため、`capture_fps` に基づくフレーム間引き判定は WGC の `FrameArrived` 側で行い、提出間隔に達したフレームのみ `CopyResource` + `Flush` を実行します。

```rust
pub struct TripleBufferSlot {
    pub textures: [ID3D11Texture2D; 3], // BindFlags = SHADER_RESOURCE, Format = B8G8R8A8_UNORM
    pub width: u32,
    pub height: u32,
    pub latest_ready_idx: AtomicUsize,  // WGC が書込完了した最新インデックス (0..3)
    pub dirty: AtomicBool,              // 新規提出可能フレーム存在フラグ
}
```

#### 定常フレーム転送シーケンス

```text
[WGC Worker Thread]                              [Main Thread (input_fps = 90Hz)]
  FrameArrived 発火
    ├─ (now - last_wgc_copy < 1 / capture_fps) なら TryGetNextFrame() 破棄して return
    ├─ frame = TryGetNextFrame()
    ├─ ContentSize() == slot.(width,height) 確認
    ├─ write_idx = (3 - latest_ready_idx - displaying_idx) % 3
    ├─ ctx.CopyResource(&textures[write_idx], &src_tex)
    ├─ ctx.Flush()
    ├─ latest_ready_idx.store(write_idx, Release)
    ├─ dirty.store(true, Release)
    └─ last_wgc_copy = now
                                                   メインループ ティック開始
                                                     ├─ 遅延解放キューの回収 (2〜3フレーム経過分をDrop)
                                                     ├─ オーバーレイ表示中かつ dirty.swap(false, AcqRel) == true か？
                                                     ├─ guard = slot.load()
                                                     ├─ next_display_idx = guard.latest_ready_idx.load(Acquire)
                                                     ├─ SetOverlayTexture(handle, &guard.textures[next_display_idx])
                                                     └─ displaying_idx = next_display_idx
```

- **OpenVR テクスチャ設定**:
  - `Texture_t { handle: tex_raw_ptr, eType: TextureType_DirectX, eColorSpace: ColorSpace_Auto }`
  - `VRTextureBounds_t { uMin: 0.0, vMin: 0.0, uMax: 1.0, vMax: 1.0 }`（D3D11 上原点のため `vMin=0.0, vMax=1.0` で反転不要）。
- **対角サイズ基準と幅算出**: モニター切替時または解像度変更時、WGC の `ContentSize()`（解像度 `w × h`）から `domain` 内で `width_meters = diagonal_meters * w / hypot(w, h)` を算出し、`SetOverlayWidthInMeters` へ反映する（アスペクト比変化時も見た目の視覚的専有面積・対角スケールを一定に保つ）。
- **GPU Use-After-Free 防止（遅延解放キュー）**: 解像度変更やモニター切替で旧バッファを破棄する際、OpenVR 内部および GPU パイプラインでの参照が残存している可能性があるため、旧 `Arc<TripleBufferSlot>` は即座に解放せず、メインスレッド側の遅延解放リングバッファ（キュー）に保持して 3 フレーム以上経過後に安全にドロップするか、`ClearOverlayTexture` 実行後に解放する。

### 4.4 異常系リカバリ設計

| 異常ケース | 検知方法 | リカバリ手順 |
| :--- | :--- | :--- |
| **動的解像度変更** | `FrameArrived` 内で `frame.ContentSize() != slot.(width, height)` を検知 | 1. 新サイズで `ID3D11Texture2D` を 3 枚新規生成し新 `TripleBufferSlot` を作成 2. `ArcSwap::store` でアトミックに差し替え、旧 `Arc` はメインスレッドの遅延解放キューへ投入（3 フレーム経過後に Drop） 3. `frame_pool.Recreate(..., new_size)` を実行 4. 次フレームから新サイズで転送継続 |
| **モニター切断 / 構成変更** | `GraphicsCaptureItem::Closed` イベント発火（主軸検知）、またはバックグラウンド 2 秒周期の `EnumDisplayMonitors` ハッシュ比較不一致検知 | 1. 稼働中 WGC セッション・プールを破棄 2. `EnumDisplayMonitors` で最新一覧を再取得 3. 対象 `HMONITOR` が消失していればプライマリモニター（`index = 0`）へフォールバック 4. WGC セッションを再生成し `domain` の `MonitorLayout` を更新 |
| **D3D11 デバイスロスト** | `GetDeviceRemovedReason() != S_OK`（`DXGI_ERROR_DEVICE_REMOVED` / `DEVICE_RESET`）または OpenVR 転送エラー | 1. WGC セッション・トリプルバッファ・キーボード/手首テクスチャを全破棄 2. バックオフ待機（500ms）後、`ID3D11Device` を再初期化（`SetMultithreadProtected(true)` 再設定） 3. WGC セッションと UI ベーステクスチャを再構築し復帰 |

## 5. OpenVR `IVRInput`・`actions.json`・インタラクションステートマシン

### 5.1 Action Manifest（`assets/actions.json`）設計

非推奨の `GetControllerState` を排し、自前薄型 FFI ラッパー経由で呼び出す `IVRInput` と 2 層の Action Set により SteamVR Input 対応ゲームへの入力リークを抑制します。

- **`/actions/global`（常時有効・低優先度 `nPriority = 0`）**:
  - オーバーレイ非表示中やレーザー未ヒット時でも受け付ける操作（表示切替、キーボード切替、グラブ、モニター切替、正面リセット）。
- **`/actions/overlay_active`（操作アクティブ時のみ有効・高優先度 `nPriority = 0x01000000`）**:
  - ステートマシンが `Hovering`, `ClickingOrDragging`, `Grabbing`, `WristInteracting` のいずれかである間、`UpdateActionState` に含める（オーバーレイ未ヒット時の空間グラブ中であってもサムスティック奥行き調整操作が高優先度で維持される）。これにより、操作中のトリガーやスティック入力が背後の VR ゲーム（VRChat 等）へ貫通するのを抑制する。

```json
{
  "default_bindings": [
    { "controller_type": "knuckles", "binding_url": "bindings_knuckles.json" },
    { "controller_type": "oculus_touch", "binding_url": "bindings_oculus_touch.json" },
    { "controller_type": "vive_controller", "binding_url": "bindings_vive_controller.json" }
  ],
  "action_sets": [
    { "name": "/actions/global", "usage": "leftright" },
    { "name": "/actions/overlay_active", "usage": "leftright" }
  ],
  "actions": [
    { "name": "/actions/global/in/pose_hand", "type": "pose" },
    { "name": "/actions/global/in/toggle_overlay", "type": "boolean" },
    { "name": "/actions/global/in/toggle_keyboard", "type": "boolean" },
    { "name": "/actions/global/in/grab", "type": "boolean" },
    { "name": "/actions/global/in/switch_monitor", "type": "boolean" },
    { "name": "/actions/global/in/reset_overlay_pose", "type": "boolean" },
    { "name": "/actions/overlay_active/in/trigger", "type": "vector1" },
    { "name": "/actions/overlay_active/in/right_click_mod", "type": "boolean" },
    { "name": "/actions/overlay_active/in/scroll_or_depth", "type": "vector2" }
  ]
}
```

※ デフォルトバインド: `right_click_mod` は A/X ボタンの `touch`、`scroll_or_depth` はサムスティック、`grab` はグリップ、`switch_monitor` は SteamVR システム予約ボタンを避けて **B/Y ボタン長押し（またはグリップ＋B/Y）**、`reset_overlay_pose` は HMD 正面呼び戻し用の長押し入力へバインド。

### 5.2 インタラクション・ステートマシン（`crates/domain/src/state/`）

#### 状態定義

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InteractionMode {
    Hidden,
    Idle,
    Hovering {
        hand: Hand,
        target: OverlayId,
        uv: Vec2,
    },
    ClickingOrDragging {
        hand: Hand,
        target: OverlayId,
        button: MouseBtn,
        press_screen_px: (i32, i32),
        is_dragging: bool,
    },
    Grabbing {
        hand: Hand,
        target: OverlayId,
        /// コントローラーローカルでの初期方向単位ベクトル
        local_dir: Vec3,
        /// コントローラーローカルでの初期回転姿勢
        local_rot: glam::Quat,
        /// 現在の配置距離 (m)
        current_dist: f32,
    },
    WristInteracting {
        hand: Hand,            // 操作を行っている手（装着腕とは反対の手）
        hovered_btn: Option<WristButtonAction>,
        pressed_btn: Option<WristButtonAction>,
    },
}
```

#### 状態遷移および詳細ルール

1. **操作ハンド（アクティブハンド）の明示的切替**:
   - 操作する手が切り替わるのは、反対の手がデスクトップウィンドウ・操作バー・VR キーボード・手首ウォッチのいずれかに向けて **トリガーまたはグリップを押した瞬間（立ち上がりエッジ）だけ**。
   - レーザーを当てただけ、操作中の手のレーザーが外れた、または追跡が切れただけでは自動で切り替わらない（時計も同じ。ただし時計を操作できるのは装着腕と反対の手のみ）。
   - 操作中の手がクリック・ドラッグ・掴み・ボタン押下・透過度ドラッグの途中なら、反対の手が押しても切り替えない。
   - 切替の 1 回目の動作：トリガー押下時は **ハンド切替のみ**（クリック・キー入力・ボタン押下は出さず、一度離して引き直したときから入力）。グリップ押下時は **切り替えてそのまま掴む**。
   - 押したままレーザーを当てた場合や、追跡瞬断・未読取状態から復帰した最初のフレームでは、押下中でも立ち上がりエッジを発火させない（一度離すまで抑止）。
2. **ホバー追従（`Hovering`）**:
   - レーザーが `OverlayId::Desktop` にヒット中、トリガー操作なしで毎ティック `MoveMouseAbs` を発行（ただし前回送信座標と同一なら発行スキップ）。
   - 状態が `Hovering`、`ClickingOrDragging`、`Grabbing`、`WristInteracting` のいずれかへ遷移した瞬間、高優先度 Action Set（`/actions/overlay_active`）を有効化する `SetHighPriorityActionSet { active: true }` を発行。いずれからも外れたら `active: false` を発行。
3. **左クリック / ドラッグ（ヒステリシス付き）**:
   - `trigger_value >= config.input.trigger_press_threshold`（デフォルト 0.8）で押下判定。
   - `right_click_mod == false` なら `MouseBtn::Left`、`true` なら `MouseBtn::Right` を確定し、`MouseButton { button, pressed: true }` を発行。
   - 押下中は `trigger_value <= config.input.trigger_release_threshold`（デフォルト 0.6）を下回るまで押下状態を維持（押下中に `right_click_mod` が離されても解放対象ボタンは押下開始時の `button` を維持）。
   - 押下中にレーザーが移動した場合、同一ティック内の `MoveMouseAbs` とボタン状態を 1 つの `SendInput(&inputs)` バッチとして送りドラッグ＆ドロップを実現する。
4. **ダブルクリック座標スナップ**:
   - 直近の左クリック完了/押下時刻 `last_left_click_ms` と仮想スクリーン座標 `last_left_click_px` を保持。
   - 次の左クリック押下時、`now_ms - last_left_click_ms <= config.input.double_click_window_ms`（デフォルト 300ms）かつユークリッド距離 `<= config.input.double_click_snap_radius_px`（デフォルト 12px）を満たす場合、現在のポインター座標ではなく `last_left_click_px` に `MoveMouseAbs` をスナップしてから `LEFTDOWN` を発行する。
5. **スクロール**:
   - `Hovering`（かつ非 `Grabbing`）中、`|stick.y| > config.input.stick_deadzone`（デフォルト 0.15）のとき、累積アキュムレータに `stick.y * scroll_sensitivity * dt_secs` を加算し、整数部（120 単位の `WHEEL_DELTA` またはスムーズスクロール刻み）が閾値を超えたら `MouseWheel { delta }` を発行する。
6. **グラブ移動＆奥行き調整（`Grabbing`）**:
   - `grab_pressed` の立ち上がりエッジで、対象オーバーレイ（ヒット中のオーバーレイ、未ヒット時はメインデスクトップ）をグラブ開始。
   - 相対変換 `rel = controller_pose.inverse() * overlay_transform` を計算し、並進成分 `rel.translation` から初期距離 `base_dist = rel.translation.length()`（ゼロ除算保護として 0.1m 下限）および方向単位ベクトル `local_dir = rel.translation / base_dist`、姿勢回転 `local_rot = Quat::from_affine3(&rel)` を記録。初期の `current_dist = base_dist.clamp(min, max)` とする（開始時に 0.3m 等へ瞬間ワープする現象を完全防止）。
   - グラブ中は毎ティック、`stick.y` に応じて `current_dist = (current_dist + stick.y * grab_depth_speed * dt_secs).clamp(config.input.grab_min_distance, config.input.grab_max_distance)` を更新（スクロールは無効化）。
   - 新しい変換行列: `new_local_rel = Affine3A::from_rotation_translation(local_rot, local_dir * current_dist)` を求め、`new_transform = controller_pose * new_local_rel` を適用。
   - グラブ解除時、その時点の `new_transform` を確定姿勢としてワールド座標を記録・保持する。非表示→再表示時はこの前回固定されたワールド座標をそのまま復元する（初回起動時のみ HMD 正面の一定距離へ配置）。プレイヤーの向きが変わった場合は `reset_overlay_pose` 操作によりいつでも現在 HMD 正面の規定位置へ再出現させることができる。
7. **レーザー光線・着弾インジケーター（`LaserVisual`）**:
   - OpenVR の `SetOverlayWidthInMeters` によるアスペクト比固定制約および非均一スケーリング不可の仕様に対応するため、光線描画には「固定長剛体クワッド＋UV クロップ方式」を採用する。
   - 幅 4mm × 最大長 `MAX_RAY_LENGTH`（4.0m）の固定ジオメトリを持つ剛体 2D ビルボードクワッドをコントローラー先端からレイ方向に配置し、「手前＝光線色 / 奥＝完全透明」のテクスチャを割り当てる。ヒット距離 `L` に応じて `SetOverlayTextureBounds` の UV 範囲（`vMax = L / MAX_RAY_LENGTH`）をクリッピングすることで、メッシュの非均一スケールを行わずに一定の太さのまま着弾点で正確に途切れる光線を描画する。
8. **モニター切替**:
   - `switch_monitor`（手首タップまたは B/Y ボタン長押し等）の立ち上がりエッジで `current_monitor_idx = (current_monitor_idx + 1) % monitor_count` を計算し、`SwitchMonitor { index }` コマンドを発行。
9. **手首ウォッチ UI（Wrist Overlay）インタラクション**:
   - **視線角度判定による自動開閉（ヒステリシス付き）**: 装着腕（`config.wrist.hand`）のコントローラー姿勢から手首オーバーレイ法線 `N_wrist` と、手首位置から HMD 位置への視線単位ベクトル `V_to_hmd` の内積 `dot = N_wrist · V_to_hmd` を計算する。表示開始閾値（デフォルト 50°、`cos(50°) ≈ 0.64`）以上で表示化し、非表示化はヒステリシスを設けた閾値（デフォルト 65°、`cos(65°) ≈ 0.42`）未満で行う（手首微振動によるチラつきを完全防止）。
   - **優先レイキャストと入力隔離**: 手首ウォッチが表示状態にあるとき、反対側の手のレーザーが手首ウォッチオーバーレイにヒットした場合、デスクトップオーバーレイへのレイ交差判定より優先して `OverlayId::Wrist` へのホバー・クリック処理を実行する。手首ウォッチ操作中は OS 側へのマウス移動（`MoveMouseAbs`）およびクリック（`MouseButton`）は一切発行しない。
   - **ランチャーアクション**: 各ボタンタップにより、デスクトップ表示トグル、モニター切替（手首タップが主操作、B/Y 長押しは併用維持）、HMD 正面呼び戻し、VR キーボード表示トグル、簡易設定メニュー開閉をトリガーする。
   - **簡易設定メニュー操作**: パネル内で `capture_fps`（30 / 60 / 90 循環）、対角サイズ（±0.1m）、透明度（±0.1）、装着腕（Left / Right）、キーボード配列（JIS / US）を即時変更。メモリ上の `ArcSwap<AppConfig>` を即時更新し、非同期に `SaveConfigAsync` を発行して設定ファイルへ原子的書き戻しを行う。
   - **差分描画トリガー（0 アロケーション維持）**: 手首ウォッチ UI テクスチャは定常フレームでは再描画を行わず、「時刻の秒変化（1 秒に 1 回）」「バッテリー残量/充電状態の変化（10〜30 秒毎）」「ボタンホバー/押下状態の変化」「簡易設定パネルの開閉/数値変更」が発生したティックのみ `RedrawWristUi` を発行し、`tiny-skia` によるオフスクリーン描画および D3D11 へのテクスチャ転送を行う。

## 6. VR キーボード設計（OS 側 IME 委譲方式）

### 6.1 配置・トグル制御

- メインデスクトップオーバーレイの直下（相対オフセット: `Y = -(main_height * 0.5) - max(0.24, kb_height * 0.5 * cos(tilt) + 0.12)m`, `Z = +0.06m`, 右手系 X 軸回転 `-25°` で上向きチルト）に 2 枚目のオーバーレイ `OverlayId::Keyboard` として配置。
- `toggle_keyboard` 操作で表示/非表示を切り替え、非表示化時に必ず Sticky 修飾キーの安全解放を実行する。

### 6.2 レイアウトとハードウェアスキャンコード定義（`domain::keyboard_layout`）

OS のキーボード配列差異による文字化けを防ぐため、Win32 `SendInput` では仮想キーコードではなく **ハードウェアスキャンコード（`KEYEVENTF_SCANCODE`）** を基本とします。`config.toml` の `keyboard.layout`（`"jis"` / `"us"`）に応じて静的配列 `&'static [KeyDef]` を切り替えます。

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModKey {
    Shift,
    Ctrl,
    Alt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Normal,
    Modifier(ModKey),
    ImeToggle,
}

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub id: u8,
    pub label: &'static str,
    pub shift_label: &'static str,
    pub u_min: f32,
    pub v_min: f32,
    pub u_max: f32,
    pub v_max: f32,
    pub scancode: u16,   // IBM PC Set 1 Scan Code
    pub extended: bool,  // KEYEVENTF_EXTENDEDKEY が必要か
    pub kind: KeyKind,
}
```

#### 主要特殊キーのスキャンコードマッピング（Set 1）

| キー種別 | ラベル例 | ScanCode (Hex) | extended | 備考 |
| :--- | :--- | :--- | :--- | :--- |
| 半角/全角 | 半/全 | `0x29` | `false` | JIS 配列の IME トグル（US では `Alt + 0x29` 展開） |
| 無変換 / 変換 | 無変換 / 変換 | `0x7B` / `0x79` | `false` | JIS 専用キー |
| Enter / Backspace / Space | Enter / BS / Space | `0x1C` / `0x0E` / `0x39` | `false` | 共通 |
| Left Shift / Ctrl / Alt | Shift / Ctrl / Alt | `0x2A` / `0x1D` / `0x38` | `false` | Sticky 修飾キー対象 |
| 矢印キー（上/下/左/右） | ↑ / ↓ / ← / → | `0x48` / `0x50` / `0x4B` / `0x4D` | `true` | `KEYEVENTF_EXTENDEDKEY` 必須 |
| Delete / Esc / Tab | Del / Esc / Tab | `0x53` (`ext:true`) / `0x01` / `0x0F` | Del のみ `true` | 共通 |

#### 拡張キー（`KEYEVENTF_EXTENDEDKEY` 必須）一覧

矢印キー（↑ ↓ ← →）に加え、テンキー重複および拡張制御キーである Insert（`0x52`）、Delete（`0x53`）、Home（`0x47`）、End（`0x4F`）、PageUp（`0x49`）、PageDown（`0x51`）、右 Ctrl（`0x1D`）、右 Alt（`0x38`）は送信時に `KEYEVENTF_EXTENDEDKEY` フラグを必須付与する。

- **IME 切替シーケンス（US 配列対応）**: `KeyKind::ImeToggle` 押下時、`config.keyboard.layout == Us` かつ Alt が押されていない場合は、`state/keyboard.rs` にて `Alt DOWN → 0x29 (半/全) DOWN/UP → Alt UP` を連続展開して発行する。
- **通常キー押下・解放ライフサイクル**: キーボード上の通常キーは、トリガー押下判定時に `KeyScanCode { pressed: true }`（KEYDOWN）を発行し、トリガー解放時またはレーザーがキー外へ外れた際に `KeyScanCode { pressed: false }`（KEYUP）を発行する。この通常キーの KEYUP 完了を受けて、`OneShot` 状態にある修飾キーを安全に自動解除（KEYUP）する。

### 6.3 Sticky 修飾キー状態遷移と安全解放

各修飾キー（Shift, Ctrl, Alt）は以下の 3 状態を持ちます。

```text
  [Off] --(1回押し)--> [OneShot] --(2回押し)--> [Locked]
    ^                      |                       |
    |                      | (通常キー入力完了)    | (3回押し / 非表示 / 終了)
    +<---------------------+-----------------------+
           (KEYUP送信)            (KEYUP送信)
```

- **押下時挙動**:
  - `Off -> OneShot`: OS へ `KeyScanCode { pressed: true }` を送信し、キーを「OneShot ハイライト」描画。
  - `OneShot -> Locked`: OS 側へは既に KEYDOWN 済みのため再送せず、キーを「Locked ハイライト」描画。
  - `Locked -> Off`: OS へ `KeyScanCode { pressed: false }` を送信し、通常描画へ戻す。
- **通常キー入力後の自動解除**:
  - 通常キーの KEYDOWN → KEYUP 送信直後、`OneShot` 状態にある全修飾キーを `Off` に戻し、KEYUP コマンドを発行する。
- **多重安全装置（スタックキー防止）**:
  - `WinInputSender` 側でも押下中の修飾キーおよびマウスボタンのビットマスクを保持し、以下の全経路で `release_all_stuck_inputs()` を必ず実行する：
    1. キーボード非表示化時
    2. オーバーレイ全体非表示化時
    3. `VREvent_Quit` 受信時
    4. `WinInputSender::drop()`（正常終了およびパニック巻き戻し時）

### 6.4 `tiny-skia` によるベーステクスチャ生成と差分更新

- 起動時および `keyboard.layout` 変更時に 1 回だけ `1024 × 384` ピクセルの BGRA8 ベース画像を CPU バッファ上にレンダリングし、D3D11 テクスチャ（`D3D11_USAGE_DEFAULT`）へ転送する。
- ホバー・押下・Sticky 状態が変化したキーが発生した場合のみ、対象キーの矩形領域（`dirty_rect`）だけを `tiny-skia` で部分再描画し、`ID3D11DeviceContext::UpdateSubresource` の `D3D11_BOX` 指定で該当矩形のみ GPU テクスチャへアップロードし、`SetOverlayTexture` を呼び出す。定常フレームでキーボード状態に変化がなければ描画コストは完全にゼロとなる。

### 6.5 専用設定パネル（`OverlayId::Settings`）および手首ウォッチ UI 刷新設計

#### 設定パネル（`OverlayId::Settings`）テクスチャ・レイアウト仕様

承認済み参考 HTML モック: `docs/mockups/settings_mockup.html`（設定パネル）/ `docs/mockups/wrist_mockup.html`（手首ウォッチ `512 × 424`）。確定寸法は以下のとおり（HTML を参照しなくてもピクセル単位で再現可能）。

- **テクスチャサイズ**: `1024 × 728 px`（BGRA8 premultiplied alpha、`VR_OVERLAY_FLAG_IS_PREMULTIPLIED = true`）。
  - **メインウィンドウ領域**: `x=0, y=0, w=1024, h=660`、角丸半径 `22px`、`panel_bg` + 上下ガラスシーングラデーション + `1px` ボーダー + 内側上下エッジハイライト（`backdrop-filter` ぼかし・ドロップシャドウなし）。
  - **下部余白（透過・入力パススルー）**: `y=660..680`（ギャップ `20px`）。
  - **下部フローティングオーナメント**: `y=680..728`（高さ `48px`、水平中央揃え）。
    - `×` 閉じる丸ボタン: `38×38`（ヒット判定 `48×48` 確保）、`panel_bg` + `1px` ボーダー。
    - 間隔 `14px`。
    - グラブピルバー: 見た目幅 `148px` × 高さ `12px`（内部インジケーターバー `64×3px`、ヒット判定は高さ `48px`・幅 `176px` で掴みやすく確保）。ホバー時は幅・色を `accent` へ強調。
- **2 ペイン構成（メインウィンドウ `1024 × 660` 内）**:
  - **左サイドバー**: `w=224px`（`x=0..224`）、右端に `1px` 縦区切り線、背景 `surface_muted`。上部にヘッダー（`assets/logo/icon.svg` 由来の FeatherOverlay ベクターロゴ `28×28` + `FeatherOverlay` / 設定サブタイトル）、その下に `config.toml` と 1 対 1 の 7 カテゴリ行（高さ `44px`・角丸 `12px`・モノクロ細線アイコン `stroke-width ~1.7` + ラベル、アクティブ行は `accent` 12% 背景 + `accent` 26% 枠、右端ドットなし）。
    1. `ui`（外観 / Appearance）
    2. `display`（表示 / Display）
    3. `input`（入力 / Input）
    4. `keyboard`（キーボード / Keyboard）
    5. `wrist`（手首 / Wrist）
    6. `notifications`（通知 / Notifications）
    7. `performance`（パフォーマンス / Performance）
  - **右コンテンツペイン**: `w=800px`（`x=224..1024`）。
    - 固定ヘッダー（カテゴリタイトル `21px Medium` のみ。見出し下の 1 行説明文なし、`1px` 下区切り線）。
    - スクロール可能な Grouped Inset List（左右パディング `28px`、カード角丸 `14–16px`、背景 `surface_muted`・**外枠線なし（面の明るさ差のみ）**、行高さ `52px`、行間 `1px` ヘアライン区切り）。
    - コントロール細部: スライダーつまみは白 `#FFFFFF`（+ 薄い暗色ヘアライン枠 `rgba(0,0,0,0.14)`、`paper` テーマでも視認性を確保）、セグメントコントロールは一体型 `surface_muted` コンテナ内に収める。
    - 各カテゴリ末尾に「初期値に戻す（カテゴリ単位）」ボタン（`danger` カラーテキスト）。
    - 右上「保存済み」バッジは**描画しない**（スライダー解放／確定時にサイレント自動保存）。
- **空間配置・操作**:
  - 表示時は毎回 HMD 正面 `1.2m` へスポーン（初期横幅 `0.90m`、`width_meters` はセッション内で維持）。
  - デスクトップ／キーボードと同様にグラブ移動およびスケーリングに対応（右下角に控えめなリサイズグリップ曲線 cues を描画）。
- **ゼロアロケーション境界（Functional Core / Imperative Shell）**:
  - `crates/domain/src/settings/` は `Copy` 値のみを保持（`visible`, `pose`, `width_meters`, `active_category`, `scroll_offset`, `hovered_item`, `active_slider`, `theme_count`, `blocked_apps_count`, `monitor_count`）。`domain::tick` 内でのヒープ確保は 0 回を維持。
  - 動的文字列・色情報（`theme_names`, `theme_swatches: &[(name, panel_rgb, accent_rgb)]`, `blocked_apps`, 接続モニター解像度配列）はレンダリング専用の `SettingsSnapshot` として `ui-renderer` / `app` 側で受け渡し、`AppCommand::SelectTheme { index }` / `AppCommand::UnblockNotificationApp { index }` / `AppCommand::RedrawSettings` / `AppCommand::SaveConfigAsync` のインデックス駆動コマンドで連携。
- **固有 UI コンポーネントと連動ルール**:
  - **テーマピッカー**: `themes.toml` から動的生成。各カードに `ThemeSpec.panel_bg` RGB と `ThemeSpec.accent` RGB の 2 トーン円形スウォッチ（`28×28`、1px 枠）を自動描画。アクティブタイルは `accent` 12% 背景＋枠で示し右端ドットは置かない。カード内左右 `20px` パディング（`SETTINGS_CARD_INNER_X = 272`, `SETTINGS_CARD_INNER_WIDTH = 704`）を他設定行と統一。画像アセット不要でカスタムテーマを追加可能。
  - **`reduce_transparency` と `panel_opacity`**: `reduce_transparency == true` のとき実効アルファが `REDUCE_TRANSPARENCY_MIN_ALPHA (224)` 以上にクランプされるため、`panel_opacity` 行を半透明グレーアウトして操作無効化し、グループフッターに理由を表示。
  - **初期モニター（`display.initial_monitor`）**: 接続モニター（`1..=8`, `MAX_MONITORS = 8`）を折り返しタイルグリッドで配置（1〜3 台: 3 列、4〜8 台: 4 列 × 2 行、横スクロールなし、カード内左右 `20px` パディング統一）。各タイルに番号・解像度・プライマリドットを表示。
  - **キーボードリピート**: `repeat_enabled == false` のときは `repeat_delay_ms` と `repeat_interval_ms` をグレーアウト無効化。`repeat_interval_ms` は ms と秒間回数（例：`50ms（20回/秒）` / `50 ms (20/s)`）を併記。
  - **UI 除外項目（手首オフセット／回転・`wrist.enabled`）**: `wrist.offset_{x,y,z}`・`wrist.rotation_{x,y,z}_deg`・`wrist.enabled` は UI に露出しない（`wrist.enabled` を OFF にすると歯車ボタンが消え VR 内から復帰できなくなるため。`config.toml` では変更可能で、保存時は既存値を維持しカテゴリ初期化時のみデフォルトへリセット）。
  - **ブロック済み通知アプリ（`[notifications].blocked_apps`）**: 一覧表示と `×` 解除のみ（新規追加は通知カードのブロック導線から行う）。
  - **相互依存不変条件の自動クランプ（`domain::settings::clamp`）**:
    - `trigger_release_threshold <= trigger_press_threshold - 0.05`（どちらのスライダーを動かしても反対側を自動クランプ。UI スライダー範囲は操作不能防止のため `press: 0.50..=0.90`, `release: 0.10..=0.85` に制限する一方、`config.toml` / `AppConfig::validate()` は引き続き `press: 0.50..=0.99`, `release: 0.10..=0.94` を許容し、パネルを開いただけや無関係設定の変更では `> 0.90` の値を書き換えない）
    - `grab_min_distance < grab_max_distance`（最低 `0.1m` 差を確保、または反対側を自動クランプ）
    - `wrist.hide_angle_deg >= wrist.show_angle_deg + 5.0`
- **フォントサブセット更新**:
  - `assets/fonts/IBMPlexSansJP-{Regular,Medium}.ttf` はサブセットフォントのため、`assets/locales/{ja,en}.json` に設定画面文言を追加した後、`scripts/subset_fonts.py` で再生成する。

#### 手首ウォッチ UI 刷新（`512 × 424`）仕様

- **テクスチャサイズ**: `512 × 544` → **`512 × 424 px`**（面積 -22.1%）。
  - 上部時計プレート: `x=0, y=0, w=512, h=300`（角丸 `28px`、現行高さを維持）。
  - ギャップ: `y=300..320`（`20px`、透明・入力パススルー）。
  - 下部ドック: `x=0, y=320, w=512, h=104`（角丸 `52px`、ピル型）。
  - 旧下部 `120px` の未使用透明領域（`y=424..544`）を削除。
- **細部調整（改訂版）**:
  1. 下部透明余白 `120px` をカットし `is_wrist_opaque_uv` / `hit_test_wrist` から `WristView::QuickSettings` 分岐を廃止。
  2. `Sora-Light` `92px` 数字と `73.6px` コロン `:` について、コロンを約 `7px` 上方向へ光学補正しつつ**水平中心を `x = 256.0` に固定**（`hh` は `colon_x - 3.0 - w_hh`、`mm` は `colon_x + w_colon + 3.0`）。分が変わっても `hh` と `:` が横に動かない。
  3. 左上日付の配置を `x=28, top=24`（`22px`）へ調整し角丸との余白バランスを改善。
  4. 右下バッテリー表示は充電時も縮小せず **`18px` 統一**。左側の丸ドットを廃止（`--%` フォールバック時もなし）し、残量警告色（`<20%`: `palette.danger`、`<50%`: `palette.warning`、通常・充電時: `palette.text_primary`、不明 `--%`: `palette.text_secondary`）を `%` 文字自体に付与。充電時は `15px` 雷アイコン（`palette.charging`）を `%` の左 `4px` に配置。通常時は枠・背景なしのボーダーレス表示で、ホバー時（`surface_hover`）およびバッテリー詳細サテライト展開時（`accent` 20%）のみカプセル背景でハイライト。
  5. ドック（6 ボタン、うち `ToggleSettings` を含む 4 種がアクティブ状態を持つ）は下部ドットを廃止し、アイコン・塗り・ホバーをドックの上下中央（`cy = fy + fh * 0.5 = 372.0`）へ配置。起動中／展開中は背後にホバーと同じ円（半径 `28px`）を**テーマ `accent` 色・不透明度 14%** で塗りつぶし、アイコンは `accent` 色を維持。アクティブ上にホバー／押下したときは、`surface_hover` / `surface_pressed` を 14% 塗りの上に重ねて明確に見分けられるようにする。

#### 手首バッテリー一覧サテライト（`OverlayId::WristBattery` / `424 × 424`）仕様

- **テクスチャ・グリッド**: `424 × 424 px`、2 列 × 3 行グリッド（タイル `176 × 120 px`、角丸 `18px`、`GRID_X = [20, 212]`、`GRID_Y = [18, 152, 286]`）。4 行以上（7 台以上）のときは右端スクロールバー（`x = 406, y = 18, w = 6, h = 388`）を表示。
- **リングゲージ**: タイル左上から中心 `(50, 60)`、半径 `33px`、線幅 `6.5px`、`LineCap::Round`。右を `0°` として時計回りに `126°` から `288°` 分を描画し、下側（`54°..126°`）を開口させる。
  - 下地トラック: `palette.text_primary` の不透明度 `14%`。
  - 残量アーク: `domain::normalize_battery(bat).1 / 100.0` に応じた角度分を既存の `battery_color`（充電中: `charging`、`<20%`: `danger`、`<50%`: `warning`、`>=50%`: `accent`）で上描き。`0%` のときは下地トラックのみ描画する。
- **中央デバイスアイコン（自作ベクター形状）**: `crates/ui-renderer/src/icons/device_paths.rs` に定義されたオリジナル形状（Tabler Icons 由来ではない）を、`37 × 37 px`・線幅 `1.54px`・`palette.text_primary` でリング中心 `(50, 60)` に配置。スロット対応は `0 = Hmd`、`1 = ControllerLeft`、`2 = ControllerRight`、`3以降 = Tracker`。
- **充電インジケーター**: `is_charging` のときはリング下部の開口中央 `(50, 92)` に小さい `IconId::Bolt`（`16 × 16 px`・線幅 `1.8px`・`palette.charging`）を描画する。
- **右側 2 行テキスト（左端 `x = 100`、中心 `y = 60` へ光学中央揃え）**:
  - 上段: 機器名（`16px`、`UiMedium`、`palette.text_secondary`、`baseline y + 52`）
  - 下段: 残量（`22px`、`UiMedium`、`palette.text_primary`、`baseline y + 80`、`58%` のように `%` 付き）
  - 従来の丸い色付きドットは廃止。手首時計側（`wrist/home.rs`）の電池表示は変更しない。

## 7. メインループ・ライフサイクル・`config.toml`・ホットリロード設計

### 7.1 スレッドトポロジー

| スレッド | 役割 | 同期・通信手段 |
| :--- | :--- | :--- |
| **Main Thread** | OpenVR イベント/入力ポーリング、`domain::tick`、`SendInput` バッチ送信、`SetOverlayTexture`、遅延解放キュー回収 | `ArcSwap`（設定・トリプルバッファ参照）、再利用 `CommandBuffer` |
| **WGC Capture Thread** | WinRT `FrameArrived`（`capture_fps` 間引き）、`CopyResource` → `Flush` → 最新スロット差し替え | `ID3D10Multithread`、`AtomicUsize` / `AtomicBool`、`ArcSwap` |
| **Config Poller Thread** | バックグラウンドスレッドによる 1 秒周期の `metadata().modified()` ポーリング、パース＆バリデーション、原子的書き戻し | `ArcSwap<AppConfig>::store`（失敗時は直前設定維持） |
| **Tokio Worker (Phase 2)** | `webrtc-rs` P2P 通信、Cloudflare シグナリング、HW コーデック制御、ローカル Web UI（`127.0.0.1:0`）サーバー | Bounded チャネル + ペア別 `ArcSwap<TripleBufferSlot>` |

### 7.2 メインループ実行シーケンス（`input_fps` と `capture_fps` の分離）

```text
loop {
  1. tick_start = Instant::now()
  2. cfg = config_store.load()  // ロックフリー・0アロケーション
  3. vr.poll_events() -> VREvent_Quit なら AcknowledgeQuit_Exiting() -> 全入力解放 -> break
  4. オーバーレイ非表示中なら target_interval = 66ms (15Hz アイドルスロットリング)
     表示中なら target_interval = 1.0 / cfg.performance.input_fps (例: 90Hz = 11.11ms)
  5. delayed_release_queue.recycle_old_frames(current_frame, threshold = 3)
  6. frame_input = vr.poll_input(state.is_high_priority_active())
  7. cmd_buffer.clear()
  8. state.tick(&frame_input, &cfg, &mut cmd_buffer)  // 参照渡し・0アロケーション
  9. command_executor.execute(&cmd_buffer)            // SendInput バッチ / 姿勢更新 / UI差分更新
 10. if state.is_desktop_visible() {
       if let Some(tex) = capturer.try_acquire_latest_texture() {
         vr.submit_d3d11_texture(OverlayId::Desktop, tex.raw_ptr);
       }
     }
 11. デバイスロスト検知時は capturer.recover_device() + UIテクスチャ再構築
 12. remaining = target_interval.saturating_sub(tick_start.elapsed())
     high_res_timer.sleep(remaining)  // CreateWaitableTimerEx + HIGH_RESOLUTION
}
```

### 7.3 SteamVR ライフサイクルと自動起動

- **未起動リトライ**: 自前薄型 FFI 経由の `VR_InitInternal2(VRApplication_Overlay)` が未起動エラーを返した場合、プロセスを即終了せず `2000ms` 間隔でリトライ待機する（Ctrl+C や SIGTERM でクリーン終了可能）。
- **自動起動マニフェスト**: `assets/manifest.vrmanifest` を同梱し、初回起動または CLI フラグ（`--register-manifest`）で `IVRApplications::AddApplicationManifest` を呼び出して SteamVR 自動起動へ登録可能とする。

### 7.4 `config.toml` 完全スキーマ定義とバリデーション規則

```toml
[ui]
theme = "charcoal"               # themes.toml 登録テーマ名（動的列挙）
language = "ja"                  # "ja" | "en"
panel_opacity = 1.0              # パネル背景不透明度 [0.3 ..= 1.0]
reduce_transparency = false      # true で実効アルファ >= 224 (約88%) にクランプ
border_strength = 1.0            # ボーダー強度 [0.0 ..= 2.0]

[display]
initial_monitor = 0              # 0 = プライマリモニター (usize, 範囲外は 0 にフォールバック)
diagonal_meters = 1.38           # 対角サイズ (m) [0.2 ..= 10.0] (16:9 で横幅約 1.2m 相当)
opacity = 1.0                    # 透明度 [0.1 ..= 1.0]
show_laser_beam = false          # レーザー光線常時表示

[performance]
input_fps = 90                   # 入力・姿勢ポーリング周波数 [30 ..= 240]
capture_fps = 30                 # 画面テクスチャ転送上限 FPS [5 ..= 144]
idle_fps = 15                    # 非表示時スロットリング周波数 [5 ..= 30]

[input]
trigger_press_threshold = 0.80   # クリック押下閾値 [0.5 ..= 0.99]
trigger_release_threshold = 0.60 # クリック解放閾値 [0.1 ..= min(0.94, press - 0.05)]
double_click_window_ms = 300     # ダブルクリック安定化制限時間 [50 ..= 800]
double_click_snap_radius_px = 12 # ダブルクリック同一座標スナップ半径 [0 ..= 50]
scroll_sensitivity = 1.0         # スクロール感度 [0.1 ..= 10.0]
stick_deadzone = 0.15            # サムスティックデッドゾーン [0.05 ..= 0.5]
grab_depth_speed = 1.2           # グラブ中奥行き調整速度 (m/s) [0.2 ..= 5.0]
grab_scale_speed = 2.0           # グラブ中スケール調整速度 [0.5 ..= 5.0]
grab_min_distance = 0.3          # 最短配置距離 (m) [0.2 ..= 1.0]
grab_max_distance = 4.0          # 最長配置距離 (m) [1.0 ..= 10.0] (< min 不可)
grab_smoothing = 0.65            # グラブ手ぶれ補正 [0.0 ..= 0.95]
pointer_smoothing = 0.70         # ポインター手ぶれ補正 [0.0 ..= 0.95]
haptics_enabled = true           # ハプティクス有効化
haptics_intensity = 0.60         # ハプティクス強度 [0.0 ..= 1.0]
block_vr_input = false           # VR 入力ブロックトグル
radial_hold_ms = 280             # ラジアルメニュー長押し時間 (ms) [100 ..= 1000]
radial_deadzone_px = 56          # ラジアルメニューデッドゾーン (px) [20 ..= 120]

[keyboard]
layout = "jis"                   # "jis" | "us"
size = "compact"                 # "minimum" | "compact" | "full-size"
width_meters = 0.8               # キーボード横幅 [0.2 ..= 3.0]
tilt_degrees = 25.0              # チルト角度 [0.0 ..= 60.0]
haptics_intensity = 0.60         # キーボード打鍵ハプティクス強度 [0.0 ..= 1.0]
repeat_enabled = true            # 長押しキーリピート有効化
repeat_delay_ms = 400            # リピート開始遅延 (ms) [100 ..= 2000]
repeat_interval_ms = 50          # リピート間隔 (ms) [20 ..= 500]

[wrist]
enabled = true                   # 手首ウォッチ UI 有効化
hand = "left"                    # "left" | "right" (ウォッチ装着腕)
width_meters = 0.12              # 手首オーバーレイ横幅 (m) [0.05 ..= 0.40]
offset_x = 0.0                   # [設定UI非表示・保存時維持] ローカル X オフセット (m) [-1.0 ..= 1.0]
offset_y = 0.04                  # [設定UI非表示・保存時維持] ローカル Y オフセット (m) [-1.0 ..= 1.0]
offset_z = 0.06                  # [設定UI非表示・保存時維持] ローカル Z オフセット (m) [-1.0 ..= 1.0]
rotation_x_deg = -80.0           # [設定UI非表示・保存時維持] ローカル X 軸傾斜角度 [-180.0 ..= 180.0]
rotation_y_deg = 0.0             # [設定UI非表示・保存時維持] ローカル Y 軸傾斜角度 [-180.0 ..= 180.0]
rotation_z_deg = 0.0             # [設定UI非表示・保存時維持] ローカル Z 軸傾斜角度 [-180.0 ..= 180.0]
show_angle_deg = 50.0            # 視線表示開始角度閾値 (deg) [20.0 ..= 80.0]
hide_angle_deg = 65.0            # 視線非表示化角度閾値 (deg) [show_angle + 5.0 ..= 90.0]
battery_poll_sec = 15            # バッテリー残量・充電状態ポーリング周期 (秒) [5 ..= 60]
media_player_visible = false     # メディアプレイヤーサテライト表示

[notifications]
enabled = true                   # Windows 通知転送有効化
haptics_intensity = 0.60         # 通知ハプティクス強度 [0.0 ..= 1.0]
blocked_apps = []                # ブロック済みアプリ識別子一覧 (AppConfig外・atomic_write_config_with_blockedで保持)

# --- Phase 2: P2P 画面共有設定 ---
[p2p]
enabled = false
web_port = 0                     # 0 = OS 自動割当ポート (127.0.0.1:0)
signaling_url = "https://example.workers.dev"
max_width = 1920                 # 送信上限幅 [640 ..= 3840]
max_height = 1080                # 送信上限高さ [360 ..= 2160]
max_fps = 30                     # 送信上限 FPS [5 ..= 60]
max_bitrate_kbps = 4000          # 送信上限ビットレート [500 ..= 15000]
pli_cooldown_ms = 1500           # PLI / FIR スロットリング間隔 [500 ..= 5000]
```

- **ホットリロード仕様**:
  - `ConfigPoller` スレッドが 1 秒周期で `config.toml` の最終更新日時（`metadata().modified()`）を監視。更新検知時にファイル共有ロックを考慮した短時間リトライ読み込み・パース・バリデーションを実行。
  - 成功時のみ `ArcSwap::store` で反映し、`tracing::info!("Config reloaded")` を出力。
  - 構文エラーや範囲外エラー時は `tracing::warn!` を出力して **直前の正常な `Arc<AppConfig>` を維持** する。
- **手首 UI からの原子的自動保存と自己リロード抑止**:
  - 手首簡易設定メニューで変更された設定は、即座にメモリ上の `ArcSwap<AppConfig>` に反映されるとともに、`AppCommand::SaveConfigAsync` を介してバックグラウンドの `ConfigPoller` へシリアライズ要求を送る。
  - 保存処理は同一ディレクトリ内のテンポラリファイル（`config.toml.tmp`）への完全書き込みおよびフラッシュ後、`std::fs::rename` による原子的置換を実行する。
  - 自己書き込み直後の更新タイムスタンプ（`mtime`）を内部保持し、ホットリロード監視ループにおいて「自社保存 `mtime` と一致する場合」は再パースおよび反映をスキップする自己ホットリロード抑止ガードを設ける。

## 8. 非機能要件・テスト・ベンチマーク・品質ゲート設計

### 8.1 ゼロアロケーション検証テスト

- `crates/domain` の統合テスト（`tests/zero_alloc.rs`）にて、`dhat::Alloc`（または `std::alloc::GlobalAlloc` をラップしたカウンタアロケータ）を有効化。
- 事前初期化完了後、ホバー・左クリック・ドラッグ・ダブルクリックスナップ・右クリック・グラブ・Sticky キー入力・手首ウォッチ操作を含む 10,000 ティックのシミュレーションを実行し、`total_allocs == 0` であることを保証する。アロケータ状態の並行干渉を防ぐため、ゼロアロケーションテストは専用統合テストバイナリとし、**`cargo test -p domain --test zero_alloc -- --test-threads=1`** で実行する。

### 8.2 パフォーマンス・レイテンシベンチマーク

- **`criterion` ベンチマーク**: `domain::state::tick()` の 1 ティック処理時間を計測（目標: `< 5 µs`）。
- **エンドツーエンド計測（開発/検証モード）**: メインループ内に 1,024 要素の固定長リングバッファ（ヒープ確保なし）を設け、1 ティックの実処理時間（スリープ除く）の P50 / P95 / P99 を定期ログ出力し、**P99 < 0.5ms** を実機で検証する。

### 8.3 単体テストマトリクス（`crates/domain`）

| 対象モジュール | 主なテストケース |
| :--- | :--- |
| `monitor.rs` | プライマリ単独、左配置サブモニター（負 X）、上配置サブモニター（負 Y）、高 DPI 混在、UV 境界外クランプ |
| `math.rs` | 正面ヒット、斜めヒット、背面（`t < 0`）非ヒット、平行レイ、グラブ相対変換の往復精度、対角サイズ→横幅算出 |
| `wrist.rs` | HMD 視線内積の 50°/65° ヒステリシス切替、装着腕 L/R 切替、ランチャー・簡易設定ボタンヒットテスト |
| `state/pointer.rs` | トリガー 0.8/0.6 ヒステリシス、押下中の A/X 解放耐性、300ms/12px ダブルクリックスナップ（範囲内/外）、グラブ中のスクロール抑止 |
| `state/keyboard.rs` | Sticky 修飾キー（Off→OneShot→自動解除、OneShot→Locked→手動解除）、US 配列 `ImeToggle` 展開、非表示時の一括 KEYUP 発行 |
| `config.rs` | デフォルト生成、異常値（`release >= press` 等）のバリデーション拒否 |

### 8.4 品質ゲートスクリプト（`scripts/check_quality.ps1`）

Antigravity IDE での実装・PR ごとに以下を一括検証する。

1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo test -p domain --test zero_alloc -- --test-threads=1`
5. 全 `.rs` ファイルの行数チェック（200 行超過で警告、250 行超過でエラー終了。ただし、配列定義データテーブルである `domain/src/keyboard_layout/jis.rs`, `us.rs`、および OpenVR フラット C-API 関数ポインタ構造体定義 `vr-openvr/src/openvr_capi.rs` は適用除外とする）。

## 9. フェーズ 2 拡張設計（P2P 画面共有・E2EE・閲覧専用）

### 9.1 ネットワーク分離アーキテクチャ（`crates/net-p2p`）

- `app` 起動時に `p2p.enabled == true` の場合、専用の OS スレッドを生成して内部に `tokio::runtime::Runtime` を起動する。ローカル Web UI は OS 自動割当ポート（`127.0.0.1:0`）にバインドし、起動時に 256-bit ランダムワンタイムセッショントークンを生成して `http://127.0.0.1:<assigned_port>/#session=<token>` を `ShellExecuteW` で既定ブラウザで開く。すべての HTTP / WebSocket 要求において `Authorization: Bearer <session_token>` および `Host` / `Origin` のローカルアドレス完全一致を厳格検証し、DNS Rebinding および CSRF を防止する。
- メインループ（OpenVR スレッド）は一切 `await` やネットワークロックを行わず、以下 2 つの非同期境界のみで連携する：
  - **制御チャネル**: `crossbeam_channel::bounded`（ルーム参加/退出、ピア増減通知）
  - **映像バッファ**: ピアごとの `Arc<ArcSwap<TripleBufferSlot>>`（受信デコード完了済みの BGRA8 テクスチャをメインループが読み取るだけ）

### 9.2 ゼロコピー・ハードウェアメディアパイプライン（`crates/platform-win/src/codec/`）

#### 送信パイプライン（1 パス HW エンコード → 複製配信）

1. `IMFDXGIDeviceManager` を生成し、WGC と同一の `ID3D11Device` をバインド。
2. WGC 取得済み `ID3D11Texture2D`（BGRA8）を `ID3D11VideoProcessor` により GPU 内でゼロコピーのまま NV12 へ色空間変換および送信最大解像度（1920x1080）へのダウンリサイズを一括実行する。
3. Media Foundation Hardware MFT（`CODECAPI_AVLowLatencyMode = true`, `CODECAPI_AVEncMPVDefaultBPictureCount = 0` で B フレーム無効化）に NV12 テクスチャを直接投入。エンコーダ出力から SPS/PPS NAL を抽出・常時キャッシュし、新規ピア接続時または IDR 送出時に先頭付与して各ピアの `TrackLocalStaticSample` へ複製送信する。

#### 受信パイプライン（D3D11VA デコード → `ID3D11VideoProcessor` NV12→BGRA8）

1. 各ピアの `webrtc-rs` 受信トラックから取得した圧縮フレームを、ピア別の Media Foundation D3D11VA デコーダへ投入。
2. デコーダが出力する `DXGI_FORMAT_NV12` の `ID3D11Texture2D` を、`ID3D11VideoContext::VideoProcessorBlt` により GPU 内でゼロコピーのまま `DXGI_FORMAT_B8G8R8A8_UNORM`（BGRA8）へ色空間変換し、ピア別 `TripleBufferSlot` の空きスロットへ出力 → `Flush` → 最新スロット差し替え。
3. メインスレッドはピア別サブオーバーレイ（`OverlayId::RemotePeer(idx)`）へ最新完了バッファを `SetOverlayTexture` で引き渡す。

### 9.3 Cloudflare Workers + Durable Objects シグナリングプロトコル

#### REST API（認証・ルーム管理・短寿命 TURN 発行）

- `POST /api/rooms`:
  - Cloudflare Turnstile 認証または事前共有 HMAC トークンによる認可を行い、IP/グローバルレート制限（例: 5 req / min）を適用した上で、128-bit 以上のランダム `room_id` および `invite_token` を発行。
- `POST /api/rooms/{room_id}/turn-credentials`:
  - `Authorization: Bearer <invite_token>` を検証し、IP / ルーム単位のレート制限（例: 10 req / min）を適用。
  - Cloudflare Realtime Managed TURN API を呼び出し、**TTL 3600〜7200 秒** の短寿命 ICE サーバー情報（`urls`, `username`, `credential`）を返却。

#### WebSocket シグナリング（Durable Objects + Hibernation API）

- 接続先: `wss://<worker-domain>/ws/rooms/{room_id}`（トークン漏洩防止のためクエリパラメータに含めず、接続確立直後の初回 JSON メッセージ `{"type":"auth","token":"<invite_token>","peer_name":"..."}` で認証する）。
- Durable Object 側で最大参加人数（6 名）とトークンを厳格検証。閲覧専用のため、リモート入力用メッセージ種別はプロトコル上存在させない。
- メッセージ形式（JSON）:
  - Server → Client: `{"type":"room_state","self_id":"p1","peers":[{"id":"p2","name":"..."}]}`
  - Server → Client: `{"type":"peer_joined","peer":{"id":"p3","name":"..."}}` / `{"type":"peer_left","peer_id":"p3"}`
  - Bidirectional Relay: `{"type":"sdp_offer","from":"p1","to":"p2","sdp":"..."}`, `{"type":"sdp_answer",...}`, `{"type":"ice_candidate","from":"p1","to":"p2","candidate":{...}}`

### 9.4 最小帯域制御と PLI スロットリング（`net-p2p/src/bandwidth.rs`）

- **最小帯域キャップ**: `webrtc-rs` の TWCC（Transport-wide Congestion Control）Interceptor を明示設定し、各ピアの TWCC / RTCP RR から推定帯域 `bw_i` を周期取得。最小値 `target_bps = min(config.p2p.max_bitrate_kbps * 1000, min_i(bw_i))` を算出して MFT の `CODECAPI_AVEncCommonMeanBitRate` を動的調整する。
- **PLI / FIR スロットリングと初回接続時即時送出**: 通常のキーフレーム要求（PLI / FIR）は `config.p2p.pli_cooldown_ms`（デフォルト 1500ms）でスロットリングするが、新規ピアの `ICE Connected` 検知時はクールダウンを即時バイパスして `CODECAPI_AVEncVideoForceKeyFrame` を 1 回発行し、即座に画面同期を開始させる。

## 10. 実装ロードマップと確定決定事項

### 10.1 推奨実装ステップ（Antigravity IDE 向け）

1. **Milestone 1（基盤・Pure Core）** ✅ 完了: Workspace 構築、`crates/domain` 全実装、単体テスト + `dhat` 0 アロケーションテスト通過 + `criterion` ベンチマーク実測 **163.9 ns / tick**。
2. **Milestone 2（キャプチャ・表示）** ✅ 完了: `crates/platform-win`（D3D11 + WGC トリプルバッファ・パディング付き `CopySubresourceRegion`・DXGI アダプタ自動選択・非表示時一時停止）および `crates/vr-openvr`（`FnTable` ローダー + `IVROverlay` + `u8` FFI `bool` 安全性）を結合。
3. **Milestone 3（入力・インタラクション）** ✅ 完了: `IVRInput` + 6 アクション最小構成 `actions.json`（`en_US`/`ja_JP` ローカライズ）+ `SendInput` アトミックバッチ、ダブルクリックスナップ、ホバー限定グラブ＋手ぶれ補正（`grab_smoothing`）、デスクトップ操作バー（操作ロック／モニター選択ドロップダウン）を完了。
4. **Milestone 4（VR キーボード・手首ウォッチ UI・設定・安定化）** ✅ 完了: `tiny-skia` 描画基盤、VR キーボード（Sticky 修飾キー）、手首ウォッチ UI（壁時計同期・部分更新・最大 8 デバイスバッテリー・`/pose/raw` 統一・簡易設定＆リトライ付き原子的保存）、`config.toml` ホットリロード、デバイスロスト/Quit/`CTRL_CLOSE`/パニックリカバリ、全ファイル 200 行ソフト上限クリア・日英 README 整備（**Phase 1 MVP 実装完了・残は実機 QA のみ**）。
5. **Milestone 5（Phase 2 インフラ・P2P 基盤）**: Cloudflare Workers/DO シグナリング＋短寿命 TURN 実装、`crates/net-p2p` の `webrtc-rs` メッシュ接続、ローカル Web UI。
6. **Milestone 6（Phase 2 HW コーデック・サブオーバーレイ）**: Media Foundation HW エンコード/デコード、`ID3D11VideoProcessor` 双方向変換（BGRA8↔NV12）、リモートサブオーバーレイ操作。

### 10.2 確定仕様・設計決定事項サマリー

1. **OpenVR Rust バインディングの選定**: `ovr_overlay` 等の外部混在方針を撤回し、公式 `openvr_capi.h` のフラット関数テーブルを `libloading` で直接読み込む単一の薄い自前 FFI ラッパー（〜300 行）に一本化。
2. **レーザー光線の描画方式（MVP）**: 固定長剛体クワッド（4mm × 4.0m）に対し、着弾距離 `L` に応じて `SetOverlayTextureBounds` の UV クロップのみで描画長を制御する方式に確定（非均一スケール制約を完全回避）。
3. **グラブ制御および再表示ルール**: グラブ開始時の 0.3m ワープを排除するため初期距離・方向ベクトルを分離保持する方式に修正。非表示→再表示時は固定ワールド姿勢を復元し、リセット操作（`reset_overlay_pose`）でいつでも HMD 正面へ呼び戻し可能。
4. **モニター切替時のサイズ基準**: 対角サイズ固定（`diagonal_meters`、規定値 1.38m）に確定。WGC から取得したアスペクト比に基づき `domain` 内で横幅を算出して `SetOverlayWidthInMeters` へ反映する。
5. **Phase 2 ローカル Web UI セキュリティ**: ポート自動割当（`127.0.0.1:0`）と 256-bit ランダムセッショントークンによる認証、および `ID3D11VideoProcessor` ゼロコピー双方向色変換（BGRA8↔NV12）・低遅延 MFT 設定を標準装備。
6. **実機 UX 改善（Phase 1 MVP 追加確定事項）**: デスクトップ下端の透過操作バー（`OverlayId::DesktopBar`）に操作ロック（入力透過で同時起動 VR ゲームを保護）と右展開モニター選択ドロップダウンを配置。グラブはホバー中のみ開始可能とし `grab_smoothing`（既定 0.65）で手ぶれを抑制。SteamVR Input は 6 アクション最小構成へ整理し、`ja_JP` ローカライズおよび `SetApplicationAutoLaunch` 自動起動登録を実装。
