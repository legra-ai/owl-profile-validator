//! Interior mutability for callbacks that live across an `await`.
//!
//! The scan futures must be `Send`, so the shared-reference callbacks of an
//! operand walk cannot capture `Cell` or `RefCell`. These wrappers keep the
//! same call shape on a `Mutex` that is never contended: a scan drives one
//! future at a time.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// A `Send + Sync` stand-in for `std::cell::Cell` over a `Copy` value.
pub(crate) struct SharedCell<T>(Mutex<T>);

impl<T: Copy> SharedCell<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    pub(crate) fn get(&self) -> T {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn set(&self, value: T) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = value;
    }
}

/// A `Send + Sync` stand-in for `std::cell::RefCell`.
pub(crate) struct SharedRefCell<T>(Mutex<T>);

impl<T> SharedRefCell<T> {
    pub(crate) fn new(value: T) -> Self {
        Self(Mutex::new(value))
    }

    pub(crate) fn borrow(&self) -> MutexGuard<'_, T> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn borrow_mut(&self) -> MutexGuard<'_, T> {
        self.borrow()
    }
}
