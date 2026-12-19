use app::{DESKTOP_BAR_TEX_HEIGHT, DESKTOP_BAR_TEX_WIDTH, DesktopBarRenderer, DesktopBarSnapshot};
use domain::{AppConfig, AppState, DesktopBarAction, MonitorLayout, MonitorRect, picker_row_rect};

pub const W: usize = DESKTOP_BAR_TEX_WIDTH as usize;
pub const H: usize = DESKTOP_BAR_TEX_HEIGHT as usize;
pub const TEX_BYTES: usize = W * H * 4;

pub fn state_with_monitors(count: usize) -> AppState {
    let monitors: Vec<MonitorRect> = (0..count)
        .map(|i| MonitorRect {
            left: i as i32 * 1920,
            top: 0,
            width: 1920 + i as i32 * 640,
            height: 1080 + i as i32 * 360,
            is_primary: i == 0,
        })
        .collect();
    let layout = MonitorLayout::from_monitors(&monitors);
    AppState::new(AppConfig::default(), layout)
}

pub fn snapshot(locked: bool, picker_open: bool, monitor_count: usize) -> DesktopBarSnapshot {
    let mut state = state_with_monitors(monitor_count);
    state.desktop_bar.locked = locked;
    state.desktop_bar.picker_open = picker_open;
    DesktopBarSnapshot::from_state(&state)
}

pub fn uv_region(rect: (f32, f32, f32, f32), inset: usize) -> (usize, usize, usize, usize) {
    let (u0, v0, u1, v1) = rect;
    (
        ((u0 * W as f32) as usize + inset).min(W),
        ((v0 * H as f32) as usize + inset).min(H),
        ((u1 * W as f32).ceil() as usize).min(W),
        ((v1 * H as f32).ceil() as usize).min(H),
    )
}

pub fn row_region(row: usize, inset: usize) -> (usize, usize, usize, usize) {
    uv_region(picker_row_rect(row).expect("valid picker row"), inset)
}

fn region_indices(region: (usize, usize, usize, usize)) -> impl Iterator<Item = usize> {
    (region.1..region.3).flat_map(move |y| (region.0..region.2).map(move |x| (y * W + x) * 4))
}

pub fn region_diff(a: &[u8], b: &[u8], region: (usize, usize, usize, usize)) -> usize {
    region_indices(region)
        .filter(|&i| a[i..i + 4] != b[i..i + 4])
        .count()
}

pub fn region_alpha_nonzero(frame: &[u8], region: (usize, usize, usize, usize)) -> usize {
    region_indices(region)
        .filter(|&i| frame[i + 3] != 0)
        .count()
}

pub fn render_with(
    renderer: &mut DesktopBarRenderer,
    base: &DesktopBarSnapshot,
    hovered: Option<DesktopBarAction>,
    pressed: Option<DesktopBarAction>,
) -> Vec<u8> {
    let mut snap = base.clone();
    snap.hovered = hovered;
    snap.pressed = pressed;
    renderer.render(&snap).to_vec()
}
