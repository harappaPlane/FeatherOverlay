# FeatherOverlay 手首ウォッチ拡張（メディアプレイヤー・3サテライト構成）仕様・詳細設計書

- 作成日: 2026-12-26
- ステータス: 確定版（全設計論点合意済み）
- 対象システム: FeatherOverlay（旧 vr-overlay / SteamVR 向け超軽量デスクトップオーバーレイ）
- 関連ドキュメント:
  - [docs/ui-design.md](ui-design.md)
  - [docs/ui-refresh-detailed-design.md](ui-refresh-detailed-design.md)
  - [docs/spec.md](spec.md)
  - [docs/design.md](design.md)

## 0. 技術前提・絶対制約【確定】

- **技術スタック**: Pure Rust / Windows 専用 / OpenVR / Windows Graphics Capture / Direct3D 11 / `tiny-skia` / `fontdue`（Phase 1 MVP 拡張）。
- **ホットパス性能制約**: 90Hz メインループ（`domain::AppState::tick_with_clock`）は **0 アロケーション**（`cargo test -p domain --test zero_alloc -- --test-threads=1` で `total_allocs == 0`）・**P99 `< 0.5ms`** を厳守する。
- **影なし 4 ステップ Liquid Glass 統一**: リアルタイム背景ブラー・外側ドロップシャドウ・ジャケット代表色の背景ティントは**不採用**。既存 `GlassSurface` と `themes.toml`（組み込み 4 テーマ＋カスタムテーマ）・`reduce_transparency`・`panel_opacity`・`border_strength` に完全準拠する。
- **再描画ゼロ開閉アニメーション**: 3 サテライト（上メディア・右バッテリー詳細・左通知スタック）の開閉アニメーション（約 `150ms` cubic ease-out）は OpenVR の **`SetOverlayAlpha` と `SetOverlayTransformTrackedDevice` のみ** を更新し、アニメーション中の `tiny-skia` 再描画・D3D11 テクスチャ転送・ヒープ確保は **0 回** とする。
- **不採用事項**:
  - ユーザー自身の通常操作（FPS 切替・設定／テーマ変更・ウィンドウ追加・正面リセット等）に対する確認トースト通知。
  - 通知の自動消去タイマー、通知件数ピル、ヘッダーの `▲▼` 送りボタン。
  - バッテリー詳細パネルのヘッダー（タイトル・件数・操作ヒント・`▲▼` ボタン）。
  - 外部画像デコードクレート（`image` 等）および `notify` クレート（アルバムアートは OS 標準 WIC を使用）。
- **品質ゲート規約**:
  - 全 `.rs` ファイルは **ソフト上限 200 行 / ハード上限 250 行**（静的キー配列・`openvr_capi.rs` のみ例外）。
  - クレート依存方向: `domain` は外部 I/O / OS 非依存、`ui-renderer` は `domain` のみに依存、`platform-win` / `vr-openvr` は `domain` のみに依存、`app` が Composition Root として全クレートを統合。
  - `cargo fmt --all -- --check` / `cargo clippy --workspace --all-targets -- -D warnings` / `powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` を必須通過とする。

## 1. 確定仕様サマリー（全 10 項目）【確定】

