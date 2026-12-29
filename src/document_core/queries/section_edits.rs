//! What the last layout of each section used, and whether each edit since then named its place.

/// `true` says that the last layout used the rules for the saved layout, and that since then only
/// edits with a known place followed. An edit without a place makes it `false`.
#[derive(Default)]
pub(crate) struct SectionEdits(Vec<bool>);

impl SectionEdits {
    fn saved_rules(&mut self, section: usize) -> &mut bool {
        if self.0.len() <= section {
            self.0.resize(section + 1, false);
        }
        &mut self.0[section]
    }

    /// Something changed, and the place is not known.
    pub(crate) fn forget(&mut self, section: usize) {
        *self.saved_rules(section) = false;
    }

    pub(crate) fn forget_all(&mut self) {
        self.0.clear();
    }

    /// The functions that an edit with a place calls forget the place. Thus the edit takes this
    /// value before, and gives it back with `restore`.
    pub(crate) fn uses_saved_rules(&mut self, section: usize) -> bool {
        *self.saved_rules(section)
    }

    pub(crate) fn restore(&mut self, section: usize, saved_rules: bool) {
        *self.saved_rules(section) = saved_rules;
    }

    /// Call this when the pages of the section belong to its paragraphs.
    pub(crate) fn laid_out(&mut self, section: usize, saved_rules: bool) {
        *self.saved_rules(section) = saved_rules;
    }
}
