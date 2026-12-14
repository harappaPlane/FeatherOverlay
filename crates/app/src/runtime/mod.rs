pub mod args;

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use domain::{AppState, OverlayId, new_command_buffer};
use platform_win::{
    CapturedTexture, D3dContext, HighResTimer, MonitorSnapshot, WgcCapturer, enumerate_monitors,
};
use vr_openvr::{
    BatteryPoller, DEFAULT_RETRY_INTERVAL, OverlayManager, VrContext, VrEventAction, VrInputAdapter,
};

use crate::command_executor::CommandExecutor;
use crate::config_watcher::ConfigWatcher;
use crate::latency::{LATENCY_RING_CAPACITY, LatencyTracker};

pub use self::args::{
    AppError, CliOptions, current_clock_hms, parse_cli_args, target_frame_interval, wall_clock_hms,
};

const MONITOR_POLL_INTERVAL: Duration = Duration::from_secs(2);
const DEVICE_LOST_BACKOFF: Duration = Duration::from_millis(500);

/// Runs the Phase 1 MVP VR desktop overlay application until SteamVR requests quit.
pub fn run(opts: CliOptions) -> Result<(), AppError> {
    let stop_flag = AtomicBool::new(false);
    let config_watcher = ConfigWatcher::start(&opts.config_path);
    let initial_cfg = **config_watcher.load();

    let vr_ctx = VrContext::init_with_retry(DEFAULT_RETRY_INTERVAL, None, || {
        stop_flag.load(Ordering::Relaxed)
    })?;

    if opts.register_manifest {
        vr_ctx.register_manifest(&opts.manifest_path, false)?;
        eprintln!(
            "[app] registered SteamVR manifest: {}",
            opts.manifest_path.display()
        );
        return Ok(());
    }

    let overlays = OverlayManager::new(&vr_ctx)?;
    let vr_input = VrInputAdapter::new(&vr_ctx, &opts.actions_path)?;
    let mut battery_poller = BatteryPoller::new(initial_cfg.wrist.battery_poll_sec as u32);

    let mut monitors = enumerate_monitors()?;
    let d3d = D3dContext::new()?;
    let mut capturer = WgcCapturer::new(d3d, initial_cfg.performance.capture_fps);
    let mut state = AppState::new(initial_cfg, monitors.layout.clone());

    if let Ok(hmon) = monitors.hmonitor_at(state.current_monitor_idx) {
        capturer.start_monitor(hmon)?;
    }

    let mut executor =
        CommandExecutor::new(capturer.d3d(), &overlays, initial_cfg.keyboard.layout)?;
    let mut cmd_buffer = new_command_buffer();
    let timer = HighResTimer::new()?;
    let mut latency = LatencyTracker::new();

    let start_time = Instant::now();
    let mut last_tick = start_time;
    let mut last_monitor_check = start_time;
    let mut frame_index: u64 = 0;
    let mut last_desktop_tex: Option<CapturedTexture> = None;

    loop {
        let tick_start = Instant::now();
        let now_ms = tick_start.duration_since(start_time).as_millis() as u64;
        let dt_secs = tick_start
            .duration_since(last_tick)
            .as_secs_f32()
            .clamp(0.0001, 0.25);
        last_tick = tick_start;
        frame_index = frame_index.wrapping_add(1);

        let cfg = config_watcher.load();

        if vr_ctx.poll_events() == VrEventAction::Quit {
            executor.release_all_inputs();
            break;
        }

        capturer.recycle_delayed_releases(frame_index);
        capturer.set_capture_fps(cfg.performance.capture_fps);
        battery_poller.set_interval_secs(cfg.wrist.battery_poll_sec as u32);
        battery_poller.poll(&vr_ctx, now_ms);
        let batteries = battery_poller.to_frame_batteries();

        let frame_input = match vr_input.poll_frame_input(
            &vr_ctx,
            now_ms,
            dt_secs,
            state.is_high_priority_active(),
            batteries,
        ) {
            Ok(fi) => fi,
            Err(err) => {
                eprintln!("[input] poll_frame_input failed: {err}");
                continue;
            }
        };

        state.tick(&frame_input, &cfg, &mut cmd_buffer);
        let clock_hms = current_clock_hms();
        executor.execute(
            &cmd_buffer,
            &state,
            &mut capturer,
            &overlays,
            &monitors,
            &config_watcher,
            clock_hms,
        );

        if state.is_desktop_visible()
            && let Some(tex) = capturer.try_acquire_latest_texture()
        {
            // SAFETY: `last_desktop_tex` keeps the `Arc<TripleBufferSlot>` alive until replaced.
            let _ = unsafe { overlays.submit_d3d11_texture(OverlayId::Desktop, tex.raw_ptr()) };
            last_desktop_tex = Some(tex);
        }

        if capturer.is_monitor_closed() || last_monitor_check.elapsed() >= MONITOR_POLL_INTERVAL {
            last_monitor_check = Instant::now();
            refresh_monitors(&mut monitors, &mut state, &mut capturer, &overlays);
        }

        if capturer.is_device_lost() {
            last_desktop_tex = None;
            recover_device(&monitors, &state, &mut capturer, &overlays, &mut executor);
        }

        latency.record(tick_start.elapsed());
        if frame_index.is_multiple_of(LATENCY_RING_CAPACITY as u64)
            && let Some(summary) = latency.summary()
        {
            eprintln!(
                "[perf] tick latency (n={}): P50={:.1}us P95={:.1}us P99={:.1}us max={:.1}us",
                summary.sample_count,
                summary.p50_us,
                summary.p95_us,
                summary.p99_us,
                summary.max_us
            );
        }

        let target_interval = target_frame_interval(state.is_desktop_visible(), &cfg.performance);
        let remaining = target_interval.saturating_sub(tick_start.elapsed());
        let _ = timer.sleep(remaining);
    }

    drop(last_desktop_tex);
    executor.release_all_inputs();
    Ok(())
}