| No. | 項目 | 確定仕様 |
| :---: | :--- | :--- |
| 1 | 全体 3 列サテライト構成 | 装着腕（Left / Right）に関わらず**左右固定**。左＝通知スタック（透明背景）、中央＝時計＋6 ボタンドック＋上メディア、右＝バッテリー詳細（枠ありガラス）。すべて手首ローカル座標系へ追従する独立 OpenVR オーバーレイ |
| 2 | 上：メディアプレイヤー（`OverlayId::WristMedia`） | 独立カプセルプレート。上段＝角丸正方形ジャケット（未取得／未再生時は `♪`）＋曲名／アーティスト（`...` 省略）＋3 ボタン（`⏮` / `▶・❚❚` / `⏭`）。下段独立帯＝クリックシーク対応の極細プログレスバー（手首表示中・再生中のみ **1Hz** で部分差分転送・ホバー時太さ拡大＋アクセントドット・ライブ配信等シーク非対応時は無効表示） |
| 3 | メディア開閉・永続化 | 下部ピルドックを 6 ボタン化（`♪` トグル追加、ON 時は `accent` 色＋ドット表示）。ON/OFF 状態は `config.toml` の `[wrist]` へ原子的保存（初回デフォルト **OFF**）。ON 時に再生セッションが無い場合は `♪ 再生中なし / Not Playing` を表示。`QuickSettings` 表示中も上部に表示を維持 |
| 4 | メディア連携バックエンド | Windows 標準 WinRT **GSMTC**（Spotify / Chrome YouTube / Apple Music / VLC 等自動対応）＋ **WIC**（`60×60` Premultiplied RGBA8 デコード・縮小）を専用バックグラウンドスレッドで実行 |
| 5 | 右：バッテリー詳細（`OverlayId::WristBattery`） | 枠・背景ありのガラスパネル。時計右下の HMD 残量タップで **ON/OFF トグル開閉（自動クローズなし・閉時は非表示で負荷ゼロ）**。ヘッダー・ヒントなし、`3×2` グリッド（6 タイル同時表示）。追跡デバイス上限を **`8 → 16` 台** へ拡張（固定長配列・0 alloc）。ホバー中のスティック上下で行スナップスクロール＋右端スクロールバー（4 行以上時のみ表示） |
| 6 | 左：通知スタック基盤（`OverlayId::WristToast`） | 外枠・背景は**完全透明**。通知カード本体のみ最大 **3 件** 同時表示。内部固定長キュー最大 **16 件**（超過時は**最古 1 件を FIFO 削除してから最新を先頭 push**）。ホバー中のスティック上下でカードスナップスクロール＋右端スクロールバー（4 件以上時のみ表示）。各カード右上に `×` 個別削除ボタン、上部右寄せに `すべて消去` ピル（**件数ピルなし・自動消去タイマーなし・0 件時はオーバーレイ非表示**） |
| 7 | 通知発火ポリシー（ノイズ防止） | 通知対象は**受動的なイベントのみ**（現行：低バッテリー `<20%` 警告、次フェーズ：Windows 通知 / Discord 等）。ユーザー自身の通常操作（FPS 切替・テーマ／設定変更・ウィンドウ追加・正面リセット等）では一切通知しない |
| 8 | 開閉アニメーション（3 サテライト統一） | 約 **`150ms` cubic ease-out** のフェード（`SetOverlayAlpha`）＋微小スライド（`SetOverlayTransformTrackedDevice`）。上メディア `+Y` 10mm / 右バッテリー `+X` 12mm / 左通知 `-X` 10mm。**閉じ開始時点でヒットテスト即無効化**、`alpha == 0` 到達時に `SetOverlayVisible(false)` |
| 9 | 手首本体（`OverlayId::Wrist`）の簡素化 | `BatteryDetail` を右側サテライトへ分離したため、`WristView` を `{ Home, QuickSettings }` の **2 ビュー** へ整理。上部トースト余白も撤去し `512 × 424` へ引き締め |
| 10 | 視線表示連動 | 視線が外れて手首全体が非表示になる際は全サテライトも即座に `visible = false` へ連動（論理的な開閉状態・通知履歴は保持）。再び手首を見たときに ON 中のサテライトが自動復帰する |

## 2. 空間レイアウト・座標・アニメーション設計【確定】

### 2.1 3 列構成ダイアグラム（装着腕に関わらず左右固定）

