//! Reactive state: a cheap `Copy` handle whose changes wake the renderer.

use std::sync::{Mutex, MutexGuard};

/// Lock a mutex without panicking, recovering the value if it was poisoned.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    match mutex.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

/// A reactive value.
///
/// A `Signal` is a tiny `Copy` handle to shared state: pass it into components and
/// handlers freely, no `.clone()` needed. Reading with [`get`](Signal::get) returns
/// a clone of the value; writing with [`set`](Signal::set) or
/// [`update`](Signal::update) replaces it and marks the UI for a re-render.
///
/// The handle points at leaked (`'static`) storage, so it is always valid and can be
/// copied and captured without lifetime friction. State created for a UI lives for
/// the program's lifetime, which suits the bounded set of signals a UI needs.
pub struct Signal<T: 'static> {
    cell: &'static Mutex<T>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Signal<T> {}

/// Create a reactive value.
///
/// Called inside a component (during a render) it PERSISTS across re-renders:
/// the same call position returns the same signal, so component-local state
/// survives (like a `useState` hook). Called outside a render it just makes a
/// fresh signal. Consequence (rules of hooks): create signals unconditionally
/// and in a stable order within a component.
pub fn signal<T: Send + Sync + 'static>(value: T) -> Signal<T> {
    super::engine::hook_signal(|| Signal { cell: Box::leak(Box::new(Mutex::new(value))) })
}

impl<T: Clone> Signal<T> {
    /// Read the current value (returns a clone).
    #[must_use]
    pub fn get(&self) -> T {
        lock(self.cell).clone()
    }
}

impl<T> Signal<T> {
    /// Read the value BY REFERENCE, without cloning it, and return whatever the
    /// closure derives from it. Prefer this over [`get`](Signal::get) when the value
    /// is expensive to clone (a `Vec`, `String`, big struct) and you only need a
    /// field, a length, or one element: `list.with(Vec::len)` or
    /// `list.with(|v| v.get(i).cloned())`.
    pub fn with<R>(&self, read: impl FnOnce(&T) -> R) -> R {
        read(&lock(self.cell))
    }

    /// A stable identifier for this signal's backing storage (its `'static` address).
    /// Used to key per-widget engine state (e.g. a multiline input's scroll offset)
    /// off a persistent hook signal without needing a separate user-set id.
    pub(crate) fn ptr_id(&self) -> usize {
        std::ptr::from_ref(self.cell) as usize
    }

    /// Create a standalone signal not tied to a component's hook slot, for
    /// framework state objects (e.g. [`TabSource`](super::TabSource)) that own
    /// signals outside the render hooks.
    pub(crate) fn detached(value: T) -> Signal<T>
    where
        T: Send + Sync,
    {
        Signal { cell: Box::leak(Box::new(Mutex::new(value))) }
    }

    /// Replace the value and wake the renderer.
    pub fn set(&self, value: T) {
        *lock(self.cell) = value;
        super::engine::notify();
    }

    /// Mutate the value in place and wake the renderer.
    pub fn update(&self, change: impl FnOnce(&mut T)) {
        change(&mut lock(self.cell));
        super::engine::notify();
    }
}

#[cfg(test)]
mod tests {
    use super::signal;

    #[test]
    fn get_returns_current_value() {
        let count = signal(1);
        assert_eq!(count.get(), 1);
        count.set(5);
        assert_eq!(count.get(), 5);
    }

    #[test]
    fn update_mutates_in_place() {
        let count = signal(10);
        count.update(|n| *n += 2);
        assert_eq!(count.get(), 12);
    }

    #[test]
    fn with_reads_by_reference() {
        let list = signal(vec![10, 20, 30]);
        assert_eq!(list.with(Vec::len), 3);
        assert_eq!(list.with(|v| v.iter().sum::<i32>()), 60);
    }

    #[test]
    fn copies_share_state() {
        let a = signal(0);
        let b = a; // Copy: same underlying storage
        b.set(7);
        assert_eq!(a.get(), 7);
    }
}
