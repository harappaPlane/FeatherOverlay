# 修正・改善 TODO リスト（Phase 1 MVP 監査結果）

- **調査日**: 2026-12-15
- **対象コミット**: `develop` (`7c2d7c3` — Merge pull request #4 `feat/step4-app`)
- **参照基準**: `GEMINI.md` / `docs/spec.md` / `docs/design.md` / `config.example.toml`
- **品質ゲート現状**: `scripts/check_quality.ps1` は全ステップ PASS（`cargo fmt`, `cargo clippy -D warnings`, `cargo test --workspace`, `zero_alloc`, ハード 250 行上限）。ただし 200 行ソフト上限超過の警告が 6 ファイル存在する。

---

## サマリー

| 優先度 | 区分 | 件数 | 主な内容 |
| :--- | :--- | :---: | :--- |
| **P0** | クリティカル（実機ブロッカー / 安全性 / 入力スタック / 自滅） | 11 | オーバーレイ非表示時入力スタック、他 VR ゲーム終了で自滅、WGC リサイズ GPU UAF・`Recreate` 競合、D3D11 デバイスロスト復旧破綻、手首座標系ズレ、レーザードット横向き、ダブルクリック即ドラッグ化、SteamVR バインド不具合 等 |
| **P1** | 高優先度（仕様乖離 / 並行性 / リカバリ / 実機操作性 / 重要テスト欠陥） | 18 | `WgcSession` ドレイン・終了競合・Drop 順、`manifest.vrmanifest` 自動起動不備、`zero_alloc.rs` 未実行パス、動的リサイズ幅追従遅延、FBT バッテリー表示/収集上限、時計同期、`Ctrl+C`/`CTRL_CLOSE` 終了制御、実機 UX 改善 4 件（非ホバー誤グラブ・同時起動ゲーム操作遮蔽・グラブ手ぶれ補正・手首ウォッチ自然姿勢）、欠落成果物 等 |
| **P2** | 中優先度（P99 パフォーマンス / 信頼性 / UX / テスト拡充） | 20 | 手首 UI / キーボード再描画のホットパス最適化、非表示中 WGC 停止、`UpdateSubresource` 後 `Flush`、設定書戻しリトライ、ハイブリッド GPU 配慮、各種境界・エッジケース、単体/統合テスト拡充 等 |
| **P3** | 低優先度（クリーンアップ / 行数上限 / ドキュメント・配布整備） | 8 | 200 行ソフト上限超過 6 ファイル整理、デッドコード・未使用依存削除、CLI `--help` 対応、`README.md`・日本語ローカライズ・`design.md` 同期 等 |

---

## P0: クリティカル（実機テスト前に必須修正）

- [x] **P0-01: オーバーレイ非表示時に押下中のマウスボタン・Sticky 修飾キーが OS 側で押しっぱなしになる** (`platform-win`, `app`, `domain`)
  - **該当箇所**:
    - `crates/domain/src/state/lifecycle.rs:104-118`
    - `crates/app/src/command_executor/dispatch.rs:26-41`
    - `crates/app/src/command_executor/mod.rs:101-104`
    - `crates/platform-win/src/input/mod.rs:55-90, 122-133`
  - **問題**:
    デスクトップ非表示時、`domain` は同一ティック内に `MouseButton(false)` / `KeyScanCode(false)` を発行した直後に `AppCommand::ReleaseAllInputs` を発行する。しかし `WinInputSender::queue_*` は `SendInput` 実行前に `self.tracker` から押下状態を消去して `UP` イベントを `self.batch` に積むため、直後の `ReleaseAllInputs` が `self.batch.clear()` で未送信の `UP` イベントを破棄したうえで `!self.tracker.has_stuck_inputs()` と判定し、Windows へ何も送信せず終了する。同じ問題はティック途中のパニック/アンワインド時や UIPI 失敗時にも発生する。
  - **修正方針**:
    `WinInputSender::tracker` を「キュー済み状態」ではなく「OS へ実際に送信済み（`SendInput` が受理した）状態」に改める。`queue_*` での `tracker` 更新を削除し、`flush_batch_with` で実際に受理された `&inputs[..sent as usize]` のみ `tracker` へ反映する。回帰テスト（`down -> flush -> queue(up) -> release_all_stuck_inputs`）を `platform-win` と `app` の両方に追加する。

- [x] **P0-02: 任意の VR ゲーム終了（`VREvent_ProcessQuit`）でオーバーレイ自身が終了してしまう** (`vr-openvr`)
  - **該当箇所**: `crates/vr-openvr/src/context/mod.rs:115-126`
  - **問題**:
    `poll_events()` が `VR_EVENT_QUIT (700)` だけでなく `VR_EVENT_PROCESS_QUIT (701)` でも `AcknowledgeQuit_Exiting()` を呼び `VrEventAction::Quit` を返している。OpenVR では `VREvent_ProcessQuit` は任意の VR アプリ（VRChat や SteamVR Home 等）が終了するたびにブロードキャストされるため、ゲーム切替や終了のたびにオーバーレイが自滅する。
  - **修正方針**:
    終了判定を `event.eventType == VR_EVENT_QUIT` のみに限定する。モック FnTable を用いて `VR_EVENT_PROCESS_QUIT` が `VrEventAction::Continue` を返し `AcknowledgeQuit_Exiting` を呼ばない単体テストを追加する。

- [x] **P0-03: WGC 動的リサイズ時の 0 フレーム遅延解放（GPU Use-After-Free 競合）** (`platform-win`, `app`)
  - **該当箇所**:
    - `crates/platform-win/src/capture/frame_handler.rs:144-150`
    - `crates/platform-win/src/capture/mod.rs:95-108`
    - `crates/app/src/runtime/mod.rs:100, 134-143`
  - **問題**:
    リサイズ発生時、`OLD_SLOT` は WGC が `NEW_SLOT` を作成したティックで `DelayedReleaseQueue` に積まれ、3 ティック後にキューから解放される。デフォルト `90Hz / 30fps`（または静止画面・非表示中）では `NEW_SLOT` の最初のフレームが届く前に 3 ティック以上経過するため、`res.last_desktop_tex` のみが `OLD_SLOT` を保持する状態になり、新フレーム到着時に `res.last_desktop_tex = Some(new_tex)` で上書きした瞬間、OpenVR コンポジタ参照中の `OLD_SLOT` が **0 フレーム遅延で即解放** される。
  - **修正方針**:
    3 フレーム遅延解放のカウントダウン開始時点を「WGC リサイズ時点」ではなく「メインスレッドが OpenVR 表示スロットを旧スロットから切り替えた時点」にする。`WgcCapturer` 側で `active_display_slot: Option<Arc<TripleBufferSlot>>` を保持し、`try_acquire_latest_texture()` で異なるスロットへ切り替わった瞬間（または `stop()` 時）に旧スロットを `delayed_release.push(self.last_frame_index, prev)` へ投入する。

- [x] **P0-04: `Direct3D11CaptureFrame` とサーフェスを開いたまま `FramePool::Recreate` を呼んでいる** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/capture/frame_handler.rs:78-80, 112-153`
  - **問題**:
    `FrameGuard(frame)` と `surface` / `IDirect3DDxgiInterfaceAccess` / `src_tex` を保持したまま `pool.Recreate(...)` を呼び出している。WGC はアクティブなフレーム（チェックアウト中のバッファ）を `Close()` してから `Recreate` することを要求しており、デッドロック・リソースリーク・クラッシュの要因になる。また破棄される旧フレームに対して不要な COM クエリを実行している。
  - **修正方針**:
    `FrameGuard` を値渡しで `process_frame` に渡し、`frame.Surface()` 取得前に `frame.ContentSize()` をチェックする。サイズ不一致時は明示的に `drop(guard)`（`Close()` 実行）してから `pool.Recreate(...)` とスロット差し替えを行い即 return する。

- [x] **P0-05: D3D11 デバイスロスト復旧時のクロスデバイス UAF・旧 UI テクスチャ未解放・復旧失敗時の永久破損** (`app`, `platform-win`)
  - **該当箇所**:
    - `crates/app/src/runtime/recovery.rs:65-87`
    - `crates/app/src/command_executor/mod.rs:23-24, 62-76`
    - `crates/platform-win/src/capture/mod.rs:151-163`
  - **問題**:
    1. `CommandExecutor` の `keyboard_texture` / `wrist_texture` が非 `Option` のため、`500ms` バックオフおよび `D3dContext::new()` の前に旧デバイスの UI テクスチャを破棄できない（`docs/design.md` §4.4 違反）。
    2. `capturer.recover_device()` 内で `D3dContext::new()` が成功した後に `start_monitor()` が失敗すると、`recovery.rs:77-80` が早期 return し `rebuild_ui_textures()` が呼ばれない。次ティック以降は新デバイスが正常なため `is_device_lost() == false` となり、旧デバイス所有の UI テクスチャへ新デバイスコンテキストで `UpdateSubresource` が走り続け永久破損する（`rebuild_ui_textures()` 失敗時も同様）。
    3. `recover_device()` が 500ms スリープ前に `release_all_inputs()` を呼んでおらず、TDR 中に入力が押しっぱなしになる。
  - **修正方針**:
    - `keyboard_texture` / `wrist_texture` を `Option<ID3D11Texture2D>` 化し、`recover_device()` 開始時に `release_all_inputs()`・`clear_all_textures()`・`release_ui_textures()` を実行してからバックオフ待機する。
    - `D3dContext` 再生成と `start_monitor` の結果を分離するか、`ui_textures_dirty` フラグを設けて新デバイス生成後は必ず UI テクスチャを再構築（失敗時は次ティックで再試行）する。

- [x] **P0-06: 手首ウォッチの描画座標系（`/pose/raw`）と視線判定・レイキャスト座標系（`/pose/tip`）の不一致** (`vr-openvr`, `domain`, `assets`)
  - **該当箇所**:
    - `assets/bindings_*.json:9,13` (`/user/hand/*/pose/tip`)
    - `crates/vr-openvr/src/input/mod.rs:149-152`
    - `crates/vr-openvr/src/overlay/mod.rs:119-145` (`SetOverlayTransformTrackedDeviceRelative`)
    - `crates/domain/src/state/wrist_step.rs:30, 62-70, 102-106`
  - **問題**:
    OpenVR の `SetOverlayTransformTrackedDeviceRelative` はトラッキングデバイスの生姿勢（`mDeviceToAbsoluteTracking` = `/pose/raw`）基準で手首オーバーレイを配置する。一方、`VrInputAdapter` は `/pose/tip` を `FrameInput.left/right.pose` として渡しており、`domain` はそれを基準に視線角度判定と反対手レーザー交差判定を行う。実機コントローラーでは `/pose/raw` と `/pose/tip` に約 5〜10cm・35°〜60° の差があるため、見えているウォッチ面と当たり判定・自動表示角度が大きくズレる。
  - **修正方針**:
    レーザーポインター用には `/pose/tip` を維持しつつ、手首ウォッチの相対変換と `domain::wrist` 判定を同一基準フレームへ統一する。具体的には、(a) `FrameInput` の `ControllerSample`（または専用フィールド）に `GetDeviceToAbsoluteTrackingPose` 由来の raw 姿勢を追加して `domain::wrist` が raw 姿勢を使う、または (b) `OverlayManager::set_transform_for_role` 側で `raw_pose.inverse() * tip_pose * rel` へ変換して設定する。

- [x] **P0-07: レーザー着弾ドットが 90° 横向き（エッジオン）になり対象オーバーレイへ貫通する** (`vr-openvr`, `domain`)
  - **該当箇所**:
    - `crates/vr-openvr/src/overlay/laser.rs:74-78`
    - `crates/domain/src/math.rs:116-149`
    - `crates/vr-openvr/tests/laser_apply.rs:99`, `crates/vr-openvr/tests/pose_and_laser.rs:190`
  - **問題**:
    `laser_dot_transform` がビームの円柱ビルボード行列をそのまま流用している。ビームの `z_axis` は常に `ray_dir` と直交（`dot == 0`）するため、画面に正面からレーザーを当てると着弾ドットクワッドが画面と 90° 垂直の薄い板になり、さらに `z_axis * 0.002` のオフセットが画面の手前ではなく画面平面に沿った横ズレとなって半分めり込み Z-fighting を起こす。
  - **修正方針**:
    着弾ドットは HMD 方向（または `-ray_dir` = ビームの `y_axis`）を法線 `dot_z` とする球面ビルボード姿勢を構築し、位置オフセットも `hit_point + dot_z * LASER_DOT_Z_OFFSET_METERS`（または `hit_point - ray_dir * LASER_DOT_Z_OFFSET_METERS`）とする。関連テストも `dot_z · (-ray_dir) > 0` を検証するよう更新する。

- [x] **P0-08: ダブルクリックスナップが次ティックで即座に解除・ドラッグ化される（＋サブピクセル座標ズレ）** (`domain`)
  - **該当箇所**:
    - `crates/domain/src/state/pointer.rs:60-112`
    - `crates/domain/src/state/interaction.rs:58-75`
  - **問題**:
    1. 2 回目クリック押下時にスナップ座標 `(960, 540)` へ `MoveMouseAbs` + `LEFTDOWN` を送信しても、11ms 後の次ティック（トリガー押下継続中）に `step_drag` が無条件に `emit_hover_move` を呼び出し、カーソルを元の生座標（例: 8px 離れた `(968, 540)`）へワープさせ、同時に `dist > DRAG_THRESHOLD_PX (4.0)` で `is_dragging = true` にしてしまう。結果、OS にはダブルクリックではなくドラッグとして解釈される。
    2. 1 回目クリックは非丸め UV の `uv_to_sendinput_abs`、2 回目スナップ時は整数丸め後の `virtual_px_to_sendinput_abs` を使うため、小数ピクセル座標で 2 回の絶対座標が一致しない。
  - **修正方針**:
    - `ClickingOrDragging` に押下時の生ピクセル座標 `raw_press_px` を保持し、`!is_dragging` の間は `MoveMouseAbs` を発行せず（スナップ座標にロック）、`dist(cur_px, raw_press_px) > DRAG_THRESHOLD_PX` を超えて初めて `is_dragging = true` にして追従移動を開始する。
    - `last_left_click_abs: Option<(i32, i32)>` を保持し、スナップ時は完全一致する `prev_abs` を送信する。押下継続ティックを含む回帰テストを追加する。

- [x] **P0-09: SteamVR Input バインド不具合（Knuckles グラブ型不一致＋高優先度 Action Set による一部グローバル操作遮蔽）** (`assets`, `vr-openvr`)
  - **該当箇所**:
    - `assets/bindings_knuckles.json:41-82, 105-122`
    - `assets/bindings_oculus_touch.json:41-64, 105-122`
    - `assets/bindings_vive_controller.json:65-82, 105-140`
    - `assets/actions.json:40-41`
  - **問題**:
    1. `bindings_knuckles.json` で boolean アクション `/actions/global/in/grab` を `mode: "force_sensor"` の `inputs.force`（アナログ `vector1`）へバインドしており、Valve Index コントローラーでグラブが正常動作しない。
    2. 全 3 コントローラーで、`/actions/overlay_active`（優先度 `0x01000000`）が `/input/a`（Knuckles）・`/input/x` `/input/a`（Oculus Touch）・`/input/trackpad`（Vive Wand）を占有するため、オーバーレイへホバーした瞬間に同じ物理ソースを使う `/actions/global`（優先度 `0`）の `toggle_keyboard` や `reset_overlay_pose` が SteamVR 仕様により遮蔽され動作しなくなる。
  - **修正方針**:
    1. `bindings_knuckles.json` のグリップを `mode: "grab"` + `inputs.grab`（または `mode: "button"` + `click`）へ変更する。
    2. `/actions/global` と `/actions/overlay_active` 間で物理入力ソースが衝突しないバインド配置にする（またはオーバーレイホバー中も有効にしたいアクションを衝突しないボタンへ移設・調整する）。

- [x] **P0-10: モニター構成変更復旧時の一時的な `switch_monitor` 失敗でキャプチャが永久停止する** (`app`)
  - **該当箇所**:
    - `crates/app/src/runtime/recovery.rs:30-61`
    - `crates/app/src/command_executor/dispatch.rs:70-78`
  - **問題**:
    `refresh_monitors()` が `*monitors = latest` で先にハッシュを更新した直後に `capturer.switch_monitor(hmon)` を呼ぶ。ディスプレイ復帰直後などで一時的に失敗すると `capturer` は `session = None` になるが、`is_monitor_closed() == false` かつ `latest.layout_hash == monitors.layout_hash` となるため、以降の 2 秒ポーリングが毎回早期 return し、キャプチャが永久に復旧しない（`AppCommand::SwitchMonitor` 失敗時も同様）。
  - **修正方針**:
    モニターが 1 台以上存在するにもかかわらず `res.capturer.current_hmonitor().is_none()` の場合は 2 秒ポーリングで再接続をリトライする条件を追加する。

- [x] **P0-11: 安全な公開関数 `D3dContext::update_texture_region` の検証不足による UB リスク、および `domain` の `NaN`/特異姿勢ガード欠落** (`platform-win`, `domain`)
  - **該当箇所**:
    - `crates/platform-win/src/d3d/texture.rs:88-150`
    - `crates/domain/src/state/interaction.rs:30-33`
    - `crates/domain/src/state/wrist_step.rs:92-95`
    - `crates/domain/src/state/grab.rs:20-66`, `crates/domain/src/math.rs:173-194`
  - **問題**:
    1. `update_texture_region` が `texture.GetDesc()` を確認せず 4 bytes/px と領域内を仮定しており、別フォーマットテクスチャでバッファオーバーリード UB・領域外ボックスでサイレント失敗する。
    2. `step_active_click` が `!ctrl.trigger_value.is_finite()` を検査しておらず `NaN` でクリック/キーが解放不能になる。
    3. `wrist_step.rs` が `DeviceBattery` の `f32` を直接 `!=` 比較しており、`NaN` 混入時に毎ティック 90Hz で `RedrawWristUi` 無限発火（さらに 1% 未満の揺らぎでも再描画）が起きる。
    4. `begin_grab`/`step_grab`/`hmd_front_pose` に `is_finite()`・正則性・`min <= max` ガードがなく、非有限/特異姿勢で `NaN` 汚染、未検証設定の `.clamp` でパニックし得る。
  - **修正方針**:
    - `update_texture_region` で `GetDesc()` により `DXGI_FORMAT_B8G8R8A8_UNORM`・`SampleDesc.Count == 1`・`right <= Width`・`bottom <= Height` を検証する。
    - `interaction.rs` に `!ctrl.trigger_value.is_finite()` を追加。
    - バッテリー比較を整数パーセント（0..=100、非有限は 0）＋ `present` ＋ `is_charging` の正規化比較にする。
    - `grab.rs` / `math.rs` に有限性・行列式・クランプ境界防御を追加する。

---

## P1: 高優先度（仕様・設計乖離 / 並行性・終了・リカバリ・重要テスト欠陥）

- [x] **P1-01: `WgcSession` のフレーム未ドレイン・Drop 時のインフライトコールバック競合・エラー時リーク・構造体 Drop 順** (`platform-win`)
  - **該当箇所**:
    - `crates/platform-win/src/capture/frame_handler.rs:75-80`
    - `crates/platform-win/src/capture/frame_pool.rs:22-28, 58-127`
    - `crates/platform-win/src/capture/mod.rs:21-31`
  - **問題**:
    1. `FrameArrived` が `TryGetNextFrame()` を 1 回しか呼ばないため、2 枚プールに溜まったフレームをドレインできず遅延増大・ストールの原因になる。
    2. `WgcSession::drop` の `RemoveFrameArrived`/`Close` は既に実行中の MTA コールバック完了を待たないため、終了後やデバイスロスト復旧後に旧コールバックが `CopyResource`/`pending_retired` へ書き込む競合がある。
    3. `WgcSession::start` 途中の失敗時に生成済み `frame_pool`/`session` の `.Close()` および登録済みイベントトークン解除が漏れる。
    4. `WgcCapturer` のフィールド先頭が `d3d: D3dContext` のため `session`/`slot_store` より先に Drop される（`WgcSession` も `item` -> `frame_pool` -> `session` 順）。
  - **修正方針**:
    `while let Ok(frame) = pool.TryGetNextFrame()` で最新フレームのみ残してドレインする。セッションごとの `stopped: Arc<AtomicBool>` を導入して `Drop` 先頭で `true` にし、コールバック先頭・スワップ前でチェックする。終了順を `stopped -> session.Close() -> RemoveFrameArrived -> frame_pool.Close() -> RemoveClosed` にし、初期化失敗時も RAII で解放する。`WgcCapturer` の `d3d` を最終フィールドへ、`WgcSession` を `session -> frame_pool -> item` 順へ並び替える。

- [x] **P1-02: SteamVR 自動起動マニフェスト登録が機能しない** (`assets`, `vr-openvr`, `app`)
  - **該当箇所**:
    - `assets/manifest.vrmanifest:8`
    - `crates/vr-openvr/src/context/mod.rs:131-150`
    - `crates/vr-openvr/src/openvr_capi.rs:448-457`
  - **問題**:
    1. `manifest.vrmanifest` が `"is_dashboard_overlay": false` になっており、SteamVR のスタートアップオーバーレイアプリとして自動起動対象にならない。
    2. `register_manifest()` が `AddApplicationManifest` のみを呼び `SetApplicationAutoLaunch` を持たないため、登録だけでは自動起動が有効化されない。
  - **修正方針**:
    `manifest.vrmanifest` を `"is_dashboard_overlay": true` に修正し、`VR_IVRApplications_FnTable` へ `SetApplicationAutoLaunch`（`IVRApplications_007` スロット検証済み）を追加して `--register-manifest` 時に有効化（またはオプション指定）できるようにする。

- [x] **P1-03: `tests/zero_alloc.rs` のフェーズ設計バグにより必須パスの大半が未検証** (`domain`)
  - **該当箇所**: `crates/domain/tests/zero_alloc.rs:31-160`（`docs/design.md` §8.1）
  - **問題**:
    フェーズ構成ミスにより、10,000 ティックの実行中に以下が **一度も実行されていない**：
    - ダブルクリックスナップ（phase 2 の立ち上がりエッジ妨害＋phase 5-7 のドラッグ化により `last_left_click_ms == None`）
    - マウスホイールスクロール（phase 11 は右クリック解放ティックで `step_scroll` 未到達）
    - 手首ボタンアクション実行・`SaveConfigAsync`（phase 21 でトリガー解放と同時にレイを外してキャンセル）
    - デスクトップ非表示/再表示（`ReleaseAllInputs`）、Sticky `Locked` 修飾キー、US 配列 `ImeToggle` 展開
  - **修正方針**:
    フェーズを再設計し、全必須コマンド種別が実際に 1 回以上発行されたことをアサートしつつ `total_blocks == 0 && total_bytes == 0` を検証する。

- [x] **P1-04: 動的解像度変更時の幅更新が最大 2 秒遅延し、無関係なモニター変更でも WGC が不要再起動する** (`app`)
  - **該当箇所**:
    - `crates/app/src/runtime/mod.rs:134-149`
    - `crates/app/src/runtime/recovery.rs:30-61`
  - **問題**:
    1. メインループが `tex.size()` の変化を見ておらず、WGC がインプレースリサイズしても最大 2 秒間 `domain` のアスペクト比・オーバーレイ幅・レーザー UV が古いまま歪む（`docs/design.md` §4.3 乖離）。
    2. 2 秒後の `refresh_monitors()` で `layout_hash` が変わると、リサイズ済みや無関係な別モニター挿抜でも `clear_texture` + `switch_monitor` で稼働中 WGC セッションを強制再起動して暗転させてしまう。
  - **修正方針**:
    `tex.size()` 変化検知時に即時モニター情報/幅を同期する。また `refresh_monitors()` では `closed || next_hmon != prev_hmon || res.capturer.current_hmonitor() != next_hmon` のときのみ WGC を再起動し、同一モニター維持時は `sync_monitor_topology()` によるレイアウト・幅更新のみ行う。

- [x] **P1-05: 終了制御（`CTRL_CLOSE_EVENT` / `CTRL_SHUTDOWN_EVENT`）・SteamVR リトライ待機中の `Ctrl+C` 応答性・パニック時入力解放** (`app`, `vr-openvr`)
  - **該当箇所**:
    - `crates/app/src/runtime/ctrl_c.rs:50-59`
    - `crates/vr-openvr/src/context/mod.rs:44-71`
    - `crates/app/src/main.rs:31-37`
  - **問題**:
    1. `CTRL_CLOSE_EVENT` / `CTRL_LOGOFF_EVENT` / `CTRL_SHUTDOWN_EVENT` はハンドラが戻った瞬間に Windows がプロセスを強制終了するため、メインスレッドの入力解放・オーバーレイ破棄・`VR_ShutdownInternal` が完了前に打ち切られる。
    2. `VrContext::init_with_retry` が `2000ms` 連続スリープするため `Ctrl+C` が最大 2 秒ブロックされ、毎回 `openvr_api.dll` のロード/アンロードを繰り返している。
    3. `install_panic_hook` は `stderr` 出力のみで、ワーカースレッドでのパニックや FFI 境界 abort 時に押下中 OS 入力を解放せずランタイム停止もしない。
  - **修正方針**:
    - `CTRL_CLOSE/LOGOFF/SHUTDOWN` 時はメインループの `shutdown()` 完了シグナルを短時間（最大 3〜4 秒）待ってからハンドラを返す。
    - `init_with_retry` は DLL をループ外で 1 度だけロードし、`50ms` 刻みで `should_stop()` を確認しながら待機する。
    - 押下中ボタン/修飾キーのグローバル原子的ビットマスクを保持し、パニックフックから緊急解放 `SendInput` と `request_stop()` を実行する。

- [x] **P1-06: `VR_InitInternal2` の FFI 戻り値型不一致と SteamVR 起動中一時 IPC エラーの非リトライ扱い** (`vr-openvr`)
  - **該当箇所**:
    - `crates/vr-openvr/src/openvr_capi.rs:75-81, 459-463, 518-527`
    - `crates/vr-openvr/src/context/helpers.rs:29-39`
  - **問題**:
    1. `FnVrInitInternal2` の戻り値型が `isize` になっているが、公式 `openvr.h` は `uint32_t` (`u32`)。
    2. SteamVR 起動直後・再起動中に出やすい `302` (`IPC_SharedStateInitFailed`), `303` (`IPC_CompositorInitFailed`), `305` (`IPC_Failed`), `306` (`IPC_CompositorConnectFailed`), `309` (`IPC_ConnectFailedAfterTargetExited`), `137` (`Init_RebootingBusy`) がリトライ対象外のため即終了してしまう。
  - **修正方針**:
    `FnVrInitInternal2` を `u32` に修正し、上記の一時 IPC / 再起動エラーコードを `is_retryable_init_error` に追加する。

- [x] **P1-07: FBT 環境でのバッテリー表示上限（4 台打ち切り）および 6 台以上トラッカー接続時のコントローラー欠落** (`app`, `vr-openvr`)
  - **該当箇所**:
    - `crates/app/src/wrist_ui/draw.rs:46-57`
    - `crates/vr-openvr/src/battery/mod.rs:153-188`
  - **問題**:
    1. `draw_clock_and_batteries()` が `drawn >= 4` で打ち切るため、HMD + 左右コントローラー + FBT トラッカー 3 台の構成で `T2`・`T3` 以降が表示されない（`docs/spec.md` §2.4 乖離）。
    2. `collect_battery_entries()` がトラッカー数を上限 5 に絞らず `out.is_full()`（8 要素）まで詰めるため、6〜8 台トラッカー接続時に OpenVR インデックス順で左右コントローラーが押し出されて欠落する。
  - **修正方針**:
    1. 手首 UI のバッテリーピルを 4 列×2 段のコンパクト表示（最大 8 デバイス）対応にする。
    2. `collect_battery_entries()` で `tracker_ordinal >= (MAX_TRACKED_DEVICES - 3) as u8` の余剰トラッカーをスキップし、HMD・左右コントローラー枠を常に保護する。

- [x] **P1-08: 手首ウォッチの時計更新タイミングがモノトニック時間駆動で壁時計とズレる** (`app`, `domain`)
  - **該当箇所**:
    - `crates/app/src/runtime/mod.rs:87, 122`
    - `crates/domain/src/state/wrist_step.rs:87-91`
  - **問題**:
    `domain` は起動経過時間 `now_ms / 1000` の変化で `RedrawWristUi` を発行しているが、描画は Win32 壁時計 `GetLocalTime()` を使っている。起動位相のズレにより表示が常に最大 ~999ms 遅れ、時刻同期/DST/アイドル時にも秒飛び・停滞が起きる。また手首非表示中も毎 90Hz ティックで `GetLocalTime()` を呼んでいる。
  - **修正方針**:
    `FrameInput` に壁時計秒（例: `clock_sec: u32`）を持たせて `domain` の秒変化トリガーに使う（`now_ms` はモノトニック維持）、あるいは `RedrawWristUi` 発行側/手首表示時のみ壁時計変化で差分発火させる。

- [x] **P1-09: `domain` ステートマシンのモード間エッジケース競合（グラブ/クリック中グローバル操作・手首遷移・`grab_override`・非表示時クリック履歴）** (`domain`)
  - **該当箇所**:
    - `crates/domain/src/state/mod.rs:156-165`
    - `crates/domain/src/state/lifecycle.rs:81-118, 158-183`
    - `crates/domain/src/state/wrist_step.rs:149-176`
    - `crates/domain/src/state/interaction.rs:28-45`
    - `crates/domain/src/state/pointer.rs:23-26, 66`
  - **問題**:
    1. `Grabbing` 中の `reset_overlay_pose` が同一ティック後半の `step_active_grab` に即上書きされる；`ClickingOrDragging` 中の `switch_monitor` / `reset_overlay_pose` がボタン押下のまま別モニターへドラッグしてしまう。
    2. `step_wrist_interaction` が `ToggleQuickSettings` 押下直後に古い `hovered` を保存して「Back」ボタンが 1 フレーム誤ハイライトされ、`ToggleWristHand` 押下直後に装着腕と操作手が一致する不正な `WristInteracting` を 1 フレーム作る。
    3. `grab_override` が同ティックで非表示になったキーボードを掴み得て、キーボードホバーハイライトを消し忘れ、中断クリックをダブルクリック起点に記録してしまう。
    4. `set_desktop_visible(false)` が `end_click(0, ...)` で `last_left_click_ms = Some(0)` を書き込み、`reset_hover` もダブルクリック履歴を消さず、`now_ms.saturating_sub(prev_ms)` が非単調時刻を誤判定する。
  - **修正方針**:
    `reset_pose`/`cycle_monitor`/`select_monitor` で進行中の `Grabbing`/`ClickingOrDragging` を安全解除、`execute_wrist_action` 後に `hovered`/モードを再評価、`grab_override` にキーボード可視判定＋ホバー解除＋キャンセル専用メソッド（`cancel_click`）を導入、`reset_hover` でダブルクリック履歴もクリアする。

- [x] **P1-10: `config/validate.rs` の `hide_angle_deg` 境界判定に `f32` 許容誤差がなく正当な境界値を誤拒否する** (`domain`)
  - **該当箇所**: `crates/domain/src/config/validate.rs:66`（参考: 60 行目）
  - **問題**:
    60 行目のトリガーヒステリシス判定には `+ 1e-5` がある一方、66 行目の `if w.hide_angle_deg < w.show_angle_deg + 5.0` には許容誤差がなく、`show_angle_deg = 27.01, hide_angle_deg = 32.01` など 120 組の正当な `+5.0°` 境界ペアが `f32` 丸め誤差で拒否される。
  - **修正方針**:
    `if w.hide_angle_deg + 1e-5 < w.show_angle_deg + 5.0` に修正し、該当境界ペアの単体テストを追加する。

- [x] **P1-11: `TripleBufferCore`/`TripleBufferSlot` の公開 `&self` SPSC 競合と `SetOverlayTexture` 前スロット返却窓** (`platform-win`)
  - **該当箇所**:
    - `crates/platform-win/src/capture/triple_core.rs:19-74`
    - `crates/platform-win/src/capture/triple_buffer.rs:134-180`
    - `crates/platform-win/src/lib.rs:13`
  - **問題**:
    1. `TripleBufferCore`/`TripleBufferSlot` が `pub` かつ `Sync` な `&self` API として公開されており、外部から複数コンシューマ/プロデューサが呼ぶと 3 スロット不変条件 `{write, shared, displaying} = {0, 1, 2}` が破綻する。
    2. `acquire_display()` が `SetOverlayTexture` 呼び出し前に旧表示スロットを `shared` へ返すため、転送失敗時や `> 1/capture_fps` のスパイク時に OpenVR 表示中テクスチャへ WGC が上書きする理論的窓がある。
  - **修正方針**:
    公開可視性を `pub(crate)`（または SPSC を型で強制するハンドル分離）へ絞り、呼び出し側で `submit_d3d11_texture` 失敗時に `clear_texture` / 復旧を行うようにする。

- [x] **P1-12: `ID3D11Multithread` クエリ先の MSDN・設計書との不整合** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/d3d/mod.rs:68-75`（`docs/spec.md` §5, `docs/design.md` §4.1）
  - **問題**:
    `ID3D11Multithread` を `ID3D11Device` から `cast()` している。MSDN 公式仕様では `ID3D11Multithread` は即時 `ID3D11DeviceContext` に対して `QueryInterface` すべきであり（`ID3D10Multithread` が `ID3D11Device` 向け）、ドライバラッパーや一部環境で `E_NOINTERFACE` になる恐れがある。
  - **修正方針**:
    `context.cast::<ID3D11Multithread>()`（または設計書通り `device.cast::<ID3D10Multithread>()`）へ修正し、`D3dContext::new()` のスモークテストを追加する。

- [x] **P1-13: `HighResTimer::new()` に Win10 1803 未満向けフォールバックがない** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/timer.rs:38-52`
  - **問題**:
    `CREATE_WAITABLE_TIMER_HIGH_RESOLUTION` 非対応環境で即起動失敗する。
  - **修正方針**:
    高分解能フラグ付き生成が失敗した場合に標準 `CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0)` へフォールバックする。

- [x] **P1-14: 仕様書・設計書で規定されたワークスペース成果物の欠落（`THIRD_PARTY_NOTICES.md`・`criterion`・`tracing`/`thiserror`）** (Workspace, `app`)
  - **該当箇所**: リポジトリルート、`Cargo.toml`、`crates/app/src/`（`docs/spec.md` §6, `docs/design.md` §1.3, §7.4, §8.2）
  - **問題**:
    1. `THIRD_PARTY_NOTICES.md`（OpenVR SDK 3-Clause BSD 等のライセンス表記）が未作成。
    2. `criterion` による `domain::state::tick()` ベンチマーク（目標 `< 5 µs`）が未実装。
    3. `tracing` / `thiserror` が未導入で全ログが生の `eprintln!`。SteamVR 自動起動時などコンソール無しの実行では診断ログが完全に失われ、`config_watcher` のリロード成功ログ（`Config reloaded`）も出力されない。
  - **修正方針**:
    `THIRD_PARTY_NOTICES.md` を作成、`crates/domain/benches/` に `criterion` ベンチを追加、`tracing`（ファイル/デバッグ出力対応可能な購読者設定）と `thiserror` 導入を検討・整備する。

- [x] **P1-15: レーザーを画面に向けていなくてもグリップで画面を動かせてしまう（非ホバー誤グラブ）** (`domain`, `assets`)
  - **該当箇所**: `crates/domain/src/state/interaction.rs`, `crates/domain/src/state/grab.rs`, `assets/bindings_*.json`
  - **問題**（実機フィードバック）:
    レーザーがデスクトップ／キーボードにヒットしていない状態でもグリップ入力で `begin_grab` が発火するため、別操作やゲーム中のグリップで意図せずオーバーレイが動いてしまう。
  - **修正方針**:
    レーザーが対象オーバーレイ（Desktop または Keyboard）へ実際にヒットしているホバー中のみグラブ開始を許可する。

- [x] **P1-16: レーザーを画面に向けると同時起動している VR ゲームの操作ができなくなる** (`domain`, `vr-openvr`, `app`, `assets`)
  - **該当箇所**: `crates/domain/src/state/mod.rs`, `crates/domain/src/wrist/`, `crates/vr-openvr/src/input/mod.rs`, `assets/actions.json`, `assets/bindings_*.json`
  - **問題**（実機フィードバック）:
    レーザーが画面をかすめただけで高優先度 Action Set（`/actions/overlay_active`）が即座に有効化され、同時起動中ゲーム（VRChat 等）のトリガー／スティック／ボタン操作が奪われる。
  - **修正方針**:
    - 手首ウォッチ（および必要に応じてショートカット）に **「操作ロック（閲覧専用／入力透過）」モード** を追加し、ロック中はレーザー判定および高優先度 Action Set の奪取を無効化してゲーム操作を一切阻害しないようにする。
    - あわせて操作可能状態でも不要なゲーム入力（移動スティック等）の奪取を最小化するバインド・優先度設計に見直す。

- [x] **P1-17: 画面を掴んで移動するとガタガタ震える（グラブ時の手ぶれ補正）** (`domain`, `config`)
  - **該当箇所**: `crates/domain/src/state/grab.rs`, `crates/domain/src/config/`, `config.example.toml`
  - **問題**（実機フィードバック）:
    `step_grab` が 90Hz の生コントローラー姿勢を 1:1 でそのまま適用しているため、1.5m 先のてこ比により手首の微小振動が大きく増幅され画面がガタガタ震える。
  - **修正方針**:
    グラブ中の位置・回転に 0 アロケーションのスムージング（指数平滑 `lerp`/`slerp` または One-Euro Filter）を導入し、`config.toml` から補正強度を調整可能にする。

- [x] **P1-18: 手首ウォッチの位置・角度が不自然で手首を強く曲げないと確認できない（腕時計の自然な姿勢へ改善）** (`domain`, `config`)
  - **該当箇所**: `crates/domain/src/config/`, `crates/domain/src/wrist/mod.rs`, `config.example.toml`（関連: **P0-06**）
  - **問題**（実機フィードバック）:
    既定値（`offset_z = -0.08`, `rotation_x_deg = 30.0`）がコントローラー前方・手首側向きになっており、さらに P0-06 の `/pose/raw`・`/pose/tip` 座標系ズレも重なって、手のひら側へ手首を痛くなるほど強く曲げないと時計を確認できない。
  - **修正方針**:
    P0-06 の座標系統一とあわせて、自然な腕時計確認姿勢（手の甲・手首の上面側＝コントローラー `+Y` 方向を法線、手首寄りの `+Z` オフセット、`rotation_x_deg ≈ -80°〜-90°` 付近）へ既定のオフセット・回転を再設計し、左右ハンド切替時も自然な向きになるようにする。

---

## P2: 中優先度（P99 パフォーマンス・信頼性・UX・テスト拡充）

### パフォーマンス・ホットパス最適化（P99 < 0.5ms / 0 アロケーション強化）

- [x] **P2-01: `RedrawWristUi` の 1 Hz ごとのヒープ確保・大量 `fill_rect`・768KB 全転送を最適化** (`app`)
  - **該当箇所**: `crates/app/src/wrist_ui/draw.rs:37-160`, `glyphs.rs:4-24`, `style.rs:19-35`, `command_executor/textures.rs:70-90`
  - **問題**:
    手首表示中は 1 秒ごとに再描画が走り、90Hz 動作では **全フレームの 1.11% = P99 バケットを直撃** する。現状は毎秒 15〜25 回の `String`/`PathBuilder` ヒープ確保、5×7 文字ごとの ~1,500 回 `fill_rect`、768KB の全画面再描画・転送を行っている。
  - **修正方針**:
    `ArrayString` / スタックバッファでの整形、枠線の 4 辺 `fill_rect` 化、5×7 グリフのピクセルスライス直接書き込み、および時計秒更新のみの `D3D11_BOX` 部分アップロードへ最適化する。

- [x] **P2-02: `KeyboardRenderer` のキー再描画時ヒープ確保・分数スケール文字ボケ・パディング部アルファ蓄積を解消** (`vr-openvr`)
  - **該当箇所**: `crates/vr-openvr/src/keyboard_glyphs/mod.rs:48-86, 143-169`
  - **問題**:
    1. 単一キー再描画時に半透明背景 `(24, 26, 32, 245)` を `BlendMode::SourceOver` で上書きするためアルファが 255 に蓄積し、ホバーしたキーの周囲に不透明な縁（ハロー）が残る。
    2. ホバー/押下変化のたびに `PathBuilder` が `Vec` をヒープ確保し、また分数 `fit_scale` により 5×7 ピクセルフォントがぼやける。
  - **修正方針**:
    背景塗りつぶしに `BlendMode::Source` を使用し、枠線と 5×7 グリフを整数スケールでピクセルバッファへ直接書き込んで 0 アロケーション＋鮮明表示にする。

- [x] **P2-03: 2 秒周期 `enumerate_monitors()` の `Vec` ヒープ確保を排除** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/monitor_enum/win32.rs:19`, `crates/app/src/runtime/mod.rs:145`
  - **問題**:
    メインループのレイテンシ計測範囲内で 2 秒ごとに `Vec::with_capacity` をヒープ確保している。
  - **修正方針**:
    スタック上の `ArrayVec<MonitorInfo, 16>`（または `32`）を使用する。

- [x] **P2-04: デスクトップ非表示中も WGC が GPU `CopyResource` + `Flush()` を継続している** (`platform-win`, `app`)
  - **該当箇所**: `crates/app/src/runtime/mod.rs:134-143`, `crates/platform-win/src/capture/frame_handler.rs:95-99`
  - **問題**:
    デスクトップオーバーレイ非表示中も WGC ワーカースレッドは `capture_fps` で GPU コピー＋フラッシュを継続しており、VR ゲームの GPU 帯域を無駄に消費する。
  - **修正方針**:
    `WgcCapturer` に `paused: Arc<AtomicBool>` を追加し、非表示時は `FrameArrived` 内でフレームを破棄して `CopyResource` + `Flush()` をスキップする（セッション自体は維持し再表示を即座に行う）。

- [x] **P2-05: レーザー毎ティック冗長 IPC 呼び出しと直アルファテクスチャの黒縁ハロー解消** (`vr-openvr`)
  - **該当箇所**: `crates/vr-openvr/src/overlay/laser.rs:83-169`
  - **問題**:
    1. `apply_laser_visual()` が可視状態無変化でも毎 90Hz ティックで `ShowOverlay`/`HideOverlay` IPC を発行している。
    2. レーザー/ドットの透明ピクセルが `[0, 0, 0, 0]` かつ非プリマルチプライドのため、GPU バイリニア補間で境界に暗い縁（ハロー）が出る。
  - **修正方針**:
    可視状態キャッシュにより遷移時のみ `ShowOverlay`/`HideOverlay` を呼び、透明ピクセルの RGB を発光色 `[100, 210, 255, 0]` に揃える（または `VR_OVERLAY_FLAG_IS_PREMULTIPLIED` を有効化する）。

- [x] **P2-06: `WgcCapturer` ホットパスの不要な原子操作（`swap` / `load_full`）と初回リサイズ時確保の削減** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/capture/mod.rs:97, 168`, `crates/platform-win/src/capture/delayed_release.rs:27`
  - **修正方針**:
    `drain_worker_retired` は `load(Acquire)` で先にチェックし、`try_acquire_latest_texture` は `store.load()` 後に `acquire_display()` が `Some` のときだけ `Arc::clone` する。`DelayedReleaseQueue::new` は `VecDeque::with_capacity(8)` で事前確保する。

### 信頼性・エッジケース・UX 改善

- [x] **P2-07: `UpdateSubresource` 後の `Flush()` 欠如および OpenVR 転送エラーの握りつぶし解消** (`app`, `platform-win`)
  - **該当箇所**:
    - `crates/app/src/runtime/mod.rs:138-142`
    - `crates/app/src/command_executor/textures.rs:43-97`
    - `crates/platform-win/src/d3d/texture.rs:88-150`
  - **問題**:
    UI テクスチャ更新後に `context.Flush()` が呼ばれておらず、また `submit_d3d11_texture` や `overlays.*` のエラーがすべて `let _ =` で無視されている（`docs/design.md` §4.4 では OpenVR 転送エラーもデバイス状態確認契機）。
  - **修正方針**:
    UI 部分/全体更新後に `d3d.flush()` を呼び、OpenVR 転送エラーをログ出力（レート制限付き）＋デバイスロスト確認へ繋げる。

- [x] **P2-08: `config_watcher` の `fs::rename` リトライ欠如・サイレント失敗・デッドコード修正** (`app`)
  - **該当箇所**: `crates/app/src/config_watcher/io.rs:72-95`, `poller.rs:13-18, 70-85`, `mod.rs:70-81`
  - **問題**:
    読み込み側には Windows 共有ロックリトライがあるが、`atomic_write_config` の `fs::rename` にはリトライがなく AV/エディタと競合すると設定保存が失われる。また初回書き出し失敗・スレッド生成失敗が黙殺され、`poller.rs:77-79` の自己リロード抑止分岐が到達不能デッドコードになっており、リロード成功ログも無い。
  - **修正方針**:
    `fs::rename` へ短時間リトライ（3〜5 回、15〜25ms）を追加し、初期化/スレッド生成失敗を警告ログ出力、リロード成功ログを追加、重複 mtime チェックを整理する。

- [x] **P2-09: パディング付き WGC サーフェス対応（`CopySubresourceRegion`）および `recover_device` 失敗時の `current_hmonitor` 整合** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/capture/frame_handler.rs:29-37, 157-174`, `crates/platform-win/src/capture/mod.rs:151-163`
  - **問題**:
    1. WGC がパディング付きテクスチャ（`desc.Width > content_w` 等）を返した場合、完全一致チェックにより全フレームが永久ドロップされる。
    2. `recover_device()` で `D3dContext::new()` 失敗時に `current_hmonitor` が古い `Some` のまま残る。
  - **修正方針**:
    `desc.Width >= slot.width && desc.Height >= slot.height` を許容し、サイズ不一致時は `CopySubresourceRegion` で有効領域のみコピーする。`recover_device` 破棄時に `current_hmonitor = None` を明示クリアする。

- [x] **P2-10: HMD 一時トラッキングロスト時の床原点スナップ・`poll_frame_input` 失敗スパム・バッテリー取得失敗時の `0%` 誤表示** (`vr-openvr`, `app`)
  - **該当箇所**:
    - `crates/vr-openvr/src/input/mod.rs:129`
    - `crates/app/src/runtime/mod.rs:114-118`
    - `crates/vr-openvr/src/battery/query.rs:65-72`
  - **問題**:
    1. `poll_hmd_pose` が 1 フレーム `None` を返すと `Affine3A::IDENTITY`（床原点）へフォールバックし、初回配置や手首視線判定が破綻する。
    2. `poll_frame_input` 継続失敗時に 90Hz でログスパムし、押下中入力が解放されない。
    3. `GetFloatTrackedDeviceProperty` がエラーを返しても `provides_battery: true, level: 0.0` で `0%` 表示になる。
  - **修正方針**:
    `VrInputAdapter` に直前有効 HMD 姿勢をキャッシュし、`poll_frame_input` 失敗ログをスロットリング＋入力解放、`lvl_err != TRACKED_PROP_SUCCESS` 時はデバイスをスキップする。

- [x] **P2-11: 手首 UI の初回表示フラッシュ・可視状態表示不足・単一モニター切替暗転** (`domain`, `app`)
  - **該当箇所**:
    - `crates/domain/src/state/wrist_step.rs:42-85, 189-194`
    - `crates/app/src/wrist_ui/mod.rs:23-24`, `style.rs:19-35`
    - `crates/domain/src/state/lifecycle.rs:158-172`, `crates/app/src/command_executor/dispatch.rs:70-78`
  - **問題**:
    1. `SetOverlayVisible(Wrist, true)` が姿勢・幅・初回 `RedrawWristUi` より先に発行され、初回表示で 1 フレーム空白/既定姿勢がちらつく恐れがある。
    2. `WristUiSnapshot` の `desktop_visible`/`keyboard_visible` が描画に使われておらず、ON/OFF 状態がボタン上で分からない。
    3. 1 モニター環境でも `cycle_monitor()` が `SwitchMonitor { index: 0 }` を発行して画面が暗転再構築され、コントローラー経由の切替で `wrist.dirty` が立たない。
  - **修正方針**:
    手首の姿勢・幅・再描画を `SetOverlayVisible(true)` より先に発行する。ランチャーボタンに `desktop_visible`/`keyboard_visible` 状態を反映する。`count <= 1` では `cycle_monitor` を no-op にし、切替成功時に `wrist.dirty = true` を設定する。

- [x] **P2-12: `dpi.rs` の `E_ACCESSDENIED` 時 PMv2 実確認、およびハイブリッド GPU 向け DXGI アダプタ選択対応** (`platform-win`, `vr-openvr`)
  - **該当箇所**: `crates/platform-win/src/dpi.rs:23`, `crates/platform-win/src/d3d/mod.rs:47`
  - **問題**:
    1. 事前設定された非 PMv2 コンテキストによる `E_ACCESSDENIED` を成功と誤認する。
    2. iGPU + dGPU のノート PC 等で `D3D11CreateDevice(None, ...)` が OpenVR と別 GPU を選ぶと `SetOverlayTexture` が失敗する。
  - **修正方針**:
    `E_ACCESSDENIED` 時に `AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` を検証する。将来的に OpenVR `IVRSystem::GetDXGIOutputInfo` で得た LUID/アダプタインデックスを `D3dContext::new_on_adapter` へ渡せるようにする。

- [x] **P2-13: `KeyboardState` の二重再描画・修飾キー状態不一致・JIS 日本語キー表記の英字略称化** (`domain`, `vr-openvr`)
  - **該当箇所**:
    - `crates/domain/src/state/keyboard.rs:50-72, 96-194`
    - `crates/vr-openvr/src/keyboard_glyphs/mod.rs:14-22`
  - **問題**:
    `release_all` が `hovered_key` 消去前に `release_active_key` を呼んで 2 回 `RedrawKeyboardKey` を出し、レイアウト切替時にも旧キー再描画を出している。また修飾キー押下中の `key_visual_state` と発行コマンドがズレる。さらに JIS 特殊キーが `"IME"`/`"MHEN"`/`"HENK"`/`"KANA"` へ英字置換されている（`docs/design.md` §6.2 は `半/全`・`無変換`・`変換`）。
  - **修正方針**:
    `release_all` の順序整理とレイアウト切替時の冗長再描画抑止、修飾キー表示状態の統一を行い、JIS 特殊キーの日本語グリフ（6 文字の小型ビットマップまたは `fontdue`）対応を検討する。

- [x] **P2-14: `domain` の細かな幾何・モニター・スクロール・入力エッジケース改善** (`domain`, `platform-win`)
  - **該当箇所**:
    - `crates/domain/src/monitor.rs:30-61`, `state/mod.rs:84-90`, `state/helpers.rs:54-61`
    - `crates/domain/src/math.rs:58-78, 173-217`
    - `crates/domain/src/state/pointer.rs:153-160`, `state/interaction.rs:128-187`
    - `crates/platform-win/src/input/mod.rs:142-156`
  - **問題**:
    - `MonitorLayout::primary_index()` がフォールバック時に未使用、`0×0` や負サイズの縮退モニターが仮想デスクトップ境界を汚染する。
    - `ray_intersect_overlay` が背面ヒットおよび `MAX_RAY_LENGTH` (4.0m) 超過ヒットを許可する（光線と着弾点が乖離）。
    - `step_scroll` の `steps * WHEEL_DELTA` オーバーフロー防御不足および非ホバー遷移時の `scroll_accum` 残留。
    - `keyboard_relative_pose` の固定 `-0.16m` オフセットにより `keyboard.width_meters > ~0.9m` でキーボード上部がデスクトップと重なる。
    - `hmd_front_pose` が真上/真下を向いたときに yaw を失う。
    - `send_input_slice` が部分送信（`0 < sent < inputs.len()`）を検知しない。
  - **修正方針**:
    それぞれフォールバックの `primary_index()` 利用・縮退矩形除外、前面カリング/最大距離仕様の明確化、`saturating_mul` と遷移時リセット、キーボード高さ考慮のオフセット算出、HMD ローカル軸投影フォールバック、部分 `SendInput` 時のログ・トラッカー整合を行う。

- [x] **P2-15: `bindings_vive_controller.json` の重複トラックパッド定義統合と FFI `bool` 安全性・Win64 ABI アサーション強化** (`assets`, `vr-openvr`)
  - **該当箇所**:
    - `assets/bindings_vive_controller.json:105-140`
    - `crates/vr-openvr/src/openvr_capi.rs:100-185`
  - **問題**:
    1. Vive Wand の `/actions/overlay_active` 内で `/input/trackpad` が `mode: "button"` と `mode: "trackpad"` の 2 ソースに重複定義されている。
    2. `openvr_capi.rs` の C 構造体フィールドに Rust `bool` を直接使用しており、外部 DLL が非 `0`/`1` バイトを書くと UB になり得る。また Win64 `#pragma pack(push, 8)` 前提のレイアウト検証が `VREvent_t` のみ。
  - **修正方針**:
    Vive トラックパッドを単一 `mode: "trackpad"` ソース（`click` + `position`）に統合し、FFI 受信構造体の `bool` を `u8` 化（またはヘルパー経由変換）、全 FFI 構造体の `size_of`/`align_of`/`offset_of!` テストを `tests/ffi_abi.rs` へ追加する。

- [x] **P2-16: `crates/app` のテストカバレッジ拡充** (`app`)
  - **該当箇所**: `crates/app/tests/`
  - **不足項目**:
    - `CommandExecutor` のコマンドディスパッチ統合テスト（特に P0-01 の `UP` + `ReleaseAllInputs` 同ティック回帰）
    - `wrist_ui` の BGRA チャンネル順序（R と B の明示アサート）および 8 デバイスバッテリー描画テスト
    - `recovery.rs` の `switch_monitor` 失敗・`recover_device` 部分失敗パスのテスト

- [x] **P2-17: `crates/platform-win` のテストカバレッジ拡充** (`platform-win`)
  - **該当箇所**: `crates/platform-win/tests/`
  - **不足項目**:
    - `D3dContext::new()`・`create_bgra8_texture`・`update_texture_region`（フォーマット/境界検証）・`is_device_lost()` のテスト（現在 0 件）
    - `WgcCapturer` / `WgcSession`（`hmonitor == 0` 拒否・遅延解放タイミング等）のテスト（現在 0 件）
    - `WinInputSender` の同ティック `UP` + `ReleaseAllInputs`、`MAX_INPUT_BATCH` 自動フラッシュ、`duration_to_due_time_100ns(Duration::MAX)` のテスト

- [x] **P2-18: `crates/domain` / `crates/vr-openvr` のテストカバレッジ拡充** (`domain`, `vr-openvr`)
  - **該当箇所**: `crates/domain/tests/`, `crates/vr-openvr/tests/`
  - **不足項目**:
    - `domain`: ダブルクリックスナップ後の保持ティック、小数ピクセルスナップ、`NaN` トリガー/バッテリー、グラブ/クリック中のグローバル操作、手首全アクション E2E、US `ImeToggle` + `Alt Locked`、`R-Ctrl`/`R-Alt` 解放、全 4 状態の `SetHighPriorityActionSet`、特異/非有限姿勢、`hide_angle_deg` `+5.0` 境界ペア、縮退モニター矩形
    - `vr-openvr`: `VREvent_ProcessQuit` 無視テスト、レーザードット法線向きテスト、全 FFI 構造体 ABI レイアウトテスト、6 台以上トラッカー時のバッテリー収集テスト

- [x] **P2-19: `release_all_stuck_inputs_with` の UIPI ブロック失敗時における未受理分トラッカー保持** (`platform-win`)
  - **該当箇所**: `crates/platform-win/src/input/mod.rs:144-146`
  - **問題**:
    `release_all_stuck_inputs_with` が `dispatch` 呼び出し前に `tracker` と緊急解放状態をクリアしているため、一時的な UIPI ブロック等で `SendInput` が失敗・部分受理となった場合、後続の `Drop` や終了時に未解放入力の再解放が行われない。
  - **修正方針**:
    `flush_batch_with` と同様に、`dispatch` の戻り値 `Ok(sent)` で実際に受理された `&release_batch[..sent]` のみを `tracker` および緊急解放状態からクリアする。

- [x] **P2-20: `rebuild_ui_textures` 連続失敗時の 90Hz リトライにバックオフを追加** (`app`)
  - **該当箇所**: `crates/app/src/runtime/mod.rs:156-162`
  - **問題**:
    D3D11 デバイス再生成後に `rebuild_ui_textures()` が連続失敗した場合、90Hz 毎ティックで無制限にリトライとログ出力が走り続ける。
  - **修正方針**:
    `rebuild_ui_textures` 再試行に短いバックオフ（例: 200ms〜500ms）およびログレート制限を追加する。

- [x] **P2-21: 左→右→左クリック連続時に右クリックで左クリック履歴をクリアする** (`domain`)
  - **該当箇所**: `crates/domain/src/state/pointer.rs` (`begin_click`)
  - **内容**: `double_click_window_ms` 以内に左クリック→右クリック→左クリックを行った場合、`button != MouseBtn::Left` の開始時に `last_left_click_*` をクリアして 2 回目の左クリックが誤スナップしないようにする（Pack A 監査所見）。

---

## P3: 低優先度（クリーンアップ・行数上限・ドキュメント・配布整備）

- [x] **P3-01: 200 行ソフト上限超過ファイルの分割・整理（`check_quality.ps1` 警告ゼロ化）** (`domain`, `vr-openvr`)
  - **対象ファイル**:
    - `crates/domain/src/math.rs` (226 行)
    - `crates/domain/src/state/interaction.rs` (224 行), `lifecycle.rs` (224 行), `wrist_step.rs` (206 行)
    - `crates/vr-openvr/tests/common/json.rs` (215 行 — `dev-dependencies` に `serde_json` を導入して手書きパーサー置換も推奨)
    - `crates/domain/tests/state_keyboard.rs` (211 行)
    - `crates/domain/tests/wrist_keyboard.rs` (208 行)
    - `crates/domain/src/state/keyboard.rs` (207 行)
    - `crates/domain/tests/state_wrist.rs` (201 行)
  - **補足**: `wrist_step.rs` の `ToggleWristHand` 実行ティックで旧手首位置のレーザーを 1 フレームだけ返す軽微挙動（Pack A 監査 P3）も整理時に合わせて非表示化を検討。

- [x] **P3-02: デッドコード・未使用依存・小規模リソースリークの削除** (`platform-win`, `app`, `vr-openvr`)
  - **該当箇所**:
    - `crates/platform-win/src/capture/triple_buffer.rs:8-130`: 本番未使用の旧ステートマシン `TripleBufferState` / `pick_write_index`（122 行）を削除
    - `crates/app/Cargo.toml:16-18`: 未使用の直接依存 `arrayvec`, `glam`, `serde` を整理（`arrayvec` は P2-01 で利用するなら維持）
    - `crates/app/src/command_executor/mod.rs:25, 52-54`: 読み取り箇所のない `high_priority_active` を整理
    - `crates/app/src/runtime/args.rs:144-150`: テスト専用の旧 `wall_clock_hms()` を整理
    - `crates/vr-openvr/src/error.rs:31`: 未使用バリアント `VrError::OverlayNotCreated` を整理
    - `crates/vr-openvr/src/overlay/raw.rs:24-41`: `create_flat_overlay` の部分初期化失敗時に生成済みハンドルを破棄する
    - `crates/platform-win/src/input/mod.rs:130`: `release_all_stuck_inputs_with` で二重 `InputBatch` 確保をやめ `self.batch` を再利用する

- [x] **P3-03: CLI UX と検証ログの改善** (`app`, `vr-openvr`)
  - **該当箇所**: `crates/app/src/runtime/args.rs:68-106`, `crates/app/src/runtime/mod.rs:48-65, 180-190`
  - **改善内容**:
    - `--help` / `-h` をエラー終了ではなく `ExitCode::SUCCESS` でヘルプ表示にする。
    - `--register-manifest` は SteamVR 待機前にファイル存在検証を行い、`--openvr-dll <path>` オプションも検討する。
    - `latency.rs` の 1,024 ティックごとの `eprintln!` を `--perf-log` フラグまたは `tracing::debug!` へゲート化する（`docs/design.md` §8.2）。
    - `VrInputAdapter::new` で `manifest_path.is_absolute()` を明示検証する。

- [ ] **P3-04: `README.md`・配布パッケージ案内・初回 `config.toml` テンプレート整備** (Workspace, `app`)
  - **改善内容**:
    - ルートに `README.md` を追加（ビルド手順、`openvr_api.dll` 配置場所、`manifest.vrmanifest` の相対パス前提の配布ディレクトリ構成、CLI フラグ、既知の MVP 制限: UIPI・HDR・レガシー入力ゲーム）。
    - 初回起動時の自動生成 `config.toml`（`config_watcher/poller.rs:15-16`）に `include_str!("../../../config.example.toml")` を用いてコメント付きテンプレートを書き出す。

- [ ] **P3-05: マニフェスト・ローカライズ・公開 API の細かな磨き込み** (`assets`, `app`, `domain`)
  - **改善内容**:
    - `assets/actions.json` に `ja_JP` ローカライズを追加（SteamVR バインド UI の日本語対応）。
    - `crates/app/app.manifest` に Windows 10/11 `<compatibility><application><supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/></application></compatibility>` を追加。
    - `crates/domain/src/lib.rs` で `WRIST_ASPECT_RATIO` と揃えて `KEYBOARD_ASPECT_RATIO` も再エクスポート。
    - JIS 逆 L 字 `Enter` キー（`jis.rs:161, 176`）の 2 分割ハイライト連動を検討。

- [ ] **P3-06: `docs/design.md` と現行実装の小規模乖離の同期** (`docs`)
  - **該当箇所**: `docs/design.md` §1.2, §3.2, §6.1, §8.4
  - **内容**:
    - `vr-openvr/src/ffi.rs` → `crates/vr-openvr/src/openvr_capi.rs`
    - `AppCommand::SetOverlayTransformTrackedDevice` の `device_index: u32` → `role: DeviceRole`、および追加済み `SetOverlayAlpha` / `SetKeyboardLayout` の反映
    - §6.1 キーボード上向きチルトの X 軸回転符号表記（右手系では `-25°`）の修正

- [ ] **P3-07: `scripts/check_quality.ps1` のリンカ環境チェック改善（任意）** (`scripts`)
  - **内容**:
    Git for Windows の `/usr/bin/link.exe` が `PATH` 先頭にある環境で `cargo` リンクが失敗しやすいため、ドキュメントまたはスクリプト先頭で MSVC `link.exe` の検出/案内を出すと開発体験が向上する。

- [ ] **P3-08: 実機（SteamVR + Windows 11/10 マルチモニター）総合検証チェックリストの実施** (QA)
  - **検証項目**:
    - オーバーレイ非表示・`VREvent_Quit`・`Ctrl+C`・コンソール閉じる時の入力非スタック確認
    - 他 VR ゲーム起動/切替/終了時にオーバーレイが終了しないこと
    - モニター解像度変更・モニター切断/復帰・TDR デバイスロスト後の正常復帰
    - 手首ウォッチの自動表示/非表示・反対手レーザータップ精度・簡易設定の `config.toml` 即時反映＆自動保存
    - Index Knuckles / Oculus Touch / Vive Wand でのバインドおよびホバー中のキーボード切替・正面リセット動作
    - レーザー着弾ドットの正面視認性とダブルクリック・ドラッグ・スクロール・JIS/US IME 入力操作性
    - P99 < 0.5ms レイテンシの実機計測

---

## 推奨対応順序（PR 分割案）

1. **PR-A: 入力安全性・GPU 寿命・OpenVR 終了の致命バグ修正**（✅ PR #10 マージ済み）
   - `P0-01`, `P0-02`, `P0-03`, `P0-04`, `P0-05`, `P0-10`, `P0-11`, `P1-01`, `P1-05`
2. **PR-B: VR 操作性・座標系・SteamVR バインド・自動起動の修正**
   - `P0-06`, `P0-07`, `P0-08`, `P0-09`, `P1-02`, `P1-04`, `P1-06`, `P1-09`, `P1-10`, `P1-15`, `P1-16`, `P1-17`, `P1-18`
3. **PR-C: パフォーマンス最適化（P99）・手首 UI / キーボード品質・テスト拡充**
   - `P1-03`, `P1-07`, `P1-08`, `P1-11`, `P1-12`, `P1-13`, `P2-01`〜`P2-20`
4. **PR-D: 配布成果物・ロギング・ベンチマーク・クリーンアップ**
   - `P1-14`, `P3-01`〜`P3-08`

---

## 付録: 品質ゲート実行結果（`develop @ 7c2d7c3`）

| チェック項目 | 結果 | 備考 |
| :--- | :--- | :--- |
| `cargo fmt --all -- --check` | PASS | 差分なし |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | 警告 0 件 |
| `cargo test --workspace` | PASS | 全クレート統合/単体テスト通過 |
| `cargo test -p domain --test zero_alloc -- --test-threads=1` | PASS | ただし P1-03 のテスト網羅漏れあり |
| ファイル行数チェック（ハード 250 行 / ソフト 200 行） | PASS (警告 6 件) | ハード違反 0 件。ソフト超過: `domain/src/math.rs` (217), `vr-openvr/tests/common/json.rs` (215), `domain/tests/state_keyboard.rs` (211), `domain/tests/wrist_keyboard.rs` (208), `domain/src/state/keyboard.rs` (207), `domain/tests/state_wrist.rs` (201) |
