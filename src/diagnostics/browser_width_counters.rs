//! Work of this thread to find the characters that need a width from the browser. It never decreases.

use std::cell::Cell;

thread_local! {
    static KEYS: Cell<u64> = const { Cell::new(0) };
}

fn add(counter: &'static std::thread::LocalKey<Cell<u64>>) {
    counter.with(|count| count.set(count.get().saturating_add(1)));
}

/// Keys built, each with the full name of its font.
pub fn thread_width_keys_built() -> u64 {
    KEYS.with(Cell::get)
}

pub(crate) fn record_width_key() {
    add(&KEYS);
}
