//! The number of a paragraph that a link or a cross reference names.
//!
//! The number stays with the text when an edit divides a paragraph before its first letter, for example with a Return
//! before a heading, or joins it to an empty paragraph.

use super::Paragraph;

impl Paragraph {
    fn takes_number_of(&self, next: &Paragraph) -> bool {
        self.text.is_empty() && !next.text.is_empty() && next.instance_id().is_some()
    }

    /// After a division: `number` is the number before it.
    pub(super) fn give_number_with_text(&mut self, number: Option<u32>, next: &mut Paragraph) {
        if let Some(number) = number.filter(|_| self.text.is_empty() && !next.text.is_empty()) {
            next.set_instance_id(number);
            self.set_instance_id(0);
        }
    }

    /// The number that this paragraph loses if it takes the content of `next`. Undo needs it.
    pub(super) fn replaced_number(&self, next: &Paragraph) -> Option<u32> {
        let own = self.raw_header_extra.get(6..10)?;
        let own = u32::from_le_bytes([own[0], own[1], own[2], own[3]]);
        self.takes_number_of(next).then_some(own)
    }

    /// `merge_from` for an edit that joins two paragraphs of the document.
    pub(crate) fn join_next(&mut self, next: &Paragraph) -> usize {
        let number = next.instance_id().filter(|_| self.takes_number_of(next));
        let at = self.merge_from(next);
        if let Some(number) = number {
            self.set_instance_id(number);
        }
        at
    }
}
