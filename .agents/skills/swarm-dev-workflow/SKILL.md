---
name: swarm-dev-workflow
description: >-
  `/swarm` を使って機能単位（縦切り）の実装・仕様ベーステスト・敵対的監査を一貫して回すための
  Coordinator 専用オーケストレーション手順と軽量ブリーフテンプレートを提供する。
  Swarm の全体進行・契約フリーズ・ロール間ハンドオフの正本として使用する。
---

# Swarm 開発ワークフロー（Coordinator / 5 ステージ縦切り型）

## 概要・適用条件

- ユーザーが `/swarm` を指定して、機能・バグ修正・マイルストーン改修を行う場合に適用する。
- クレート単位の水平スライスではなく、**1 機能・1 改修を関連クレート貫通（縦切り）＋境界テスト＋独立監査込みで 1 PR** として完結させる。
- 本スキルは **全体進行・ブランチ準備・ハンドオフ規約の単一正本** とし、各ワーカー固有の実行ルールはロール別スキルへ委譲する。

## ロール分担と担当スキル

| ロール | Roster 名 | 担当スキル | ファイル所有権 | 主な責務 |
| :--- | :--- | :--- | :--- | :--- |
| **Coordinator** | `coordinator` (ホスト) | `swarm-dev-workflow` (本スキル) | `plan.json` 等（コード編集不可） | ブランチ準備、Stage 1 契約フリーズ、所有権管理、軽量ブリーフ配布、最終承認・ワーカー終了。 |
| **Implementer** | `implementer` | `swarm-implementer` | 対象クレートの `src/**`, `Cargo.toml`, `assets/**` | 契約と外部 API 仕様に基づき実装。`fmt` / `check` / `clippy` 通過後に引き渡し。 |
| **Tester** | `tester` | `swarm-tester` | 対象クレートの `tests/**` のみ | `implementer` と **並列起動** し、実装を見ずに仕様・契約からブラックボックステストを先書き。結合後に `check_quality.ps1` を実行。 |
| **Auditor** | `auditor` | `vr-overlay-audit` | なし（読み取り専用） | **コンテキスト非共有（`fork` 禁止）で新規起動**。クレート横断・敵対的視点で P0/P1 の再現シナリオを探索。 |
| **Monitor** | `monitor` | `swarm_monitor` | なし（読み取り専用） | Swarm 全体の停滞（stall）検知と解除のみを担当。 |

- 推奨モデル: ユーザー指定がなければ Coordinator と同一モデル（または既存運用に合わせ `implementer` / `tester` に指定モデル）を使用する。

## 実行バックエンド選択（`native` vs `opencode`）

Stage 1（契約フリーズ）・Stage 4（フレッシュ `auditor`）・Stage 5（クローズ）は **常に Antigravity（Coordinator / Auditor）** が担当し、Stage 2〜3 の実行エンジンのみ切り替えられる。

| モード | Stage 2〜3 の実行エンジン | 切替条件・用途 |
| :--- | :--- | :--- |
| **`native`** | Swarm ネイティブワーカー（`swarm add` で `implementer` / `tester` 起動） | デフォルト、または OpenCode 差し戻し上限（2 回）超過時のエスカレーション先。 |
| **`opencode`** | `scripts/run-opencode.ps1`（非対話 `opencode run`、既定モデル: `opencode-go/deepseek-v4.1-flash-fast`） | ユーザーが OpenCode 委譲を指定した場合。コスト・利用枠を抑えつつ常設 `git worktree` で並列実行する。 |

### `opencode` モード時の Stage 2〜3 実行手順（Coordinator チェックリスト）

`opencode` モードでは **Stage 2〜3 で `swarm add` しない**（`auditor` のみ Stage 4 でフレッシュ起動する）。