```text
                        ┌──────────────────────────────────┐
                        │  [ART] Title / Artist   ⏮ ▶/❚❚ ⏭ │  ← OverlayId::WristMedia
                        │  ━━━━━━━━━━━━━━●───────────────  │    (512×116, 独立カプセル)
                        └──────────────────────────────────┘
                                       ↕ 20px相当
                  [すべて消去]  ┌──────────────────┐  ┌──────────────────────────┐
 ┌───────────────────────────┐  │ 12/26 (土)     L │  │ ┌──────────┐ ┌──────────┐│
 │ ● バッテリー低下        × │  │                  │  │ │● HMD 84% │ │● 左手72% ││
 │   右足 (T3) 18%           │  │      20:19       │  │ └──────────┘ └──────────┘│
 │ ● Discord (次期)        × │  │                  │  │ ┌──────────┐ ┌──────────┐│
 │   みんな集まってるよ〜    │  │            ● 84% │  │ │● 右手45% │ │● 腰T1 91%││
 │ ● バッテリー注意        × │  └──────────────────┘  │ └──────────┘ └──────────┘│
 │   右手 45%                │         ↕ 20px         │ ┌──────────┐ ┌──────────┐│
 └───────────────────────────┘  ┌──────────────────┐  │ │● 左足68% │ │● 右足18% ││
  OverlayId::WristToast         │ +  ▭  ⌨  ◎  ♪  ⚙ │  │ └──────────┘ └──────────┘│
  (424×468, 背景・外枠透明)     └──────────────────┘  └──────────────────────────┘
                                 OverlayId::Wrist      OverlayId::WristBattery
                                 (512×424, 6ドック)    (424×424, ヘッダーなし 3×2)
```

### 2.2 テクスチャ寸法・内部レイアウト・相対配置

基準スケール: `W = cfg.wrist.width_meters`（既定 `0.12m`）、`px_to_m = W / 512.0`、`gap_px = 20.0`（`gap_m = gap_px * px_to_m`）。

| オーバーレイ | 解像度 (px) | 物理幅 (m) | 主な内部矩形・ヒット領域（px） |
| :--- | :---: | :---: | :--- |
| **`Wrist`**（中央） | `512 × 424` | `W` | `Home`: 時計プレート `(0, 0, 512, 300)`（角丸 28）、透明隙間 `y = 300..320`、6 ボタンドック `(0, 320, 512, 104)`（完全カプセル、各 `72×80` 当たり判定・`x = 15, 97, 179, 261, 343, 425`, `y = 332`）。時計右下バッテリーボタン `(408, 228, 88, 60)`。<br>`QuickSettings`: 拡大プレート `(0, 0, 512, 528)`（角丸 28、既存 7 行完結） |
| **`WristMedia`**（上） | `512 × 116` | `W` | カプセル角丸 `28`。ジャケット `(16, 14, 60, 60)`（角丸 12）、テキスト `x = 88..310`（Title `20px` Medium / Artist `16px` Regular）、3 ボタン各 `58×58`（`x = 318, 380, 442`, `y = 15`）。<br>シーク帯: 視覚バー `y = 96, x = 22..490`（通常 `4px` / ホバー `6px` + ドット `r = 6`）、当たり判定 `(20, 82, 472, 32)` |
| **`WristBattery`**（右） | `424 × 424` | `W × 424/512` | ガラスプレート角丸 `28`、**ヘッダーなし**。上下パディング `18px`・左右 `20px`、`3×2` タイル各 `176×120`（横間隔 `16px` / 縦間隔 `14px`）。右端スクロールバー幅 `6px`（タイル群との間隔 `10px`、4 行以上時のみ表示） |
| **`WristToast`**（左） | `424 × 468` | `W × 424/512` | **外枠・背景完全透明**。上部右寄せ `すべて消去` ピル（`height = 44px`, `y = 0..44`、通知 1 件以上時のみ描画＆ヒット判定）。隙間 `12px`。カード 3 スロット `y = 56..468`（各高さ `128px` / 縦間隔 `14px` / 幅 `408px`）。右上 `×` 当たり判定 `44×44`。右端スクロールバー幅 `6px`（4 件以上時のみ表示）。不透明度 `[1.0, 0.85, 0.65]`（ホバー中は `1.0`） |

