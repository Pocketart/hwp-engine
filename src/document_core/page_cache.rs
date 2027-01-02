// The store has an entry for each page that it keeps. The entries know the page that was used before and after them.
// The order is in a Cell, because a search for the caret can read the store again while it reads it.
// The cost is an estimate of the bytes of the pages and their entries. Pages that a caller still has after the store gave
// them up, the allocator and the inner nodes of the BTreeMap are not in it.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::mem::size_of;

/// A picture that pages can share: its address and its size. The address is only a name here.
pub(crate) type SharedPicture = (usize, usize);

/// What a page needs in the store. Pages can share a picture, and then the store counts it one time.
#[derive(Clone, Default)]
pub(crate) struct Cost {
    pub(crate) own: usize,
    pub(crate) pictures: Vec<SharedPicture>,
}

impl From<usize> for Cost {
    fn from(own: usize) -> Self {
        let pictures = Vec::new();
        Self { own, pictures }
    }
}

impl Cost {
    fn add(&mut self, other: &Cost) {
        self.own = self.own.saturating_add(other.own);
        self.pictures.extend_from_slice(&other.pictures);
        self.pictures.sort_unstable();
        self.pictures.dedup();
    }

    /// The bytes if no other page has one of the pictures.
    fn alone(&self) -> usize {
        let pictures = self.pictures.iter().map(|picture| picture.1);
        pictures.fold(self.own, usize::saturating_add)
    }
}

struct Slot<T> {
    value: T,
    cost: Cost,
    older: Cell<Option<usize>>,
    newer: Cell<Option<usize>>,
}

pub(crate) struct PageCache<T> {
    slots: BTreeMap<usize, Slot<T>>,
    oldest: Cell<Option<usize>>,
    newest: Cell<Option<usize>>,
    retained: usize,
    limit: usize,
    /// The number of pages that have each picture.
    pictures: BTreeMap<SharedPicture, usize>,
    picture_bytes: usize,
    /// The limit for the pages together with their pictures.
    limit_with_pictures: usize,
    max_pages: usize,
}

impl<T> PageCache<T> {
    const SLOT_BYTES: usize = size_of::<(usize, Slot<T>)>();

    pub(crate) fn new(limit: usize) -> Self {
        Self::with_pictures(limit, limit)
    }

