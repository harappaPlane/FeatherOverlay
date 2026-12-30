use std::thread;

use platform_win::{PlatformError, init_com_mta};
use windows::Win32::System::WinRT::{RO_INIT_SINGLETHREADED, RoInitialize, RoUninitialize};

const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

/// All COM tests run on dedicated threads so the test harness thread's
/// apartment state is never touched.
#[test]
fn init_nested_and_drop_leaves_thread_uninitialized() {
    thread::spawn(|| {
        let outer = init_com_mta().expect("first RoInitialize(MTA) -> S_OK");
        // Same-thread nested init takes the S_FALSE path and must still yield a guard.
        let inner = init_com_mta().expect("nested RoInitialize(MTA) -> S_FALSE is Ok");
        drop(inner);

        // Outer guard still holds the MTA: switching to STA must fail.
        let sta = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) };
        assert_eq!(sta.expect_err("STA over MTA").code().0, RPC_E_CHANGED_MODE);

        drop(outer);

        // Both guards released -> refcount balanced -> apartment fully torn down,
        // so the thread may now pick a different apartment model.
        unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }
            .expect("apartment must be uninitialized after all guards dropped");
        unsafe { RoUninitialize() };
    })
    .join()
    .expect("COM worker thread panicked");
}

#[test]
fn init_fails_with_win32_error_when_thread_is_sta_and_does_not_unbalance() {
    thread::spawn(|| {
        unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.expect("STA init");

        let err = init_com_mta().expect_err("MTA over STA must fail");
        match err {
            PlatformError::Win32Error { op, code, .. } => {
                assert_eq!(op, "RoInitialize");
                assert_eq!(code, RPC_E_CHANGED_MODE);
            }
            other => panic!("unexpected error variant: {other:?}"),
        }

        // The failed call must not have consumed an STA reference: one balanced
        // RoUninitialize fully tears it down, so MTA init then succeeds.
        unsafe { RoUninitialize() };
        let guard = init_com_mta().expect("MTA init after STA teardown");
        drop(guard);
    })
    .join()
    .expect("COM worker thread panicked");
}

#[test]
fn many_sequential_guards_are_balanced() {
    thread::spawn(|| {
        for _ in 0..50 {
            let a = init_com_mta().unwrap();
            let b = init_com_mta().unwrap();
            drop(b);
            drop(a);
        }
        unsafe { RoInitialize(RO_INIT_SINGLETHREADED) }.expect("balanced after loop");
        unsafe { RoUninitialize() };
    })
    .join()
    .expect("COM worker thread panicked");
}
