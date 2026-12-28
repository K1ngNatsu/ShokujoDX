//! A word from work that takes long: it calls [`told`] when a count of its
//! progress changes. On the desktop the screen reads the counts of another
//! thread, so nothing happens. In a page the work runs in a worker (ADR
//! 0391), which has its own memory: [`on_told`] sets what sends the counts to
//! the page.

use std::cell::RefCell;
use std::rc::Rc;

thread_local! {
    static TOLD: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Sets what [`told`] does on this thread.
pub fn on_told(f: impl Fn() + 'static) {
    TOLD.with(|t| *t.borrow_mut() = Some(Rc::new(f)));
}

/// A count of the progress changed.
pub fn told() {
    if let Some(f) = TOLD.with(|t| t.borrow().clone()) {
        f();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_work_tells_only_its_own_thread() {
        let n = Rc::new(std::cell::Cell::new(0));
        let m = n.clone();
        told();
        on_told(move || m.set(m.get() + 1));
        told();
        std::thread::scope(|s| s.spawn(told).join().unwrap());
        assert_eq!(n.get(), 1);
    }
}