    pub(crate) fn with_pictures(limit: usize, limit_with_pictures: usize) -> Self {
        Self {
            slots: BTreeMap::new(),
            oldest: Cell::new(None),
            newest: Cell::new(None),
            retained: 0,
            limit,
            pictures: BTreeMap::new(),
            picture_bytes: 0,
            limit_with_pictures,
            max_pages: 0,
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, &T)> {
        self.slots.iter().map(|(&page, slot)| (page, &slot.value))
    }

    fn unlink(&self, slot: &Slot<T>) {
        let older = slot.older.take();
        let newer = slot.newer.take();
        if let Some(i) = older {
            self.slots[&i].newer.set(newer);
        } else {
            self.oldest.set(newer);
        }
        if let Some(i) = newer {
            self.slots[&i].older.set(older);
        } else {
            self.newest.set(older);
        }
    }

    fn append(&self, page: usize, slot: &Slot<T>) {
        let older = self.newest.replace(Some(page));
        slot.older.set(older);
        if let Some(i) = older {
            self.slots[&i].newer.set(Some(page));
        } else {
            self.oldest.set(Some(page));
        }
    }

    fn touch(&self, page: usize, slot: &Slot<T>) {
        if self.newest.get() != Some(page) {
            self.unlink(slot);
            self.append(page, slot);
        }
    }

    pub(crate) fn get(&self, page: usize) -> Option<&T> {
        let slot = self.slots.get(&page)?;
        self.touch(page, slot);
        Some(&slot.value)
    }

    fn has_place(&self, cost: &Cost) -> bool {
        cost.own <= self.limit && cost.alone() <= self.limit_with_pictures
    }

    fn charge(&mut self, cost: &Cost) {
        self.retained += cost.own;
        for picture in &cost.pictures {
            let pages = self.pictures.entry(*picture).or_insert(0);
            self.picture_bytes += if *pages == 0 { picture.1 } else { 0 };
            *pages += 1;
        }
    }

    fn refund(&mut self, cost: &Cost) {
        self.retained -= cost.own;
        for picture in &cost.pictures {
            let pages = self.pictures.get_mut(picture).expect("a page has it");
            *pages -= 1;
            if *pages == 0 {
                self.pictures.remove(picture);
                self.picture_bytes -= picture.1;
            }
        }
    }

    pub(crate) fn remove(&mut self, page: usize) -> Option<T> {
        let slot = self.slots.remove(&page)?;
        self.refund(&slot.cost);
        self.unlink(&slot);
        Some(slot.value)
    }

    pub(crate) fn remove_from(&mut self, from: usize) {
        while let Some((&page, _)) = self.slots.last_key_value() {
            if page < from {
                break;
            }
            self.remove(page);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.slots.clear();
        self.oldest.set(None);
        self.newest.set(None);
        self.pictures.clear();
        self.picture_bytes = 0;
        self.retained = 0;
    }

    pub(crate) fn set_max_pages(&mut self, max_pages: usize) {
        self.max_pages = max_pages;
        if max_pages != 0 {
            while self.slots.len() > max_pages {
                self.remove(self.oldest.get().expect("cached page has an owner"));
            }
        }
    }

    pub(crate) fn insert(&mut self, page: usize, value: T, payload: impl Into<Cost>) {
        let mut cost = Cost::from(Self::SLOT_BYTES);
        cost.add(&payload.into());
        self.insert_with_slot(page, value, cost);
    }

    fn insert_with_slot(&mut self, page: usize, value: T, cost: Cost) {
        self.remove(page);
        if !self.has_place(&cost) {
            return;
        }
        // The new page can share pictures with the oldest one, so it is in the sum before the store gives up a page.
        self.charge(&cost);
        while self.retained > self.limit
            || self.retained + self.picture_bytes > self.limit_with_pictures
            || (self.max_pages != 0 && self.slots.len() >= self.max_pages)
        {
            self.remove(self.oldest.get().expect("retained bytes have an owner"));
        }
        let slot = Slot {
            value,
            cost,
            older: Cell::new(None),
            newer: Cell::new(None),
        };
        self.append(page, &slot);
        self.slots.insert(page, slot);
    }

    /// An edit at the end of a line changes only the text of this line. The pictures of the page stay the same, and
    /// nobody visits the rest of the page again.
    pub(crate) fn edit<R>(
        &mut self,
        page: usize,
        edit: impl FnOnce(&mut T) -> Option<(R, usize, usize)>,
    ) -> Option<R> {
        let slot = self.slots.get_mut(&page)?;
        let (result, before, after) = edit(&mut slot.value)?;
        let own = (slot.cost.own - Self::SLOT_BYTES)
            .checked_sub(before)
            .and_then(|n| n.checked_add(after))
            .unwrap_or(usize::MAX);
        let pictures = slot.cost.pictures.clone();
        let value = self.remove(page)?;
        self.insert(page, value, Cost { own, pictures });
        Some(result)
    }
}

pub(crate) struct Variant<T> {
    #[cfg(feature = "wasm-api")]
    serial: u64,
    key: u16,
    value: T,
    cost: Cost,
}

pub(crate) type OutputCache<T> = PageCache<Vec<Variant<T>>>;

impl<T: Clone> OutputCache<T> {
    const VARIANTS: usize = 4;
    const STORAGE: usize = Self::VARIANTS * size_of::<Variant<T>>();

    pub(crate) fn get_variant(&self, page: usize, key: u16) -> Option<T> {
        let slot = self.slots.get(&page)?;
        let found = slot.value.iter().find(|v| v.key == key)?;
        self.touch(page, slot);
        Some(found.value.clone())
    }

    // Only certify a parsed JS object while the exact JSON is still present.
    // Options, re-insertion, font changes and eviction must all retire a match.
    #[cfg(feature = "wasm-api")]
    pub(crate) fn variant_serial(&self, page: usize, key: u16, max_bytes: usize) -> Option<u64> {
        let slot = self.slots.get(&page)?;
        let found = slot
            .value
            .iter()
            .find(|v| v.key == key && v.cost.own <= max_bytes)?;
        self.touch(page, slot);
        Some(found.serial)
    }

    fn cost_of(variants: &[Variant<T>]) -> Cost {
        let mut all = Cost::from(Self::SLOT_BYTES + Self::STORAGE);
        variants.iter().for_each(|v| all.add(&v.cost));
        all
    }

    // A page has at most 4 variants, and the store gives up all variants of a page together.
    // It makes no copy of a large JSON text that has no place in it.
    pub(crate) fn insert_variant(
        &mut self,
        page: usize,
        key: u16,
        value: &T,
        cost: impl Into<Cost>,
    ) {
        let cost = cost.into();
        let with = |variants: &[Variant<T>]| {
            let mut all = Self::cost_of(variants);
            all.add(&cost);
            all
        };
        if !self.has_place(&with(&[])) {
            self.retain_variants(page, |old| old != key);
            return;
        }
        let mut variants = self
            .remove(page)
            .unwrap_or_else(|| Vec::with_capacity(Self::VARIANTS));
        variants.retain(|v| v.key != key);
        while variants.len() >= Self::VARIANTS || !self.has_place(&with(&variants)) {
            variants.remove(0);
        }
        let all = with(&variants);
        variants.push(Variant {
            #[cfg(feature = "wasm-api")]
            serial: {
                use std::sync::atomic::{AtomicU64, Ordering};
                static NEXT: AtomicU64 = AtomicU64::new(1);
                NEXT.fetch_add(1, Ordering::Relaxed)
            },
            key,
            value: value.clone(),
            cost,
        });
        self.insert_with_slot(page, variants, all);
    }

    fn retain_variants(&mut self, page: usize, keep: impl Fn(u16) -> bool) {
        let Some(slot) = self.slots.get_mut(&page) else {
            return;
        };
        slot.value.retain(|v| keep(v.key));
        if slot.value.is_empty() {
            self.remove(page);
        } else {
            let remaining = Self::cost_of(&slot.value);
            let before = std::mem::replace(&mut slot.cost, remaining.clone());
            self.refund(&before);
            self.charge(&remaining);
        }
    }

    pub(crate) fn retain_from(&mut self, from: usize, keep: impl Fn(u16) -> bool) {
        let mut next = from;
        while let Some((&page, _)) = self.slots.range(next..).next() {
            self.retain_variants(page, &keep);
            let Some(after) = page.checked_add(1) else {
                break;
            };
            next = after;
        }
    }
}