**手首ローカル座標系での基準オフセット（`Wrist` の中心を `(0, 0, 0)` とした相対値）**:

- `top_of_wrist = +(424.0 * 0.5) * px_to_m`
- `clock_dock_center_y = top_of_wrist - (424.0 * 0.5) * px_to_m`（`= 0.0`）
- `WristMedia`: `x = 0.0`, `y = top_of_wrist + (gap_px + 116.0 * 0.5) * px_to_m`, `z = 0.0`
- `WristBattery`: `x = +W * 0.5 + (gap_px + 424.0 * 0.5) * px_to_m`, `y = clock_dock_center_y`, `z = 0.0`
- `WristToast`: `x = -W * 0.5 - (gap_px + 424.0 * 0.5) * px_to_m`, `y = (top_of_wrist - 424.0 * px_to_m) + (468.0 * 0.5) * px_to_m`, `z = 0.0`

※ `QuickSettings` 表示時（高さ `528px`）も各サテライトの基準位置は固定し、ジャンプを防ぐ。

### 2.3 開閉アニメーション（`SatelliteAnim`）

```rust
pub const SATELLITE_ANIM_DURATION_SECS: f32 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SatelliteAnim {
    pub progress: f32,      // 0.0 (closed) ..= 1.0 (open)
    pub target_open: bool,
    pub overlay_visible: bool,
    pub last_alpha_sent: f32,
}
```

- **補間関数**: `eased = 1.0 - (1.0 - progress).powi(3)`（cubic ease-out）。
- **スライド量（`1.0 - eased` に乗算）**:
  - `WristMedia`: `dy = -(1.0 - eased) * 0.010` m（時計上端から上へスライドイン）
  - `WristBattery`: `dx = -(1.0 - eased) * 0.012` m（時計右端から右へスライドイン）
  - `WristToast`: `dx = +(1.0 - eased) * 0.010` m（時計左端から左へスライドイン）
- **アルファ**: `alpha = eased`（`SetOverlayAlpha`）。前回送信値との差が `1e-3` を超えるとき（または端点 `0.0` / `1.0` 到達時）のみコマンド発行。
- **閉じ際の安全設計**: `target_open = false` になった瞬間にそのサテライトへのヒットテストを**即無効化**する。`progress == 0.0` に到達したら `SetOverlayVisible { target, visible: false }` を 1 回だけ発行する。
- **手首非表示連動**: `wrist.visible == false` になった場合はアニメーションを待たず全サテライトを即座に `visible = false`（`progress = 0.0`）へ戻し、論理フラグ（`media_open` / `battery_open` / `toast_count > 0`）は維持する。

## 3. データ構造・コマンド・クレート境界設計【確定】

### 3.1 `crates/domain`（Pure Rust・0 アロケーション・`Copy` 維持）

- **定数拡張**:
  - `MAX_TRACKED_DEVICES: usize = 16`（HMD 1 + 両手 2 + トラッカー最大 13）
  - `MAX_WRIST_TOASTS: usize = 16`
  - `WRIST_TOAST_VISIBLE_SLOTS: usize = 3`
  - `WRIST_BATTERY_VISIBLE_ROWS: usize = 3`（2 列 × 3 行 = 6 タイル同時表示）
  - `INITIAL_COMMAND_CAPACITY`: `192 → 224`
- **`OverlayId` 拡張（計 23 オーバーレイ枠）**:
  - 追加バリアント: `WristMedia`, `WristBattery`, `WristToast`
- **`WristConfig` 拡張**:
  - `pub media_player_visible: bool`（既定 `false`、`#[serde(default)]` で既存 `config.toml` と完全互換）
