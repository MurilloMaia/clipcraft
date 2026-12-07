//! Locks that survive a panic (#126).
//!
//! A `std::sync::Mutex` is "poisoned" when a thread panics while it holds the lock, and every
//! later `lock().unwrap()` panics too. For ClipCraft that would turn one bad clipboard payload on
//! the watcher thread into a crashed window and a lost final save. [`LockExt::lock_or_recover`]
//! takes the lock anyway: the data is whatever the panicking thread left (every change to the
//! store is a plain field update, so it is still usable), the poison flag is cleared, and the
//! first recovery is logged once.
//!
//! Every lock in ClipCraft goes through it; the lock order is in ARCHITECTURE.md
//! ("Threads and locking").

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A poisoned lock was recovered at least once this run (logged only the first time).
static RECOVERED: AtomicBool = AtomicBool::new(false);

pub(crate) trait LockExt<T> {
    /// Lock, even when a thread panicked while it held the lock (see the module comment).
    fn lock_or_recover(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn lock_or_recover(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|poisoned: PoisonError<_>| {
            if !RECOVERED.swap(true, Ordering::Relaxed) {
                eprintln!(
                    "a thread panicked while holding a lock; carrying on with the data it left"
                );
            }
            self.clear_poison();
            poisoned.into_inner()
        })
    }
}

/// Did any lock need recovering this run? (Tests only.)
#[cfg(test)]
pub(crate) fn recovered() -> bool {
    RECOVERED.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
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
}
