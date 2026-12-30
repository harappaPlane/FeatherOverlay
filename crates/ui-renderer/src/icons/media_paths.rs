use super::PathCmd;

/// Tabler `music` note icon.
pub(super) const MUSIC: &[PathCmd] = &[
    PathCmd::MoveTo(9.0, 17.0),
    PathCmd::LineTo(9.0, 5.0),
    PathCmd::LineTo(19.0, 3.0),
    PathCmd::LineTo(19.0, 15.0),
    PathCmd::MoveTo(9.0, 9.0),
    PathCmd::LineTo(19.0, 7.0),
    PathCmd::MoveTo(3.0, 17.0),
    PathCmd::CubicTo(3.0, 18.66, 4.34, 20.0, 6.0, 20.0),
    PathCmd::CubicTo(7.66, 20.0, 9.0, 18.66, 9.0, 17.0),
    PathCmd::CubicTo(9.0, 15.34, 7.66, 14.0, 6.0, 14.0),
    PathCmd::CubicTo(4.34, 14.0, 3.0, 15.34, 3.0, 17.0),
    PathCmd::Close,
    PathCmd::MoveTo(13.0, 17.0),
    PathCmd::CubicTo(13.0, 18.66, 14.34, 20.0, 16.0, 20.0),
    PathCmd::CubicTo(17.66, 20.0, 19.0, 18.66, 19.0, 17.0),
    PathCmd::CubicTo(19.0, 15.34, 17.66, 14.0, 16.0, 14.0),
    PathCmd::CubicTo(14.34, 14.0, 13.0, 15.34, 13.0, 17.0),
    PathCmd::Close,
];

/// Tabler `player-skip-back` icon.
pub(super) const MEDIA_PREV: &[PathCmd] = &[
    PathCmd::MoveTo(20.0, 5.0),
    PathCmd::LineTo(20.0, 19.0),
    PathCmd::LineTo(8.0, 12.0),
    PathCmd::Close,
    PathCmd::MoveTo(4.0, 5.0),
    PathCmd::LineTo(4.0, 19.0),
];

/// Tabler `player-skip-forward` icon.
pub(super) const MEDIA_NEXT: &[PathCmd] = &[
    PathCmd::MoveTo(4.0, 5.0),
    PathCmd::LineTo(4.0, 19.0),
    PathCmd::LineTo(16.0, 12.0),
    PathCmd::Close,
    PathCmd::MoveTo(20.0, 5.0),
    PathCmd::LineTo(20.0, 19.0),
];

/// Tabler `player-play` icon.
pub(super) const MEDIA_PLAY: &[PathCmd] = &[
    PathCmd::MoveTo(7.0, 4.0),
    PathCmd::LineTo(7.0, 20.0),
    PathCmd::LineTo(20.0, 12.0),
    PathCmd::Close,
];

/// Tabler `player-pause` icon.
pub(super) const MEDIA_PAUSE: &[PathCmd] = &[
    PathCmd::MoveTo(6.0, 5.0),
    PathCmd::LineTo(10.0, 5.0),
    PathCmd::LineTo(10.0, 19.0),
    PathCmd::LineTo(6.0, 19.0),
    PathCmd::Close,
    PathCmd::MoveTo(14.0, 5.0),
    PathCmd::LineTo(18.0, 5.0),
    PathCmd::LineTo(18.0, 19.0),
    PathCmd::LineTo(14.0, 19.0),
    PathCmd::Close,
];

/// Tabler `x` close icon.
pub(super) const CLOSE: &[PathCmd] = &[
    PathCmd::MoveTo(18.0, 6.0),
    PathCmd::LineTo(6.0, 18.0),
    PathCmd::MoveTo(6.0, 6.0),
    PathCmd::LineTo(18.0, 18.0),
];
