use super::*;

/// Spec §4.13: one toast at a time, the newest. An error after a deletion takes the undo
/// toast's place (so they never overlap); a deletion after a message takes the message's.
#[test]
fn one_toast_at_a_time_the_newest() {
    assert_eq!(front(None, None), None);
    assert_eq!(front(Some(1.0), None), Some(Front::Message));
    assert_eq!(front(None, Some(1.0)), Some(Front::Undo));
    assert_eq!(
        front(Some(2.0), Some(1.0)),
        Some(Front::Message),
        "an error after a deletion"
    );
    assert_eq!(
        front(Some(1.0), Some(2.0)),
        Some(Front::Undo),
        "a deletion after a message"
    );
    assert_eq!(front(Some(1.0), Some(1.0)), Some(Front::Undo));
}

/// Spec §4.13: toasts sit at the bottom centre of the list column (not the window), 12 points
/// above the 32-point status bar, and never wider than the column less 12 on each side.
#[test]
fn toasts_sit_in_the_list_column() {
    // 900 × 600: sidebar 224, list 336, detail 340.
    let column = Rect::from_min_max(pos2(224.0, 0.0), pos2(560.0, 568.0));
    let at = toast_anchor(column, 600.0);
    assert_eq!(at, pos2(392.0, 600.0 - 32.0 - 12.0));
    assert!(
        at.x < 900.0 / 2.0 + 224.0 / 2.0,
        "left of the content's middle: the detail panel is not under it"
    );
    assert_eq!(toast_max_width(column), 312.0);
    // Narrow 760 × 480 with the rail: list 760 - 52 - 300.
    let narrow = Rect::from_min_max(pos2(52.0, 0.0), pos2(460.0, 448.0));
    assert_eq!(toast_anchor(narrow, 480.0).x, 256.0);
    assert!(toast_max_width(narrow) <= narrow.width() - 24.0);
}

#[test]
fn errors_stay_at_least_six_seconds() {
    assert!(hold_secs(ToastKind::Error, "Oops") >= ERROR_MIN_SECS);
    assert!(hold_secs(ToastKind::Success, "Copied") < ERROR_MIN_SECS);
    let t = Toast::new(
        ToastKind::Error,
        "Couldn't reach the clipboard".into(),
        None,
        100.0,
    );
    assert!(t.until - t.shown_at >= ERROR_MIN_SECS);
}

#[test]
fn longer_text_stays_longer() {
    let short = hold_secs(ToastKind::Success, "Copied");
    let long = hold_secs(
        ToastKind::Success,
        "Copied. To paste for you, allow “ClipCraft” under System & App Protection Override",
    );
    assert_eq!(short, MIN_SECS);
    assert!(long > short + 2.0, "{long}");
    assert!(hold_secs(ToastKind::Info, &"x".repeat(10_000)) <= 8.0);
    assert!(hold_secs(ToastKind::Error, &"x".repeat(200)) > hold_secs(ToastKind::Error, "x"));
}

/// Reduce motion (spec §2.4): the toast still fades in and out, at `MOTION_FAST`, but never
/// rises; with motion it rises 8 points over `MOTION_BASE`.
#[test]
fn reduce_motion_keeps_only_the_toast_fades() {
    use th::tok::{MOTION_BASE, MOTION_FAST};
    for age in [0.0, 0.01, 0.05, 0.2, 2.0] {
        assert_eq!(toast_motion(age, 5.0, true).1, 0.0, "age {age}: no rise");
    }
    assert!(toast_motion(0.0, 5.0, true).0 < 0.01);
    let mid = toast_motion(MOTION_FAST / 2.0, 5.0, true).0;
    assert!(mid > 0.3 && mid < 0.7, "{mid}");
    assert_eq!(toast_motion(MOTION_FAST, 5.0, true).0, 1.0);
    let out = toast_motion(3.0, MOTION_FAST / 2.0, true).0;
    assert!(out > 0.3 && out < 0.7, "{out}");
    assert_eq!(toast_motion(0.0, 5.0, false).1, 8.0);
    assert!(toast_motion(MOTION_BASE / 2.0, 5.0, false).1 > 0.0);
    assert_eq!(toast_motion(MOTION_BASE, 5.0, false), (1.0, 0.0));
    assert!(toast_motion(MOTION_FAST, 5.0, false).0 < 1.0);
}

#[test]
fn detail_counts_and_is_dropped_when_empty_or_repeated() {
    let plain = Toast::new(
        ToastKind::Error,
        "Couldn't save the backup.".into(),
        None,
        0.0,
    );
    let with = Toast::new(
        ToastKind::Error,
        "Couldn't save the backup.".into(),
        Some("Permission denied (os error 13), a long reason".into()),
        0.0,
    );
    assert!(with.until > plain.until);
    assert!(
        Toast::new(ToastKind::Error, "A".into(), Some("  ".into()), 0.0)
            .detail
            .is_none()
    );
    assert!(
        Toast::new(ToastKind::Error, "A".into(), Some("A".into()), 0.0)
            .detail
            .is_none()
    );
}