- **`WristView` 簡素化**:
  - `enum WristView { Home, QuickSettings }`（`BatteryDetail` 削除）
- **`BatteryAlertTracker` 拡張**:
  - `notified_mask: u8 → u16`
  - `device_role_for_slot(3..=15) => Some(DeviceRole::Tracker((slot - 3) as u8))`
- **通知リングバッファ（`WristToastList`・固定長 0 alloc）**:
  - `items: [Option<WristToastEntry>; MAX_WRIST_TOASTS]`（`id: u32` と `toast: WristToast` を保持）
  - `len: usize`, `scroll_row: usize`, `next_id: u32`
  - `push(toast)`: `len == 16` のときは最古（末尾）を削除してから先頭へ挿入（FIFO 押し出し）、`scroll_row = 0` に戻す。
  - `dismiss_by_slot(visible_slot)` / `clear_all()`: 削除後に `scroll_row` を `[0, max_scroll]` へクランプ。
  - **自動消去タイマーは持たない**。
- **メディア状態（`MediaTickState`・`Copy`）**:
  - `FrameInput` へ `pub media: MediaTickState` を追加（`String` / `Vec` / `Arc` 禁止）。
  - `{ generation: u64, has_session: bool, is_playing: bool, can_seek: bool, position_secs: u32, duration_secs: u32 }`
  - `generation` 変化（曲・アート・再生状態変化）で全描画フラグ、再生中の `position_secs` 変化のみでプログレスバー差分描画フラグを立てる。
- **操作コマンド拡張（`AppCommand`）**:
  - `RedrawWristMedia` / `RedrawWristBattery` / `RedrawWristToast`
  - `MediaControl(MediaControlCmd)`（`PlayPause`, `Next`, `Prev`, `SeekRatio(f32)`）
- **レイキャスト & `block_vr_input` 連携**:
  - 反対手レイは `Wrist` および `target_open && overlay_visible` なサテライト群へレイキャストし、最近接ヒット（最小 `hit.distance`）を採用する。
  - `InteractionMode::WristInteracting` が全 4 サーフェス（`Wrist`, `WristMedia`, `WristBattery`, `WristToast`）を包含する。これにより、`WristBattery` / `WristToast` ホバー中のスティック上下スクロール時にも既存の High-Priority Action Set（`block_vr_input`）が自動的に機能し、アバター誤移動を防止する。
- **スティック スクロール（行スナップ）**:
  - `WristBattery` / `WristToast` ホバー中に `stick.y`（デッドゾーン `cfg.input.stick_deadzone` 適用）が閾値を超えたら、既存の `scroll_accum` と同様に整数ステップ単位で `scroll_row` を増減させる（連続変化でなく行単位のみ再描画発火）。

### 3.2 `crates/vr-openvr`

- `OVERLAY_SLOT_COUNT`: `20 → 23`、`CONTENT_OVERLAY_COUNT`: `18 → 21`
- 新規スロット `sort_order`（既存 `Wrist = 17`, `Laser = 18`, `LaserDot = 19` の後ろまたは `Laser` より手前の順序を整理して配置。必ずレーザーが全 UI より前面に描画される順序を保つ）:
  - `Wrist = 17`, `WristMedia = 18`, `WristBattery = 19`, `WristToast = 20`, `Laser = 21`, `LaserDot = 22`
- 全 3 サテライトへ `VR_OVERLAY_FLAG_IS_PREMULTIPLIED = true` を設定。
- `BatteryPoller` / `MAX_TRACKER_BATTERIES` は `MAX_TRACKED_DEVICES = 16`（トラッカー最大 13 台）へ自動追従。

### 3.3 `crates/platform-win`（GSMTC + WIC バックグラウンドメディア）

- `Cargo.toml` に追加する `windows` feature（最小限）:
  - `"Media_Control"`, `"Storage_Streams"`, `"Win32_Graphics_Imaging"`（既存の `"Foundation"`, `"Win32_System_Com"`, `"Win32_System_WinRT"` を再利用）。
