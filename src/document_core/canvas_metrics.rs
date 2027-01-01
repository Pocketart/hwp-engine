//! Backend-bound metric ownership. Font data is render state, never document IR.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::error::HwpError;
use crate::model::paragraph::Paragraph;
use crate::renderer::style_resolver::ResolvedStyleSet;
use crate::renderer::supplemental_metrics::{
    MetricBackend, MetricContext, MetricError, SupplementalMetric, SupplementalMetricSnapshot,
    SupplementalMetricStore,
};

use super::canvas_metric_requests::{CanvasMetricReply, CanvasMetricRequest};
use super::DocumentCore;

/// Measures letters at once. None: the browser cannot answer now, for example because a font still loads.
#[cfg(not(target_arch = "wasm32"))]
pub type CanvasWidthSource =
    Box<dyn FnMut(&[CanvasMetricRequest]) -> Option<Vec<CanvasMetricReply>> + Send>;
/// A function of the browser stays in its thread.
#[cfg(target_arch = "wasm32")]
pub type CanvasWidthSource =
    Box<dyn FnMut(&[CanvasMetricRequest]) -> Option<Vec<CanvasMetricReply>>>;

pub(crate) struct CanvasMetricSession {
    context: MetricContext,
    store: SupplementalMetricStore,
    enabled: bool,
    source: Option<CanvasWidthSource>,
    pub(super) pending: Option<super::canvas_metric_requests::PendingCanvasRequests>,
    /// The font of each request that the store has a width for.
    pub(super) registered: BTreeMap<String, String>,
    pub(super) kept: super::kept_width_requests::KeptWidthRequests,
}

impl CanvasMetricSession {
    pub(super) fn prepared_snapshot(
        &self,
        context: MetricContext,
    ) -> Option<Arc<SupplementalMetricSnapshot>> {
        if self.context != context || self.pending.is_some() {
            return None;
        }
        self.store.snapshot()
    }

    /// Gives each new letter of an edited paragraph its width before the paragraph gets its lines. No layout asked for
    /// these letters before, so all other lines and pages stay correct. Without an answer, the letters get their widths
    /// after the edit, with a new layout of the full document.
    fn supply_new_letters(&mut self, paragraph: &Paragraph, styles: &ResolvedStyleSet) {
        let (Some(snapshot), Some(source)) = (self.store.snapshot(), self.source.as_mut()) else {
            return;
        };
        let in_use = styles.supplemental_metrics.as_ref();
        if !in_use.is_some_and(|used| Arc::ptr_eq(used, &snapshot)) {
            return;
        }
        let Ok(entries) = self.kept.new_letters(paragraph, styles, &snapshot) else {
            return;
        };
        if entries.is_empty() {
            return;
        }
        let requests: Vec<_> = entries.iter().map(|entry| entry.request.clone()).collect();
        let Some(replies) = source(&requests).filter(|replies| replies.len() == entries.len())
        else {
            return;
        };
        let metrics: Result<Vec<_>, _> = (entries.iter().zip(replies))
            .map(|(entry, reply)| entry.answered(reply))
            .collect();
        if metrics.is_ok_and(|metrics| snapshot.add(metrics)) {
            let answered = entries.iter().map(|entry| &entry.request);
            self.registered
                .extend(answered.map(|request| (request.key.clone(), request.font.clone())));
        }
    }

    pub(crate) fn active_snapshot(&self) -> Option<Arc<SupplementalMetricSnapshot>> {
        self.enabled.then(|| self.store.snapshot()).flatten()
    }
}

impl DocumentCore {
    /// `source` measures a letter that an edit adds. It stays until the session gets another context.
    pub fn set_canvas_width_source(&mut self, source: Option<CanvasWidthSource>) {
        if let Some(session) = self.canvas_metrics.as_mut() {
            session.source = source;
        }
    }