1. **タスクファイル書き出しとクリーン状態の確認（Stage 1 末尾）**:
   - `.tasks/<id>-impl.md` と `.tasks/<id>-test.md`（`.gitignore` 対象）を作成し、Stage 1 の確定契約・所有権・必須異常系を記載する。
   - **並列実行（`-Action parallel`）を原則とし、初回から `-Action run` で直列実行しない**（`-Action run` は片方のみ失敗した際の再実行や Stage 3 の差し戻し修正に限定する）。
   - 未追跡・未コミットの前提ファイル（設計書やルート配置ファイル `themes.toml` 等）が作業ツリーにあると `-Action parallel` のクリーンチェックで停止し worktree 側からも参照できないため、Stage 2 着工前に作業ブランチへ事前コミットしてクリーン状態にしてから `-Action parallel` を起動する。
2. **Stage 2（並列実行 ∥ 自動回収）**:
   - **必ず `BypassSandbox: true`** で以下を実行する（OpenCode のログ出力・API 通信のため）：
     ```powershell
     powershell -ExecutionPolicy Bypass -File scripts/run-opencode.ps1 -Action parallel -ImplTaskFile .tasks/<id>-impl.md -TestTaskFile .tasks/<id>-test.md
     ```
   - 常設 2 worktree（`../vr-overlay-wt-impl`, `../vr-overlay-wt-test`）で並列実行され、所有権・250 行上限チェック通過後に自動で親ワークツリーへ回収される。
   - **終了コード判定**: `0`=成功 / `10`=所有権違反 / `11`=250 行超過 / `12`=タイムアウト（`taskkill /T /F` 済み）。片方のみ成功した場合は成功側の変更が親ワークツリーへ自動回収済みのため、失敗側のみ `-Action run -Role <失敗側> -TaskFile .tasks/<id>-fix-N.md` で再実行する（両方失敗時は原因解消後に再実行または `native` へ切替）。
3. **Stage 3（品質ゲート・差し戻し最大 2 回）**:
   - 通常サンドボックスで `powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` を実行する。
   - 失敗した場合、失敗ログ抜粋と修正指示を `.tasks/<id>-fix-1.md`（2 回目は `-fix-2.md`）へ書き出し、**新規セッションで**差し戻す（`BypassSandbox: true`）：
     ```powershell
     powershell -ExecutionPolicy Bypass -File scripts/run-opencode.ps1 -Action run -Role implementer -TaskFile .tasks/<id>-fix-1.md
     ```
     （※テスト側の契約誤りが原因の場合は `-Role tester` を指定する）。
   - **2 回の差し戻しで解決しない場合**: 深追いせず `native` モード（`swarm add`）へエスカレーションする。
4. **Stage 4 以降**: `check_quality.ps1` 全通過後、通常通り `auditor` をフレッシュ起動（`fork` 禁止）する。

#### 2-Wave ＋ 多シャード並列運用（`-Action shards` 推奨パターン）

複数クレートに跨る機能や `domain` 型・コマンド変更を伴う改修では、単一 `implementer` のタイムアウトやスコープ肥大を避けるため **2-Wave ＋ 多シャード並列（`-Action shards -ShardsFile ...`）** を使用する。

- **使い分け基準**:
  - **2-way `-Action parallel`**: 変更が 1〜2 クレートかつ小規模で、下流クレートとの型依存がない場合。
  - **2-Wave ＋ `-Action shards`**: `domain` の公開型変更を下流クレート（`ui-renderer` / `app` / `platform-win` / `vr-openvr`）が参照する場合、または 3 クレート以上へ同時変更が入る中〜大規模改修の場合。
