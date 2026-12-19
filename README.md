# vr-overlay

English | [日本語](README.ja.md)

An ultra-lightweight, low-latency SteamVR desktop overlay for Windows, written in pure Rust (`OpenVR` + `Windows Graphics Capture` + `Direct3D 11`). Built with zero game-engine overhead and a zero-allocation 90 Hz interaction hot path.

---

## Features (Phase 1 MVP)

- **Zero-copy GPU Desktop Capture**: Windows Graphics Capture (WGC) -> Direct3D 11 BGRA8 triple buffer -> OpenVR `IVROverlay` (`EVRSubmitFlags` / `TextureType_DirectX`), with frame-rate throttling (`capture_fps`, default 30 FPS) and automatic pause while hidden.
- **Ultra-Low-Latency Input Loop**: 90 Hz active / 15 Hz idle high-resolution waitable timer, pure-Rust `domain::AppState::tick` (**~0.16 µs / tick**, **0 heap allocations**), atomic Win32 `SendInput` batching, double-click coordinate snap, and automatic stuck-input release on hide, `VREvent_Quit`, `Ctrl+C`, or panic.
- **Multi-Monitor & Mixed-DPI Ready**: Per-Monitor DPI Awareness V2 at process startup and PE manifest (`asInvoker`), virtual-desktop coordinate normalization, dynamic resize handling, WGC `Closed` disconnect recovery, and OpenVR DXGI GPU adapter matching for hybrid-GPU laptops.
- **Desktop Control Bar**: Compact icon bar below the desktop overlay with **Interaction Lock** (pass-through viewing mode so VR games keep full control) and a **Monitor Selector** dropdown.
- **Wrist Watch UI**: Natural watch-check gaze auto-show/hide on either hand, wall-clock time, up to 8 tracked device batteries (HMD + L/R controllers + up to 5 FBT trackers), quick-settings panel, and atomic `config.toml` write-back.
- **VR Software Keyboard**: JIS 109 / US 104 layouts with hardware scancode dispatch, Sticky modifiers (`Off -> OneShot -> Locked`), and `半/全` / `Alt+Grave` IME toggle support.
- **Live Config Hot-Reload**: 1-second background polling of `config.toml` via lock-free `ArcSwap`.

---

## Requirements

- **OS**: Windows 10 (1803+) or Windows 11 (x64)
- **VR Runtime**: SteamVR (OpenVR)
- **Build Toolchain**: Rust (stable, Edition 2024) + Visual Studio 2022 C++ Build Tools (MSVC `x64`)
- **Runtime Library**: `openvr_api.dll` (64-bit, from the [OpenVR SDK](https://github.com/ValveSoftware/openvr))

---

## Build Instructions

Open a **Visual Studio x64 Native Tools Command Prompt** (or load `vcvars64.bat` so MSVC `link.exe` precedes Git for Windows `/usr/bin/link.exe` in `PATH`):

```powershell
cargo build --release
```

The compiled executable is placed at `target\release\vr-overlay.exe`.

### Verification & Benchmarks

```powershell
# Full quality gate (fmt, clippy -D warnings, workspace tests, zero_alloc, line-count limits)
powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1

# Hot-path micro-benchmark (domain::AppState::tick)
cargo bench -p domain --bench tick_bench
```

---

## Distribution Layout & Setup

`assets/manifest.vrmanifest` references `vr-overlay.exe` relative to `assets/` (`../vr-overlay.exe`). Place files in the following layout:

```text
vr-overlay/
├── vr-overlay.exe
├── openvr_api.dll          # 64-bit OpenVR runtime DLL (required)
├── config.toml             # Auto-generated from config.example.toml on first launch
├── THIRD_PARTY_NOTICES.md
└── assets/
    ├── manifest.vrmanifest
    ├── actions.json
    ├── bindings_knuckles.json
    ├── bindings_oculus_touch.json
    └── bindings_vive_controller.json
```

### Register SteamVR Auto-Launch (Optional)

With SteamVR running:

```powershell
.\vr-overlay.exe --register-manifest
```

This registers `assets\manifest.vrmanifest` and enables SteamVR auto-launch for `vr_overlay.desktop_overlay`.

---

## CLI Options

| Flag | Description |
| :--- | :--- |
| `--config <path>` | Path to `config.toml` (default: `config.toml` next to executable) |
| `--register-manifest` | Register SteamVR application manifest & enable auto-launch, then exit |
| `--manifest <path>` | Path to `.vrmanifest` file (default: `assets/manifest.vrmanifest`) |
| `--actions <path>` | Path to `actions.json` (default: `assets/actions.json`) |
| `--perf-log` | Print tick latency percentiles (P50 / P95 / P99 / max) every 1,024 ticks |
| `-h`, `--help` | Print usage and exit with code `0` |
| `-V`, `--version` | Print version and exit with code `0` |

---

## Default Controls

| Action | Oculus Touch | Valve Index Knuckles | HTC Vive Wand |
| :--- | :--- | :--- | :--- |
| **Toggle Overlay** | `X` / `A` (double press) | `A` (double press) | App Menu (double press) |
| **Click / Drag** | Trigger | Trigger | Trigger |
| **Right-Click Modifier** | `Y` / `B` (hold) | `B` (hold) | Trackpad Click (hold) |
| **Grab & Move Overlay** | Grip (while hovering) | Grip Grab (while hovering) | Grip (while hovering) |
| **Scroll / Grab Depth** | Thumbstick | Thumbstick | Trackpad Position |

All bindings can be customized in SteamVR's Controller Binding UI (with English and Japanese labels).

---

## Known Phase 1 MVP Limitations

- **UIPI (Elevated Windows)**: `vr-overlay` runs as `asInvoker` (without `uiAccess="true"`). Windows User Interface Privilege Isolation blocks `SendInput` to elevated (Administrator) windows such as Task Manager or UAC prompts.
- **HDR Displays**: Capture format is fixed to `BGRA8` (`B8G8R8A8UIntNormalized`); HDR monitors may appear overexposed/clipped in MVP.
- **Legacy DirectInput / Exclusive-Mode Games**: Some fullscreen games that bypass standard Win32 cursor/scancode input may not respond to `SendInput`.
- **Flat Plane Only**: Curved overlay projection and P2P network streaming are out of scope for Phase 1 MVP.

---

## License

Licensed under the **Apache License, Version 2.0**. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for OpenVR SDK (3-Clause BSD) and third-party crate notices.

This software is provided "AS IS", without warranty of any kind, under the Apache License, Version 2.0. Bug reports and feature requests are welcome via GitHub Issues (AI coding assistance was used during implementation).
