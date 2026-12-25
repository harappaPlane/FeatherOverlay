# QA・ミューテーションテスト結果 & 残タスク引き継ぎメモ

- 更新日: 2026-12-25（PR #43 マージ後反映）
- ベースブランチ: `develop`（`2564af9`）

---

## 1. 完了済み作業（v0.0.1 前の最優先 4 件＋#7 すべて解消済み）

| トラック | 内容 | コミット | 品質ゲート / 監査 |
|---|---|---|---|
| モデル設定 | OpenCode 既定モデルを全ロール `opencode-go/deepseek-v4.1-flash` に統一（`scripts/run-opencode.ps1`, `swarm-dev-workflow/SKILL.md`） | `32a9f66` | PASS |
| **Track C (#4 + i18n)** | `IBMPlexSansJP-{Regular,Medium}.ttf` フル版同梱、`assets/locales/{ja,en}.json` 導入、手首 7 行 QuickSettings（`ToggleLanguage` 追加）、`FontCache::has_glyph` ＆グリフ網羅テスト | `32a9f66`, `eaa0622` | `check_quality.ps1` PASS / `auditor` PASS (P0/P1: 0) |
| **Track B (#3)** | 無効な `config.toml`（起動時・ホットリロード・ポーリング間隔内外部破壊・非 UTF-8 含む）を上書き前に `config.toml.bak` へ生バイト原子退避（退避失敗時は上書き中止） | `4c9a530` | `check_quality.ps1` PASS / `auditor-b` PASS (P0〜P3: 0) |
| **Track A (#1 + #2 + #7)** | `ControllerSample.actions_sampled` 追加、未読取・押下中追跡瞬断の `trigger_rearm`/`grab_rearm` 抑止、自動ハンド切替廃止（押下切替のみ・トリガー1回目は切替のみ・グリップ即掴み・手首も押下切替のみ）、`vr-openvr` 両手読取＋アクティブ手のみ VR 入力ブロック優先度＋`bActive` 反映、`docs/design.md` 更新 | `de3e889`, `172e735`, `704d72c`, `82b41b0` | `check_quality.ps1` PASS / `auditor-a` PASS (P0〜P3: 0) |
| **PR #43（Priority 1〜3 + カテゴリ 2・3）** | ミューテーションテスト Priority 1〜3 解消（`ui-renderer` / `domain` / `vr-openvr` モック `FnTable`）、`partial_redraw_walk_tests.rs` 追加、`Cargo.toml` `opt-level = 2`、スキル補強、**#6** `initial_monitor` 実装、**#8** 見た目 3 件（枠線 0.5px インセット・電池 7% 以下クリップ・二重マスク解消）、**#9** 不要コード整理 | `2564af9`（PR #43） | `check_quality.ps1` PASS / `cargo mutants` Priority 1〜3 95.0%・カテゴリ 3 実質 100% キル / `auditor` 2 回とも PASS (P0/P1: 0) |

---

## 2. ミューテーションテスト & カバレッジ計測結果

### 計測サマリー
- **カバレッジ（`cargo llvm-cov --workspace --summary-only`）**
  - ワークスペース全体: Lines **70.76%** / Regions **72.58%** / Functions **73.36%**
  - 今回変更した主要モジュールの Line カバレッジ:
    - `domain/src/config/ui.rs`: **100.00%**
    - `domain/src/state/{mod,lifecycle}.rs`: **100.00%**
    - `domain/src/state/{interaction,wrist_step,tick,hand_switch}.rs`: **97.44% 〜 99.35%**
    - `ui-renderer/src/{i18n,wrist/home}.rs`: **100.00%**
    - `ui-renderer/src/wrist/views/quick/rows.rs`: **98.63%**
    - `vr-openvr/src/input/active_sets.rs`: **100.00%**
    - `app/src/config_watcher/{poller,io,mod}.rs`: **84.35% 〜 90.36%**
    - `vr-openvr/src/input/actions.rs`: **19.86%** / `adapter.rs`: **0.00%**（SteamVR FFI 直結のため未テスト）
- **ミューテーションテスト（`cargo mutants --in-diff .tasks/recent.diff -j 6`）**
  - 全 **208 件**: **caught 132** / **missed 57** / unviable 19 / timeout 0
  - FFI 直結 20 件を除くキル率: **78.1%**（132 / 169）
  - テストの細工・改ざんによる素通りはなし。ただし以下に挙げる「テスト観点の抜け」が検出された。

### Priority 1〜3 `MISSED` リスト（すべて PR #43 にて解消済み）

#### Priority 1: `ui-renderer`（テスト強化の費用対効果が最も高い）
1. **`crates/ui-renderer/src/font_cache.rs:120` (`FontCache::has_glyph -> true`)**
   - 原因: 全文字が `true` であることしか検証しておらず、存在しない文字で `false` を返す負のテストが無い。
   - 対策: `i18n_and_glyph_tests.rs` に、未収録文字（例: `'😀'`, `'\u{E000}'`、および `FontRole::ClockLight` に対する `'A'` や `'あ'`）で `has_glyph == false` を検証するアサーションを追加。
2. **`crates/ui-renderer/src/desktop_bar.rs:37` (`DesktopBarRenderSnapshot::from_state -> None`)**
   - 対策: `AppState` にウィンドウ 0 を生成し、`DesktopBarRenderSnapshot::from_state(&state, 0)` が `Some` を返し `language`・`fps`・`opacity_percent` 等が一致することを検証（存在しない `window_id` で `None` も確認）。
3. **`crates/ui-renderer/src/wrist/text.rs:120,122-124,134` (`device_label`, `format_toast`)**
   - 対策: `BatteryDetail` で `batteries[0..=3].present = true` を設定して `Ja` vs `En` の描画差分を検証。さらに `WristToast::low_battery(DeviceRole::LeftController, 15)` 等のトースト描画を `Ja` vs `En` およびトースト領域の非透明ピクセル存在で検証。
4. **`crates/ui-renderer/src/desktop_bar/popover.rs:171` (`draw_opacity_section -> ()`) / `wrist/views/quick.rs:41,131` (`draw_quick_label` / `draw_quick_back -> ()`)**
   - 対策: 透過度セクション領域・QuickSettings の左ラベル領域・戻るボタン領域に、背景色とは異なる前景（テキスト）ピクセルが存在することを検証。

#### Priority 2: `domain`（Track A の境界ガード強化）
1. **`crates/domain/src/state/hand_switch.rs:60,63` (`delete !` in `update_input_latches`)**
   - 原因: 追跡瞬断復帰後に **2 フレーム以上押し続けた** ケースの検証が不足（1 フレーム目だけ見て解放していた）。
   - 対策: 追跡瞬断復帰後、`trigger_value = 0.9` / `grab_pressed = true` を **3 ティック連続** で維持してもクリック・掴みが発火せず、一度離して再押下したときのみ発火することを検証。
2. **`crates/domain/src/state/helpers.rs:151` (`sample_ready -> true` / `&& -> ||`)**
   - 対策: `valid: true, actions_sampled: false` かつ `trigger_value: 0.9` / `grab_pressed: true`（未読取なのに旧値が残っている入力）で、クリック・掴み・ハンド切替が一切発火しないテストを追加。
3. **`crates/domain/src/state/{bar_drag.rs:41, grab_step.rs:63, wrist_grab.rs:62,65}` (`!ctrl.actions_sampled` 解放ガード)**
   - 対策: 透過度ドラッグ中・ウィンドウ掴み中・手首掴み中に、`valid: true, actions_sampled: false` かつ `trigger_value: 0.9` / `grab_pressed: true` が届いたときに安全に操作終了（解放）されるテストを追加。
4. **`crates/domain/src/state/interaction.rs:20` (`!= -> ==` in `step_idle_or_hover`) & `wrist/hit_test.rs:99` (`delete -` in `AdjustDiagonal(-1)`)**
   - 対策: `AdjustDiagonal(-1)` ボタンのヒット結果が負値 `-1`（`diagonal_meters` が減少）であることを明示テスト。`active_hand` が操作バー等で busy 中に反対の手がウィンドウへ `grab_pressed` しても奪えないテストを追加。

#### Priority 3: `vr-openvr`（モック `FnTable` による FFI 境界テスト）
- **`crates/vr-openvr/src/input/actions.rs` (17 件) / `adapter.rs` (3 件)**
  - `read_digital_state` / `read_analog_state` は `VR_IVRInput_FnTable` を受け取る純粋な薄いラッパー。
  - `pub(crate)` またはテスト用モジュールからダミー `VR_IVRInput_FnTable`（`GetDigitalActionData` / `GetAnalogActionData` にモック `extern "C"` 関数をセット）を渡し、`VR_INPUT_ERROR_NONE` × `bActive = 0/1` × `bState = 0/1` × エラーコード時の返り値と `actions_sampled` 判定を SteamVR 実機なしで検証可能。

#### 対応不要寄り（等価ミュータント・リトライ内部・座標微差: 約 20 件）
- `config_watcher/io.rs:43`（リトライ間 `sleep` 条件 5 件）、`io.rs:173`（空親パスガード 1 件）、`poller.rs:78`（`is_some() && !=` 1 件）、および描画座標 `+`/`*`・`>`/`>=` 境界の微差。

---

## 3. 未着手の残タスク一覧

### 実機スモーク確認（v0.0.1 リリース前・残タスクはこれのみ）
- **#1**: トリガー／グリップ押しっぱなしでウィンドウ・手首 UI にレーザーを当てても誤操作しないこと。
- **#2**: 反対の手を当てただけでは切り替わらず、トリガー 1 回目は切替のみ（2 回目でクリック）、グリップで切替＋即掴み。VR アプリ側で反対の手がブロックされないこと。
- **#3**: `config.toml` に範囲外値を入れて起動→手首 UI で設定変更したとき、元設定が `config.toml.bak` に残ること。
- **#4 + i18n**: 手首 7 行目「言語 / Language」で `日本語` ⇄ `English` 切替と「VR入力ブロック」の文字抜けがないこと。
- **#5（再現確認）**: 30fps 設定でメモ帳に 1 文字ずつ打って手を止めたとき、最後の文字が VR 側に出ない現象が起きるか実機確認（再現するなら `platform-win/src/capture/frame_handler.rs` に最終フレーム遅延コピーを追加）。
- **#6 / #8（目視確認）**: `initial_monitor` 指定で初回ウィンドウが対象モニターに開くこと、手首 UI / デスクトップバーの 1px 枠線が欠けないこと、電池 7% 以下でバーが角丸からはみ出さないこと。

### 完了済み（PR #43 で対応完了）
- ~~`crates/ui-renderer/tests/partial_redraw_walk_tests.rs` の追加~~
- ~~ルート `Cargo.toml` に `[profile.dev.package."*"] opt-level = 2` を追加~~
- ~~`.agents/skills/swarm-tester/SKILL.md`・`.agents/skills/vr-overlay-audit/SKILL.md` のチェック項目追記~~
- ~~**#6**: `initial_monitor` の実装（`AppState::pick_new_window_monitor`、範囲外は 0 フォールバック）~~
- ~~**#8**: 見た目 3 件（枠線 0.5px インセット、電池 7% 以下クリップ、`paint_glass_panel` 二重マスク解消）~~
- ~~**#9**: 不要コード整理（`with_margin`, `clamp_to`, `draw_pill`）~~

---

## 4. 次回 `/swarm opencode` 運用メモ
- `crates/domain/tests/` はテスト数が多いため、`test-domain` シャードは「既存テスト更新」と「新規テスト追加」で分割すると 600s タイムアウトを防げる。
- 契約フリーズ前に、既存テストのセットアップ（例: `ControllerSample::default()` の 1 ティック初期化）を事前確認する。
- ミューテーション再実行コマンド（MSVC 環境読み込み後）:
  ```powershell
  git diff --output=.tasks/recent.diff 98bc7ce..HEAD -- crates/
  cargo mutants --in-diff .tasks/recent.diff -j 6 --output .tasks/mutants-out
  ```
