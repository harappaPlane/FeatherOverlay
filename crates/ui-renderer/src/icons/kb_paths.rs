use super::PathCmd;

/// Tabler `copy` icon: two overlapping rounded rectangles.
pub(super) const COPY: &[PathCmd] = &[
    PathCmd::MoveTo(10.0, 8.0),
    PathCmd::LineTo(18.0, 8.0),
    PathCmd::QuadTo(20.0, 8.0, 20.0, 10.0),
    PathCmd::LineTo(20.0, 18.0),
    PathCmd::QuadTo(20.0, 20.0, 18.0, 20.0),
    PathCmd::LineTo(10.0, 20.0),
    PathCmd::QuadTo(8.0, 20.0, 8.0, 18.0),
    PathCmd::LineTo(8.0, 10.0),
    PathCmd::QuadTo(8.0, 8.0, 10.0, 8.0),
    PathCmd::Close,
    PathCmd::MoveTo(16.0, 8.0),
    PathCmd::LineTo(16.0, 6.0),
    PathCmd::QuadTo(16.0, 4.0, 14.0, 4.0),
    PathCmd::LineTo(6.0, 4.0),
    PathCmd::QuadTo(4.0, 4.0, 4.0, 6.0),
    PathCmd::LineTo(4.0, 14.0),
    PathCmd::QuadTo(4.0, 16.0, 6.0, 16.0),
    PathCmd::LineTo(8.0, 16.0),
];

/// Tabler `clipboard` icon: clipboard outline with top clip tab.
pub(super) const PASTE: &[PathCmd] = &[
    PathCmd::MoveTo(9.0, 5.0),
    PathCmd::LineTo(7.0, 5.0),
    PathCmd::QuadTo(5.0, 5.0, 5.0, 7.0),
    PathCmd::LineTo(5.0, 19.0),
    PathCmd::QuadTo(5.0, 21.0, 7.0, 21.0),
    PathCmd::LineTo(17.0, 21.0),
    PathCmd::QuadTo(19.0, 21.0, 19.0, 19.0),
    PathCmd::LineTo(19.0, 7.0),
    PathCmd::QuadTo(19.0, 5.0, 17.0, 5.0),
    PathCmd::LineTo(15.0, 5.0),
    PathCmd::MoveTo(10.0, 3.0),
    PathCmd::LineTo(14.0, 3.0),
    PathCmd::QuadTo(15.0, 3.0, 15.0, 4.0),
    PathCmd::LineTo(15.0, 6.0),
    PathCmd::QuadTo(15.0, 7.0, 14.0, 7.0),
    PathCmd::LineTo(10.0, 7.0),
    PathCmd::QuadTo(9.0, 7.0, 9.0, 6.0),
    PathCmd::LineTo(9.0, 4.0),
    PathCmd::QuadTo(9.0, 3.0, 10.0, 3.0),
    PathCmd::Close,
];

/// Tabler `menu-2` icon: three horizontal bars at `y = 6, 12, 18`.
pub(super) const MENU: &[PathCmd] = &[
    PathCmd::MoveTo(4.0, 6.0),
    PathCmd::LineTo(20.0, 6.0),
    PathCmd::MoveTo(4.0, 12.0),
    PathCmd::LineTo(20.0, 12.0),
    PathCmd::MoveTo(4.0, 18.0),
    PathCmd::LineTo(20.0, 18.0),
];
