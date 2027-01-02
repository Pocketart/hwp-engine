//! Counters for the work of the current thread with files and their pictures. Tests compare them.

use std::cell::Cell;

thread_local! {
    static LETTERS_MEASURED_FOR_HALF_WIDTH: Cell<u64> = const { Cell::new(0) };
    static SECTION_HASHES: Cell<u64> = const { Cell::new(0) };
    static IMAGES_DECOMPRESSED: Cell<u64> = const { Cell::new(0) };
    static PICTURES_CONVERTED: Cell<u64> = const { Cell::new(0) };
    static PICTURE_BYTES_READ: Cell<u64> = const { Cell::new(0) };
    static DOCUMENTS_COPIED: Cell<u64> = const { Cell::new(0) };
    static CELLS_VISITED_FOR_ROWS: Cell<u64> = const { Cell::new(0) };
    static FILES_COPIED: Cell<u64> = const { Cell::new(0) };
    static XML_PASSES: Cell<u64> = const { Cell::new(0) };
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

/// How many times the engine hashed the full model of a section.
pub fn thread_section_hashes() -> u64 {
    SECTION_HASHES.with(Cell::get)
}

pub(crate) fn record_section_hash() {
    add_one(&SECTION_HASHES);
}

/// How many times the engine read and decompressed the data of an image or another embedded file.
pub fn thread_images_decompressed() -> u64 {
    IMAGES_DECOMPRESSED.with(Cell::get)
}

pub(crate) fn record_image_decompressed() {
    add_one(&IMAGES_DECOMPRESSED);
}

/// How many times the engine changed a picture into another form, for example BMP to PNG or JPEG to gray PNG.
pub fn thread_pictures_converted() -> u64 {
    PICTURES_CONVERTED.with(Cell::get)
}

pub(crate) fn record_picture_converted() {
    add_one(&PICTURES_CONVERTED);
}

/// How many bytes of pictures the engine read to recognize a picture that it knows.
pub fn thread_picture_bytes_read() -> u64 {
    PICTURE_BYTES_READ.with(Cell::get)
}

pub(crate) fn record_picture_read(bytes: usize) {
    PICTURE_BYTES_READ.with(|count| count.set(count.get().saturating_add(bytes as u64)));
}

/// How many times a save copied the full document.
pub fn thread_documents_copied() -> u64 {
    DOCUMENTS_COPIED.with(Cell::get)
}

pub(crate) fn record_document_copied() {
    add_one(&DOCUMENTS_COPIED);
}

/// How many cells the save as HWPX visited to find the cells of each row.
pub fn thread_cells_visited_for_rows() -> u64 {
    CELLS_VISITED_FOR_ROWS.with(Cell::get)
}

pub(crate) fn record_cells_visited_for_rows(cells: usize) {
    CELLS_VISITED_FOR_ROWS.with(|count| count.set(count.get().saturating_add(cells as u64)));
}

/// How many times a parser copied all bytes of a file to read its parts.
pub fn thread_files_copied() -> u64 {
    FILES_COPIED.with(Cell::get)
}

pub(crate) fn record_file_copied() {
    add_one(&FILES_COPIED);
}

/// How many times a parser read a header or a section of an HWPX file from its start to its end.
pub fn thread_xml_passes() -> u64 {
    XML_PASSES.with(Cell::get)
}

pub(crate) fn record_xml_pass() {
    add_one(&XML_PASSES);
}
