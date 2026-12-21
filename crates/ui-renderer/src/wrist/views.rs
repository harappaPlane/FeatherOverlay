mod detail;
mod quick;

pub(super) use detail::{draw_battery_detail, draw_battery_row};
pub(super) use quick::{
    draw_quick_back, draw_quick_row, draw_quick_settings, quick_back_rect, quick_row_rect,
};
