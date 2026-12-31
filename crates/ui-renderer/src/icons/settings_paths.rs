use super::PathCmd;

/// Tabler-style monochrome `palette` icon (appearance category).
pub(super) const PALETTE: &[PathCmd] = &[
    PathCmd::MoveTo(12.0, 3.0),
    PathCmd::CubicTo(7.03, 3.0, 3.0, 7.03, 3.0, 12.0),
    PathCmd::CubicTo(3.0, 16.97, 7.03, 21.0, 12.0, 21.0),
    PathCmd::CubicTo(13.66, 21.0, 15.0, 19.66, 15.0, 18.0),
    PathCmd::CubicTo(15.0, 17.17, 14.67, 16.42, 14.14, 15.88),
    PathCmd::CubicTo(13.69, 15.42, 13.45, 14.74, 13.45, 14.0),
    PathCmd::CubicTo(13.45, 13.31, 14.09, 13.0, 14.8, 13.0),
    PathCmd::LineTo(16.5, 13.0),
    PathCmd::CubicTo(19.0, 13.0, 21.0, 11.2, 21.0, 9.0),
    PathCmd::CubicTo(21.0, 5.69, 16.97, 3.0, 12.0, 3.0),
    PathCmd::Close,
    PathCmd::MoveTo(7.5, 11.5),
    PathCmd::LineTo(8.2, 11.5),
    PathCmd::MoveTo(9.5, 7.8),
    PathCmd::LineTo(10.2, 7.8),
    PathCmd::MoveTo(14.0, 7.2),
    PathCmd::LineTo(14.7, 7.2),
    PathCmd::MoveTo(17.2, 10.0),
    PathCmd::LineTo(17.9, 10.0),
];

/// Tabler-style monochrome `pointer` arrow icon (input category).
pub(super) const POINTER: &[PathCmd] = &[
    PathCmd::MoveTo(5.0, 3.0),
    PathCmd::LineTo(19.0, 11.0),
    PathCmd::LineTo(12.8, 13.0),
    PathCmd::LineTo(10.8, 19.0),
    PathCmd::Close,
];

/// Tabler-style monochrome `watch` icon (wrist category).
pub(super) const WATCH: &[PathCmd] = &[
    PathCmd::MoveTo(9.0, 3.0),
    PathCmd::LineTo(15.0, 3.0),
    PathCmd::LineTo(15.0, 6.0),
    PathCmd::MoveTo(9.0, 18.0),
    PathCmd::LineTo(9.0, 21.0),
    PathCmd::LineTo(15.0, 21.0),
    PathCmd::LineTo(15.0, 18.0),
    PathCmd::MoveTo(12.0, 6.0),
    PathCmd::CubicTo(15.314, 6.0, 18.0, 8.686, 18.0, 12.0),
    PathCmd::CubicTo(18.0, 15.314, 15.314, 18.0, 12.0, 18.0),
    PathCmd::CubicTo(8.686, 18.0, 6.0, 15.314, 6.0, 12.0),
    PathCmd::CubicTo(6.0, 8.686, 8.686, 6.0, 12.0, 6.0),
    PathCmd::Close,
    PathCmd::MoveTo(12.0, 9.0),
    PathCmd::LineTo(12.0, 12.0),
    PathCmd::LineTo(15.0, 14.0),
];

/// Tabler-style monochrome `gauge` icon (performance category).
pub(super) const GAUGE: &[PathCmd] = &[
    PathCmd::MoveTo(3.0, 14.0),
    PathCmd::CubicTo(3.0, 9.03, 7.03, 5.0, 12.0, 5.0),
    PathCmd::CubicTo(16.97, 5.0, 21.0, 9.03, 21.0, 14.0),
    PathCmd::MoveTo(12.0, 14.0),
    PathCmd::LineTo(16.2, 9.0),
    PathCmd::MoveTo(11.6, 14.0),
    PathCmd::LineTo(12.4, 14.0),
];

/// Tabler-style monochrome `rotate-ccw` icon (category reset).
pub(super) const ROTATE_CCW: &[PathCmd] = &[
    PathCmd::MoveTo(4.0, 12.0),
    PathCmd::CubicTo(4.0, 16.42, 7.58, 20.0, 12.0, 20.0),
    PathCmd::CubicTo(16.42, 20.0, 20.0, 16.42, 20.0, 12.0),
    PathCmd::CubicTo(20.0, 7.58, 16.42, 4.0, 12.0, 4.0),
    PathCmd::CubicTo(9.62, 4.0, 7.5, 4.92, 5.93, 6.43),
    PathCmd::MoveTo(5.0, 2.8),
    PathCmd::LineTo(5.0, 7.6),
    PathCmd::LineTo(9.8, 7.6),
];

/// Tabler-style monochrome `check` icon (active badge).
pub(super) const CHECK: &[PathCmd] = &[
    PathCmd::MoveTo(5.0, 12.5),
    PathCmd::LineTo(9.8, 17.3),
    PathCmd::LineTo(19.0, 7.0),
];
