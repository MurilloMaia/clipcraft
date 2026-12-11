use super::*;

#[test]
fn the_same_seed_gives_the_same_history() {
    let a = history(300, 5);
    let b = history(300, 5);
    assert_eq!(
        a.iter().map(|c| c.hash).collect::<Vec<_>>(),
        b.iter().map(|c| c.hash).collect::<Vec<_>>()
    );
    assert_eq!(a[0].id, 300, "newest first");
    assert!(a.iter().any(|c| c.pinned) && a.iter().any(|c| !c.pinned));
}
