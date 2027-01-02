//! The bytes of a picture. The document, its pages and the converted form of the picture share them, because one picture
//! can have many megabytes and can be on each page.
use super::image_resolver::png_sampling;
use std::cell::{OnceCell, RefCell};
use std::ops::Deref;
use std::sync::{Arc, Weak};

pub(crate) enum PictureBytes<'a> {
    Borrowed(&'a [u8]),
    Shared(Arc<[u8]>),
}

impl PictureBytes<'_> {
    pub(crate) fn new(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self::Shared(bytes.into())
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn into_shared(self) -> Arc<[u8]> {
        match self {
            Self::Borrowed(bytes) => bytes.into(),
            Self::Shared(bytes) => bytes,
        }
    }
}

impl Deref for PictureBytes<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Self::Borrowed(bytes) => bytes,
            Self::Shared(bytes) => bytes,
        }
    }
}

impl AsRef<[u8]> for PictureBytes<'_> {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

/// Keeps the mark of [`png_sampling::preserve`] in bytes that have other owners.
pub(crate) fn preserve_png_sampling(source: &[u8], output: &mut Arc<[u8]>) {
    if png_sampling::loses_mark(source, output) {
        edit(output, |output| png_sampling::preserve(source, output));
    }
}

/// Changes a copy of the bytes. The other owners keep the old ones.
pub(crate) fn edit(bytes: &mut Arc<[u8]>, change: impl FnOnce(&mut Vec<u8>)) {
    let mut own = bytes.to_vec();
    change(&mut own);
    *bytes = own.into();
}

/// A picture in memory with the numbers that name its content. To find such a number, the engine reads all bytes of the
/// picture. Each layout of a page needs it again.
struct Known {
    bytes: Weak<[u8]>,
    number: OnceCell<u64>,
    #[cfg_attr(not(any(test, target_arch = "wasm32")), expect(dead_code))]
    digest: OnceCell<[u8; 32]>,
}

thread_local! {
    static KNOWN: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) };
}

const MOST_KNOWN: usize = 512;

/// Remembers the numbers of this picture from now on. Its bytes stay as they are while it is in memory, and no other
/// picture gets its place, because this list also names it.
pub(crate) fn remember(bytes: &Arc<[u8]>) {
    KNOWN.with_borrow_mut(|known| {
        if !known.iter().any(|item| item.is(bytes)) {
            known.retain(Known::is_in_memory);
            if known.len() == MOST_KNOWN {
                known.remove(0);
            }
            known.push(Known {
                bytes: Arc::downgrade(bytes),
                number: OnceCell::new(),
                digest: OnceCell::new(),
            });
        }
    });
}

impl Known {
    fn is(&self, bytes: &[u8]) -> bool {
        std::ptr::eq(self.bytes.as_ptr(), bytes)
    }

    fn is_in_memory(&self) -> bool {
        self.bytes.strong_count() > 0
    }
}

/// A number for the content, from `count` or from an earlier call for this picture.
pub(crate) fn content_number(bytes: &[u8], count: impl FnOnce(&[u8]) -> u64) -> u64 {
    KNOWN.with_borrow(|known| match known.iter().find(|item| item.is(bytes)) {
        Some(item) => *item.number.get_or_init(|| count(bytes)),
        None => count(bytes),
    })
}

/// The BLAKE3 digest of the content.
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) fn content_digest(bytes: &[u8]) -> [u8; 32] {
    let count = || *blake3::hash(bytes).as_bytes();
    KNOWN.with_borrow(|known| match known.iter().find(|item| item.is(bytes)) {
        Some(item) => *item.digest.get_or_init(count),
        None => count(),
    })
}

/// Gives the memory of the pictures of a closed document back. A document has it as its last field.
#[derive(Default)]
pub(crate) struct ForgetClosedPictures;

impl Drop for ForgetClosedPictures {
    fn drop(&mut self) {
        // The list is gone if the thread ends.
        let _ = KNOWN.try_with(|known| known.borrow_mut().retain(Known::is_in_memory));
        super::image_resolver::forget_old_conversions();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_reads_a_picture_one_time_while_it_is_in_memory() {
        let reads = std::cell::Cell::new(0);
        let number = |bytes: &[u8]| {
            content_number(bytes, |bytes| {
                reads.set(reads.get() + 1);
                bytes.iter().map(|byte| u64::from(*byte)).sum()
            })
        };
        let picture: Arc<[u8]> = vec![1, 2, 3].into();
        assert_eq!((number(&picture), number(&picture), reads.get()), (6, 6, 2));
        remember(&picture);
        remember(&picture);
        assert_eq!((number(&picture), number(&picture), reads.get()), (6, 6, 3));
        // A part of a picture, and a copy, have their own numbers.
        assert_eq!((number(&picture[..2]), number(&picture.to_vec())), (3, 6));
        assert_eq!(reads.get(), 5);
        assert_eq!(
            content_digest(&picture),
            *blake3::hash(&[1, 2, 3]).as_bytes()
        );

        let mut changed = Arc::clone(&picture);
        edit(&mut changed, |bytes| bytes.push(4));
        assert_eq!((number(&changed), number(&picture)), (10, 6));
    }

    #[test]
    fn a_closed_document_leaves_no_pictures() {
        let pictures: Vec<Arc<[u8]>> = (0..3).map(|n| vec![n; 9].into()).collect();
        pictures.iter().for_each(remember);
        assert_eq!(KNOWN.with_borrow(Vec::len), 3);
        drop((pictures, ForgetClosedPictures));
        assert_eq!(KNOWN.with_borrow(Vec::len), 0);
    }
}
