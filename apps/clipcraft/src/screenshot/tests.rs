use super::*;

/// Runs frames `from..=to`, `per_frame` apart from `t0 + start`, and returns the frames
/// that asked for the picture, and the first that gave up.
fn run(
    wait: &mut ShotWait,
    t0: Instant,
    frames: std::ops::RangeInclusive<u32>,
    start: Duration,
    per_frame: Duration,
) -> (Vec<u32>, Option<u32>) {
    let first = *frames.start();
    let mut asked = vec![];
    for f in frames {
        let now = t0 + start + per_frame * (f - first);
        match wait.step(f, now) {
            ShotStep::Wait => {}
            ShotStep::Request => asked.push(f),
            ShotStep::GiveUp => return (asked, Some(f)),
        }
    }
    (asked, None)
}

const FPS60: Duration = Duration::from_micros(16_667);

#[test]
fn asks_first_at_frame_120_and_not_before() {
    let t0 = Instant::now();
    let mut w = ShotWait::new(t0);
    let (asked, gave_up) = run(&mut w, t0, 1..=130, Duration::ZERO, FPS60);
    assert_eq!(asked, vec![120]);
    assert_eq!(gave_up, None);
    assert_eq!(w.requests, 1);
}

#[test]
fn asks_again_after_60_frames_when_frames_come_quickly() {
    let t0 = Instant::now();
    let mut w = ShotWait::new(t0);
    // 60 frames at 60 fps is 1 s: the frame count, not the clock, asks again.
    let (asked, _) = run(&mut w, t0, 1..=300, Duration::ZERO, FPS60);
    assert_eq!(asked, vec![120, 180, 240, 300]);
}

#[test]
fn asks_again_after_2_s_when_frames_come_slowly() {
    let t0 = Instant::now();
    let mut w = ShotWait::new(t0);
    assert_eq!(w.step(120, t0 + Duration::from_secs(1)), ShotStep::Request);
    // Logic-only passes of a window that isn't redrawn come about every 250 ms.
    let slow = Duration::from_millis(250);
    let (asked, _) = run(&mut w, t0, 121..=140, Duration::from_millis(1250), slow);
    // 2 s after frame 120 (at 1 s) is 3 s: frame 128; then frame 136.
    assert_eq!(asked, vec![128, 136]);
}

#[test]
fn waits_while_a_request_is_fresh() {
    let t0 = Instant::now();
    let mut w = ShotWait::new(t0);
    assert_eq!(w.step(120, t0), ShotStep::Request);
    assert_eq!(
        w.step(179, t0 + Duration::from_millis(1999)),
        ShotStep::Wait
    );
    assert_eq!(w.step(179, t0 + RETRY_AFTER), ShotStep::Request);
    assert_eq!(w.requests, 2);
}

#[test]
fn gives_up_at_the_deadline_even_before_frame_120() {
    let t0 = Instant::now();
    let mut w = ShotWait::new(t0);
    // A window starved of frames: 10 frames in 30 s.
    assert_eq!(
        w.step(9, t0 + DEADLINE - Duration::from_millis(1)),
        ShotStep::Wait
    );
    assert_eq!(w.step(10, t0 + DEADLINE), ShotStep::GiveUp);
    assert_eq!(w.requests, 0);
}

#[test]
fn gives_up_at_the_deadline_after_asking_again() {
    let t0 = Instant::now();
    let mut w = ShotWait::new(t0);
    let (asked, gave_up) = run(&mut w, t0, 1..=10_000, Duration::ZERO, FPS60);
    // 30 s at 60 fps is frame 1801; asked at 120 and every 60 frames after.
    assert_eq!(gave_up, Some(1801));
    assert_eq!(asked.first(), Some(&120));
    assert_eq!(asked.last(), Some(&1800));
    assert_eq!(w.requests as usize, asked.len());
    // And it stays given up.
    assert_eq!(w.step(1802, t0 + DEADLINE * 2), ShotStep::GiveUp);
}

#[test]
fn a_clock_that_seems_to_go_back_does_not_panic_or_ask() {
    let t0 = Instant::now() + Duration::from_secs(10);
    let mut w = ShotWait::new(t0);
    assert_eq!(w.step(120, t0), ShotStep::Request);
    assert_eq!(w.step(121, t0 - Duration::from_secs(5)), ShotStep::Wait);
}

#[test]
fn only_the_first_picture_is_saved() {
    let f = Finish::default();
    assert!(f.claim_save());
    assert!(!f.claim_save(), "a second picture is ignored");
    assert!(!f.claim_timeout(), "the deadline doesn't cut a save short");
}

#[test]
fn no_picture_is_saved_once_timed_out() {
    let f = Finish::default();
    assert!(f.claim_timeout());
    assert!(!f.claim_save());
    assert!(!f.claim_timeout());
}

#[test]
fn the_timeout_message_says_what_happened() {
    assert_eq!(
        timeout_message(Some(15)),
        "screenshot timed out: no picture after 30 s (15 request(s) sent to the renderer)"
    );
    assert!(timeout_message(None).contains("no frame ran to notice"));
}
