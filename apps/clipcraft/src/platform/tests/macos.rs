#[test]
fn reads_app_bundle_name_and_id() {
    let app =
        super::super::app_from_path(std::path::Path::new("/System/Applications/Calculator.app"));
    assert_eq!(app.id, "com.apple.calculator");
    assert!(!app.name.is_empty());
}

/// #368: a banner left by an earlier run names an item that may be another one now, so it
/// is never read as an item of this run; an item of this run is.
#[test]
fn a_notice_of_an_earlier_run_is_never_taken_for_an_item_of_this_one() {
    use super::super::{NoticeOf, notice_id, notice_of, run_nonce};
    let now = run_nonce();
    assert_eq!(notice_of(&notice_id(now, 7), now), NoticeOf::Item(7));
    let before = now ^ 1;
    assert_eq!(notice_of(&notice_id(before, 7), now), NoticeOf::Stale);
    // The identifier of 0.14.0 had no run number.
    assert_eq!(notice_of("clipcraft.temp.7", now), NoticeOf::Stale);
    assert_eq!(notice_of("something.else.7", now), NoticeOf::Other);
}
