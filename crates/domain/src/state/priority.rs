use crate::commands::{AppCommand, CommandBuffer};
use crate::types::{Hand, LaserVisual, OverlayId};

use super::{AppState, InteractionMode};

impl AppState {
    /// Returns per-hand high-priority flags (`[Left, Right]`).
    #[must_use]
    pub const fn high_priority_hands(&self) -> [bool; 2] {
        let mut hp = self.high_priority_hands;
        match self.mode {
            InteractionMode::Hovering { hand, .. }
            | InteractionMode::ClickingOrDragging { hand, .. }
            | InteractionMode::Grabbing { hand, .. }
            | InteractionMode::WristInteracting { hand, .. }
            | InteractionMode::BarInteracting { hand, .. }
            | InteractionMode::SettingsInteracting { hand, .. }
            | InteractionMode::MonitorRadial { hand, .. } => match hand {
                Hand::Left => hp[0] = true,
                Hand::Right => hp[1] = true,
            },
            InteractionMode::Idle | InteractionMode::Hidden => {}
        }
        if self.keyboard.pressed_keys[0].is_some() {
            hp[0] = true;
        }
        if self.keyboard.pressed_keys[1].is_some() {
            hp[1] = true;
        }
        hp
    }

    /// Returns the hand currently driving a high-priority interaction, if any.
    #[must_use]
    pub const fn high_priority_hand(&self) -> Option<Hand> {
        let hp = self.high_priority_hands();
        let active_idx = match self.active_hand {
            Hand::Left => 0,
            Hand::Right => 1,
        };
        if hp[active_idx] {
            Some(self.active_hand)
        } else if hp[1 - active_idx] {
            Some(self.active_hand.other())
        } else {
            None
        }
    }

    /// Returns `true` when the high-priority OpenVR action set should be active on either hand.
    #[must_use]
    pub const fn is_high_priority_active(&self) -> bool {
        let hp = self.high_priority_hands();
        hp[0] || hp[1]
    }

    /// Returns the hand that should drive the scoped scroll action set while hovering
    /// a desktop or scrollable wrist satellite (`WristBattery` / `WristToast`).
    #[must_use]
    pub const fn scroll_action_hand(&self) -> Option<Hand> {
        match self.mode {
            InteractionMode::Hovering {
                hand,
                target: OverlayId::Desktop(_),
                ..
            } => Some(hand),
            InteractionMode::WristInteracting { hand, .. }
                if matches!(
                    self.wrist.hovered_surface,
                    Some(OverlayId::WristBattery | OverlayId::WristToast)
                ) =>
            {
                Some(hand)
            }
            InteractionMode::SettingsInteracting {
                hand,
                dragging_slider: None,
                ..
            } => Some(hand),
            _ => None,
        }
    }

    /// Returns the hand that should drive the grab depth action set while grabbing.
    #[must_use]
    pub const fn grab_depth_hand(&self) -> Option<Hand> {
        match self.mode {
            InteractionMode::Grabbing { hand, .. } => Some(hand),
            _ => None,
        }
    }

    pub(super) fn sync_high_priority_and_laser(
        &mut self,
        lasers: [LaserVisual; 2],
        hp_hands: [bool; 2],
        out: &mut CommandBuffer,
    ) {
        self.high_priority_hands = hp_hands;
        let hp = hp_hands[0] || hp_hands[1];
        if hp != self.last_high_priority {
            self.last_high_priority = hp;
            out.push(AppCommand::SetHighPriorityActionSet { active: hp });
        }
        for (idx, hand) in [Hand::Left, Hand::Right].into_iter().enumerate() {
            let laser = lasers[idx];
            if laser.visible || self.last_laser_visible[idx] {
                self.last_laser_visible[idx] = laser.visible;
                out.push(AppCommand::UpdateLaser {
                    hand,
                    visual: laser,
                });
            }
        }
    }
}
