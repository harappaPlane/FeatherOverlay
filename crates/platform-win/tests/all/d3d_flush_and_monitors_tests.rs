use platform_win::{D3dContext, enumerate_monitors};

#[test]
fn d3d_context_flush_succeeds_without_panicking() {
    let d3d = match D3dContext::new() {
        Ok(ctx) => ctx,
        Err(err) => {
            eprintln!("skipping D3D11 flush smoke test (no D3D11 device available): {err}");
            return;
        }
    };

    assert!(
        !d3d.is_device_lost(),
        "fresh D3D11 device must be healthy before flush"
    );
    // Repeated flushes model consecutive UI texture uploads in the main loop.
    for tick in 0..3 {
        d3d.flush();
        assert!(
            !d3d.is_device_lost(),
            "tick {tick}: flush must not lose the D3D11 device"
        );
    }
    assert!(
        d3d.check_device_status().is_ok(),
        "D3D11 device must remain healthy after flush"
    );
}

#[test]
fn enumerate_monitors_returns_valid_snapshot() {
    let snap = enumerate_monitors().expect("EnumDisplayMonitors should succeed on Windows");
    assert_eq!(
        snap.monitors.len(),
        snap.layout.monitors.len(),
        "monitor handle list and layout must stay in sync"
    );
    for (idx, monitor) in snap.layout.monitors.iter().enumerate() {
        assert!(
            monitor.width > 0 && monitor.height > 0,
            "monitor {idx} must have positive dimensions, got {}x{}",
            monitor.width,
            monitor.height
        );
    }

    // Repeated 2-second polling must be stable without disturbing topology.
    let again = enumerate_monitors().expect("repeated enumerate_monitors should succeed");
    assert_eq!(again.monitors.len(), snap.monitors.len());
    assert_eq!(again.layout_hash, snap.layout_hash);
    for (a, b) in again.layout.monitors.iter().zip(&snap.layout.monitors) {
        assert_eq!(
            (a.left, a.top, a.width, a.height),
            (b.left, b.top, b.width, b.height)
        );
    }
}