- **2-Wave 手順**:
  1. **Wave 1（`domain` 先行＋中間コミット）**: `crates/domain` の実装（必要に応じて `domain` テスト並列）を先行完了し、`cargo check -p domain` 等を確認のうえ作業ブランチへ中間コミットしてクリーン状態にする。
  2. **Wave 2（クレート別実装 ∥ クレート別テスト多シャード並列）**: クレート単位で非重複の `allowed_paths` と軽量な `verify_cmd` を定義したマニフェスト（`.tasks/<id>-shards.json`）を作成し、先に `-DryRun` で事前検証してから実行する。
     ```json
     {
       "shards": [
         {
           "name": "impl-renderer",
           "role": "implementer",
           "task_file": ".tasks/<id>-impl-renderer.md",
           "allowed_paths": ["crates/ui-renderer/src/"],
           "verify_cmd": "cargo check -p ui-renderer --lib"
         },
         {
           "name": "impl-app",
           "role": "implementer",
           "task_file": ".tasks/<id>-impl-app.md",
           "allowed_paths": ["crates/app/src/"],
           "verify_cmd": "cargo check -p app --bins"
         },
         {
           "name": "test-domain",
           "role": "tester",
           "task_file": ".tasks/<id>-test-domain.md",
           "allowed_paths": ["crates/domain/tests/"],
           "verify_cmd": "cargo test -p domain"
         }
       ]
     }
     ```
     ```powershell
     # 1. 事前検証（通常サンドボックス可・OpenCode 未起動）
     powershell -ExecutionPolicy Bypass -File scripts/run-opencode.ps1 -Action shards -ShardsFile .tasks/<id>-shards.json -DryRun
     # 2. 本実行（必ず BypassSandbox: true）
     powershell -ExecutionPolicy Bypass -File scripts/run-opencode.ps1 -Action shards -ShardsFile .tasks/<id>-shards.json
     ```
  3. **部分回収・リトライ・後片付け**: 成功シャードのみ変更競合なしを確認して親ワークツリーへ自動適用される。失敗・タイムアウトしたシャードは出力された個別リトライコマンド（`-Action run -Role ... -ShardName ... -TaskFile ... -UseWorktree -ApplyToMain -AllowedPaths ...`）で再実行する。作業完了後は `-Action cleanup-worktrees` で全シャード worktree を一括削除できる。

## 5 ステージ協調フロー（ハンドオフ規約の正本）

```text
[Stage 1] coordinator: ブランチ準備 + 契約・仕様フリーズ（外部API・境界契約・異常系を確定）
   │
   ▼  implementer & tester を同時起動（並列）
[Stage 2] implementer (src/** 実装)  ∥  tester (仕様・契約から tests/** 先書き)
   │  implementer 完了 ──▶ @tester [done] <変更概要・ファイル一覧>
   ▼
[Stage 3] tester: 境界結合テスト追加 + check_quality.ps1 全通過検証
   ├── バグ・契約違反あり ──▶ @implementer [fix] <再現条件・期待値・実測値>
   └── 全ゲート通過 ──▶ @coordinator [done] <テスト一覧・ゲート結果・警告有無>
   ▼
[Stage 4] coordinator: auditor をフレッシュ起動（fork 禁止・読み取り専用）
   │  auditor: vr-overlay-audit に従い敵対的監査を実施
   ├── P0/P1 発見 ──▶ @coordinator [findings] ──▶ coordinator が修正・回帰テストを指示（Stage 2/3 へ戻す）
   └── P0/P1 ゼロ ──▶ @coordinator [pass]
   ▼
[Stage 5] coordinator: 最終確認 → ワーカー終了 (kill) → PR 案内・実機スモーク項目提示
```

## Coordinator の開始手順

### 1. ブランチ準備（ワーカー起動前に必須）

`main` / `develop` 上での直接開発は禁止（`GEMINI.md` 準拠）。

1. `git checkout develop`
2. `git pull origin develop`
3. `git checkout -b <branch-name> develop`（例: `fix/pr-a-input-gpu-safety`）
4. `git status -sb` で作業ブランチ上かつクリーンであることを確認

### 2. Stage 1: 契約・仕様フリーズ（着工前に 3 点を確定）

ブリーフ配布前に以下を明文化し、`implementer`・`tester` 双方のブリーフに同じ契約を含める。

