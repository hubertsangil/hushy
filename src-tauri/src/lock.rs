//! A lock that a panic on another thread does not poison for good.
//!
//! The windows, the tray and the watch loop all share the engine. One panic
//! while it was locked would otherwise make every later command panic too, and
//! Hushy would stop answering while the audio still ran.

use std::sync::{Mutex, MutexGuard, PoisonError};

pub trait LockExt<T> {
    /// Locks, and takes the value even if a thread panicked while holding it.
    fn lock_ok(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn lock_ok(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn a_panic_while_locked_does_not_stop_the_next_lock() {
        let shared = Arc::new(Mutex::new(1));
        let other = shared.clone();
        let _ = std::thread::spawn(move || {
            let _held = other.lock().unwrap();
            panic!("on purpose");
        })
        .join();
        assert!(shared.lock().is_err());
        assert_eq!(*shared.lock_ok(), 1);
    }
}