fn refresh_monitors(
    monitors: &mut MonitorSnapshot,
    state: &mut AppState,
    capturer: &mut WgcCapturer,
    overlays: &OverlayManager,
) {
    let closed = capturer.is_monitor_closed();
    let Ok(latest) = enumerate_monitors() else {
        return;
    };
    if !closed && latest.layout_hash == monitors.layout_hash {
        return;
    }

    let prev_hmon = monitors.hmonitor_at(state.current_monitor_idx).ok();
    *monitors = latest;
    state.set_monitor_layout(monitors.layout.clone());

    let next_idx = prev_hmon
        .and_then(|h| monitors.find_by_hmonitor(h))
        .unwrap_or(0);
    state.current_monitor_idx = next_idx;

    if let Ok(hmon) = monitors.hmonitor_at(next_idx) {
        let _ = overlays.clear_texture(OverlayId::Desktop);
        if let Err(err) = capturer.switch_monitor(hmon) {
            eprintln!("[capture] monitor recovery failed: {err}");
        }
    }
}

fn recover_device(
    monitors: &MonitorSnapshot,
    state: &AppState,
    capturer: &mut WgcCapturer,
    overlays: &OverlayManager,
    executor: &mut CommandExecutor,
) {
    eprintln!("[d3d] device lost detected; recovering after 500ms backoff");
    let _ = overlays.clear_texture(OverlayId::Desktop);
    let _ = overlays.clear_texture(OverlayId::Keyboard);
    let _ = overlays.clear_texture(OverlayId::Wrist);
    thread::sleep(DEVICE_LOST_BACKOFF);

    let target = monitors.hmonitor_at(state.current_monitor_idx).ok();
    if let Err(err) = capturer.recover_device(target) {
        eprintln!("[d3d] recover_device failed: {err}");
        return;
    }
    if let Err(err) = executor.rebuild_ui_textures(capturer.d3d(), overlays) {
        eprintln!("[d3d] rebuild_ui_textures failed: {err}");
    }
}
