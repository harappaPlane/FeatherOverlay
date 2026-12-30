use crate::mock::{
    HANDLE_POSE, SIZE_ANALOG, SIZE_DIGITAL, SIZE_POSE, TEST_SOURCE, analog_calls, digital_calls,
    empty_table, full_table, pose_calls, reset_mock, set_analog, set_digital, set_err,
    set_pose_active,
};
use glam::{Affine3A, Vec3};
use vr_openvr::openvr_capi::{TRACKING_UNIVERSE_STANDING, VR_INPUT_ERROR_NONE};
use vr_openvr::{read_analog, read_analog_state, read_digital, read_digital_state, read_pose};

#[test]
fn read_digital_pointer_none_and_active_state_error_matrix() {
    let missing = empty_table();
    assert_eq!(
        read_digital_state(&missing, HANDLE_POSE, TEST_SOURCE),
        (false, false)
    );
    assert!(!read_digital(&missing, HANDLE_POSE, TEST_SOURCE));

    reset_mock();
    let table = full_table();
    let cases = [
        (VR_INPUT_ERROR_NONE, 1u8, 1u8, (true, true)),
        (VR_INPUT_ERROR_NONE, 1, 0, (true, false)),
        (VR_INPUT_ERROR_NONE, 0, 1, (false, false)),
        (5, 1, 1, (false, false)),
    ];
    for (err, active, state, expected) in cases {
        set_err(err);
        set_digital(HANDLE_POSE, active, state);
        assert_eq!(
            read_digital_state(&table, HANDLE_POSE, TEST_SOURCE),
            expected
        );
        assert_eq!(read_digital(&table, HANDLE_POSE, TEST_SOURCE), expected.1);
    }
    let calls = digital_calls();
    assert_eq!(calls.len(), cases.len() * 2);
    assert!(
        calls
            .iter()
            .all(|c| *c == (HANDLE_POSE, SIZE_DIGITAL, TEST_SOURCE))
    );
}

#[test]
fn read_analog_pointer_none_and_active_state_error_boundaries() {
    let missing = empty_table();
    let (active, data) = read_analog_state(&missing, HANDLE_POSE, TEST_SOURCE);
    assert!(!active);
    assert_eq!((data.x, data.y), (0.0, 0.0));
    let data = read_analog(&missing, HANDLE_POSE, TEST_SOURCE);
    assert_eq!((data.x, data.y), (0.0, 0.0));

    reset_mock();
    let table = full_table();
    set_analog(HANDLE_POSE, 1, 0.75, -0.25);
    let (active, data) = read_analog_state(&table, HANDLE_POSE, TEST_SOURCE);
    assert!(active);
    assert_eq!((data.x, data.y), (0.75, -0.25));
    let data = read_analog(&table, HANDLE_POSE, TEST_SOURCE);
    assert_eq!((data.x, data.y), (0.75, -0.25));

    set_analog(HANDLE_POSE, 0, 0.9, 0.4);
    let (active, data) = read_analog_state(&table, HANDLE_POSE, TEST_SOURCE);
    assert!(!active);
    assert_eq!((data.x, data.y), (0.0, 0.0));

    set_err(7);
    set_analog(HANDLE_POSE, 1, 0.9, 0.4);
    let (active, data) = read_analog_state(&table, HANDLE_POSE, TEST_SOURCE);
    assert!(!active);
    assert_eq!((data.x, data.y), (0.0, 0.0));
    assert_eq!(read_analog(&table, HANDLE_POSE, TEST_SOURCE).x, 0.0);

    let calls = analog_calls();
    assert_eq!(calls.len(), 5);
    assert!(
        calls
            .iter()
            .all(|c| *c == (HANDLE_POSE, SIZE_ANALOG, TEST_SOURCE))
    );
}

#[test]
fn read_pose_pointer_none_and_active_error_boundaries() {
    let missing = empty_table();
    assert!(read_pose(&missing, HANDLE_POSE, TEST_SOURCE).is_none());

    reset_mock();
    let table = full_table();
    let expected = Affine3A::from_translation(Vec3::new(1.0, 2.0, -3.0));
    assert_eq!(read_pose(&table, HANDLE_POSE, TEST_SOURCE), Some(expected));

    set_pose_active(HANDLE_POSE, 0);
    assert!(read_pose(&table, HANDLE_POSE, TEST_SOURCE).is_none());

    set_pose_active(HANDLE_POSE, 1);
    set_err(9);
    assert!(read_pose(&table, HANDLE_POSE, TEST_SOURCE).is_none());

    let calls = pose_calls();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|(a, origin, pred, size, src)| {
        *a == HANDLE_POSE
            && *origin == TRACKING_UNIVERSE_STANDING
            && *pred == 0.0
            && *size == SIZE_POSE
            && *src == TEST_SOURCE
    }));
}
