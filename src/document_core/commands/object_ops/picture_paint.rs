//! Changes of a picture that move nothing: its description, its colours, a flip, the crop in the same frame.
//!
//! A saved file has corrections for its saved layout, and an edit that can move text turns them off. These changes
//! keep them. Without that, a new description moved the pictures and the tables of some documents.

use crate::document_core::DocumentCore;
use crate::error::HwpError;
use crate::model::event::DocumentEvent;
use crate::model::image::Picture;

/// The properties that change only what the page shows in the frame of the picture, or nothing on the page.
const PAINT: [&str; 14] = [
    "description",
    "brightness",
    "contrast",
    "transparency",
    "effect",
    "borderColor",
    "horzFlip",
    "vertFlip",
    "cropLeft",
    "cropTop",
    "cropRight",
    "cropBottom",
    "sizeProtect",
    "locked",
];

/// `properties` is the answer to a question for the properties of the picture.
fn only_paints(properties: Result<String, HwpError>, change: &str) -> bool {
    let object = |json: &str| match serde_json::from_str(json) {
        Ok(serde_json::Value::Object(object)) => Some(object),
        _ => None,
    };
    let (Some(now), Some(change)) = (
        properties.ok().and_then(|json| object(&json)),
        object(change),
    ) else {
        return false;
    };
    change
        .iter()
        .all(|(key, value)| PAINT.contains(&key.as_str()) || now.get(key) == Some(value))
}

impl DocumentCore {
    /// Makes a change that only paints. `None` says that the change can move something, and nothing changed then.
    ///
    /// `properties` are the present ones. `address` has the paragraph and the control for the event, and `find` finds
    /// the picture.
    pub(super) fn paint_picture(
        &mut self,
        section_idx: usize,
        address: (usize, usize),
        properties: Result<String, HwpError>,
        change: &str,
        find: impl FnOnce(&mut Self) -> Result<&mut Picture, HwpError>,
    ) -> Option<String> {
        if !only_paints(properties, change) {
            return None;
        }
        let picture = find(self).ok()?;
        let locked = serde_json::from_str::<serde_json::Value>(change)
            .ok()
            .and_then(|change| change["locked"].as_bool());
        if let Some(locked) = locked {
            picture.set_locked(locked);
        }
        Self::apply_picture_props_inner(picture, change);
        self.begin_paint_only_edit(section_idx, true);
        self.document.sections[section_idx].raw_stream = None;
        self.mark_section_dirty(section_idx);
        self.invalidate_page_tree_cache();
        self.paginate_if_needed();
        self.end_paint_only_edit();
        self.event_log.push(DocumentEvent::PictureResized {
            section: section_idx,
            para: address.0,
            ctrl: address.1,
        });
        Some("{\"ok\":true}".to_owned())
    }
}
