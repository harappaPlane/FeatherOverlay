use glam::Affine3A;

use crate::commands::{AppCommand, CommandBuffer};
use crate::types::OverlayId;

pub(super) fn emit_vis(target: OverlayId, visible: bool, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayVisible { target, visible });
}

pub(super) fn emit_pose(target: OverlayId, transform: Affine3A, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayTransform { target, transform });
}

pub(super) fn emit_width(target: OverlayId, width_meters: f32, out: &mut CommandBuffer) {
    out.push(AppCommand::SetOverlayWidth {
        target,
        width_meters,
    });
}
