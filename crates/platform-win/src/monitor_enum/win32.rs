use std::mem::size_of;

use arrayvec::ArrayVec;
use domain::MonitorRect;
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, MONITORINFOF_PRIMARY, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use super::{MonitorInfo, MonitorSnapshot, build_monitor_snapshot};
use crate::error::{PlatformError, PlatformResult};

const MAX_ENUMERATED_MONITORS: usize = 16;

/// Enumerates all active OS displays via `EnumDisplayMonitors` and
/// `GetSystemMetrics(SM_*VIRTUALSCREEN)`.
pub fn enumerate_monitors() -> PlatformResult<MonitorSnapshot> {
    let mut collected: ArrayVec<MonitorInfo, MAX_ENUMERATED_MONITORS> = ArrayVec::new();

    // SAFETY: `enum_monitor_proc` receives a valid pointer to `collected` for the
    // synchronous duration of `EnumDisplayMonitors`.
    let ok = unsafe {
        EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitor_proc),
            LPARAM(
                (&mut collected as *mut ArrayVec<MonitorInfo, MAX_ENUMERATED_MONITORS>) as isize,
            ),
        )
    };

    if !ok.as_bool() {
        return Err(PlatformError::win32(
            "EnumDisplayMonitors",
            windows::core::Error::from_win32(),
        ));
    }

    // SAFETY: `GetSystemMetrics` is a pure query on OS display metrics.
    let virtual_rect = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };

    Ok(build_monitor_snapshot(&collected, virtual_rect))
}

unsafe extern "system" fn enum_monitor_proc(
    hmonitor: HMONITOR,
    _hdc: HDC,
    _clip_rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = unsafe { &mut *(lparam.0 as *mut ArrayVec<MonitorInfo, MAX_ENUMERATED_MONITORS>) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };

    if list.len() >= MAX_ENUMERATED_MONITORS {
        return BOOL(1);
    }

    if unsafe { GetMonitorInfoW(hmonitor, &mut info).as_bool() } {
        let r = info.rcMonitor;
        let width = r.right.saturating_sub(r.left);
        let height = r.bottom.saturating_sub(r.top);
        if width > 0 && height > 0 {
            list.push(MonitorInfo {
                hmonitor: hmonitor.0 as isize,
                rect: MonitorRect {
                    left: r.left,
                    top: r.top,
                    width,
                    height,
                    is_primary: (info.dwFlags & MONITORINFOF_PRIMARY) != 0,
                },
            });
        }
    }

    BOOL(1)
}
