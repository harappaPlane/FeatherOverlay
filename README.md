<p align="center">
  <img src="assets/logo/banner.png" alt="FeatherOverlay — A lightweight desktop overlay for SteamVR" width="760">
</p>

# FeatherOverlay (vr-overlay)

English | [日本語](README.ja.md)

An ultra-lightweight, low-latency SteamVR desktop overlay for Windows, written in pure Rust (`OpenVR` + `Windows Graphics Capture` + `Direct3D 11`). Built with zero game-engine overhead and a zero-allocation 90 Hz interaction hot path.

---

## Features (Phase 1 MVP)

- **Zero-copy Multi-Window GPU Desktop Capture**: Starts at 0 windows (zero GPU/WGC load on launch). Up to 8 floating desktop windows share a single WGC session + Direct3D 11 BGRA8 triple buffer per `HMONITOR` (`MonitorCaptureHub`), syncing effective capture FPS to the maximum across sharing windows, restoring individual FPS on close, and releasing WGC automatically when the last window closes.
- **Ultra-Low-Latency Input Loop**: 90 Hz active / 15 Hz idle high-resolution waitable timer, pure-Rust `domain::AppState::tick` (**< 1 µs / tick**, **0 heap allocations**), atomic Win32 `SendInput` batching, double-click coordinate snap, and automatic stuck-input release on hide, `VREvent_Quit`, `Ctrl+C`, or panic.
- **Multi-Monitor & Mixed-DPI Ready**: Per-Monitor DPI Awareness V2 at process startup and PE manifest (`asInvoker`), virtual-desktop coordinate normalization, dynamic resize handling with 3-frame deferred GPU release, WGC `Closed` disconnect recovery, and OpenVR DXGI GPU adapter matching for hybrid-GPU laptops.
- **Desktop Control Bar (`640×480` Fixed Canvas)**: Per-window floating bar below each desktop overlay with **Individual Interaction Lock** (pass-through viewing mode so VR games keep full control while unlock/delete stay active), **Window Settings Popover** (monitor selector, 30/60/90 FPS, and 10%–100% 1%-step opacity slider with instant alpha preview and atomic drop-save), and **Delete Window**.
- **Wrist Watch UI (3-Satellite Layout)**: Central `512×424` clock plate (natural watch-check gaze auto-show/hide with `50°`/`65°` hysteresis, minute-granularity partial-diff clock using `Sora` + unmodified full `IBM Plex Sans JP`, transparent gap pass-through) with a 6-button pill dock (`+ Add`, `Toggle`, `Keyboard`, `Front Reset / 2-Column Gather Picker`, `Media ♪`, `Settings`), top GSMTC media player capsule, right `3×2` battery details satellite (up to 16 tracked devices), left notification stack satellite (transparent background, up to 3 visible cards, 16-item FIFO queue with thumbstick scroll, no auto-expire), and 7-row Settings (including live **Language (`日本語` / `English`)** switching and a **VR Input Block** toggle, off by default).
- **Windows Notifications**: Receives Windows toast notifications via `UserNotificationListener` with **no MSIX/Appx package registration or Developer Mode required**, rendering them alongside low-battery alerts (20%/25% hysteresis) as iOS-style Liquid Glass cards on the left wrist satellite. Includes 48×48 app icons (bell badge fallback for classic Win32 apps without a UWP logo), relative timestamps (`now` / `Nm ago` / `Nh ago`, swapping to `×` on hover), bidirectional dismiss sync with Windows Action Center (`×` and `Clear all`), wrist controller haptic alerts on new arrivals, and 1-second hot-reload via `config.toml` `[notifications]` (`enabled`, `haptics_intensity`, `blocked_apps`).
- **VR Software Keyboard (3 Sizes)**: JIS / US layouts in `minimum`, `compact` (default), and `full-size` presets with hardware scancode dispatch, Sticky modifiers (`Off -> OneShot -> Locked`), and `半/全` / `Alt+Grave` IME toggle support.
- **Live Config & Theme Hot-Reload with Backup Protection**: 1-second background polling of `config.toml` (including `display.initial_monitor` and `ui.language`) and `themes.toml` (4 built-in themes: `charcoal`, `paper`, `stone`, `midnight` + `reduce_transparency` and theme-synced laser color) via lock-free `ArcSwap`. Invalid or corrupted `config.toml` files are atomically backed up byte-for-byte to `config.toml.bak` before any UI-triggered save overwrites them.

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
# Recommended: build release binary + sync assets/, THIRD_PARTY_NOTICES.md, and openvr_api.dll
powershell -ExecutionPolicy Bypass -File scripts/build_dist.ps1

# Or build into a standalone portable directory
powershell -ExecutionPolicy Bypass -File scripts/build_dist.ps1 -OutDir dist\FeatherOverlay

# Binary only (without syncing assets/ or openvr_api.dll)
cargo build --release
```

`scripts/build_dist.ps1` syncs the latest `assets/`, `setup.bat`, `scripts/setup.ps1`, and `THIRD_PARTY_NOTICES.md` into `target\release\` (or `-OutDir`) and places `openvr_api.dll` (reusing a local copy via `-OpenVrDll` / `OPENVR_API_DLL` / repo root / `target/`, or downloading the SHA256-verified 64-bit DLL from the pinned OpenVR SDK release if not found locally). Useful flags: `-Profile debug`, `-SkipBuild`, `-SkipDownload`.

### Verification & Benchmarks

```powershell
# Full quality gate (fmt, clippy -D warnings, workspace tests, zero_alloc, line-count limits)
powershell -ExecutionPolicy Bypass -File scripts/check_quality.ps1

