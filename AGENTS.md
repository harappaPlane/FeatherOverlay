# AGENTS.md — vr-overlay Coding & Safety Guardrails

This file defines mandatory repository guardrails for automated coding agents (including OpenCode).
Full specification and design details live in `docs/spec.md`, `docs/design.md`, and `GEMINI.md`.

## 1. Scope & Architecture
- **Phase 1 (MVP) only**: Do NOT implement Phase 2 (`crates/net-p2p`, WebRTC, signaling, local Web UI) unless explicitly instructed in the task file.
- **Strict Functional Core / Imperative Shell**:
  - `crates/domain`: Pure Rust only. **ZERO** dependencies on `windows`, OpenVR FFI, D3D11, or I/O crates. Use `glam` for math. Do NOT add redundant `ports.rs` trait layers.
  - `crates/vr-openvr`: Single thin `libloading` FnTable wrapper over `openvr_capi.h`. Never use `ovr_overlay` or mix OpenVR binding crates.
  - `crates/platform-win`: WGC capture, D3D11 triple buffer, `SendInput`, monitor enumeration, Per-Monitor DPI V2.
  - `crates/app`: Composition root, main loop, `tiny-skia` 2D UI, `config.toml` 1s polling + `arc-swap` + atomic write-back (do NOT add `notify`).

## 2. Hard Technical Guardrails
1. **D3D11 / WGC**:
   - Triple buffering only (never 2-buffer). Fixed `BGRA8` (`B8G8R8A8UIntNormalized`).
   - Throttle `capture_fps` inside WGC `FrameArrived` before `CopyResource` + `Flush()`.
   - Keep old texture `Arc`s in a 2-3 frame deferred drop queue (or `ClearOverlayTexture` first) on resize/monitor switch to prevent GPU UAF.
   - Detect monitor disconnect via WGC `Closed` event (not `WM_DISPLAYCHANGE`).
2. **Overlay & Laser**:
   - Flat plane only (no `curvature`). Constant `diagonal_meters` (default `1.38`).
   - Laser beam uses a fixed-size rigid billboard quad + `SetOverlayTextureBounds` UV offset (never non-uniform scale in `HmdMatrix34_t`).
3. **Win32 Input & Safety**:
   - Batch `MoveMouseAbs` + `MouseButton` in a single atomic `SendInput` call.
   - Use `KEYEVENTF_SCANCODE` (+ `KEYEVENTF_EXTENDEDKEY` for arrows/Home/End/PgUp/PgDn/Insert/R-Ctrl/R-Alt).
   - Track only actually-dispatched OS inputs; always release active buttons and Sticky modifiers on hide, `VREvent_Quit`, or `Drop`.
   - Never bind SteamVR-reserved System Menu button.
4. **Performance & Defensive Math**:
   - Hot path (`input -> domain::tick -> SendInput -> SetOverlayTexture`) must stay **0 heap allocations** (`P99 < 0.5ms`).
   - Guard against `f32` `NaN`/`inf`, singular matrices, `min > max` clamps, and `f32` boundary rounding (`1e-5`).
   - Never silence critical GPU/OpenVR/Win32 errors with `let _ =` or weaken tests / abuse `#[allow(clippy::...)]`.
   - Order struct fields carefully for Rust Drop order (keep `D3dContext` / `VrContext` dropped last).

## 3. File Size & Quality Limits
- **File size limit**: **200 lines soft / 250 lines hard** per `.rs` file.
  - Exceptions ONLY: `keyboard_layout/{jis,us}_{min,compact,full}.rs`, `openvr_capi.rs`.
- **Test file naming**: Name test files by feature/domain/behavior (e.g., `capture_hub_lifecycle.rs`, `gather_picker_tests.rs`). Do NOT use task/pack/PR prefixes such as `pack5_`, `pack_a_`, or `pr_a_`.
- **Ownership**: Only edit files explicitly permitted by your assigned role / task file.
  - Implementer: `crates/*/src/**`, `crates/*/Cargo.toml`, `Cargo.toml`, `Cargo.lock`, `assets/**` (NO `tests/**`).
  - Tester: `crates/*/tests/**` ONLY (NO `src/**`, `Cargo.toml`, `assets/**`).
  - Do NOT leave scratch/temp files outside `.tasks/` (untracked files outside allowed paths fail the ownership check).

## 4. Verification Commands
- Format & Lint: `cargo fmt --all` and `cargo clippy --workspace --all-targets -- -D warnings`
- Full Quality Gate: `powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1`
- Never commit directly to `main` or `develop`, and never run `git push` without explicit user instruction (automated workers such as OpenCode must never run `git push`).
