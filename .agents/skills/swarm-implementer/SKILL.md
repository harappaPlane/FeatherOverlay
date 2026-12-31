---
name: swarm-implementer
description: >-
  ONLY for a swarm worker explicitly assigned the implementer role in its brief.
  Provides vertical-slice implementation rules, external API contract verification,
  and handoff checks for vr-overlay. Do not load in normal chat or for other roles.
---

# Swarm Implementer ガイド

## 役割と所有権

- ブリーフで指定されたプロダクションコード（`src/**`, `Cargo.toml`, 指定時のみ `assets/**`）だけを編集する。
- **`tests/**` は編集禁止**。テスト観点の補足や契約変更が必要な場合は `@tester` または `@coordinator` へ共有する。
- ハンドオフ形式・全体フローは `coordinator` のブリーフ指示に従う。

## 着工前チェック

1. **Stage 1 契約の確認**: ブリーフの「クレート間契約」「外部 API 前提」「異常系リスト」を読み、曖昧な点があれば実装前に `@coordinator` へ確認する。
2. **外部 API / OS 仕様の裏取り**: OpenVR C-API / SteamVR Input / WGC / D3D11 / Win32 API に触れる場合、推測で実装せず既存の FFI 定義・公式ヘッダ規約・`docs/design.md` と突き合わせる。
   - 例: OpenVR イベント ID の意味（自プロセス向け vs ブロードキャスト）、WGC `Recreate` 前のフレーム `Close()`、SteamVR Action Set 優先度の物理ソース排他、`ID3D11Multithread` の QI 対象。
3. **縦切り整合**: `domain` の出力コマンドや型を変更する場合は、呼び出し元（`app`）と実行先（`platform-win` / `vr-openvr`）の整合まで同時に確認する。

## 実装ガードレール（手戻り防止の急所）

`GEMINI.md` の全ガードレールに加え、以下の実機トラブル頻発点を必ず検査する：

- **ファイルサイズ**: 非例外 `.rs` ファイルは **200 行ソフト / 250 行ハード上限** を厳守する。200 行を超えそうな時点で責務分割する。
- **ホットパス性能**: 入力〜`domain::tick`〜`SendInput`〜`SetOverlayTexture` でヒープ確保（`Vec` / `String` / `PathBuilder` 等）を発生させない。
- **入力・GPU・COM の終了安全**:
  - 構造体フィールドは Drop 順（依存先を後ろ、`D3dContext` や `VrContext` を最後に落とす）を意識して並べる。
  - OS 入力トラッカーは「キュー時」ではなく「`SendInput` 受理時」の実態と一致させ、非表示・Quit・異常系で押しっぱなしを作らない。
  - 重要な GPU / OpenVR / Win32 エラーを無条件に `let _ =` で握りつぶさず、復旧または状態整合を行う。
- **異常入力防御**: `f32` の `NaN` / `inf`、特異行列、`min > max` クランプ、`f32` 境界丸め誤差（`1e-5` 許容）に対してパニックや無限再描画を起こさない。

## State design

- Do not add a new field directly to `AppState`. Put it in the sub-state it belongs to (`hands`, `keyboard`, `wrist`, `settings`, ...). If none fits, explain why in the PR.
- Pass the narrowest state a function needs. Take `&mut AppState` only when it coordinates two or more sub-states.
- Do not represent choices as bare integers or bools. Use an `enum`, and match it without `_ =>` so that new variants are caught at compile time.

## 差し戻し（`[fix]`）対応ルール

- `@tester` や `@coordinator`（`auditor` 指摘経由）から修正依頼を受けたら、表面的な回避ではなく根本原因を修正する。
- 修正で Stage 1 契約に影響が出る場合は独断で変えず `@coordinator` に相談する。

## 完了検証とハンドオフ

以下をすべて警告・エラーゼロで通過してから完了とする：

1. `cargo fmt --all`
2. `cargo check --workspace --all-targets`
3. `cargo clippy --workspace --all-targets -- -D warnings`
4. 変更した全非例外 `.rs` ファイルが 200 行ソフト上限（やむを得ない場合でも 250 行ハード上限）以内であることを確認

- **Swarm ネイティブワーカー時**: `@tester [done]` に **変更ファイル一覧・対応した契約要点・注意点** を添えて投稿し待機する。
- **OpenCode 非対話実行時**: メッセージボード投稿は不要。変更ファイル一覧と検証結果の要約を最終出力して終了する。
  - シャード実行等で `verify_cmd` が指定された場合は、上記の固定 `--all-targets` 全ワークスペース検証ではなく `cargo fmt --all` と指定 `verify_cmd` を優先実行する。
  - 新規・変更 `.rs` ファイルは最初から 150〜180 行目安で分割設計し、完了条件と指定検証を満たしたら他 worktree 探索や不要な再確認を行わず即終了する。