    /// Call it after an edit changed the text of a paragraph, and before the paragraph gets its lines.
    pub(crate) fn supply_widths_of_new_letters(
        &mut self,
        paragraph: impl FnOnce(&Self) -> Option<&Paragraph>,
    ) {
        let ready = |session: &mut CanvasMetricSession| session.enabled && session.source.is_some();
        let Some(mut session) = self.canvas_metrics.take_if(ready) else {
            return;
        };
        if let Some(paragraph) = paragraph(self) {
            session.supply_new_letters(paragraph, &self.styles);
        }
        self.canvas_metrics = Some(session);
    }

    /// Bind the renderer's document/font generation. Changing context discards
    /// old measurements before restoring portable pagination. Repeating it is a no-op.
    pub fn begin_canvas_metric_session(
        &mut self,
        context: MetricContext,
    ) -> Result<(), MetricError> {
        if self.batch_mode {
            return Err(MetricError::EditInProgress);
        }
        if context.backend != MetricBackend::Canvas2d {
            return Err(MetricError::ContextMismatch);
        }
        if self
            .canvas_metrics
            .as_ref()
            .is_some_and(|s| s.context == context)
        {
            return Ok(());
        }
        let was_active = self.canvas_metrics_active();
        self.canvas_metrics = Some(CanvasMetricSession {
            context,
            store: SupplementalMetricStore::new(context),
            enabled: false,
            source: None,
            pending: None,
            registered: BTreeMap::new(),
            kept: Default::default(),
        }); // dropping the old owner invalidates retained TextStyles too
        self.styles.supplemental_metrics = None;
        if was_active {
            self.rebuild_derived_state();
        }
        Ok(())
    }

    /// Validate the whole batch before publishing. Unchanged data does not cause
    /// another pagination pass. Registration alone does not select Canvas2D.
    pub fn register_canvas_metrics(
        &mut self,
        context: MetricContext,
        entries: Vec<SupplementalMetric>,
    ) -> Result<bool, MetricError> {
        if self.batch_mode {
            return Err(MetricError::EditInProgress);
        }
        let session = self
            .canvas_metrics
            .as_mut()
            .ok_or(MetricError::ContextMismatch)?;
        let before = session.store.snapshot();
        session.store.replace(context, entries)?;
        session.registered.clear();
        let after = session.store.snapshot();
        let changed = match (&before, &after) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (None, None) => false,
            _ => true,
        };
        if changed && session.enabled {
            self.rebuild_derived_state();
        }
        Ok(changed)
    }

    /// Switch the whole layout context, not just the painter. Portable exports
    /// must use false; a Canvas2D view may restore true after the export ends.
    pub fn select_canvas_metrics(&mut self, enabled: bool) -> Result<bool, MetricError> {
        if self.batch_mode {
            return Err(MetricError::EditInProgress);
        }
        let Some(session) = self.canvas_metrics.as_mut() else {
            return if enabled {
                Err(MetricError::ContextMismatch)
            } else {
                Ok(false)
            };
        };
        if enabled && session.store.snapshot().is_none() {
            return Err(MetricError::ContextMismatch);
        }
        if session.enabled == enabled {
            return Ok(false);
        }
        session.enabled = enabled;
        self.change_layout_widths();
        Ok(true)
    }

    pub fn canvas_metrics_active(&self) -> bool {
        self.canvas_metrics.as_ref().is_some_and(|s| s.enabled)
    }

    /// Do not export positions derived from Canvas's implicit fallback to a
    /// backend that cannot paint that same source. Caller must select portable
    /// metrics (and thus rebuild pagination) before enumerating export pages.
    pub(crate) fn require_portable_metrics(&self) -> Result<(), HwpError> {
        if self.canvas_metrics_active() {
            return Err(HwpError::RenderError(
                "Canvas2D supplemental metrics are active; select portable metrics before exporting"
                    .into(),
            ));
        }
        Ok(())
    }
}
