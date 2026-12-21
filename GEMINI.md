# GEMINI.md — Lightweight VR Desktop Overlay (Rust / OpenVR)

## 1. Project Overview & Scope
- **Goal**: Ultra-lightweight, low-latency VR desktop overlay replacing XSOverlay (Rust + OpenVR + Windows Graphics Capture + Direct3D 11, zero GC/engine overhead).
- **Current Focus**: **Phase 1 (MVP) only**. Do NOT implement Phase 2 (`crates/net-p2p`, WebRTC, Cloudflare signaling, local Web UI) unless explicitly instructed.
- **Reference Docs**: Keep implementation aligned with the Spec Doc and Detailed Design Doc (single source of truth).

## 2. Architecture & Crate Boundaries
Strict **Functional Core / Imperative Shell** separation:
- `crates/domain` (**Functional Core**):
  - Pure Rust. **ZERO dependencies** on `windows`, OpenVR FFI, D3D11, or I/O crates.
  - Use `glam` for math.
  - `state::tick(&mut self, input: &FrameInput, cfg: &AppConfig, out: &mut CommandBuffer)` takes a pre-allocated reusable `CommandBuffer` (`Vec::with_capacity(64)`, cleared each tick).
  - Do **NOT** create redundant trait abstraction layers like `ports.rs` — `app` dispatches commands directly to concrete shell types.
- `crates/platform-win`: WGC capture, D3D11 triple buffer, `SendInput`, monitor enumeration, Per-Monitor DPI Awareness V2.
- `crates/vr-openvr`: Single thin FFI wrapper dynamically loading `openvr_capi.h` `FnTable` via `libloading`, overlay management, `IVRInput` (`actions.json`), device battery polling.
- `crates/app`: Composition root, high-res waitable timer main loop, `tiny-skia` shared 2D renderer (VR keyboard + Wrist Watch UI), `config.toml` polling & atomic write-back.

## 3. Hard Technical Guardrails (DO NOT VIOLATE)
1. **OpenVR Binding**:
   - Do **NOT** use `ovr_overlay` (unmaintained / `autocxx` + `libclang` issues) and never mix two OpenVR binding crates. Use the single `libloading` FnTable wrapper.
2. **D3D11 / WGC Pipeline**:
   - Use **Triple Buffering** (WGC write / latest ready / OpenVR displaying) — never 2-buffer.
   - Throttle `capture_fps` inside the WGC `FrameArrived` callback before `CopyResource` + `Flush()`.
   - On resize or monitor switch, keep old texture `Arc`s in a 2–3 frame deferred drop queue (or `ClearOverlayTexture` first) to prevent GPU Use-After-Free.
   - Format is `BGRA8` (`B8G8R8A8UIntNormalized`) fixed in MVP. Monitor disconnect detection uses WGC `Closed` event (do not rely on `WM_DISPLAYCHANGE`).
3. **Overlay Display & Laser**:
   - Flat plane only in MVP (do **NOT** add `curvature`).
   - Size uses constant `diagonal_meters` (default `1.38`) with OS-detected monitor aspect ratio.
   - Laser beam uses a **fixed-size rigid 2D billboard quad** + `SetOverlayTextureBounds` UV offset to cut at hit distance `L` (never put non-uniform scale into `HmdMatrix34_t`).
4. **Input & Win32 Safety**:
   - Set **Per-Monitor DPI Awareness V2** at process startup and manifest (`asInvoker`, no `uiAccess="true"`).
   - Batch `MoveMouseAbs` + `MouseButton` in a single atomic `SendInput` call.
   - Use `KEYEVENTF_SCANCODE` (+ `KEYEVENTF_EXTENDEDKEY` for arrows/Home/End/PgUp/PgDn/Insert/R-Ctrl/R-Alt). Always release active mouse buttons and Sticky modifiers on hide, `VREvent_Quit`, or `Drop`.
   - Never bind SteamVR-reserved System Menu button.
5. **Config & Performance**:
   - Hot path (input → `domain::tick` → `SendInput` → `SetOverlayTexture`) must be **0 heap allocations** and **P99 < 0.5ms**.
   - Separate `input_fps` (default 90Hz) and `capture_fps` (default 30fps).
   - Config hot-reload uses a **1-second background polling thread** (`metadata().modified()`) + `arc-swap` — do **NOT** add the `notify` crate. Wrist UI quick-settings write back atomically (temp file + rename) with a self-reload mtime guard.

## 4. Coding Standards & File Size Limits
- Prefer well-maintained existing crates (`glam`, `arc-swap`, `tiny-skia`, `libloading`, `windows`, `serde`, `toml`) over reinventing math/parsing/2D rendering.
- **File size limit**: **200 lines soft / 250 lines hard** per `.rs` file.
  - **Exceptions**: Keyboard layout data tables (`keyboard_layout/{jis,us}_{min,compact,full}.rs`) and `openvr_capi` FFI struct/FnTable definitions.
- Every bug fix or state-machine feature in `crates/domain` must include unit tests runnable without SteamVR hardware.

## 5. Mandatory Quality Gate (Run Before Completing Any Task)
Before reporting a task done, run and verify all checks pass with zero warnings:
1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo test -p domain --test zero_alloc -- --test-threads=1` (once `zero_alloc` test exists)
5. File line-count check (verify no non-exempt `.rs` file exceeds 250 lines)

## 6. Recommended Implementation Order (MVP)
1. Workspace skeleton + `crates/domain` (math, monitor normalization, input/grab/wrist/keyboard state machines + unit tests + `zero_alloc` test)
2. `crates/vr-openvr` (`FnTable` dynamic loader, `IVROverlay`, `IVRInput` + `actions.json`, battery polling)
3. `crates/platform-win` (DPI V2, D3D11 device + triple buffer, WGC capture, `SendInput`)
4. `crates/app` (main loop, `config.toml` polling/write-back, `tiny-skia` VR keyboard & Wrist Watch UI)

## 7. Git Branching Workflow
- Before starting any new task or feature, always switch to `develop` and pull the latest changes (`git checkout develop` → `git pull`), then create a new feature/task branch from `develop` (`git checkout -b <branch-name> develop`).
- **Never** develop or commit directly on `main` or `develop`.
