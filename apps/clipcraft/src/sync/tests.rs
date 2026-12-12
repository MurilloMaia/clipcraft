use super::*;
use std::sync::Arc;

#[test]
fn a_panic_while_locked_does_not_poison_later_locks() {
    let m = Arc::new(Mutex::new(vec![1]));
    let m2 = m.clone();
    let r = std::thread::spawn(move || {
        let mut g = m2.lock_or_recover();
        g.push(2);
        panic!("boom while holding the lock");
    })
    .join();
    assert!(r.is_err(), "the thread panicked");
    assert!(m.is_poisoned());
    assert_eq!(*m.lock_or_recover(), [1, 2], "what it left is still there");
    assert!(!m.is_poisoned(), "and the flag is cleared");
    assert!(recovered());
    m.lock_or_recover().push(3);
    assert_eq!(m.lock().unwrap().len(), 3, "plain locks work again too");
}
