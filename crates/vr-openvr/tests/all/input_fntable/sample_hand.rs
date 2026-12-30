use crate::mock::{
    HANDLE_GRAB, HANDLE_GRAB_DEPTH, HANDLE_POSE, HANDLE_RIGHT_CLICK, HANDLE_SCROLL, HANDLE_TOGGLE,
    HANDLE_TRIGGER, TEST_SOURCE, analog_calls, call_counts, full_table, handles, reset_mock,
    set_analog, set_digital, set_pose_active,
};
use domain::Hand;
use glam::{Affine3A, Vec2, Vec3};
use vr_openvr::{PollInputScope, sample_hand_from_table};

#[test]
fn sample_hand_actions_sampled_truth_table_across_ticks() {
    let table = full_table();
    let h = handles();
    let scope = PollInputScope::default();
    let raw = Some(Affine3A::from_translation(Vec3::new(0.25, 1.5, -0.5)));
    let cases = [
        (true, 1u8, 0u8, true, (3, 3, 9)),
        (true, 0, 1, true, (3, 3, 6)),
        (true, 0, 0, false, (3, 3, 6)),
        (false, 1, 1, false, (3, 0, 0)),
    ];
    for (valid, trig_active, grab_active, expected, expected_calls) in cases {
        reset_mock();
        set_pose_active(HANDLE_POSE, u8::from(valid));
        set_analog(HANDLE_TRIGGER, trig_active, 0.4, 0.0);
        set_digital(HANDLE_RIGHT_CLICK, 1, 1);
        set_digital(HANDLE_GRAB, grab_active, 1);
        set_digital(HANDLE_TOGGLE, 1, 1);
        for tick in 0..3 {
            let sample = sample_hand_from_table(&table, h, TEST_SOURCE, Hand::Left, scope, raw);
            assert_eq!(sample.actions_sampled, expected, "tick={tick}");
            assert_eq!(sample.valid, valid, "tick={tick}");
            assert_eq!(
                sample.right_click_mod,
                valid && trig_active != 0,
                "tick={tick}"
            );
            assert_eq!(
                sample.grab_pressed,
                valid && grab_active != 0,
                "tick={tick}"
            );
            assert_eq!(sample.toggle_overlay, valid, "tick={tick}");
            assert_eq!(sample.raw_pose, raw, "tick={tick}");
        }
        assert_eq!(call_counts(), expected_calls);
    }
}

#[test]
fn sample_hand_clamps_trigger_and_routes_digital_and_raw_pose() {
    let table = full_table();
    let h = handles();
    let scope = PollInputScope::default();
    let raw = Some(Affine3A::IDENTITY);

    reset_mock();
    set_analog(HANDLE_TRIGGER, 1, 1.5, 0.0);
    set_digital(HANDLE_RIGHT_CLICK, 1, 1);
    set_digital(HANDLE_GRAB, 1, 1);
    set_digital(HANDLE_TOGGLE, 1, 1);
    let sample = sample_hand_from_table(&table, h, TEST_SOURCE, Hand::Right, scope, raw);
    assert_eq!(sample.trigger_value, 1.0);
    assert!(sample.right_click_mod);
    assert!(sample.grab_pressed);
    assert!(sample.toggle_overlay);
    assert_eq!(sample.raw_pose, raw);

    reset_mock();
    set_analog(HANDLE_TRIGGER, 1, -0.3, 0.0);
    set_digital(HANDLE_RIGHT_CLICK, 0, 1);
    set_digital(HANDLE_GRAB, 0, 1);
    set_digital(HANDLE_TOGGLE, 0, 1);
    let sample = sample_hand_from_table(&table, h, TEST_SOURCE, Hand::Right, scope, None);
    assert_eq!(sample.trigger_value, 0.0);
    assert!(!sample.right_click_mod);
    assert!(!sample.grab_pressed);
    assert!(!sample.toggle_overlay);
    assert_eq!(sample.raw_pose, None);
    assert_eq!(call_counts(), (1, 1, 2));
}

#[test]
fn sample_hand_routes_stick_only_for_scoped_hand() {
    let table = full_table();
    let h = handles();
    let (hand, opposite) = (Hand::Left, Hand::Right);

    reset_mock();
    set_analog(HANDLE_SCROLL, 1, 0.25, -0.5);
    set_analog(HANDLE_GRAB_DEPTH, 1, 0.75, 0.125);

    let both = PollInputScope {
        grab_depth_hand: Some(hand),
        scroll_hand: Some(hand),
        ..PollInputScope::default()
    };
    let stick = sample_hand_from_table(&table, h, TEST_SOURCE, hand, both, None).stick;
    assert_eq!(stick, Vec2::new(0.75, 0.125));

    let scroll = PollInputScope {
        scroll_hand: Some(hand),
        ..PollInputScope::default()
    };
    let stick = sample_hand_from_table(&table, h, TEST_SOURCE, hand, scroll, None).stick;
    assert_eq!(stick, Vec2::new(0.25, -0.5));

    let opposite_scope = PollInputScope {
        grab_depth_hand: Some(opposite),
        scroll_hand: Some(opposite),
        ..PollInputScope::default()
    };
    let stick = sample_hand_from_table(&table, h, TEST_SOURCE, hand, opposite_scope, None).stick;
    assert_eq!(stick, Vec2::ZERO);
    let default_scope = PollInputScope::default();
    let stick = sample_hand_from_table(&table, h, TEST_SOURCE, hand, default_scope, None).stick;
    assert_eq!(stick, Vec2::ZERO);

    let calls = analog_calls();
    let count = |handle| calls.iter().filter(|c| c.0 == handle).count();
    let counts = (
        count(HANDLE_TRIGGER),
        count(HANDLE_GRAB_DEPTH),
        count(HANDLE_SCROLL),
    );
    assert_eq!(counts, (4, 1, 1));
}
