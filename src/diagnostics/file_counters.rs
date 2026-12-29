//! Counters for the work of the current thread when it opens or saves a file. Tests compare them.

use std::cell::Cell;

thread_local! {
    static LETTERS_MEASURED_FOR_HALF_WIDTH: Cell<u64> = const { Cell::new(0) };
}

fn add_one(counter: &'static std::thread::LocalKey<Cell<u64>>) {
    counter.with(|count| count.set(count.get().saturating_add(1)));
}

/// How many letters the check for half-width ASCII letters measured. It runs one time for each
/// document that this thread opens.
pub fn thread_letters_measured_for_half_width() -> u64 {
    LETTERS_MEASURED_FOR_HALF_WIDTH.with(Cell::get)
}

pub(crate) fn record_letter_measured_for_half_width() {
    add_one(&LETTERS_MEASURED_FOR_HALF_WIDTH);
}
