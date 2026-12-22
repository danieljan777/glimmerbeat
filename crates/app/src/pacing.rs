//! When the event loop may sleep.

use std::time::Duration;
use winit::event_loop::ControlFlow;

/// Polling keeps frames on time. A hidden window gets no redraws, and polling
/// then would only burn a processor core.
pub fn control_flow(since_last_frame: Duration) -> ControlFlow {
    if since_last_frame < Duration::from_millis(200) {
        ControlFlow::Poll
    } else {
        ControlFlow::Wait
    }
}
