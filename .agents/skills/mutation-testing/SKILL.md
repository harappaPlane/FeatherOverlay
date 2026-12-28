---
name: mutation-testing
description: >-
  Mutation testing workflow for vr-overlay using cargo-mutants,
  scripts/run_mutants.ps1, and the TCE LLVM-IR post-filter
  (scripts/filter_tce_mutants.ps1). Use when asked to run mutation tests,
  measure test effectiveness, find weak assertions, filter equivalent mutants,
  or kill surviving mutants.
---

# Mutation Testing ガイド（cargo-mutants + TCE）

## 適用場面と基本方針

- **適用場面**:
  - PR / ブランチ差分のテスト実効性チェック
  - 重要ロジック（特に `crates/domain` のステートマシン・幾何計算・検証ロジック）のアサーション強度測定
  - 敵対的コード監査（`vr-overlay-audit`）後のテスト補強
- **基本方針**:
  - ワークスペース全量（約 5,700 件）をいきなり回さない。必ず **`-List` で対象件数を見積もってから**、差分単位またはファイル・クレート単位で絞り込んで実行する。
  - 既定設定は `.cargo/mutants.toml` で管理する（`cap_lints = true`, `timeout_multiplier = 3.0`, `minimum_test_timeout = 30.0`, `skip_calls` で容量確保系呼び出しを除外、FFI / 静的キー配列 / `main.rs` を除外）。
  - Windows 環境で `link.exe` が未設定または Git/MSYS の GNU coreutils を指している場合、`run_mutants.ps1` / `filter_tce_mutants.ps1` は VS 2022 の `vcvars64.bat` を自動読み込みする。

## 実行コマンド例

```powershell
# 1. 事前見積もり（テストは走らせない）
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -Package domain -File "crates/domain/src/state/click.rs" -List

# 2. ブランチ差分のみ実行 + TCE 等価フィルタ
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -DiffBase develop -FilterTce

# 3. 未コミットの作業ツリー差分のみ実行（HEAD 比較）
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -WorkingTree -FilterTce

# 4. クレート / ファイル単位で実行（引数なしは domain 全体が既定）
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -Package domain -File "crates/domain/src/state/click.rs" -FilterTce

# 5. 既存の mutants.out/ に対して TCE ポストフィルタだけ単体実行
powershell -ExecutionPolicy Bypass -File scripts/filter_tce_mutants.ps1

# 6. 前回 Caught 済みをスキップして再検証（テスト追加後の高速確認）
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -Package domain -File "crates/domain/src/state/click.rs" -Iterate -FilterTce

# 7. 並列・シャード分割（件数が多い場合）
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -Package domain -Jobs 4
powershell -ExecutionPolicy Bypass -File scripts/run_mutants.ps1 -Package domain -Shard 1/4
```

### 主な終了コード

- `0`: 全ミュータント撃破（`-FilterTce` 指定時は、全 Missed が TCE で等価証明され Timeout も 0 件の場合を含む）
- `2`: Missed（生き残り）あり
- `3`: Timeout あり
- `4`: Unviable / ベースラインテスト失敗・ビルドエラー等

## TCE ポストフィルタ（等価ミュータントの機械的除外）

`scripts/filter_tce_mutants.ps1` は `mutants.out/outcomes.json` の `MissedMutant` のみを対象に、Trivial Compiler Equivalence（最適化後の LLVM IR 一致）で等価ミュータントを **偽陰性（誤除外）ゼロ** で仕分ける。

- **仕組み**:
  - `target/tce-src` にソースツリーを同期（`robocopy`）、`target/tce` に専用ビルドキャッシュを保持する（初回以降は依存クレートの再ビルド不要）。
  - `cargo rustc -p <pkg> --lib -- -C opt-level=2 -C debuginfo=0 -C lto=off --emit=llvm-ir=<path>` をリンク無しで実行し、元コードとミュータントの SHA-256 を比較する。
  - ビルド失敗・差分適用失敗・バイナリ専用クレート等では **必ず保守的に `SURVIVED`（生き残り）へ残す**。
- **出力ファイル**（`mutants.out/` 内）:
  - `tce_equivalent.txt`: 最適化後 LLVM IR が完全一致した等価ミュータント
  - `missed_after_tce.txt`: 引き続き人手トリアージが必要な生き残り
  - `tce_summary.json`: 件数・所要時間・各ミュータントの判定結果

## 結果の読み方とトリアージ手順（4 分類）

`-FilterTce` 使用時は `mutants.out/missed_after_tce.txt`（未使用時は `missed.txt`）、`timeout.txt`、`diff/` を確認し、残った生き残りを次の 4 つに分類して対応する：

1. **テスト不足（Test Gap）**:
   - `docs/spec.md`・`docs/design.md` に照らして、未検証の境界値・分岐・状態遷移・副作用を特定し、仕様ベースでテストを追加して撃破する。
2. **デッドコード・冗長分岐（Dead / Redundant Code）**:
   - 削除・置換しても外部仕様が変わらない到達不能コードや重複ガード。不要であれば実装整理を検討する（別タスクに切る場合は報告に残す）。
3. **等価ミュータント（Equivalent Mutant）**:
   - TCE をすり抜けたが意味論的に挙動が同一のもの（型/不変条件上あり得ない境界、キャッシュ最適化の条件等）。**無理に実装依存のもろいテストを書かず**、等価と判断した根拠を報告に記録する。
4. **実機 / OS 境界（Hardware / OS Boundary）**:
   - `platform-win` / `vr-openvr` など実機 SteamVR や Windows API 依存箇所。モック境界で検証できるか検討し、不可なら `.cargo/mutants.toml` での除外候補として報告する。

## `vr-overlay` 固有ガードレール

- **OS 副作用の安全確認**: `platform-win` の `SendInput` など実 OS 入力を起こし得るモジュールを対象にする場合は、テストがモック / ディスパッチフック経由で実 OS 副作用を起こさないことを先に確認する。
- **行数制限の遵守**: テスト追加時も **200 行ソフト / 250 行ハード上限** を守る。最終確認は `powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1` で行う。
- **テストの誠実性**: 実装のバグをそのまま期待値として固定化しない。`zero_alloc.rs` の 0 アロケーション制約を壊さない。
- **生成物の非コミット**: `mutants.out/` および `mutants.out.old/` は `.gitignore` 済み。コミットに含めないこと。

## 完了報告フォーマット

- **対象範囲**: パッケージ / ファイル / 差分ベース
- **件数サマリ**: Total / Caught / Original Missed / **TCE Equivalent** / Remaining Missed / Timeout / Unviable / **Adjusted Mutation Score**
- **トリアージ結果**:
  - 追加したテストと撃破したミュータント
  - TCE 外の等価ミュータント判定（理由付き）
  - デッドコード候補・実機/OS 境界・残課題
- **品質ゲート**: テストやコードを変更した場合は `scripts/check_quality.ps1` の結果
