//! Copies the compressed data of an unchanged image into an HWPX file.
//!
//! An image must be decompressed one time to know that it is not damaged and not too large. The
//! source of the images keeps what this check found, so later saves do not repeat it.

use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;

use super::bin_data::{DeflatedZipEntry, MAX_BIN_DATA_BYTES};

/// The size and the checksum of the content, and the end of the compressed data.
#[derive(Debug, Clone, Copy)]
struct Checked {
    crc32: u32,
    uncompressed_size: u64,
    compressed_len: usize,
}

/// What the source of the images knows about each key. `None`: the data cannot be copied.
#[derive(Debug, Default)]
pub(crate) struct CheckedDeflate {
    entries: Mutex<HashMap<String, Option<Checked>>>,
}

impl CheckedDeflate {
    /// Gives the raw deflate data of `key`, if it is complete and its content is not larger than
    /// [`MAX_BIN_DATA_BYTES`]. `stored` reads the data. `expected` is the checksum and the size that
    /// the file has for the content.
    pub(crate) fn entry(
        &self,
        key: &str,
        stored: impl FnOnce() -> Option<Vec<u8>>,
        expected: Option<(u32, u64)>,
    ) -> Option<DeflatedZipEntry> {
        let known = self.lock().get(key).copied();
        if matches!(known, Some(None)) {
            return None;
        }
        let bytes = stored();
        let checked = match known.flatten() {
            Some(checked) => Some(checked),
            None => {
                let checked = bytes.as_deref().and_then(check).filter(|found| {
                    expected.is_none_or(|file| file == (found.crc32, found.uncompressed_size))
                });
                self.lock().insert(key.to_string(), checked);
                checked
            }
        };
        let (checked, mut compressed_bytes) = (checked?, bytes?);
        // The end marker of an HWPX entry is the end of the entry. HWP can have more bytes after it.
        if expected.is_none() {
            compressed_bytes.truncate(checked.compressed_len);
        }
        Some(DeflatedZipEntry {
            crc32: checked.crc32,
            uncompressed_size: checked.uncompressed_size,
            compressed_bytes,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Option<Checked>>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Decompresses `stored` and does not keep the content.
fn check(stored: &[u8]) -> Option<Checked> {
    crate::diagnostics::file_counters::record_image_decompressed();
    let mut inflated = flate2::CrcReader::new(flate2::read::DeflateDecoder::new(stored));
    let uncompressed_size = std::io::copy(
        &mut (&mut inflated).take(MAX_BIN_DATA_BYTES as u64 + 1),
        &mut std::io::sink(),
    )
    .ok()
    .filter(|size| *size <= MAX_BIN_DATA_BYTES as u64)?;
    let compressed_len = usize::try_from(inflated.get_ref().total_in())
        .ok()
        .filter(|len| (1..=stored.len()).contains(len))?;
    Some(Checked {
        crc32: inflated.crc().sum(),
        uncompressed_size,
        compressed_len,
    })
}