- 新規モジュール `crates/platform-win/src/media/`:
  - `mod.rs`: `MediaService`（`poll_tick_state() -> MediaTickState`〔0 alloc〕、`snapshot() -> Arc<MediaDisplaySnapshot>`、`send_command(MediaControlCmd)`、`Drop` で安全停止＋スレッド join）。
  - `worker.rs`: MTA（`CoInitializeEx(COINIT_MULTITHREADED)`）専用スレッド、コマンドチャネル受信、セッション監視ループ（イベント通知＋フォールバック再取得）。
  - `gsmtc.rs`: `GlobalSystemMediaTransportControlsSessionManager` 初期化、`CurrentSessionChanged` / `MediaPropertiesChanged` / `PlaybackInfoChanged` / `TimelinePropertiesChanged` 購読、`TimelineProperties` からの現在再生秒補間。
  - `thumbnail.rs`: `IRandomAccessStreamReference` 読み出し → WIC（`IWICImagingFactory` + `IWICBitmapDecoder` + `IWICBitmapScaler`）で **`60 × 60` Premultiplied RGBA8** へ縮小・変換（取得失敗時は `None` で `♪` フォールバック）。
- `MediaDisplaySnapshot`（`ArcSwap` 経由で UI スレッドと共有）:
  - `{ generation: u64, has_session: bool, is_playing: bool, can_seek: bool, position_secs: u32, duration_secs: u32, title: String, artist: String, artwork_rgba_pm: Option<Vec<u8>> }`
  - `AppState::tick_with_clock` へ渡すのは固定長 `Copy` な `MediaTickState` のみ。文字列・画像バッファの読み取りは `RedrawWristMedia` 実行時に `UiBridge` 側でのみ行う。

### 3.4 `crates/ui-renderer`

- 既存 `GlassSurface`・`FontCache`・`ThemePalette` をそのまま再利用し、3 つの新規レンダラーを追加（各 ≤200 行）:
  - `src/media.rs`（`WristMediaRenderer`, `512 × 116`）: 曲変更・ホバー変更時のみ上段を描画、再生進行時（`position_secs` 変化のみ）はシーク帯矩形（`DirtyRect`）のみ部分差分描画。
  - `src/wrist_battery.rs`（`WristBatteryRenderer`, `424 × 424`）: ヘッダーなし `3×2` グリッド＋右端スクロールバー。変化のあるタイルのみ差分描画または全体更新。
  - `src/wrist_toast.rs`（`WristToastRenderer`, `424 × 468`）: 完全透明ベースに右寄せ `すべて消去` ピル＋最大 3 枚の浮遊ガラスカード＋右上 `×`＋右端スクロールバーを描画。
- `src/icons.rs` / `src/icons/paths.rs`: Tabler Icons（MIT）由来の静的 `PathCmd` として `Music`, `MediaPrev`, `MediaNext`, `MediaPlay`, `MediaPause`, `Close`（`×`）を追加。
- `src/wrist/home/dock.rs`: 6 ボタン構成（`ToggleMediaPlayer` 追加）へ更新。
- `src/i18n.rs`: `not_playing`, `waiting_for_media`, `clear_all` の日英文字列を追加。

### 3.5 `crates/app`

- `src/ui_bridge/`:
  - `media.rs` / `wrist_battery.rs` / `wrist_toast.rs` を追加し、3 つの D3D11 テクスチャ（`BGRA8`・`Usage = Default`）を管理。
  - テーマ変更・デバイスロスト復旧時は 3 テクスチャを再生成し、各レンダラーを `invalidate()` して再描画。
  - Struct フィールド Drop 順序で `D3dContext` / `VrContext` が最後に解放される規約を厳守。
