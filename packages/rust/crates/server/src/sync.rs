//! The lock that every module of the server takes.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A poisoned lock gives its value: a panic in one task leaves the data whole.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
