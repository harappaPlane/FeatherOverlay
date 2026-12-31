//! 24x24 static vector path geometry (Tabler Icons (MIT) UI icons and original device icons).

use domain::Rgba8;
use tiny_skia::{Color, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

mod device_paths;
mod kb_paths;
mod media_paths;
mod notif_paths;
mod paths;
mod settings_paths;

use self::device_paths::{CONTROLLER_LEFT, CONTROLLER_RIGHT, HMD, TRACKER};
use self::kb_paths::{COPY, MENU, PASTE};
use self::media_paths::{CLOSE, MEDIA_NEXT, MEDIA_PAUSE, MEDIA_PLAY, MEDIA_PREV, MUSIC};
use self::notif_paths::{BATTERY_LOW, BELL};
use self::paths::{
    ARROW_LEFT, BOLT, KEYBOARD, LOCK, LOCK_OPEN, MONITOR, PLUS, RECENTER, SETTINGS, SLIDERS, TRASH,
};
use self::settings_paths::{CHECK, GAUGE, PALETTE, POINTER, ROTATE_CCW, WATCH};

/// Bundled icon identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconId {
    Plus,
    Monitor,
    Keyboard,
    Recenter,
    Settings,
    Lock,
    LockOpen,
    Trash,
    Sliders,
    ArrowLeft,
    Bolt,
    Music,
    MediaPrev,
    MediaNext,
    MediaPlay,
    MediaPause,
    Close,
    Bell,
    BatteryLow,
    Copy,
    Paste,
    Menu,
    Palette,
    Pointer,
    Watch,
    Gauge,
    RotateCcw,
    Check,
    Hmd,
    ControllerLeft,
    ControllerRight,
    Tracker,
}

/// All bundled icons in deterministic order.
pub const ALL_ICONS: &[IconId] = &[
    IconId::Plus,
    IconId::Monitor,
    IconId::Keyboard,
    IconId::Recenter,
    IconId::Settings,
    IconId::Lock,
    IconId::LockOpen,
    IconId::Trash,
    IconId::Sliders,
    IconId::ArrowLeft,
    IconId::Bolt,
    IconId::Music,
    IconId::MediaPrev,
    IconId::MediaNext,
    IconId::MediaPlay,
    IconId::MediaPause,
    IconId::Close,
    IconId::Bell,
    IconId::BatteryLow,
    IconId::Copy,
    IconId::Paste,
    IconId::Menu,
    IconId::Palette,
    IconId::Pointer,
    IconId::Watch,
    IconId::Gauge,
    IconId::RotateCcw,
    IconId::Check,
    IconId::Hmd,
    IconId::ControllerLeft,
    IconId::ControllerRight,
    IconId::Tracker,
];

/// One path command in a 24x24 icon viewBox.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

/// Returns the static path commands for `icon` in a 24x24 viewBox.
#[must_use]
pub fn icon_commands(icon: IconId) -> &'static [PathCmd] {
    match icon {
        IconId::Plus => PLUS,
        IconId::Monitor => MONITOR,
        IconId::Keyboard => KEYBOARD,
        IconId::Recenter => RECENTER,
        IconId::Settings => SETTINGS,
        IconId::Lock => LOCK,
        IconId::LockOpen => LOCK_OPEN,
        IconId::Trash => TRASH,
        IconId::Sliders => SLIDERS,
        IconId::ArrowLeft => ARROW_LEFT,
        IconId::Bolt => BOLT,
        IconId::Music => MUSIC,
        IconId::MediaPrev => MEDIA_PREV,
        IconId::MediaNext => MEDIA_NEXT,
        IconId::MediaPlay => MEDIA_PLAY,
        IconId::MediaPause => MEDIA_PAUSE,
        IconId::Close => CLOSE,
        IconId::Bell => BELL,
        IconId::BatteryLow => BATTERY_LOW,
        IconId::Copy => COPY,
        IconId::Paste => PASTE,
        IconId::Menu => MENU,
        IconId::Palette => PALETTE,
        IconId::Pointer => POINTER,
        IconId::Watch => WATCH,
        IconId::Gauge => GAUGE,
        IconId::RotateCcw => ROTATE_CCW,
        IconId::Check => CHECK,
        IconId::Hmd => HMD,
        IconId::ControllerLeft => CONTROLLER_LEFT,
        IconId::ControllerRight => CONTROLLER_RIGHT,
        IconId::Tracker => TRACKER,
    }
}

pub(crate) fn draw_icon_on(
    pixmap: &mut Pixmap,
    icon: IconId,
    x: f32,
    y: f32,
    size: f32,
    stroke_width: f32,
    color: Rgba8,
) {
    if !x.is_finite()
        || !y.is_finite()
        || !size.is_finite()
        || size <= 0.0
        || !stroke_width.is_finite()
        || stroke_width <= 0.0
        || color.a() == 0
    {
        return;
    }
    let scale = size / 24.0;
    let sx = |v: f32| x + v * scale;
    let sy = |v: f32| y + v * scale;
    let mut pb = PathBuilder::new();
    for &cmd in icon_commands(icon) {
        match cmd {
            PathCmd::MoveTo(px, py) => pb.move_to(sx(px), sy(py)),
            PathCmd::LineTo(px, py) => pb.line_to(sx(px), sy(py)),
            PathCmd::QuadTo(cx, cy, px, py) => pb.quad_to(sx(cx), sy(cy), sx(px), sy(py)),
            PathCmd::CubicTo(c1x, c1y, c2x, c2y, px, py) => {
                pb.cubic_to(sx(c1x), sy(c1y), sx(c2x), sy(c2y), sx(px), sy(py));
            }
            PathCmd::Close => pb.close(),
        }
    }
    let Some(path) = pb.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(Color::from_rgba8(
        color.r(),
        color.g(),
        color.b(),
        color.a(),
    ));
    let stroke = Stroke {
        width: stroke_width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}
