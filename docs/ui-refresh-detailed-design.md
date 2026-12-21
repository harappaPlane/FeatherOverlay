# FeatherOverlay UI刷新 詳細設計書（Rust / OpenVR）

- 作成日: 2026-12-21（確定版・実装前アーキテクチャ監査反映）
- ステータス: 確定版（全 10 論点合意済み・実装前監査指摘反映済み）
- 対象システム: FeatherOverlay（旧 vr-overlay / SteamVR 向け超軽量デスクトップオーバーレイ）
- 参照ドキュメント:
  - [FeatherOverlay UI設計書（Rust / OpenVR）](https://docs.google.com/document/d/10XuKCyv4HDzVQaq-zxs48Mqo_R604Ixx-lsvXO8OYpU/edit)（ローカル同期先: `docs/ui-design.md`）
  - [軽量VRデスクトップオーバーレイ仕様書（Rust / OpenVR）](https://docs.google.com/document/d/1cLpdGObULo5NBFTBMDpFlbzvMf51zyuFcQ2SgdArJk8/edit)（ローカル同期先: `docs/spec.md`）
  - [軽量VRデスクトップオーバーレイ詳細設計書（Rust / OpenVR）](https://docs.google.com/document/d/1JZJ-Knkrer6JIkwnPYkOwOoKMH_D_9czNYH_hYt3PXE/edit)

## 0. 技術前提・絶対制約【確定】

- **技術スタック**: Pure Rust / Windows 専用 / OpenVR / Windows Graphics Capture / Direct3D 11 / `tiny-skia` / `fontdue`
- **パフォーマンス制約**: 90Hz ホットパス（`domain::AppState::tick`）は 0 アロケーションを厳守（`cargo test -p domain --test zero_alloc -- --test-threads=1` で `total_allocs == 0`）。静的背景は起動時・テーマ変更時に 1 回だけ描画してキャッシュし、変化時のみ `D3D11_BOX` 部分アップロードを行う。メインループ P99 `< 0.5ms` を維持する。
- **不採用事項**: `wgpu`、`resvg`（パネルは `tiny-skia` 直接描画、アイコンは静的パス定数）、リアルタイム背景ブラー、外側ドロップシャドウ、常時再描画を伴うアニメーション（移動アニメ・縮むタイマーバー等）、`IVRNotifications`（手首内トーストへ統一）。
- **品質ゲート・規約**: 全 `.rs` ファイルの行数制限（ソフト上限 200 行 / ハード上限 250 行、静的キー配列テーブルおよび `openvr_capi.rs` のみ除外）、クレート依存方向（`domain` は純粋・依存なし、`ui-renderer` は `domain` のみに依存）、`cargo fmt` / `cargo clippy --workspace --all-targets -- -D warnings` 通過。
- **ライセンス**: Apache-2.0（同梱フォントは OFL サブセット、アイコンは Tabler Icons MIT で `THIRD_PARTY_NOTICES.md` に明記）。

## 1. 確定設計決定事項サマリー（全 10 論点）【確定】

| No. | 論点 | 確定仕様 |
| :---: | :--- | :--- |
| 1 | 手首ウォッチ 2 枚分離プレート構成 | 1 枚の透明背景オーバーレイ（`OverlayId::Wrist`）内に上部トースト枠＋上プレート＋透明隙間＋下ピルドックを描画。透明隙間はヒットテスト `None` で入力透過 |
| 2 | UI 描画基盤のクレート配置 | 新クレート `crates/ui-renderer`（`domain` のみに依存）を切り出し。`vr-openvr` から `tiny-skia` 依存を削除し、`ui-renderer` は `RenderOutput { pixels_rgba_pm: &[u8], width, height, dirty }` を返却、`app` が D3D11 部分転送を実行（Pack 5 完了時に `app` からも `tiny-skia` 直接依存を除去） |
| 3 | 低バッテリー通知（将来の Windows 通知互換） | `IVRNotifications` は不採用。手首オーバーレイ内のトースト枠（`WristToast`）に影なしガラス風トーンで表示。手首非表示時は未表示保持し、次に手首を見たタイミングで 6 秒間表示（視界を邪魔しない） |
| 4 | 仮想キーボード 3 サイズ構成・解像度 | TKL 基準の 3 段階（`minimum`: 5 段メインのみ `960x320` / `compact` 既定: 5 段＋`Del/Home/End`＋逆 T 字矢印 `1152x360` / `full-size`: 6 段 `Esc+F1..F12`＋2 段ナビ 6 キー＋逆 T 字矢印・テンキーなし `1280x432`）。サイズ変更時は新 D3D11 テクスチャ生成＋旧 3F 遅延解放 |
| 5 | デスクトップ操作バー構成 | 各ウィンドウ直下の操作バー（`OverlayId::DesktopBar(WindowId)`）は固定サイズ `640x480`（上部バー `640x96`＋下部ポップオーバー展開域、非展開時は透明＆入力透過・テクスチャ再生成なし）の 3 ボタン構成（ウィンドウ単位の個別操作ロック / ウィンドウ設定ポップオーバー〔モニター選択・FPS 30/60/90・透明度 `10%〜100%` 1% 刻みスライダーを集約、VR キーボードと排他〕 / ウィンドウ削除）。ドラッグ中は `SetOverlayAlpha` 即時反映、ドロップ時に `config.toml` 既定値へ原子的保存 |
| 6 | 手首簡易設定（`QuickSettings`）レイアウト | スクロールなし 1 画面 5 行完結（1 行約 72px）。デスクトップ透過度・FPS を各ウィンドウ設定へ一元化し、テーマ / 透明度を下げる / 画面サイズ / キーボード（JIS/US + Min/Cmp/Full） / 装着腕の 5 行構成。テーマ循環は `domain` が `AppCommand::CycleTheme` のみ発行して 0 アロケーション維持 |
| 7 | フォントサブセット・アイコン組み込み | `scripts/subset_fonts.py` で `Sora`（300 暫定）＋`IBM Plex Sans JP`（400/500）の最小サブセットを生成し `assets/fonts/` へ同梱（ビルド時は `include_bytes!` のみ）。将来 Windows 通知対応時は OS 標準フォントフォールバック層を `FontCache` に追加。アイコンは Tabler Icons（MIT）由来の 24x24 静的 `PathCmd` 配列を `tiny-skia::Stroke` で描画 |
| 8 | 複数ウィンドウ管理と WGC 共有 | `domain` 内部は固定長配列（`MAX_DESKTOP_WINDOWS = 8`）で 0 アロケーション維持。起動時は 0 枚スタート（XSOverlay 準拠・起動直後 GPU 負荷ゼロ）。手首 `+` 押下で未表示モニター優先（全表示済みならプライマリ）で HMD 正面へオフセット配置（8 枚到達時は `+` 無効表示）。同一モニターは `platform-win` の `MonitorCaptureHub` で `HMONITOR` 単位に単一コンシューマ・参照カウント共有（完全ゼロコピー）し、WGC は参照中ウィンドウの最大 FPS で稼働。共有中はスロット進行・リサイズ時に全共有可視ウィンドウへ最新スロットを同期 `SetOverlayTexture`（GPU レース・3F UAF 防止）し、各ウィンドウの個別 FPS は要求値として保持（単独時や他ウィンドウ削除時に自動復帰） |
| 9 | 手首ピルドック 5 ボタン化と 2 列グリッド正面ピッカー | 下ピルドックを 5 ボタン（`+ 追加` / `表示トグル` / `VR キーボード` / `正面リセット` / `簡易設定`）に変更。表示トグルは全ウィンドウ一括切替（0 枚時は 1 枚自動追加）。正面リセット時は開いているポップオーバー・VR キーボードを自動クローズし、個別ロック中ウィンドウは元位置に固定。未ロックが 2 枚以上なら対象のみ `pre_gather_pose` へ退避して HMD 正面に 2 列グリッド整列し、最初にグリップ／インタラクトした 1 枚のみ現在位置へ確定（そのままグラブ可）、他は元位置へ即復帰（再押しキャンセル時も全復帰。未ロック 1 枚時は通常正面リセット、0 枚時は無動作） |
| 10 | 複数ウィンドウの永続化方針 | 起動時は常に 0 枚スタートとし、追加したウィンドウ構成はセッション中のみ維持（`config.toml` の `capture_fps` / `opacity` / `diagonal_meters` は新規ウィンドウ追加時の既定値として機能） |

## 2. クレート・モジュール分割設計【確定】

Workspace を 5 クレート構成（`app`, `domain`, `platform-win`, `vr-openvr`, `ui-renderer`）とし、依存方向は以下を厳守する:
- **`domain`**: ワークスペース内依存なし（`glam`, `arrayvec`, `serde` のみ）
- **`ui-renderer`**: `domain` のみに依存（`tiny-skia`, `fontdue`）。Windows API / OpenVR 非依存のため `cargo test -p ui-renderer` で単体・スモークテストを高速実行可能
- **`platform-win` / `vr-openvr`**: `domain` のみに依存（`vr-openvr` から `tiny-skia` 依存を削除）
- **`app`**: Composition Root として全クレートを統合し、`ui-renderer` が出力した `RenderOutput`（Premultiplied RGBA8 スライス＋`DirtyRect`）を D3D11 `UpdateSubresource` および `SetOverlayTexture` へ橋渡し（Pack 5 完了時に `app` の `tiny-skia` 直接依存も削除）

| クレート / ファイル | 行数予算 | 主な責務 |
| :--- | :---: | :--- |
| `crates/domain/src/theme/{mod,color,spec,palette}.rs` | 各 ~70–170 行 | （Pack 1 実装済み）`Rgba8`、`ThemePalette`（全 20 色 `Copy`）、Hex パーサー、相対輝度 L 算出、派生・ガラス 5 色自動解決、`config.toml` 補正合成、内蔵デフォルト定数 |
| `crates/domain/src/ui_tokens.rs` | ~30 行 | （Pack 1 実装済み）共通形状定数（角丸 14/28/6px、キー間隔 5px、枠線 1px、当たり判定 60pt 相当） |
| `crates/domain/src/battery_alert.rs` | ~100 行 | 最大 8 台の低バッテリーヒステリシス判定（20% 未満発火 / 25% 以上解除 / 充電中除外）および固定長 `Copy` な `WristToast` イベント生成 |
| `crates/domain/src/wrist/{mod,math,state,hit_test}.rs` | 各 ~120–170 行 | 既存 `wrist/mod.rs`（185 行）を事前分割。視線角度ヒステリシス（50°/65°）、`WristView` 遷移、10 秒自動クローズ、未表示トースト保持→視認時 6 秒表示制御、2 枚分離プレート UV ヒットテスト（隙間パススルー・5 ボタン・`BatteryDetail`・5 行 `QuickSettings`） |
| `crates/domain/src/keyboard_layout/mod.rs` | ~120 行 | `KeyboardLayoutKind` × `KeyboardSize` 選択、`LayoutSpec`（解像度・サイズ別 `aspect_ratio()`・キー配列参照）、UV ヒットテスト |
| `crates/domain/src/keyboard_layout/{jis,us}_{min,compact,full}.rs` | 除外 | 6 種の静的キー配列テーブル（TKL 独立逆 T 字矢印、`Del / Home / End`、`Win` 表記）。`scripts/check_quality.ps1` の除外正規表現も同時更新 |
| `crates/domain/src/state/{mode,raycast,windows}.rs` 他 | 各 ~130–180 行 | 既存高行数ファイル（`state/mod.rs`, `grab.rs`, `helpers.rs`, `bar_step.rs`, `interaction.rs`, `visibility.rs`, `wrist_step.rs`）を事前分割。最大 8 枚の固定長デスクトップウィンドウ配列管理、2 列グリッド正面ピッカー（`GatherPicker`）状態遷移 |
| `crates/domain/src/{types/,commands.rs,config/}` | 各 ~120–180 行 | 既存 `types.rs`（197 行）を `types/{mod,input,ui}.rs` へ事前分割。`WindowId`, `WallClockKey`, `WristView`, `WristToast`, `DesktopBarPopover::WindowSettings`, `UiConfig`, `KeyboardSize`, `AppCommand` 拡張、`INITIAL_COMMAND_CAPACITY = 192` |
| `crates/vr-openvr/src/overlay/{mod,lifecycle,laser_tex}.rs` | 各 ~100–170 行 | `OverlayManager` の最大 20 枠管理（`Desktop(0..8)` / `DesktopBar(0..8)` / `Keyboard` / `Wrist` / `Laser` / `LaserDot`）、全 `DesktopBar(0..8)` への `VR_OVERLAY_FLAG_IS_PREMULTIPLIED = true`、`set_laser_color(Rgba8)`（非 Premultiplied RGBA8・ハロー防止維持） |
| `crates/platform-win/src/capture/hub.rs` | ~170 行 | `HMONITOR` 単位の単一コンシューマ・参照カウント付き WGC 共有プール（`MonitorCaptureHub`）。同一モニターの `TripleBufferSlot` ゼロコピー共有、最大 FPS 同期、スロット進行・リサイズ時の全共有可視ウィンドウ同期提出と 3F 遅延解放一元管理、参照数 0 で自動解放 |
| `crates/ui-renderer/src/lib.rs` | ~60 行 | `DirtyRect`, `RenderOutput<'a>`（`pixels_rgba_pm: &[u8]`, `width`, `height`, `dirty`）, 公開 API 再エクスポート |
| `crates/ui-renderer/src/glass.rs` | ~140 行 | 影なしガラス風 4 ステップ描画（塗り→クリップ縦グラデ→内側上下ハイライト→条件付き 1px 枠線）、角丸・ピル・ドット・スライダー描画ヘルパー |
| `crates/ui-renderer/src/font_cache.rs` | ~170 行 | `Sora` / `IBM Plex Sans JP` サブセットの `include_bytes!` 読込、`fontdue` 起動時グリフキャッシュ、Premultiplied `SourceOver` 合成＋1px 下影合成 |
| `crates/ui-renderer/src/icons.rs` | ~180 行 | Tabler Icons（MIT）由来の 24x24 静的 `PathCmd` 配列と `tiny-skia::Stroke` 描画 |
| `crates/ui-renderer/src/wrist.rs` | ~190 行 | 手首ウォッチ（5 ボタンピルドック・5 行 `QuickSettings`・3 ビュー＋上部トースト枠）の 2 枚 `Pixmap` 復元・差分描画 |
| `crates/ui-renderer/src/keyboard.rs` | ~180 行 | 仮想キーボード（3 サイズ＋Sticky 3 状態）の 2 枚 `Pixmap` 復元・±2px 差分描画 |
| `crates/ui-renderer/src/desktop_bar.rs` | ~170 行 | デスクトップ操作バー（固定 `640x480`、3 ボタン〔個別ロック / 統合ウィンドウ設定ポップオーバー（モニター・FPS・10〜100% 1% 刻みスライダー） / 削除〕）の差分描画 |
| `crates/app/src/theme_loader/{mod,spec_parser}.rs` | 各 ~110–150 行 | （Pack 1 実装済み）`themes.toml` の初回自動生成・読み込み・パース・`ThemeCatalog` 管理・内蔵フォールバック |
| `crates/app/src/config_watcher/{mod,io,poller,state}.rs` | 各 ~120–195 行 | （Pack 1 実装済み）`config.toml`＋`themes.toml` の 2 ファイル 1 秒ポーリング、再合成、`ArcSwap` 更新、原子的書き戻し＋自己リロード抑止（テーマ循環メソッドは `state.rs` へ配置し `mod.rs` を 200 行以内に維持） |
| `crates/app/src/ui_bridge.rs` | ~160 行 | 旧 `command_executor/textures.rs` を置換統合。`ui-renderer` の `RenderOutput` を BGRA8 変換スクラッチバッファ経由で `D3D11_BOX` 部分転送し OpenVR へ提出。テーマ世代検知・レーザー色更新・デバイスロスト時再構築・キーボードサイズ変更時の 3F 遅延解放を統括 |
| `crates/app/src/runtime/{mod,loop_helpers,windows_submit,recovery}.rs` | 各 ~130–180 行 | 複数ウィンドウ提出処理を `windows_submit.rs` へ分離。`RuntimeBundle` 監視、0 枚スタート対応の `recovery.rs` / `is_active_loop_mode` 更新 |

## 3. データ構造と状態設計【確定】

### 3.1 `ThemePalette` と輝度ベース自動算出（`crates/domain/src/theme.rs`）

- 全 20 トークンを `Copy` な構造体 `ThemePalette`（`Rgba8([u8; 4])` × 20 = 80 バイト）へ起動時・ホットリロード時に 1 回だけ解決する。
- 相対輝度 L（`panel_bg` の sRGB 線形化相対輝度: `0.2126*R + 0.7152*G + 0.0722*B`）で `L < 0.5` をダーク系、`L >= 0.5` をライト系と判定し、省略された派生 3 色・拡張 2 色・ガラス 5 色を自動算出する。
- `config.toml` の `[ui]` 補正（`reduce_transparency: bool`, `panel_opacity: f32`, `border_strength: f32`）は解決の最終段で 1 回だけ合成する:
  - `panel_bg.a` に `panel_opacity`（`[0.3..=1.0]`）を乗算。
  - `reduce_transparency == true` 時は `panel_bg.a` を最小 `224`（約 0.88）へ引き上げ、`glass_sheen_top.a` / `glass_sheen_bottom.a` を半減。
  - `border.a` / `border_hover.a` に `border_strength`（`[0.0..=2.0]`）を乗算（`0.0` で縁なし）。

### 3.2 `WristView`・`WristToast`・`WallClockKey` と手首状態遷移（`crates/domain/src/wrist/`）

- `WristView`: `Home` / `BatteryDetail` / `QuickSettings` の 3 ビュー構成。
- **`WallClockKey`**（`Copy`）: `{ month: u8, day: u8, weekday: u8, hour: u8, minute: u8 }`。`app` の `GetLocalTime()` から 5 項目を取得し、`AppState::tick_with_clock` の引数も `Option<WallClockKey>` へ統一する（秒を除外し、1 分ごとのみ差分描画を発火）。
- **`WristToast`**（`Copy`・0 アロケーション厳守）: `String` を禁止し、`ToastKind::LowBattery { role: DeviceRole, percent: u8 }`（将来の Windows 通知互換テキスト追加時も固定長 `arrayvec::ArrayString<64>` のみ）として定義する。
- `WristState`: `visible`, `view`, `detail_opened_at_ms: Option<u64>`, `hovered: Option<WristHitTarget>`, `pressed: Option<WristHitTarget>`, `last_clock_key: Option<WallClockKey>`, `pending_toast: Option<WristToast>`, `active_toast_started_ms: Option<u64>`。
- `BatteryDetail` は再タップ・外側クリック・10 秒経過（`now_ms - opened_at >= 10_000`）で自動クローズする（縮むタイマーバーなし）。
- **トースト表示制御（パターン 1）**:
  - 90Hz ループ外のバッテリーポーリング側で `BatteryAlertTracker` が生成した `WristToast` を `AppState::push_toast(toast, now_ms)`（または `FrameInput::incoming_toast: Option<WristToast>`）経由で注入し、`pending_toast` に格納する（既に手首が `visible` なら即座に `active_toast_started_ms = Some(now_ms)` としてトースト領域を差分描画）。
  - 手首が非表示の間に発生した場合は強制表示せず `pending_toast` を保持し、次に視線角度が `show_angle_deg`（50°）を満たして手首が表示された瞬間に `active_toast_started_ms = Some(now_ms)` を開始して 6 秒間表示する。
  - 6 秒経過（`now_ms - started >= 6_000`）でトーストを消去し、トースト領域のみ 1 回 `D3D11_BOX` で透明復元する。

### 3.3 低バッテリー通知ヒステリシス（`crates/domain/src/battery_alert.rs`）

- `BatteryAlertTracker` は `notified_mask: u8`（最大 8 デバイス）を保持し、90Hz ループ外のバッテリーポーリング側（既定 15 秒周期）で評価して固定長 `Copy` の `WristToast` を生成し `AppState` へ注入する。
- **発火条件**: `present && !is_charging && level < 0.20` かつ未通知のとき 1 回だけ `WristToast` を発行。
- **解除条件**: `!present || is_charging || level >= 0.25` で通知済みフラグを解除。

### 3.4 複数ウィンドウ・2 列グリッド正面ピッカー・操作バー状態・`AppCommand` 契約

- **オーバーレイ識別と `OverlayManager` 20 枠管理**: `OverlayId::Desktop(WindowId)` / `OverlayId::DesktopBar(WindowId)`（`WindowId = u8`, `0..8`）。`vr-openvr::OverlayManager` は最大 20 枠（`Desktop(0..8)` + `DesktopBar(0..8)` + `Keyboard` + `Wrist` + `Laser` + `LaserDot`）を管理し、`WindowId >= 8` は防御的にエラー返却する。全 `DesktopBar(0..8)`・`Keyboard`・`Wrist` へ `VR_OVERLAY_FLAG_IS_PREMULTIPLIED = true` を設定する（`Desktop(0..8)`・レーザーは `false`）。
- **`CommandBuffer` 初期容量**: 8 ウィンドウ一括表示 ON 時の同時コマンド発行（64 件超）でヒープ再確保が起きないよう、`INITIAL_COMMAND_CAPACITY` を `64` → **`192`** へ拡張する。
- **追加・拡張 `AppCommand` 一覧**:
  - `CycleTheme`（`app` 側で `ConfigWatcher` の `ThemeCatalog::next_theme_name` により次テーマへ切替＋`request_save`）
  - `SetKeyboardLayout { kind: KeyboardLayoutKind, size: KeyboardSize }`（サイズ変更時は `sync_external_config` からも発行し、サイズ別 `LayoutSpec::aspect_ratio()` をレイキャストへ反映）
  - `AttachWindowMonitor { window_id: WindowId, monitor_idx: usize, fps: u32 }` / `DetachWindow { window_id: WindowId }` / `SetWindowFps { window_id: WindowId, fps: u32 }` / `RedrawDesktopBar(WindowId)`
- **`DesktopWindowState`**: `id: WindowId`, `monitor_idx: usize`, `fps: u32`（30/60/90、個別要求値）, `opacity: f32`（`0.10..=1.00`）, `locked: bool`, `pose: Affine3A`, `pre_gather_pose: Option<Affine3A>`。
- **2 列グリッド正面ピッカー（`GatherPicker`）**:
  - 正面リセット実行時、展開中の `DesktopBarPopover` と VR キーボードを自動で閉じる。
  - **個別ロック中ウィンドウは元の位置に固定**し、未ロックの可視ウィンドウのみを対象とする（未ロック 0 枚なら無動作、1 枚なら通常正面リセット、2 枚以上でピッカー起動）。
  - 対象ウィンドウの `pose` を `pre_gather_pose` に退避して HMD 正面 2 列グリッドへ配置。いずれか 1 枚へのグリップ／クリック検知でピッカー終了し、対象のみ現在位置（またはそのままグラブ追従）、非選択ウィンドウは `pre_gather_pose` へ即復帰（再押しキャンセル時も全復帰）。
- **`DesktopBarPopover`**: `None` / `WindowSettings(WindowId)`（対象 `WindowId` のみ排他展開、VR キーボードとも排他）。モニター選択、FPS 切替（30/60/90）、透過度スライダー（`10%〜100%` 1% 刻み）を集約。スライダー操作中は該当ウィンドウの `SetOverlayAlpha` を即時発行し、トリガー解放時に `config.toml` 既定値へ原子的保存する。
- **0 枚スタート時のライフサイクル整合**:
  - 起動時（`session.rs`）は初期 `start_monitor` を行わず GPU 負荷ゼロで待機する。
  - `recovery.rs` の `should_refresh_monitors` は「参照中ウィンドウが存在するのに未稼働な `HMONITOR` がある場合」にのみ再起動判定を行い、0 枚待機中の空振り起動を防止する。
  - `is_active_loop_mode` は可視デスクトップウィンドウ数 `> 0` で判定し、0 枚かつ手首・キーボード非表示時は `idle_fps`（15Hz）で省電力動作する。
- **`MonitorCaptureHub` ゼロコピー共有と 3F 遅延解放安全規約**:
  - `TripleBufferCore` は厳密な SPSC のため、`MonitorCaptureHub` が `HMONITOR` ごとに 1 tick 最大 1 回だけ `acquire_display()` を行う単一コンシューマとなる。
  - 同一 `HMONITOR` を共有する複数ウィンドウがある場合、WGC は参照中ウィンドウの最大 FPS で稼働し、**スロットが進行したとき（またはリサイズ `!Arc::ptr_eq` 発生時）は同一 `HMONITOR` を参照する全可視ウィンドウへ最新スロットを同期 `SetOverlayTexture`** する（別世代スロットの残留による GPU 上書きレースおよび 3F 遅延解放 UAF を構造的に排除）。
  - `RuntimeResources` の Drop 順序は `overlays -> last_desktop_texs ([Option<CapturedTexture>; 8]) -> executor -> capture_hub (D3dContext last)` を厳守する。

### 3.5 `config.toml` / `themes.toml` スキーマとホットリロード経路

- **`config.toml` 拡張項目**:
  - `[ui]`: `theme = "charcoal"`, `reduce_transparency = false`, `panel_opacity = 1.0`, `border_strength = 1.0`
  - `[keyboard]`: `layout = "jis"`, `size = "compact"`, `width_meters = 0.8`, `tilt_degrees = 25.0`
- **`themes.toml`**: `[themes.<name>]` 形式で初期 4 テーマ（`charcoal` / `paper` / `stone` / `midnight`）を同梱・初回自動生成。未配置・構文エラー・未定義テーマ名時は内蔵 `charcoal` へフォールバック。
- **ホットリロード**: `ConfigPoller`（1 秒周期）が `config.toml` と `themes.toml` の両 `mtime` を監視し、更新検知時に 1 回だけ再合成して `RuntimeBundle { config, palette, theme_names, theme_generation: u64 }` を `ArcSwap` で差し替える。メインループは `theme_generation` の整数比較のみで変化を検知する。

## 4. 描画・転送パイプライン設計【確定】

### 4.1 静的プレートキャッシュと 2 枚 `Pixmap` 復元・Premultiplied Alpha 規約

- `ui-renderer` 内の各レンダラーは CPU 側に `base_pixmap`（静的プレートのみ焼いた不変キャッシュ）と `work_pixmap`（提出用）の 2 枚を保持する。
- 静的プレートは起動時・テーマ変更時・デバイスロスト復帰時のみ、ライト／ダーク分岐なしの共通 4 ステップ（塗り → クリップ縦グラデ → 内側上下ハイライト 1.5px/1px → `border.a > 0` のみ 1px 枠線）で `base_pixmap` へ焼く。
- **アルファ規約（黒フリンジ・二重蓄積防止）**:
  - `tiny-skia::Pixmap` は **Premultiplied RGBA8**。`base_pixmap` → `work_pixmap` の `dirty_rect`（±2px マージン込み）復元は **生ピクセル矩形コピー（または `BlendMode::Source`）** を使用し、`SourceOver` による半透明の二重蓄積を防ぐ。
  - `ui-renderer` は `RenderOutput { pixels_rgba_pm: &[u8], width, height, dirty }` を返し、`app/src/ui_bridge.rs` が起動時確保済みの BGRA8 スクラッチバッファへ R↔B スワップコピーして `D3D11_BOX` 部分アップロードを行う。
  - OpenVR 側では全 UI オーバーレイ（`DesktopBar(0..8)`, `Keyboard`, `Wrist`）に `VR_OVERLAY_FLAG_IS_PREMULTIPLIED = true` を設定する（`Desktop(0..8)` と `SetOverlayRaw` を使うレーザーは `false`）。レーザー色連動（`OverlayManager::set_laser_color(Rgba8)`）時は非 Premultiplied RGBA8 で生成し、透明部にも `[r, g, b, 0]` を残してバイリニア補間ハローを防ぐ。

### 4.2 `fontdue` グリフキャッシュとアイコン描画

- **フォント**: `scripts/subset_fonts.py`（`fonttools` 利用）で `Sora`（ウェイト 300 暫定、`0-9:`）と `IBM Plex Sans JP`（400/500、ASCII＋曜日＋`%`＋矢印＋日本語 UI ラベル）の最小サブセットを Pack 2 冒頭で先行生成し `assets/fonts/` へ同梱する。ビルド時は `include_bytes!` で内蔵し、起動時に `fontdue` で事前ラスタライズ・キャッシュする。`Pixmap` へのテキスト合成は **Premultiplied Alpha 空間の `SourceOver`（または `tiny_skia::Mask` 経由）** で行い、ガラス半透明背景上のアンチエイリアス黒ずみを防ぐ。将来 Windows 通知で任意日本語を扱う場合は、サブセット外グリフのみ OS 標準フォントへフォールバックする層を `FontCache` に追加する。
- **アイコン**: `resvg` 不採用。Tabler Icons（MIT）由来の 24x24 幾何学パスを `crates/ui-renderer/src/icons.rs` に静的 `PathCmd` 配列として組み込み、`tiny-skia::Stroke` で直接描画する。

### 4.3 `D3D11_BOX` 差分更新の境界設計

- **手首ウォッチ**（基準 `512x620` 固定: 上部トースト枠 `512x64` ＋ 隙間 `12px` ＋ 上プレート `512x300` ＋ 透明隙間 `20px` ＋ 下ピルドック `512x104` ＋ 下部展開余白。`WRIST_ASPECT_RATIO = 512.0 / 620.0` への変更に伴い物理高さが約 `0.145m` となるため、`offset_y`・視認性は P3-08 実機 QA で微調整）:
  - 分変化（1 分ごと）: 時計＋日付矩形（±2px）のみ部分転送。
  - バッテリー変化（15 秒周期）: `Home` は右下 `96x64` 領域、`BatteryDetail` は変化行のみ部分転送。
  - ドック操作: 該当ボタン `80x80` 領域のみ部分転送。
  - トースト表示・6 秒後消去: 上部トースト枠 `512x68` 領域のみ部分転送。
  - ビュー切替・テーマ変更: テクスチャ全体転送。
- **仮想キーボード**（`minimum`: `960x320` / `compact`: `1152x360` / `full-size`: `1280x432`）:
  - ホバー・押下・Sticky 3 状態変化: 対象キー矩形 `±2px` のみ部分転送。
  - 配列・サイズ・テーマ変更: 全体転送（サイズ変更時は新 D3D11 テクスチャ生成＋旧 3F 遅延解放）。
- **デスクトップ操作バー**（固定サイズ **`640x480`**: 上部操作バー `640x96` ＋ 下部ウィンドウ設定ポップオーバー展開域、非展開時は下部完全透明＆ヒットテスト `None` で入力透過・テクスチャ再生成なし）:
  - ボタン状態変化・スライダー整数 `%` 変化: 該当ボタンまたはスライダー矩形 `±2px` のみ部分転送。
  - ウィンドウ設定ポップオーバー開閉・テーマ変更: 全体転送。

## 5. 実装フェーズとテスト計画【確定】

### 5.1 PR / Pack 単位のタスク分解

1. **Pack 1: テーマシステム・設定基盤（実装済み）**（`domain/src/theme/`, `ui_tokens.rs`, `config/`, `app/src/theme_loader/`, `config_watcher/`, `themes.toml`）
2. **Pack 2: 独立クレート `crates/ui-renderer` 構築**（`Cargo.toml` へ `crates/ui-renderer`・`fontdue` 追加、`scripts/subset_fonts.py` 実行と `assets/fonts/` 先行同梱、`THIRD_PARTY_NOTICES.md`、`ui-renderer/src/{lib,glass,font_cache,icons}.rs`、`app/src/ui_bridge.rs` へ旧 `command_executor/textures.rs` を置換統合、`runtime/mod.rs` の `RuntimeBundle` / `theme_generation` 接続）
3. **Pack 3: 手首ウォッチ UI 刷新＋時計側低バッテリートースト**（`domain/src/types/` と `wrist/` 事前分割、`WallClockKey` 統一、`WristToast`（固定長 `Copy`）・`battery_alert.rs`・`AppCommand::CycleTheme`、`ui-renderer/src/wrist.rs`、5 ボタンピルドック・5 行 `QuickSettings`）
4. **Pack 4: 仮想キーボード UI 刷新＋JIS/US × 3 サイズ対応**（`scripts/check_quality.ps1` の行数除外正規表現更新、`domain/src/keyboard_layout/` 6 プリセット＋サイズ別 `aspect_ratio()`、`SetKeyboardLayout { kind, size }`、`ui-renderer/src/keyboard.rs` 移設、`vr-openvr` から `tiny-skia` / `keyboard_renderer` / `keyboard_glyphs` 削除および既存テスト 3 本〔`keyboard_glyphs.rs`, `keyboard_renderer.rs`, `pack_g_keyboard_and_input.rs` の該当部〕を `ui-renderer/tests/` へ移設・分離）
5. **Pack 5: 複数ウィンドウ基盤・WGC 共有・操作バー刷新**（`domain/src/state/` 高行数ファイル事前分割、`INITIAL_COMMAND_CAPACITY = 192`、`domain/src/state/windows.rs`、`vr-openvr::OverlayManager` 20 枠化・`VR_OVERLAY_FLAG_IS_PREMULTIPLIED` 全バー適用・`set_laser_color(Rgba8)`、`platform-win/src/capture/hub.rs` 単一コンシューマ同期提出、`ui-renderer/src/desktop_bar.rs`（固定 `640x480`）、`runtime/recovery.rs` / `session.rs` の 0 枚スタート対応、2 列グリッド正面ピッカー、`app/Cargo.toml` から `tiny-skia` 直接依存削除）
6. **Pack 6: 実機 QA（P3-08）と最終チューニング**（0 枚〜複数ウィンドウ表示負荷、WGC 共有同期・最大 FPS 切替、2 列グリッド正面ピッカー操作感、手首 `512x620` 物理サイズ・斜め視認性・メインループ P99 `< 0.5ms` 維持）

### 5.2 品質ゲート・検証項目

- **単体テスト（`domain`）**: `theme`、`wrist/hit_test.rs`、`battery_alert.rs`、`keyboard_layout`（6 プリセット＋サイズ別アスペクト比）、複数ウィンドウ配列管理（0 枚スタート・上限 8 枚・`+` 追加・削除）、2 列グリッド正面ピッカー（ロック中固定・未ロック 0/1/2+ 枚分岐・選択確定・非選択 `pre_gather_pose` 復帰・キャンセル復帰・ポップオーバー/キーボード自動クローズ）、個別ロック、操作バー 1% スライダー境界（10〜100% クランプ・ドロップ時保存）。
- **オフスクリーン描画テスト（`ui-renderer`）**: `cargo test -p ui-renderer` で Windows / OpenVR なしに 4 テーマ × `reduce_transparency`・3 ビュー・トースト・3 サイズキーボード・固定 `640x480` 操作バー・ホバー往復時のアルファ非蓄積（旧 `pack_g` 移設分含む）の描画スモークテストを実行。
- **0 アロケーション検証**: `cargo test -p domain --test zero_alloc -- --test-threads=1`（`zero_alloc.rs` ヘルパー分離の上、8 ウィンドウ一括トグル・複数ウィンドウ追加/削除・正面ピッカー遷移・トースト表示/消去を含む 10,000 ティックで `total_allocs == 0`）。`platform-win` 側では `MonitorCaptureHub` の単一コンシューマ同期提出・`HMONITOR` 参照カウント共有・参照数 0 自動解放・リサイズ時 3F 遅延解放テストを検証。
- **静的解析・規約ゲート**: `scripts/check_quality.ps1`（`cargo fmt` / `cargo clippy --workspace --all-targets -- -D warnings` / 200 行ソフト・250 行ハード上限チェック）。
- **実機 QA（P3-08）**: 斜め 50°〜65° 視認性、`Sora` 300 vs 400 確認、4 テーマの暗所/明所コントラスト、手首トースト視認性、1% スライダー操作感、メインループ P99 `< 0.5ms` 維持。
