use super::*;

#[test]
fn lowering_counts_and_applies() {
    let mut s = store::Store::empty(None);
    for i in 0..40 {
        s.add_text(format!("item {i}"));
    }
    assert_eq!(Lowering::Limit(500).removes(&s), 0);
    assert_eq!(Lowering::Limit(2).removes(&s), 38);
    assert_eq!(Lowering::Age(0).removes(&s), 0);
    assert_eq!(Lowering::Age(1).removes(&s), 0); // all copied just now
    let mut st = store::Settings::default();
    Lowering::Limit(500).apply(&mut st);
    Lowering::Age(7).apply(&mut st);
    assert_eq!((st.max_history, st.max_age_days), (500, 7));
    assert_eq!(
        st.max_age_days_last, 7,
        "the number is remembered for when the box is ticked again"
    );
    Lowering::Age(0).apply(&mut st);
    assert_eq!((st.max_age_days, st.max_age_days_last), (0, 7));
}
