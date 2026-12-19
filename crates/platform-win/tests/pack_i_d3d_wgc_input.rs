use std::time::Duration;

use platform_win::{
    D3dContext, MAX_INPUT_BATCH, PlatformError, WgcCapturer, WinInputSender,
    duration_to_due_time_100ns,
};

#[test]
fn d3d_bgra8_texture_update_validation_and_health() {
    let d3d = match D3dContext::new() {
        Ok(ctx) => ctx,
        Err(err) => {
            eprintln!("skipping D3D11 texture test (no device available): {err}");
            return;
        }
    };
    assert!(!d3d.is_device_lost());
    let tex = d3d
        .create_bgra8_texture(64, 64, None)
        .expect("64x64 BGRA8 texture creation must succeed");

    let full = vec![0x80u8; 64 * 64 * 4];
    d3d.update_texture_region(&tex, 0, 0, 64, 64, 64 * 4, &full)
        .expect("full-texture update must succeed");
    let sub = vec![0x40u8; 16 * 12 * 4];
    d3d.update_texture_region(&tex, 8, 8, 16, 12, 16 * 4, &sub)
        .expect("in-bounds sub-rect update must succeed");

    let oob_data = vec![0u8; 9 * 4 * 4];
    let oob = d3d.update_texture_region(&tex, 56, 0, 9, 4, 9 * 4, &oob_data);
    assert!(
        matches!(oob, Err(PlatformError::InvalidArgument(_))),
        "x + w > texture width must return Err, got {oob:?}"
    );
    let zero_width = d3d.update_texture_region(&tex, 0, 0, 0, 4, 0, &[]);
    assert!(
        matches!(zero_width, Err(PlatformError::InvalidArgument(_))),
        "zero-width rect must return Err, got {zero_width:?}"
    );
    let zero_height = d3d.update_texture_region(&tex, 0, 0, 4, 0, 16, &[]);
    assert!(
        matches!(zero_height, Err(PlatformError::InvalidArgument(_))),
        "zero-height rect must return Err, got {zero_height:?}"
    );
    let short = vec![0u8; 8 * 8 * 4 - 1];
    let short_res = d3d.update_texture_region(&tex, 0, 0, 8, 8, 8 * 4, &short);
    assert!(
        matches!(short_res, Err(PlatformError::InvalidArgument(_))),
        "short pixel slice must return Err, got {short_res:?}"
    );
    assert!(!d3d.is_device_lost());
}

#[test]
fn wgc_start_monitor_zero_fails_without_leaving_active_monitor() {
    let d3d = match D3dContext::new() {
        Ok(ctx) => ctx,
        Err(err) => {
            eprintln!("skipping WGC null-monitor test (no D3D11 device): {err}");
            return;
        }
    };
    let mut capturer = WgcCapturer::new(d3d, 30);
    assert_eq!(capturer.current_hmonitor(), None);
    let result = capturer.start_monitor(0);
    assert!(
        matches!(result, Err(PlatformError::InvalidArgument(_))),
        "start_monitor(0) must return InvalidArgument, got {result:?}"
    );
    assert_eq!(capturer.current_hmonitor(), None);
}

#[test]
fn input_batch_boundary_and_timer_duration_saturation() {
    let mut sender = WinInputSender::new();
    for i in 0..MAX_INPUT_BATCH {
        sender
            .queue_mouse_move(i as i32, i as i32)
            .expect("queueing below MAX_INPUT_BATCH must not flush");
    }
    assert_eq!(sender.pending_batch().len(), MAX_INPUT_BATCH);
    assert_eq!(
        sender
            .flush_batch_with(|inputs| Ok(u32::try_from(inputs.len()).unwrap()))
            .unwrap(),
        MAX_INPUT_BATCH as u32
    );
    assert!(sender.pending_batch().is_empty());
    assert!(!sender.tracker().has_stuck_inputs());

    let _ = sender.release_all_stuck_inputs_with(|_| Ok(0));
    assert_eq!(duration_to_due_time_100ns(Duration::MAX), -i64::MAX);
}
