---
name: swarm-dev-workflow
description: >-
  `/swarm` を使ってマイルストーンやステップ単位の実装を行う際の、Implementer・Tester・Coordinator/Reviewer のロール分離ワークフローとブリーフテンプレートを提供する。Swarm でファイル所有権を分離しつつ、実装・テスト・品質ゲート・コードレビューを一貫して回したいときに使用する。
---

# Swarm 開発ワークフロー (Implementer / Tester / Reviewer 分離型)

## 概要・トリガー条件

以下の条件に当てはまるタスクで本スキルを適用する。

- ユーザーが `/swarm` を指定して、マイルストーンまたはステップ単位の機能実装・改修を行う場合
- 実装者 (`implementer`)・テスト担当 (`tester`)・統括兼レビュアー (`coordinator`) の責務とファイル所有権を明確に分離し、品質ゲート (`scripts/check_quality.ps1`) を通したうえでコードレビューまで完結させたい場合

## ロール分担とモデル割り当て

| ロール | Roster 名 | 推奨モデル | ファイル所有権 | 主な責務・制約 |
| :--- | :--- | :--- | :--- | :--- |
| **Coordinator / Reviewer** | `coordinator` (会話ホスト) | 現在のモデル | `plan.json` 等（コードは編集しない） | 作業開始前のブランチ準備（`develop` 最新化・作業ブランチ作成）、計画策定、所有権の非重複管理、`plan.json` 作成。品質ゲート通過後に実装とテストをレビューし、差し戻しまたは承認・最終報告を行う。 |
| **Implementer** | `implementer` | `gemini-4-hydrogen-high` *(ユーザー指定で変更可)* | 対象クレートの `src/**`, `Cargo.toml` | `GEMINI.md`・`docs/design.md` に準拠して実装。200行ソフト / 250行ハード上限を厳守。`cargo fmt` / `cargo check` / `cargo clippy -- -D warnings` 通過後、`@tester [done] <summary>` を投稿。`tests/**` は編集禁止。 |
| **Tester** | `tester` | `gemini-4-hydrogen-high` *(ユーザー指定で変更可)* | 対象クレートの `tests/**` のみ | 境界値・異常系／不正入力・（該当箇所の）`dhat` ゼロアロケーション検証を中心にテスト作成。`src/**` は編集禁止（バグは `@implementer` へ報告）。`powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` 全通過後、`@coordinator [done] <summary>` を投稿。 |
| **Monitor** | `monitor` | Coordinator のデフォルトモデル | なし（読み取り専用） | `swarm_monitor` スキルを読み込み、Swarm 全体の停滞（stall）検知と解除のみを担当する。 |

## ハンドオフと協調フロー

```text
coordinator (ブランチ準備: develop 最新化 → 作業ブランチ作成 / 計画・plan.json・ブリーフ配布)
   │
   ▼
implementer (src/** 実装 + fmt / check / clippy)
   │  @tester [done] <変更概要>
   ▼
tester (tests/** 作成 + check_quality.ps1 実行) ──▶ バグ発見時は @implementer へ差し戻し
   │  @coordinator [done] <テスト結果・ゲート結果>
   ▼
coordinator (コードレビュー)
   ├── 修正あり ──▶ @implementer または @tester へ修正依頼
   └── 承認 ──▶ ワーカー終了 (kill) ・最終 [done] ・ユーザーへ報告
```

### Coordinator の開始手順（ブランチ準備）

ワーカーを起動する前に、必ず以下を実施して作業ブランチを用意する（`main` や `develop` 上での直接開発は禁止）。

1. `git checkout develop` で `develop` ブランチへ切り替える
2. `git pull` で最新の `develop` を取得する（リモート未設定・未プッシュ時はローカルの最新状態を確認）
3. `git checkout -b <branch-name> develop` で `develop` から新規作業ブランチを作成する（例: `feat/step1-domain`）
4. `git branch -a` / `git status -sb` で作業ブランチ上にいることを確認してからワーカーへブリーフを配布する

### Coordinator のレビュー観点

`@coordinator [done]` を受け取ったら、以下を確認してから承認または差し戻しを行う。

1. **行数制限**: 非例外 `.rs` ファイルが 200行ソフト / 250行ハード上限に収まっているか
2. **仕様準拠**: `GEMINI.md` のガードレールおよび `docs/design.md` の設計と齟齬がないか
3. **エッジケース**: 境界値・異常系・リソース解放（Drop 等）・ゼロアロケーション要件がテストで担保されているか
4. **品質ゲート**: `scripts/check_quality.ps1` の全項目（`fmt` / `clippy` / `test` / `zero_alloc` / 行数チェック）がエラー・警告ゼロで通過しているか

## 再利用可能なブリーフテンプレート

### `implementer` 用テンプレート

```markdown
あなたは `implementer` です。<マイルストーン/ステップ名> の実装を担当します。

## 所有権
- 編集可能: `<対象クレート>/src/**`, `<対象クレート>/Cargo.toml`
- 編集禁止: `tests/**` および上記以外のファイル

## 要件・参照資料
- `GEMINI.md` の技術ガードレールと `docs/design.md`（該当セクション: <セクション名>）に準拠すること
- 1ファイル 200行（ソフト）/ 250行（ハード）上限を厳守すること
- 実装内容:
  - <要件1>
  - <要件2>

## 完了条件・ハンドオフ
1. `cargo fmt --all` を適用し、`cargo check --workspace --all-targets` および `cargo clippy --workspace --all-targets -- -D warnings` が警告ゼロで通ること
2. 完了したら変更ファイル一覧と設計上の要点を添えて `@tester [done] <summary>` を投稿し、`swarm_wait` で待機すること
```

### `tester` 用テンプレート

```markdown
あなたは `tester` です。<マイルストーン/ステップ名> のテスト作成と品質ゲート検証を担当します。

## 所有権
- 編集可能: `<対象クレート>/tests/**` のみ
- 編集禁止: `src/**`, `Cargo.toml` および上記以外のファイル

## 待機・作業開始条件
- `@implementer` から `@tester [done]` が届くまで待機し、届き次第テスト実装を開始すること（先に `docs/design.md` 等を読んでテスト設計を準備してよい）

## テスト観点
- 正常系に加え、境界値・異常系／不正入力・状態遷移のコーナーケースを重点的に網羅すること
- 該当クレート（`crates/domain` 等）では `dhat` によるゼロアロケーション検証テストを含めること
- 実装側のバグを見つけた場合は `src/**` を直接修正せず、再現条件と期待値を明記して `@implementer` へ報告すること

## 完了条件・ハンドオフ
1. `powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` を実行し、全ゲートが警告・失敗ゼロで通過すること
2. 全通過したらテスト内容とゲート結果を簡潔にまとめ、`@coordinator [done] <summary>` を投稿して `swarm_wait` で待機すること
```
