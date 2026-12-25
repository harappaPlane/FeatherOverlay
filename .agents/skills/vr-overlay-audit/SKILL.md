---
name: vr-overlay-audit
description: >-
  Adversarial cross-crate code audit checklist and source-verification workflow
  for vr-overlay. Use when assigned the auditor role in a /swarm session, or when
  asked to audit a PR, branch, or codebase for bugs, safety hazards, and spec gaps.
---

# VR Overlay 敵対的コード監査ガイド（Auditor）

## 適用場面と基本姿勢

- `/swarm` の Stage 4 独立監査ワーカーとして、または通常チャットでの PR 前・`develop` 全体監査で使用する。
- **読み取り専用（コード編集禁止）**。
- 「要件通りに書かれているか」を確認する承認レビューではなく、**「実機（SteamVR + Windows マルチモニター）でクラッシュ・入力スタック・GPU UAF・仕様違反を起こす再現シナリオを最低 1 つ見つける」** 敵対的（Adversarial）視点で監査する。

## 監査手順

1. **対象範囲と境界の把握**: 変更差分（`git diff develop...HEAD` 等）または監査対象クレートを特定し、呼び出し元（`app`）と下流（`domain` / `platform-win` / `vr-openvr` / `assets`）の接合部をリストアップする。
2. **クレート横断トレース**: 単一関数で止めず、実際の 1 ティックおよび連続ティック（2 ティック目、失敗後の次ティック、終了時）のデータフローをクレートを跨いで追跡する。
3. **5 大敵対的チェックリスト適用**: 下表の全観点で破綻シナリオがないか検証する。
4. **一次ソース直接検証（必須）**: 指摘を確定する前に、必ず該当するすべてのファイルを `read_file` で直接読み込み、**ファイルパス・行番号・コードロジックを 100% 裏付ける**。推測・未確認の指摘は一切報告しない。
5. **重要度分類と報告**: 発見事項を `P0`〜`P3` に分類し、再現シーケンスと具体的な修正方針を添えて報告する。

## 5 大敵対的監査チェックリスト

### 1. 入力スタック安全性
- 非表示化・`VREvent_Quit`・`Ctrl+C`・`CTRL_CLOSE/SHUTDOWN_EVENT`・パニック（ワーカースレッド含む）・`NaN` トリガーでマウスボタンや Sticky 修飾キーが OS 側で押しっぱなしにならないか？
- 同一ティック内で `UP` イベントと `ReleaseAllInputs` が並んだとき、バッチ破棄とトラッカー状態の不整合が起きないか？
- `SendInput` の失敗・部分送信後にトラッカーが実態とズレないか？
- 入力側の境界契約（`actions_sampled == false` / `bActive == 0` などの未読取状態が `0`/`false` へ化けて立ち上がりエッジ誤発火やドラッグ・掴み継続を起こさないか）がクレート横断で守られているか？

### 2. GPU 寿命・WGC・スレッド安全
- WGC 動的リサイズやモニター切替時、遅延解放カウントダウンが「OpenVR 表示終了時点」から始まっているか（`90Hz / 30fps` や非表示中に 0 フレームドロップ GPU UAF にならないか）？
- `FramePool::Recreate` 前に `Direct3D11CaptureFrame` とサーフェスを `Close()` / 解放しているか？
- `FrameArrived` がプールをドレインしているか？`Drop` 時のインフライトコールバック競合・エラー時 `Close()` 漏れ・構造体フィールド Drop 順（`D3dContext` / `VrContext` が最後か）は安全か？
- D3D11 デバイスロスト復旧で旧 UI テクスチャを事前解放しているか？部分失敗時にクロスデバイス UAF やリトライ不能に陥らないか？
- 公開 API の `unsafe` 境界（`UpdateSubresource` の `GetDesc()` 検証、`Sync` な SPSC 構造体の並行安全性）に UB リスクはないか？

### 3. 座標系・物理幾何・ステートマシン
- OpenVR 描画座標系（例: `SetOverlayTransformTrackedDeviceRelative` の `/pose/raw`）と `domain` の判定座標系（`/pose/tip`）が一致しているか？
- ビルボード（レーザー本体・着弾ドット）の法線と Z オフセットが画面手前・HMD 側を向いており、非均一スケールが入っていないか？
- 右手系回転符号・D3D11 上原点 UV・負座標マルチモニター・ダブルクリックスナップ後の次ティック保持・グラブ/クリック中のグローバル操作競合に不整合はないか？

### 4. 外部ランタイム契約（OpenVR / SteamVR Input / Win32）
- OpenVR FFI の FnTable スロット順・戻り値型・Win64 構造体レイアウト・イベント種別（`VREvent_Quit` と `VREvent_ProcessQuit` の区別）は一次仕様と一致しているか？
- `assets/actions.json` / `bindings_*.json` の入力型一致・Action Set 高優先度による低優先度物理ソース遮蔽・System Menu 非バインド・`manifest.vrmanifest` の自動起動要件（`is_dashboard_overlay`, `SetApplicationAutoLaunch`）を満たしているか？
- Win32 API の共有ロックリトライ（`fs::rename` 含む）・`ID3D11Multithread` の QI 対象・PMv2 実確認・古い Windows フォールバックは適切か？

### 5. レート分離・P99 (< 0.5ms)・テスト実効性
- `90Hz` メインループ・`30fps` キャプチャ・`1Hz` UI 更新・`2s` ポーリングに不要なヒープ確保・全転送・冗長 IPC・非表示中 GPU コピーが混入していないか？
- `config.example.toml` に記載された設定キーが実装で未使用のまま放置されていないか、また不正・破損 `config.toml` に対する上書き保護（`.bak` 生バイト原子退避・退避失敗時の上書き中止）が抜けていないか？
- テストが実装のバグをそのまま期待値として固定化していないか？`zero_alloc.rs` 等のシナリオテストで全対象パスが実際に発火しているか？

## 重要度定義と出力フォーマット

- **P0 (Critical)**: 実機ブロッカー、メモリ安全性/UB/GPU UAF、OS 入力スタック、誤終了、操作不能。
- **P1 (High)**: 仕様/設計との明確な乖離、並行性・終了・復旧の欠陥、重要テストの未検証バグ。
- **P2 (Medium)**: P99 レイテンシ・リソース浪費、エッジケース、UX 改善、テスト不足。
- **P3 (Low)**: デッドコード、200 行ソフト上限整理、CLI/ドキュメント整備。

### Swarm 実行時の報告形式
- `P0` / `P1` が **0 件** の場合:
  `@coordinator [pass] 監査完了（対象: <範囲>、P0/P1: 0件、P2/P3 提案: <件数>）`
- `P0` / `P1` が **1 件以上** の場合:
  `@coordinator [findings]` を投稿し、各指摘に **重要度・対象 `path:line`・具体的再現シーケンス・推奨修正方針** を明記して待機する。

### 単発実行時の報告形式
- `P0`〜`P3` ごとに構造化した監査レポートを出力する（ユーザー指定があれば `docs/todo.md` 等へチェックリスト形式で書き出す）。
