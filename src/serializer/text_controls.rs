//! Control characters in the text of a paragraph that an HWP file cannot hold.
//!
//! In PARA_TEXT, most codes below 32 start a control of eight units. If the writer puts such a
//! code there as a letter, the reader takes the seven units after it for a part of the control.

use crate::model::paragraph::Paragraph;

/// The reader takes these codes as one letter or as a tab, which has its own case in the writer.
fn is_writable(ch: char) -> bool {
    ch >= ' '
        || matches!(
            ch,
            '\t' | '\n' | '\u{0018}' | '\u{0019}' | '\u{001E}' | '\u{001F}'
        )
}

/// A copy of the paragraph without the control characters that the writer cannot save, or
/// `None` if it has none. The formats, lines and fields move with the letters after them.
pub(super) fn without_unwritable_controls<S: crate::storage::Storage>(
    para: &Paragraph,
    storage: &S,
) -> Result<Option<Paragraph>, S::Error> {
    if para.text.chars().all(is_writable) {
        return Ok(None);
    }
    let mut clean = storage.clone_paragraph(para)?;
    let chars: Vec<char> = storage.collect(para.text.chars())?;
    if clean.char_offsets.len() != chars.len() {
        // A paragraph without the place of each letter has no positions to move.
        clean.text.retain(is_writable);
        return Ok(Some(clean));
    }
    // A new paragraph can have a count without its end mark. The deletion subtracts from it.
    clean.char_count = clean
        .char_count
        .max(para.char_offsets.last().map_or(0, |last| last + 1));
    let mut end = chars.len();
    while end > 0 {
        if is_writable(chars[end - 1]) {
            end -= 1;
            continue;
        }
        let start = chars[..end]
            .iter()
            .rposition(|&ch| is_writable(ch))
            .map_or(0, |last| last + 1);
        clean.delete_text_at(start, end - start);
        end = start;
    }
    Ok(Some(clean))
}