- `src/command_executor/dispatch.rs`: `RedrawWristMedia`, `RedrawWristBattery`, `RedrawWristToast`, `MediaControl` をディスパッチ。
- `src/runtime/`: `MediaService` 起動・シャットダウン、`tick_with_polled_input` での `MediaTickState` 注入、`PendingToastQueue` の最大容量を `16` へ更新。

## 4. クレート別ファイル分割・行数予算テーブル【確定】

| クレート / ファイル | 区分 | 行数予算 | 主な責務 |
| :--- | :---: | :---: | :--- |
| `crates/domain/src/types/{mod,input,ui}.rs` | 更新 | 各 ~120–170 | `OverlayId` 3 種追加、`MAX_TRACKED_DEVICES = 16`、`MAX_WRIST_TOASTS = 16`、`MediaTickState`、`MediaControlCmd`、`WristView` 2 ビュー化 |
| `crates/domain/src/battery_alert.rs` | 更新 | ~110 | `notified_mask: u16`、スロット `3..=15` 対応 |
| `crates/domain/src/wrist/satellites.rs` | 新規 | ~150 | `SatelliteAnim`、相対オフセット計算、3 サテライト寸法定数・UV ヒットテスト |
| `crates/domain/src/wrist/toast_list.rs` | 新規 | ~130 | 固定長 16 件 FIFO リングバッファ、個別 `×` 削除、全消去、スクロールクランプ |
| `crates/domain/src/wrist/{mod,state,hit_test,math}.rs` | 更新 | 各 ~100–170 | `512×424` 化、6 ボタンドック座標、`BatteryDetail` ビュー撤去 |
| `crates/domain/src/state/{wrist_step,wrist_interact,wrist_actions,wrist_scroll}.rs` | 更新/新規 | 各 ~100–190 | 3 サテライト追従・アニメ更新・最近接レイキャスト・スティック行スクロール |
| `crates/vr-openvr/src/overlay/lifecycle.rs` | 更新 | ~170 | 23 オーバーレイ枠登録・`IS_PREMULTIPLIED`・`sort_order`（`Laser` 最前面維持） |
| `crates/platform-win/src/media/{mod,worker,gsmtc,thumbnail}.rs` | 新規 | 各 ~100–180 | GSMTC イベント監視・コマンド実行・WIC `60×60` サムネイル縮小 |
| `crates/ui-renderer/src/media.rs` | 新規 | ~180 | `WristMediaRenderer`（1Hz プログレスバー差分更新・未再生プレースホルダ） |
| `crates/ui-renderer/src/wrist_battery.rs` | 新規 | ~170 | `WristBatteryRenderer`（ヘッダーなし `3×2` グリッド・スクロールバー） |
| `crates/ui-renderer/src/wrist_toast.rs` | 新規 | ~180 | `WristToastRenderer`（透過背景・`すべて消去`・最大 3 カード・`×`・スクロールバー） |
| `crates/ui-renderer/src/{icons.rs,icons/paths.rs,i18n.rs,wrist/home/dock.rs}` | 更新 | 各 ~90–190 | 6 新規アイコン、日英テキスト、6 ボタンドック描画 |
| `crates/app/src/ui_bridge/{mod,media,wrist_battery,wrist_toast}.rs` | 更新/新規 | 各 ~50–150 | 3 サテライト D3D11 テクスチャ管理・部分転送 |
| `crates/app/src/command_executor/dispatch.rs` | 更新 | ~180 | 新コマンドディスパッチ |
| `crates/app/src/runtime/{session,toast_queue,loop_helpers}.rs` | 更新 | 各 ~120–180 | `MediaService` ライフサイクル、`PendingToastQueue` 16 枠化 |

## 5. 既知の落とし穴と防御設計【確定】

