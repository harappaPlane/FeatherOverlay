use std::time::Duration;

use platform_win::timer::create_timer_with_fallback;
use platform_win::{D3dContext, HighResTimer};

#[test]
fn d3d_context_new_succeeds_and_reports_healthy_device() {
    let ctx = D3dContext::new().expect("D3dContext::new() should succeed on a D3D11 adapter");
    assert!(
        ctx.check_device_status().is_ok(),
        "freshly created D3D11 device must be healthy"
    );
    assert!(
        !ctx.is_device_lost(),
        "freshly created D3D11 device must not be lost"
    );
}

#[test]
fn create_timer_with_fallback_uses_high_res_flag_on_first_success() {
    let mut calls: Vec<u32> = Vec::new();
    let result: Result<u32, &'static str> = create_timer_with_fallback(|flag| {
        calls.push(flag);
        Ok(7)
    });
    assert_eq!(result, Ok(7));
    assert_eq!(
        calls.len(),
        1,
        "must not fall back when first call succeeds"
    );
    assert_ne!(calls[0], 0, "first attempt must use non-zero high-res flag");
}

#[test]
fn create_timer_with_fallback_retries_with_zero_flag_on_high_res_failure() {
    let mut calls: Vec<u32> = Vec::new();
    let result: Result<u32, &'static str> = create_timer_with_fallback(|flag| {
        calls.push(flag);
        if flag != 0 {
            Err("high-res unsupported")
        } else {
            Ok(9)
        }
    });
    assert_eq!(result, Ok(9));
    assert_eq!(calls.len(), 2, "must retry once with fallback flag");
    assert_ne!(calls[0], 0, "first attempt must use non-zero high-res flag");
    assert_eq!(calls[1], 0, "fallback attempt must pass flag 0");
}

#[test]
fn create_timer_with_fallback_returns_fallback_error_when_both_fail() {
    let mut calls: Vec<u32> = Vec::new();
    let result: Result<u32, &'static str> = create_timer_with_fallback(|flag| {
        calls.push(flag);
        if flag != 0 {
            Err("high-res unsupported")
        } else {
            Err("fallback failed")
        }
    });
    assert_eq!(result, Err("fallback failed"));
    assert_eq!(calls.len(), 2, "must try both high-res and fallback flags");
    assert_ne!(calls[0], 0, "first attempt must use non-zero high-res flag");
    assert_eq!(calls[1], 0, "fallback attempt must pass flag 0");
}

#[test]
fn high_res_timer_new_and_repeated_sleeps_succeed_on_windows() {
    let timer = HighResTimer::new().expect("HighResTimer::new() should succeed on Windows");
    assert!(timer.sleep(Duration::ZERO).is_ok());
    for _ in 0..3 {
        timer
            .sleep(Duration::from_millis(1))
            .expect("1ms high-res sleep should succeed");
    }
}
