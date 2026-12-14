use std::mem::size_of;

use arrayvec::ArrayVec;
use domain::{MAX_MONITORS, MonitorLayout, MonitorRect};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, MONITORINFOF_PRIMARY, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::error::{PlatformError, PlatformResult};

/// OS monitor handle paired with its virtual-desktop rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorInfo {
    /// Raw Win32 `HMONITOR` handle stored as `isize`.
    pub hmonitor: isize,
    /// Monitor bounds in virtual-desktop pixel coordinates.
    pub rect: MonitorRect,
}

/// Snapshot of the current multi-monitor topology and its change-detection hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorSnapshot {
    pub layout: MonitorLayout,
    pub monitors: ArrayVec<MonitorInfo, MAX_MONITORS>,
    pub layout_hash: u64,
}

impl MonitorSnapshot {
    /// Returns the `HMONITOR` handle for `index`, or [`PlatformError::InvalidMonitorIndex`].
    pub fn hmonitor_at(&self, index: usize) -> PlatformResult<isize> {
        self.monitors
            .get(index)
            .map(|m| m.hmonitor)
            .ok_or(PlatformError::InvalidMonitorIndex {
                index,
                count: self.monitors.len(),
            })
    }

    /// Finds the index of a previously tracked `HMONITOR`, if still present.
    #[must_use]
    pub fn find_by_hmonitor(&self, hmonitor: isize) -> Option<usize> {
        self.monitors.iter().position(|m| m.hmonitor == hmonitor)
    }
}

/// Computes a deterministic 64-bit FNV-1a hash over the virtual desktop bounds
/// and ordered monitor list for topology change detection.
#[must_use]
pub fn compute_layout_hash(monitors: &[MonitorInfo], virtual_rect: (i32, i32, i32, i32)) -> u64 {
    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;

    let mut hash = FNV_OFFSET;
    let mut mix = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    };

    mix(&virtual_rect.0.to_le_bytes());
    mix(&virtual_rect.1.to_le_bytes());
    mix(&virtual_rect.2.to_le_bytes());
    mix(&virtual_rect.3.to_le_bytes());
    mix(&(monitors.len() as u64).to_le_bytes());

    for m in monitors {
        mix(&(m.hmonitor as i64).to_le_bytes());
        mix(&m.rect.left.to_le_bytes());
        mix(&m.rect.top.to_le_bytes());
        mix(&m.rect.width.to_le_bytes());
        mix(&m.rect.height.to_le_bytes());
        mix(&[u8::from(m.rect.is_primary)]);
    }

    hash
}

/// Builds a [`MonitorSnapshot`] from raw enumerated monitors and virtual-screen
/// metrics `(virtual_x, virtual_y, virtual_width, virtual_height)`.
///
/// Primary monitors are placed first (index `0`) while preserving relative order
/// of secondary monitors. At most [`MAX_MONITORS`] monitors are retained.
#[must_use]
pub fn build_monitor_snapshot(
    raw_monitors: &[MonitorInfo],
    virtual_rect: (i32, i32, i32, i32),
) -> MonitorSnapshot {
    let mut ordered: ArrayVec<MonitorInfo, MAX_MONITORS> = ArrayVec::new();
    for m in raw_monitors.iter().filter(|m| m.rect.is_primary) {
        if ordered.try_push(*m).is_err() {
            break;
        }
    }
    for m in raw_monitors.iter().filter(|m| !m.rect.is_primary) {
        if ordered.try_push(*m).is_err() {
            break;
        }
    }

    let mut rects: ArrayVec<MonitorRect, MAX_MONITORS> = ArrayVec::new();
    for m in &ordered {
        rects.push(m.rect);
    }

    let (vx, vy, vw, vh) = virtual_rect;
    let layout = if vw > 0 && vh > 0 {
        MonitorLayout {
            virtual_x: vx,
            virtual_y: vy,
            virtual_width: vw,
            virtual_height: vh,
            monitors: rects,
        }
    } else {
        MonitorLayout::from_monitors(&rects)
    };

    let effective_virtual = (
        layout.virtual_x,
        layout.virtual_y,
        layout.virtual_width,
        layout.virtual_height,
    );
    let layout_hash = compute_layout_hash(&ordered, effective_virtual);

    MonitorSnapshot {
        layout,
        monitors: ordered,
        layout_hash,
    }
}

/// Enumerates all active OS displays via `EnumDisplayMonitors` and
/// `GetSystemMetrics(SM_*VIRTUALSCREEN)`.
pub fn enumerate_monitors() -> PlatformResult<MonitorSnapshot> {
    let mut collected: Vec<MonitorInfo> = Vec::with_capacity(MAX_MONITORS);

    // SAFETY: `enum_monitor_proc` receives a valid pointer to `collected` for the
    // synchronous duration of `EnumDisplayMonitors`.
    let ok = unsafe {
        EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_monitor_proc),
            LPARAM((&mut collected as *mut Vec<MonitorInfo>) as isize),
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
    let list = unsafe { &mut *(lparam.0 as *mut Vec<MonitorInfo>) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };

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