1. **`BatteryAlertTracker` のビット幅不足**: `MAX_TRACKED_DEVICES` を `16` にしても `notified_mask` が `u8` のままだとシフトオーバーフローが起きるため、必ず `u16` へ変更する。
2. **`zero_alloc` 回帰**: `FrameInput` へ `String` / `Vec` / `Arc` を混ぜない。メディア情報は `Copy` な `MediaTickState` のみ渡し、`MediaDisplaySnapshot` は `UiBridge` 側でのみ `ArcSwap::load()` する。
3. **GSMTC タイムライン異常値**: ライブ配信（`EndTime <= StartTime` または `EndTime == 0`）、`LastUpdatedTime` が未来時刻、シーク比率の `NaN` / 範囲外に対し防御ガードを入れ、非対応時は `can_seek = false` でバー操作を無効化する。
4. **閉じアニメ中の誤爆・貫通**: `target_open == false` の時点で即ヒットテストから除外し、`alpha == 0` 到達時のみ `SetOverlayVisible(false)` を発行する。
5. **手首グラブ移動時の追従**: `InteractionMode::Grabbing { target: OverlayId::Wrist }` 中も毎フレーム更新される手首トランスフォームに連動させ、全サテライトを同じフレームで追従させる。
6. **レーザー描画順**: `OverlayManager` の `sort_order` で `Laser` / `LaserDot` を必ず `WristMedia` / `WristBattery` / `WristToast` より大きい値にする。
7. **D3D11 デバイスロスト復旧**: 復旧処理で 3 サテライトテクスチャも必ず再生成＋レンダラー `invalidate()`＋再描画を行う。
8. **WGC / スレッド終了**: アプリ終了時に `MediaService` のコマンドチャネルをクローズしてワーカースレッドを確実に `join` し、COM 解放順序違反を防ぐ。

## 6. 段階的実装ロードマップ（全 5 ステップ）【確定】

`GEMINI.md` のブランチ規約に従い、`develop` から新規ブランチ（例: `feat/wrist-satellites`）を作成して単一エージェントで縦切り実装する。

1. **Step 1（`crates/domain`）**: 23 枠 `OverlayId`、`MAX_TRACKED_DEVICES = 16`、`BatteryAlertTracker` (`u16`)、`WristToastList`（16 件 FIFO・`×`・全消去）、`SatelliteAnim`、`WristView` 2 ビュー化、6 ボタンドック、3 サテライト座標・ヒットテスト・スクロール・`MediaTickState` ＋ 単体テスト＆`zero_alloc` 通過。
2. **Step 2（`crates/vr-openvr`）**: 23 枠オーバーレイ（`IS_PREMULTIPLIED`, `sort_order`）と 16 台バッテリーポーリング対応 ＋ 単体テスト通過。
3. **Step 3（`crates/ui-renderer`）**: 6 新規アイコン、日英テキスト、6 ボタンドック、`WristMediaRenderer` / `WristBatteryRenderer` / `WristToastRenderer` ＋ 差分描画・コントラストテスト通過。
4. **Step 4（`crates/platform-win`）**: WinRT GSMTC + WIC バックグラウンド `MediaService` 実装（異常値ガード・非同期コマンド・安全シャットダウン）＋ モック／ユニットテスト通過。
5. **Step 5（`crates/app` & 統合検証）**: `UiBridge` 3 テクスチャ、`CommandExecutor`、`Runtime`、`config.toml`（`media_player_visible`）永続化を統合し、`powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` を全パス。その後 SteamVR 実機で以下を確認する:
   - Spotify / Chrome YouTube でのジャケット表示・曲切替・再生/停止・クリックシーク・ライブ配信時無効表示
   - 10 台以上のトラッカー模擬環境での `3×2` グリッド スティック上下スクロールと `block_vr_input` 連動
   - 通知 16 件超過時の FIFO 押し出し、個別 `×` 削除、`すべて消去`、0 件時完全透過
   - 3 サテライトの 150ms スライド＆フェード開閉、手首視線外れ／復帰時の連動、4 テーマ＆`透明度を下げる` の視認性