1. **クレート間契約**: 座標系（`/pose/raw` vs `/pose/tip` 等）、状態管理の正本（例: `tracker` は送信済みのみ記録）、リソース解放の起点（例: 表示切替時）、失敗時の次ティック挙動。
2. **外部 API / OS 仕様の一次確認**: 変更対象の OpenVR イベント/Action Set・WGC・D3D11・Win32 API 仕様に前提ズレがないか事前確認。
3. **検証すべき異常系・時系列リスト**: 多ティック保持・部分失敗リトライ・`NaN`/特異値・`90Hz × 30fps` 位相ズレ等の必須ケース。

## 軽量ブリーフテンプレート

手順の重複を避けるため、各ワーカーには **担当スキルの読み込み指示 + タスク固有の契約・所有権のみ** を渡す。

### `implementer` 用ブリーフ

```markdown
あなたは `implementer` です。まず `.agents/skills/swarm-implementer/SKILL.md` を読み込み、その手順に従って実装してください。

## 対象タスク
- <タスク概要・該当 TODO ID（例: P0-01, P0-03）>

## 所有権
- 編集可能: `<対象クレート>/src/**`, `<対象クレート>/Cargo.toml`（必要時 `assets/**`）
- 編集禁止: `tests/**` および上記以外

## Stage 1 確定契約
- クレート間契約: <記載>
- 外部 API 前提: <記載>
- 考慮必須の異常系・時系列: <記載>

## 完了ハンドオフ
- 完了後、`@tester [done] <変更ファイルと要点>` を投稿して待機してください。
```

### `tester` 用ブリーフ

```markdown
あなたは `tester` です。まず `.agents/skills/swarm-tester/SKILL.md` を読み込み、その手順に従って仕様ベーステストと品質ゲート検証を行ってください。

## 対象タスク
- <タスク概要・該当 TODO ID>

## 所有権
- 編集可能: `<対象クレート>/tests/**` のみ
- 編集禁止: `src/**`, `Cargo.toml`, `assets/**`

## Stage 1 確定契約（仕様先書きの正本）
- 参照設計: `docs/spec.md` / `docs/design.md`（該当セクション: <セクション名>）
- クレート間契約: <記載>
- 必須検証ケース（多ティック・発火実績・境界結合）: <記載>

## 完了ハンドオフ
- `@implementer [done]` を待たずに仕様からテスト設計・先書きを開始し、実装完了後に結合実行・`check_quality.ps1` を通してください。
- バグ発見時は `@implementer [fix] <再現条件・期待値・実測値>` で差し戻し、全通過後に `@coordinator [done] <テスト概要・ゲート結果>` を投稿してください。
```

### `auditor` 用ブリーフ（Stage 3 完了後にフレッシュ起動・`fork` 禁止）

```markdown
あなたは `auditor` です。まず `.agents/skills/vr-overlay-audit/SKILL.md` を読み込み、その手順に従って敵対的監査を行ってください。

## 監査対象
- ブランチ: `<branch-name>`（ベース: `develop`）
- 主な変更対象・関連境界: <変更クレート・TODO ID>

## 制約
- 読み取り専用（ファイル編集禁止）。実装意図への忖度は不要です。
- すべての指摘は該当ファイルを直接読み込み、ファイルパス・行番号・再現シナリオを裏付けて報告してください。

## 完了ハンドオフ
- P0/P1 が 0 件なら `@coordinator [pass] <確認範囲サマリー>`、1 件以上なら `@coordinator [findings] <P0〜P3 一覧>` を投稿して待機してください。
```

## Stage 5: 最終承認とクローズ

1. `auditor` から `[pass]` を受領し、`scripts/check_quality.ps1` の最終通過とソフト上限（200 行）超過の有無を確認する。
2. 全ワーカーを `kill` で終了する。
3. 作業ブランチをコミット・push し、`develop` 宛の PR/MR を **日本語（タイトル・本文とも日本語）** で作成する（`main` / `develop` への直接 push は引き続き禁止）。
4. ユーザーへ変更概要・テスト結果・監査結果・PR URL・該当する実機スモーク確認項目（`docs/todo.md` の P3-08 参照）を報告する。