# Hot-path micro-benchmark (domain::AppState::tick)
cargo bench -p domain --bench tick_bench
```

---

## Distribution Layout & Setup

`assets/manifest.vrmanifest` references `FeatherOverlay.exe` relative to `assets/` (`../FeatherOverlay.exe`). Place files in the following layout:

```text
FeatherOverlay/
├── FeatherOverlay.exe
├── openvr_api.dll          # 64-bit OpenVR runtime DLL (required)
├── setup.bat               # SteamVR auto-launch setup launcher
├── config.toml             # Auto-generated from config.example.toml on first launch
├── themes.toml             # Auto-generated 4-theme catalog (hot-reloaded every 1s)
├── LICENSE
├── THIRD_PARTY_NOTICES.md
├── scripts/
│   └── setup.ps1
└── assets/
    ├── manifest.vrmanifest
    ├── actions.json
    ├── bindings_knuckles.json
    ├── bindings_oculus_touch.json
    ├── bindings_vive_controller.json
    └── fonts/
        ├── OFL-Sora.txt
        └── OFL-IBMPlexSansJP.txt
```

### Register SteamVR Auto-Launch (Optional)

With SteamVR running, run `setup.bat` (recommended):

```powershell
.\setup.bat
```

You can also register directly from the CLI:

```powershell
.\FeatherOverlay.exe --register-manifest
```

This registers `assets\manifest.vrmanifest` and enables SteamVR auto-launch for `vr_overlay.desktop_overlay`.

---

## Windows Notifications Setup & Troubleshooting

### No Extra Installation Required

FeatherOverlay works as a portable `.exe` out of the box — **no Developer Mode, Sparse/MSIX package registration, or self-signed certificates are needed**.

### Required Windows Settings (If Notifications Do Not Appear)

1. Open Windows **`Settings > Privacy & security > Notifications`** and ensure **`Notification access`** is **ON**.
2. Open **`Settings > System > Notifications`** and ensure notifications are **ON** for the apps you want to see (and Focus / Do Not Disturb is not suppressing banners).
3. **Restart required after enabling**: If Windows notification access was OFF (`Denied`) when FeatherOverlay launched, the Windows notification listener disables itself safely for that session (logging one warning; low-battery alerts continue normally). **Restart FeatherOverlay after turning the Windows setting ON.**

### Configuration (`config.toml`)

```toml
[notifications]
enabled = true            # false to disable Windows notification forwarding
haptics_intensity = 0.40  # Wrist controller haptic pulse [0.0 ..= 1.0] (0.0 = off)
blocked_apps = []         # Case-insensitive substring filter on app name or AUMID (e.g. ["Discord", "Outlook"])
```

Edits hot-reload within **1 second** without restarting.

### Expected Behavior

- **Startup notifications**: Only notifications arriving *after* FeatherOverlay launches are displayed (existing Action Center history is seeded and skipped on startup).
- **Polling latency (~2s)**: Because unpackaged Win32 apps cannot subscribe to Windows' `NotificationChanged` push event (`0x80070490`), FeatherOverlay automatically polls every 2 seconds.
- **Bidirectional dismiss**: Dismissing a card (`×`) or clicking `Clear all` in VR also removes it from Windows Action Center; clearing it in Windows removes it from VR on the next sync.
- **App icons**: Apps without a UWP logo asset automatically fall back to a bell badge icon.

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
| **Right-Click Modifier** | `Y` / `B` (touch) | `B` (touch) | App Menu (hold) |
| **Grab & Move Overlay** | Grip (while hovering) | Grip Grab (while hovering) | Grip (while hovering) |
| **Scroll / Grab Depth** | Thumbstick | Thumbstick | Trackpad Position |

- **Explicit Hand Switching & Entry Guards**: Pointing the opposite hand never steals focus automatically. Pressing the trigger on the opposite hand switches the active hand without misfiring a click (press again to click), while pressing grip switches and grabs immediately. Moving onto an overlay or recovering from tracking loss while holding trigger/grip never triggers unintended clicks or grabs.
- By default (`input.block_vr_input = false`), overlay actions do **not** block VR app input so movement/controls keep reaching VR apps.
- Enabling **VR Input Block** (from the Wrist UI **Settings** screen or `config.toml`) blocks trigger/grip/right-click modifier and grab depth on the active hand only, while hover scroll and the opposite hand still pass through to VR apps.
- All bindings can be customized in SteamVR's Controller Binding UI (with English and Japanese labels).

---

## Known Phase 1 MVP Limitations

- **UIPI (Elevated Windows)**: `vr-overlay` runs as `asInvoker` (without `uiAccess="true"`). Windows User Interface Privilege Isolation blocks `SendInput` to elevated (Administrator) windows such as Task Manager or UAC prompts.
- **HDR Displays**: Capture format is fixed to `BGRA8` (`B8G8R8A8UIntNormalized`); HDR monitors may appear overexposed/clipped in MVP.
- **Legacy DirectInput / Exclusive-Mode Games**: Some fullscreen games that bypass standard Win32 cursor/scancode input may not respond to `SendInput`.
- **Windows Notifications**: Uses ~2-second polling in unpackaged mode, requires restarting FeatherOverlay after enabling Windows `Privacy & security > Notifications`, and falls back to a bell badge icon for apps without a UWP logo.
- **Flat Plane Only**: Curved overlay projection and P2P network streaming are out of scope for Phase 1 MVP.

---

## License

Licensed under the **Apache License, Version 2.0**. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for OpenVR SDK (3-Clause BSD) and third-party crate notices.

This software is provided "AS IS", without warranty of any kind, under the Apache License, Version 2.0. Bug reports and feature requests are welcome via GitHub Issues (AI coding assistance was used during implementation).
