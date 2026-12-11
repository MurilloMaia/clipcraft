use super::*;

#[test]
fn a_pattern_for_everything_is_flagged_and_a_narrow_one_is_not() {
    assert_eq!(broad("."), Some((SAMPLES.len(), SAMPLES.len())));
    assert!(broad(r"\d+").is_some(), "most ordinary texts have a digit");
    assert_eq!(broad(r"ACME-\d{6}"), None);
    assert_eq!(broad("(?i)password"), None);
    assert_eq!(broad("(["), None, "not a pattern: refused elsewhere");
}
