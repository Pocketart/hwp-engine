//! Work of this thread for the widths that come from the browser. The numbers never decrease.

use std::cell::Cell;

thread_local! {
    static KEYS: Cell<u64> = const { Cell::new(0) };
    static PARAGRAPHS: Cell<u64> = const { Cell::new(0) };
    static FULL_LAYOUTS: Cell<u64> = const { Cell::new(0) };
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

/// Paragraphs that were composed to read their characters. A table does not count the paragraphs of its cells.
pub fn thread_width_paragraphs_scanned() -> u64 {
    PARAGRAPHS.with(Cell::get)
}

pub(crate) fn record_width_paragraph() {
    add(&PARAGRAPHS);
}

/// Page layouts of all sections of a document.
pub fn thread_full_layouts() -> u64 {
    FULL_LAYOUTS.with(Cell::get)
}

pub(crate) fn record_full_layout() {
    add(&FULL_LAYOUTS);
}
