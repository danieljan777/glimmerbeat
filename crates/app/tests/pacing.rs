use glimmerbeat::pacing::control_flow;
use std::time::Duration;
use winit::event_loop::ControlFlow;

#[test]
fn polls_while_frames_are_drawn() {
    assert_eq!(control_flow(Duration::from_millis(16)), ControlFlow::Poll);
}

#[test]
fn sleeps_when_nothing_is_drawn() {
    assert_eq!(control_flow(Duration::from_secs(1)), ControlFlow::Wait);
}
