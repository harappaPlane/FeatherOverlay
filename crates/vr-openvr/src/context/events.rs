use crate::openvr_capi::{VR_EVENT_QUIT, VR_IVRSystem_FnTable, VREvent_t};

/// High-level result returned by [`crate::context::VrContext::poll_events`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VrEventAction {
    /// Continue normal main-loop execution.
    Continue,
    /// SteamVR requested process exit (`VREvent_Quit`).
    Quit,
}

/// Polls all queued OpenVR events from `sys`. Only `VREvent_Quit (700)` triggers
/// `AcknowledgeQuit_Exiting` and returns [`VrEventAction::Quit`]; other process
/// broadcasts such as `VREvent_ProcessQuit (701)` are ignored.
#[must_use]
pub fn poll_events_from_table(sys: &VR_IVRSystem_FnTable) -> VrEventAction {
    let mut event = VREvent_t::default();
    let event_size = std::mem::size_of::<VREvent_t>() as u32;
    let Some(poll_fn) = sys.PollNextEvent else {
        return VrEventAction::Continue;
    };

    let mut should_quit = false;
    // SAFETY: `event` is valid and `event_size` matches `sizeof(VREvent_t)`.
    while unsafe { poll_fn(&mut event, event_size) } {
        if event.eventType == VR_EVENT_QUIT {
            should_quit = true;
        }
    }

    if should_quit {
        if let Some(ack_fn) = sys.AcknowledgeQuit_Exiting {
            // SAFETY: Valid function pointer from initialized `IVRSystem`.
            unsafe { ack_fn() };
        }
        return VrEventAction::Quit;
    }
    VrEventAction::Continue
}
