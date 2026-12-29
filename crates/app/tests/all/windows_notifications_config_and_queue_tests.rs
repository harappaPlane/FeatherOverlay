use app::{
    ExecCmdBucket, PendingOsRemovalQueue, PendingToastQueue, atomic_write_config_with_blocked,
    classify_exec_cmd, load_config_with_blocked, tick_with_polled_input_and_removals,
};
use domain::{
    AppCommand, AppConfig, AppState, FrameInput, MAX_WRIST_TOASTS, MediaTickState, MonitorLayout,
    WallClockKey, WristToast, new_command_buffer,
};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_config_path(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("vr_overlay_notif_{label}_{nanos}"));
    let _ = std::fs::create_dir_all(&dir);
    dir.join("config.toml")
}

#[test]
fn load_and_atomic_write_config_preserve_notifications_and_blocked_apps() {
    let path = temp_config_path("roundtrip");
    let mut cfg = AppConfig::default();
    cfg.notifications.enabled = false;
    cfg.notifications.haptics_intensity = 0.72;
    let blocked = vec!["Discord".to_owned(), "Microsoft.Outlook".to_owned()];

    let mtime =
        atomic_write_config_with_blocked(&path, &cfg, &blocked).expect("atomic write must succeed");
    assert!(mtime.is_some());

    let (loaded, loaded_blocked) =
        load_config_with_blocked(&path).expect("load_config_with_blocked must succeed");
    assert!(!loaded.notifications.enabled);
    assert!((loaded.notifications.haptics_intensity - 0.72).abs() < 1e-5);
    assert_eq!(loaded_blocked, blocked);

    // Simulating a subsequent SaveConfigAsync write preserves blocked_apps.
    loaded.validate().expect("loaded config must remain valid");
    let mut updated = loaded;
    updated.ui.reduce_transparency = !updated.ui.reduce_transparency;
    atomic_write_config_with_blocked(&path, &updated, &loaded_blocked)
        .expect("second atomic write must succeed");
    let (reloaded, reloaded_blocked) =
        load_config_with_blocked(&path).expect("reload must succeed");
    assert_eq!(
        reloaded.ui.reduce_transparency,
        updated.ui.reduce_transparency
    );
    assert_eq!(reloaded_blocked, blocked);

    let _ = std::fs::remove_file(&path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::remove_dir(parent);
    }
}

#[test]
fn load_config_with_blocked_rejects_invalid_haptics_intensity() {
    let path = temp_config_path("invalid");
    std::fs::write(
        &path,
        "[notifications]\nenabled = true\nhaptics_intensity = 1.5\nblocked_apps = [\"Slack\"]\n",
    )
    .expect("write invalid config");

    assert!(load_config_with_blocked(&path).is_err());

    let _ = std::fs::remove_file(&path);
    if let Some(parent) = path.parent() {
        let _ = std::fs::remove_dir(parent);
    }
}

#[test]
fn pending_os_removal_queue_fifo_and_overflow_behavior() {
    let mut q = PendingOsRemovalQueue::new();
    assert!(q.is_empty());
    assert_eq!(q.len(), 0);
    assert_eq!(q.pop_front(), None);

    q.push(10);
    q.push(20);
    assert_eq!(q.len(), 2);
    assert!(!q.is_empty());
    assert_eq!(q.pop_front(), Some(10));
    assert_eq!(q.pop_front(), Some(20));
    assert!(q.is_empty());

    for id in 0..(MAX_WRIST_TOASTS as u32 + 2) {
        q.push(id);
    }
    assert_eq!(q.len(), MAX_WRIST_TOASTS);
    assert_eq!(q.pop_front(), Some(2));
}

#[test]
fn tick_with_polled_input_and_removals_preserves_queues_on_error_and_removes_toast() {
    let cfg = AppConfig::default();
    let mut state = AppState::new(cfg, MonitorLayout::default());
    let mut cmds = new_command_buffer();
    let mut toasts = PendingToastQueue::new();
    let mut removals = PendingOsRemovalQueue::new();
    let clock = WallClockKey::new(12, 29, 2, 12, 0);

    toasts.push(WristToast::windows(77));
    let err: Result<FrameInput, &'static str> = Err("transient vr error");
    assert!(
        tick_with_polled_input_and_removals(
            &mut state,
            &cfg,
            err,
            MediaTickState::default(),
            &mut toasts,
            &mut removals,
            || clock,
            &mut cmds,
        )
        .is_err()
    );
    assert_eq!(toasts.len(), 1);
    assert!(state.wrist.toast_list.is_empty());

    // First Ok tick delivers toast 77.
    let ok1: Result<FrameInput, &'static str> = Ok(FrameInput {
        now_ms: 1_000,
        dt_secs: 1.0 / 90.0,
        ..Default::default()
    });
    assert!(
        tick_with_polled_input_and_removals(
            &mut state,
            &cfg,
            ok1,
            MediaTickState::default(),
            &mut toasts,
            &mut removals,
            || clock,
            &mut cmds,
        )
        .is_ok()
    );
    assert_eq!(state.wrist.toast_list.len(), 1);

    // Enqueue removal; transient error preserves it; next Ok tick removes toast 77.
    removals.push(77);
    let err2: Result<FrameInput, &'static str> = Err("transient vr error");
    assert!(
        tick_with_polled_input_and_removals(
            &mut state,
            &cfg,
            err2,
            MediaTickState::default(),
            &mut toasts,
            &mut removals,
            || clock,
            &mut cmds,
        )
        .is_err()
    );
    assert_eq!(removals.len(), 1);

    let ok2: Result<FrameInput, &'static str> = Ok(FrameInput {
        now_ms: 1_020,
        dt_secs: 1.0 / 90.0,
        ..Default::default()
    });
    assert!(
        tick_with_polled_input_and_removals(
            &mut state,
            &cfg,
            ok2,
            MediaTickState::default(),
            &mut toasts,
            &mut removals,
            || clock,
            &mut cmds,
        )
        .is_ok()
    );
    assert!(removals.is_empty());
    assert!(state.wrist.toast_list.is_empty());
}

#[test]
fn classify_exec_cmd_maps_dismiss_os_notification_to_other() {
    assert_eq!(
        classify_exec_cmd(&AppCommand::DismissOsNotification { os_id: 42 }),
        ExecCmdBucket::Other
    );
}
