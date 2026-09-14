extern crate multiqueue;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

static DROPS: AtomicUsize = AtomicUsize::new(0);
static PANICKED: AtomicBool = AtomicBool::new(false);

/// Counts its own drops and unwinds on the first one, so that a second drop of
/// the same element is observable.
#[derive(Debug)]
struct PanicOnDrop {
    id: usize,
}

impl Drop for PanicOnDrop {
    fn drop(&mut self) {
        DROPS.fetch_add(1, Ordering::SeqCst);
        if self.id == 0 && !PANICKED.swap(true, Ordering::SeqCst) {
            panic!("drop panicked on purpose");
        }
    }
}

/// `try_recv_view` destroys the element it lends out and only then advances the
/// read cursor. If the element's `Drop` unwinds, the cursor is not advanced and
/// `Drop for MultiQueue` walks over the already-destroyed slot, dropping it a
/// second time.
#[test]
fn try_recv_view_unwind_does_not_double_drop() {
    let (tx, rx) = multiqueue::mpmc_queue::<PanicOnDrop>(4);
    let rx = rx.into_single().unwrap();

    tx.try_send(PanicOnDrop { id: 0 }).unwrap();
    tx.try_send(PanicOnDrop { id: 1 }).unwrap();
    drop(tx);

    let _ = catch_unwind(AssertUnwindSafe(|| {
        let _ = rx.try_recv_view(|v: &PanicOnDrop| v.id);
    }));

    drop(rx);

    // Two elements were sent, so two drops are expected.
    assert_eq!(DROPS.load(Ordering::SeqCst), 2);
}
