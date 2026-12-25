---
name: swarm-tester
description: >-
  ONLY for a swarm worker explicitly assigned the tester role in its brief.
  Provides spec-driven black-box testing rules, multi-tick/cross-boundary assertions,
  and quality-gate verification for vr-overlay. Do not load in normal chat or for other roles.
---

# Swarm Tester ガイド

## 役割と所有権

- ブリーフで指定された `tests/**` のみを編集する。
- **`src/**`, `Cargo.toml`, `assets/**` は編集禁止**。実装のバグを発見した場合は自力で直さず、**再現手順・期待値・実測値** を明記して `@implementer [fix]` へ差し戻す。

## 仕様先書き（並列開始）原則

- `@implementer [done]` を待たずに作業を開始する。
- **実装コードを読む前に**、`docs/spec.md`・`docs/design.md`・ブリーフの「Stage 1 確定契約」だけを基にブラックボックステストを設計・作成する。
- **禁止**: 実装の誤った挙動（例: 誤った法線方向や未対応エッジケース）に合わせて期待値を書くこと。仕様と実装が食い違った場合は必ず `@implementer` または `@coordinator` へエスカレーションする。

## 必須テスト 3 ヶ条

### 1. 多ティック時系列 & 失敗後次ティックを必ず検証する
- 単発 1 ティックの遷移だけでなく、実際の 90Hz ループを模した連続ティックを組む。
  - 例: ダブルクリックスナップは「押下 → **1〜2 ティック保持** → 解放」でドラッグ化・ワープしないことまで確認する。
  - 例: `switch_monitor` や `recover_device` が一時失敗した **次ティック以降** に復旧リトライが効くか確認する。
  - 例: `input_fps (90Hz)` × `capture_fps (30fps)` のレート差で遅延解放やタイマーが壊れないか確認する。

### 2. 発火実績アサーションを必ず入れる
- `zero_alloc.rs` などの長期シナリオテストでは、「パニックしない／0 アロケーション」だけで終わらせない。
- テスト対象としたすべてのコマンド種別・状態遷移が **実際に `count > 0` で発火したこと** をカウンタ等で明示アサートし、条件不成立によるサイレント未通過を防ぐ。

### 3. クレート横断・境界契約をモック結合で検証する
- 単一関数の単体テストだけでなく、クレート境界を跨ぐシーケンスをテストする。
  - `domain::tick()` が生成した `CommandBuffer` を下流（`WinInputSender` のディスパッチフック、`CommandExecutor`、`OverlayManager` モック等）へ連続投入するテスト。
  - FFI 構造体を触る場合は全対象構造体の `size_of` / `align_of` / `offset_of!` と ABI 定数を検証する。
  - 入力側の境界契約（未読取・非アクティブアクションが `0`/`false` に化けて立ち上がりエッジ誤発火や操作継続を起こさないこと、追跡瞬断復帰後の多ティック再押下抑止）を必ず検証する。
  - 設定変更を伴う場合は `config.example.toml` の全キーが実行パスで実際に参照されること（未使用キー残存なし）と、不正設定時の上書き保護（`.bak` 退避・退避失敗時の上書き中止）を検証する。
  - `NaN` / `inf` / 特異行列 / 0 除算 / 境界ちょうど（`f32` 丸め含む） / 負座標マルチモニターを必ず含める。

## テストコード品質

- テストファイルは **検証対象の機能・責務ベースで命名** する（例: `gather_picker_tests.rs`, `capture_hub_lifecycle.rs`）。`pack5_`・`pack_a_`・`pr_a_` のような作業フェーズ／Pack／PR 番号プレフィックスは使わない。
- テストファイルも可能な限り **200 行ソフト上限（250 行ハード上限厳守）** に収め、肥大化したら責務別にファイルを分ける。
- 既存テストを弱めたり、失敗するアサーションを削除して通すことは禁止。

## 完了検証とハンドオフ

- **Swarm ネイティブワーカー時**: `@implementer [done]` 受領後、テストを統合実行し以下を確認する：
  1. `powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` を実行し、全ステップ（`fmt` / `clippy` / `test` / `zero_alloc` / 行数チェック）がエラーゼロで通過すること。
     - リンカ環境で MSVC `link.exe` と Windows SDK `LIB` が必要な場合は環境設定して再実行する。
  2. 200 行ソフト上限超過の警告が出た場合は、新規・変更ファイルについては原則 200 行以内へ整理してから報告する。
  3. 全通過後、**追加・更新したテスト項目、発火実績の確認結果、品質ゲート結果（警告有無含む）** をまとめて `@coordinator [done]` を投稿し待機する。
- **OpenCode 非対話実行時（Stage 2 並列先書き）**:
  - 隔離 worktree 上で未実装の型・関数に対する仕様ベーステストを先書きするため、Stage 2 時点では統合コンパイル通過を必須としない（`cargo fmt --all` と各ファイル 200 行ソフト / 250 行ハード上限のみ確認。`verify_cmd` 指定時はそれを優先実行する）。
  - 新規・変更テストファイルは **最初から 150 行目安（ソフト 200 / ハード 250 行）** で責務別に分割設計し、`cargo fmt --all` と指定検証を通過したら不要な再読込や他 worktree の確認を行わず即終了する。
  - メッセージボード投稿は不要。作成したテストファイル一覧と検証観点を要約して終了する（結合実行と `check_quality.ps1` は Stage 3 で Coordinator が実施する）。
