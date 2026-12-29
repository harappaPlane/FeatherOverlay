use super::PathCmd;

/// Tabler `bell` notification icon.
pub(super) const BELL: &[PathCmd] = &[
    PathCmd::MoveTo(10.0, 5.0),
    PathCmd::CubicTo(10.0, 3.9, 10.9, 3.0, 12.0, 3.0),
    PathCmd::CubicTo(13.1, 3.0, 14.0, 3.9, 14.0, 5.0),
    PathCmd::CubicTo(16.3, 5.7, 18.0, 7.9, 18.0, 11.0),
    PathCmd::LineTo(18.0, 14.0),
    PathCmd::CubicTo(18.0, 15.1, 18.9, 16.0, 20.0, 16.0),
    PathCmd::LineTo(4.0, 16.0),
    PathCmd::CubicTo(5.1, 16.0, 6.0, 15.1, 6.0, 14.0),
    PathCmd::LineTo(6.0, 11.0),
    PathCmd::CubicTo(6.0, 7.9, 7.7, 5.7, 10.0, 5.0),
    PathCmd::Close,
    PathCmd::MoveTo(9.0, 17.0),
    PathCmd::LineTo(9.0, 18.0),
    PathCmd::CubicTo(9.0, 19.7, 10.3, 21.0, 12.0, 21.0),
    PathCmd::CubicTo(13.7, 21.0, 15.0, 19.7, 15.0, 18.0),
    PathCmd::LineTo(15.0, 17.0),
];

/// Tabler `battery-1` low-battery icon.
pub(super) const BATTERY_LOW: &[PathCmd] = &[
    PathCmd::MoveTo(6.0, 7.0),
    PathCmd::LineTo(17.0, 7.0),
    PathCmd::CubicTo(18.1, 7.0, 19.0, 7.9, 19.0, 9.0),
    PathCmd::LineTo(19.0, 9.5),
    PathCmd::CubicTo(19.0, 10.1, 19.4, 10.5, 20.0, 10.5),
    PathCmd::CubicTo(20.6, 10.5, 21.0, 10.9, 21.0, 11.5),
    PathCmd::LineTo(21.0, 12.5),
    PathCmd::CubicTo(21.0, 13.1, 20.6, 13.5, 20.0, 13.5),
    PathCmd::CubicTo(19.4, 13.5, 19.0, 13.9, 19.0, 14.5),
    PathCmd::LineTo(19.0, 15.0),
    PathCmd::CubicTo(19.0, 16.1, 18.1, 17.0, 17.0, 17.0),
    PathCmd::LineTo(6.0, 17.0),
    PathCmd::CubicTo(4.9, 17.0, 4.0, 16.1, 4.0, 15.0),
    PathCmd::LineTo(4.0, 9.0),
    PathCmd::CubicTo(4.0, 7.9, 4.9, 7.0, 6.0, 7.0),
    PathCmd::Close,
    PathCmd::MoveTo(7.0, 10.0),
    PathCmd::LineTo(9.0, 10.0),
    PathCmd::LineTo(9.0, 14.0),
    PathCmd::LineTo(7.0, 14.0),
    PathCmd::Close,
];
