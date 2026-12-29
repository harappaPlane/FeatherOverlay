use platform_win::{
    NOTIFICATION_ICON_SIZE, NotificationEvent, NotificationPayload, NotificationPayloadMap,
    NotificationService, NotificationTracker, is_app_blocked, split_toast_texts,
};
use std::collections::HashSet;
use std::sync::Arc;

#[test]
fn notification_icon_size_and_payload_map_contract() {
    assert_eq!(NOTIFICATION_ICON_SIZE, 48);
    let payload = Arc::new(NotificationPayload {
        os_id: 42,
        app_name: "Slack".to_owned(),
        title: "Hello".to_owned(),
        body: "World".to_owned(),
        icon_rgba_pm: None,
    });
    let mut map = NotificationPayloadMap::new();
    map.insert(payload.os_id, Arc::clone(&payload));
    assert_eq!(map.get(&42).map(|p| p.title.as_str()), Some("Hello"));
    assert_eq!(NotificationEvent::Added(42), NotificationEvent::Added(42));
    assert_ne!(NotificationEvent::Added(42), NotificationEvent::Removed(42));
}

#[test]
fn is_app_blocked_matches_case_insensitive_substrings_on_name_and_aumid() {
    let blocked = vec!["discord".to_owned(), "Microsoft.Outlook".to_owned()];

    assert!(!is_app_blocked("Slack", "com.tinyspeck.slackdesktop", &[]));
    assert!(is_app_blocked("Discord", "com.squirrel.Discord", &blocked));
    assert!(is_app_blocked(
        "Chat",
        "COM.SQUIRREL.DISCORD.DISCORD",
        &blocked
    ));
    assert!(is_app_blocked(
        "Mail",
        "microsoft.outlookforwindows_8wekyb3d8bbwe",
        &blocked
    ));
    assert!(!is_app_blocked(
        "Slack",
        "com.tinyspeck.slackdesktop",
        &blocked
    ));
    assert!(!is_app_blocked("Teams", "MSTeams_8wekyb3d8bbwe", &blocked));

    // Whitespace-only or empty block entries must not block every app.
    let blank = vec!["".to_owned(), "   ".to_owned()];
    assert!(!is_app_blocked(
        "Slack",
        "com.tinyspeck.slackdesktop",
        &blank
    ));
}

#[test]
fn split_toast_texts_handles_zero_one_two_and_many_elements() {
    assert_eq!(split_toast_texts(&[]), (String::new(), String::new()));

    let one = vec!["Single line".to_owned()];
    assert_eq!(
        split_toast_texts(&one),
        ("Single line".to_owned(), String::new())
    );

    let two = vec!["Title".to_owned(), "Body line".to_owned()];
    assert_eq!(
        split_toast_texts(&two),
        ("Title".to_owned(), "Body line".to_owned())
    );

    let three = vec!["Title".to_owned(), "Line 1".to_owned(), "Line 2".to_owned()];
    let (title, body) = split_toast_texts(&three);
    assert_eq!(title, "Title");
    assert!(body.contains("Line 1"), "body={body:?}");
    assert!(body.contains("Line 2"), "body={body:?}");
}

#[test]
fn notification_service_lifecycle_handles_filter_drain_dismiss_and_drop() {
    let service = NotificationService::new();
    let blocked: Arc<[String]> = Arc::from(vec!["discord".to_owned()]);
    service.set_filter(true, Arc::clone(&blocked));
    service.set_filter(false, Arc::from([]));

    let mut empty_buf: [Option<NotificationEvent>; 0] = [];
    assert_eq!(service.drain_events(&mut empty_buf), 0);

    let mut buf = [None; 8];
    assert_eq!(service.drain_events(&mut buf), 0);
    assert!(service.payload_snapshot().is_empty());

    // Dismissing a non-existent sentinel ID must not panic, hang, or touch real toasts.
    service.dismiss(u32::MAX);
    assert_eq!(service.drain_events(&mut buf), 0);
}

#[test]
fn tracker_emits_removed_only_for_unsuppressed_surfaced_notifications() {
    let mut tracker = NotificationTracker::seeded_ids([1, 2]);
    assert!(tracker.is_known(1));
    assert!(!tracker.is_surfaced(1));

    // New blocked/disabled notification (10): known, never surfaced.
    assert!(tracker.should_process_added(10));
    assert!(!tracker.is_surfaced(10));

    // New surfaced notification (20): known and surfaced.
    assert!(tracker.should_process_added(20));
    tracker.mark_surfaced(20);
    assert!(tracker.is_surfaced(20));

    // Clearing all from OS emits Removed ONLY for 20 (not seeded 1/2 or unsurfaced 10).
    let present = HashSet::new();
    let (mut removed_known, removed_surfaced) = tracker.reconcile_removals(&present);
    removed_known.sort_unstable();
    assert_eq!(removed_known, vec![1, 2, 10, 20]);
    assert_eq!(removed_surfaced, vec![20]);
    assert!(!tracker.is_known(20));
    assert!(!tracker.is_surfaced(20));
}

#[test]
fn tracker_dismissed_id_blocks_zombie_readd_and_suppresses_echo_removed() {
    let mut tracker = NotificationTracker::seeded_ids([]);
    assert!(tracker.should_process_added(42));
    tracker.mark_surfaced(42);

    tracker.mark_dismissed(42);
    assert!(tracker.is_known(42));
    assert!(!tracker.is_surfaced(42));
    // While still present in OS list, it must NOT be treated as newly added.
    assert!(!tracker.should_process_added(42));

    // Once OS removes it, no echo Removed event is emitted and known_ids is cleared.
    let (removed_known, removed_surfaced) = tracker.reconcile_removals(&HashSet::new());
    assert_eq!(removed_known, vec![42]);
    assert!(removed_surfaced.is_empty());
    assert!(!tracker.is_known(42));
}
