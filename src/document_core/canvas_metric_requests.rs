//! Bounded source-side preparation. No font I/O and no paint-time document scan.
use super::kept_width_requests::{Entry, KeptWidthRequests};
use super::DocumentCore;
use crate::model::{control::Control, paragraph::Paragraph, shape::ShapeObject};
use crate::renderer::{
    canvas_text_font::CanvasTextFont,
    composer::compose_paragraph_for_metric_requests,
    layout::char_width_decisions_without_advances,
    style_resolver::ResolvedStyleSet,
    supplemental_metrics::{
        accepts_prepared_glyph_advance, MetricContext, MetricError, SupplementalMetric,
        SupplementalMetricSnapshot, MAX_SUPPLEMENTAL_ENTRIES, MAX_SUPPLEMENTAL_KEY_BYTES,
    },
    TextStyle,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Serialize)]
pub struct CanvasMetricRequest {
    pub key: String,
    pub cluster: String,
    pub font: String,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasMetricBatch {
    pub revision: u64,
    pub requests: Vec<CanvasMetricRequest>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewCanvasMetricBatch {
    pub revision: u64,
    pub requests: Vec<CanvasMetricRequest>,
    /// How many widths the document needs, with those that the engine has.
    pub needed: usize,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CanvasMetricReply {
    pub key: String,
    pub cluster: String,
    pub font: String,
    pub resolved_font: String,
    pub measured_advance_px: f64,
}

pub(super) struct PendingCanvasRequests {
    context: MetricContext,
    revision: u64,
    source: (u64, Vec<u64>, u64),
    entries: BTreeMap<String, Arc<Entry>>,
    /// Widths that the caller does not have to measure again.
    measured: Vec<SupplementalMetric>,
}

/// None: the browser cannot measure this style. The run keeps its portable layout.
fn request(style: &TextStyle, cluster: &str) -> Result<Option<CanvasMetricRequest>, MetricError> {
    crate::diagnostics::browser_width_counters::record_width_key();
    let font = CanvasTextFont::for_positioned_text(style, 0.0)
        .descriptor()
        .to_owned();
    // Validate the same style/scalar/descriptor contract before exposing a request.
    match SupplementalMetric::from_canvas_measurement(style, cluster, &font, font.clone(), 0.0) {
        Ok(metric) => Ok(Some(CanvasMetricRequest {
            key: metric.request_key(),
            cluster: cluster.into(),
            font,
        })),
        Err(MetricError::InvalidStyle) => Ok(None),
        Err(error) => Err(error),
    }
}

impl Entry {
    /// The width that the browser measured for this request.
    pub(super) fn answered(
        &self,
        reply: CanvasMetricReply,
    ) -> Result<SupplementalMetric, MetricError> {
        if reply.key != self.request.key
            || reply.font != self.request.font
            || reply.cluster != self.request.cluster
        {
            return Err(MetricError::InvalidDescriptor);
        }
        SupplementalMetric::from_canvas_measurement(
            &self.style,
            &reply.cluster,
            &reply.font,
            reply.resolved_font,
            reply.measured_advance_px,
        )
    }

    fn character(&self) -> Option<char> {
        // The collector accepted only clusters of one letter.
        self.request.cluster.chars().next()
    }
}

impl KeptWidthRequests {
    /// The letters of this paragraph that `snapshot` has no width for, without those of its tables and boxes.
    pub(super) fn new_letters(
        &mut self,
        paragraph: &Paragraph,
        styles: &ResolvedStyleSet,
        snapshot: &SupplementalMetricSnapshot,
    ) -> Result<Vec<Arc<Entry>>, MetricError> {
        let letters = Collector::new(styles, self).scan(paragraph, None)?;
        let mut keys = std::collections::BTreeSet::new();
        Ok((letters.iter())
            .filter(|entry| {
                let known = entry
                    .character()
                    .is_some_and(|ch| snapshot.known(&entry.style, ch).is_some());
                !known && keys.insert(&entry.request.key)
            })
            .cloned()
            .collect())
    }
}

struct Collector<'a> {
    styles: &'a ResolvedStyleSet,
    kept: &'a mut KeptWidthRequests,
    /// By the number of the entry.
    joined: Vec<bool>,
    entries: BTreeMap<String, Arc<Entry>>,
    work: usize,
    bytes: usize,
}
impl<'a> Collector<'a> {
    fn new(styles: &'a ResolvedStyleSet, kept: &'a mut KeptWidthRequests) -> Self {
        Self {
            styles,
            kept,
            joined: Vec::new(),
            entries: BTreeMap::new(),
            work: 0,
            bytes: 0,
        }
    }

    fn budget(&mut self, work: usize, depth: usize) -> Result<(), MetricError> {
        self.work = self.work.saturating_add(work);
        if self.work > 4 * 1024 * 1024 || depth > 128 {
            return Err(MetricError::LimitExceeded);
        }
        Ok(())
    }
    /// The entries of one paragraph, without its tables and boxes.
    fn scan(
        &mut self,
        para: &Paragraph,
        key: Option<u64>,
    ) -> Result<Arc<[Arc<Entry>]>, MetricError> {
        crate::diagnostics::browser_width_counters::record_width_paragraph();
        let mut list: Vec<Arc<Entry>> = Vec::new();
        let mut own_shapes = true;
        for line in compose_paragraph_for_metric_requests(para, self.styles).lines {
            for run in line.runs {
                own_shapes &= run.char_style_id == 0
                    || para
                        .char_shapes
                        .iter()
                        .any(|shape| shape.char_shape_id == run.char_style_id);
                // Markers/overlap have their own paint contracts, not ordinary text.
                if run.footnote_marker.is_some()
                    || run.char_overlap.is_some()
                    || run.display_text.is_some()
                    || run.supplemental_metrics_blocked
                {
                    continue;
                }
                let mut style = run.text_style(self.styles);
                style.supplemental_metrics = None;
                let decisions = char_width_decisions_without_advances(&run.text, &style);
                let mut slot = None;
                let mut index = 0;
                for cluster in run.text.graphemes(true) {
                    let count = cluster.chars().count();
                    let decision = &decisions[index];
                    index += count;
                    let ch = cluster.chars().next().unwrap();
                    if count != 1
                        || !accepts_prepared_glyph_advance(decision.width_source)
                        || decision.dash_leader
                        || ch.is_whitespace()
                        || ch.is_control()
                        || crate::renderer::enclosed_pua(ch).is_some()
                    {
                        continue;
                    }
                    let slot = *slot.get_or_insert_with(|| self.kept.style_slot(&style));
                    let answer = match self.kept.answer(slot, ch) {
                        Some(answer) => answer,
                        None => {
                            let request = request(&style, cluster)?;
                            self.kept.keep_answer(slot, ch, request)
                        }
                    };
                    if let Some(entry) = answer {
                        if !list.iter().any(|known| known.number == entry.number) {
                            list.push(entry);
                        }
                    }
                }
            }
        }
        let list: Arc<[_]> = list.into();
        if let Some(key) = key.filter(|_| own_shapes) {
            self.kept.keep(key, list.clone());
        }
        Ok(list)
    }

    fn join(&mut self, list: &[Arc<Entry>]) -> Result<(), MetricError> {
        for entry in list {
            if self.joined.len() <= entry.number {
                self.joined.resize(entry.number + 1, false);
            }
            if std::mem::replace(&mut self.joined[entry.number], true) {
                continue;
            }
            let CanvasMetricRequest { key, cluster, font } = &entry.request;
            if self.entries.contains_key(key) {
                continue;
            }
            self.bytes = self.bytes.saturating_add(
                key.len() + font.len() + cluster.len() + entry.style.font_family.len(),
            );
            if self.entries.len() >= MAX_SUPPLEMENTAL_ENTRIES
                || self.bytes > MAX_SUPPLEMENTAL_KEY_BYTES
            {
                return Err(MetricError::LimitExceeded);
            }
            self.entries.insert(key.clone(), entry.clone());
        }
        Ok(())
    }

    fn paragraphs(&mut self, paragraphs: &[Paragraph], depth: usize) -> Result<(), MetricError> {
        for para in paragraphs {
            self.budget(1 + para.text.len() + para.controls.len(), depth)?;
            let key = self.kept.key(para, self.styles);
            let list = match key.and_then(|key| self.kept.get(key)) {
                Some(list) => list,
                None => self.scan(para, key)?,
            };
            self.join(&list)?;
            for control in &para.controls {
                match control {
                    Control::Table(t) => {
                        if let Some(c) = &t.caption {
                            self.paragraphs(&c.paragraphs, depth + 1)?;
                        }
                        for cell in &t.cells {
                            self.paragraphs(&cell.paragraphs, depth + 1)?;
                        }
                    }
                    Control::Shape(s) => self.shape(s, depth + 1)?,
                    Control::Picture(p) => {
                        if let Some(c) = &p.caption {
                            self.paragraphs(&c.paragraphs, depth + 1)?;
                        }
                    }
                    Control::Equation(eq) => {
                        if let Some(c) = &eq.caption {
                            self.paragraphs(&c.paragraphs, depth + 1)?;
                        }
                    }
                    Control::Header(h) => self.paragraphs(&h.paragraphs, depth + 1)?,
                    Control::Footer(h) => self.paragraphs(&h.paragraphs, depth + 1)?,
                    Control::Footnote(n) => self.paragraphs(&n.paragraphs, depth + 1)?,
                    Control::Endnote(n) => self.paragraphs(&n.paragraphs, depth + 1)?,
                    Control::HiddenComment(c) => self.paragraphs(&c.paragraphs, depth + 1)?,
                    Control::Field(f) => self.paragraphs(&f.memo_paragraphs, depth + 1)?,
                    _ => {}
                }
            }
        }
        Ok(())
    }
    fn shape(&mut self, shape: &ShapeObject, depth: usize) -> Result<(), MetricError> {
        self.budget(1, depth)?;
        if let Some(drawing) = shape.drawing() {
            if let Some(t) = &drawing.text_box {
                self.paragraphs(&t.paragraphs, depth + 1)?;
            }
            if let Some(c) = &drawing.caption {
                self.paragraphs(&c.paragraphs, depth + 1)?;
            }
        }
        match shape {
            ShapeObject::Group(g) => {
                if let Some(c) = &g.caption {
                    self.paragraphs(&c.paragraphs, depth + 1)?;
                }
                for child in &g.children {
                    self.shape(child, depth + 1)?;
                }
            }
            ShapeObject::Picture(p) => {
                if let Some(c) = &p.caption {
                    self.paragraphs(&c.paragraphs, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl DocumentCore {
    /// `canvas_metrics_cover_paragraph` for a paragraph of the body.
    pub fn canvas_metrics_cover_body_paragraph(
        &self,
        context: MetricContext,
        section: usize,
        paragraph: usize,
    ) -> bool {
        self.canvas_metrics_cover_paragraph(context, section, paragraph, &[])
    }

    /// The caller has established that only the text of this paragraph changed. The path leads to a paragraph in a
    /// cell or a box, and it is empty for a paragraph of the body.
    /// Check the same requests the whole-document path would make, including
    /// off-screen lines. Text effects and control content have separate font
    /// providers and must go through full preparation.
    pub fn canvas_metrics_cover_paragraph(
        &self,
        context: MetricContext,
        section: usize,
        paragraph: usize,
        path: &[(usize, usize, usize)],
    ) -> bool {
        let Some(snapshot) = self
            .canvas_metrics
            .as_ref()
            .and_then(|s| s.prepared_snapshot(context))
        else {
            return false;
        };
        let para = if path.is_empty() {
            (self.document.sections.get(section)).and_then(|s| s.paragraphs.get(paragraph))
        } else {
            (self.resolve_paragraph_by_path(section, paragraph, path)).ok()
        };
        let Some(para) = para else {
            return false;
        };
        // Page visibility, page-side and column directives carry no text or paint
        // font of their own. The body edit leaves their attributes unchanged.
        let has_content_control = para.controls.iter().any(|control| {
            !matches!(
                control,
                Control::PageHide(_) | Control::PageNumCtrl(_) | Control::ColumnDef(_)
            )
        });
        if self.batch_mode || has_content_control || para.text.contains('\t') {
            return false;
        }
        // A continuous shadow can request a new paint glyph even if its
        // advance is already known. An implicit initial run uses style zero.
        if std::iter::once(0)
            .chain(para.char_shapes.iter().map(|r| r.char_shape_id))
            .any(|id| {
                self.document
                    .doc_info
                    .char_shapes
                    .get(id as usize)
                    .is_some_and(|s| s.shadow_type == 2)
            })
        {
            return false;
        }
        let mut kept = KeptWidthRequests::default();
        let mut collector = Collector::new(&self.styles, &mut kept);
        if collector.paragraphs(std::slice::from_ref(para), 0).is_err() {
            return false;
        }
        // The widths are off while no letter of the document needs one.
        (self.canvas_metrics_active() || collector.entries.is_empty())
            && collector.entries.values().all(|entry| {
                (entry.character()).is_some_and(|ch| snapshot.known(&entry.style, ch).is_some())
            })
    }

    /// Collect once per settled document revision, outside layout/paint.
    pub fn collect_canvas_metric_requests(
        &mut self,
        context: MetricContext,
    ) -> Result<CanvasMetricBatch, MetricError> {
        self.begin_canvas_metric_session(context)?;
        let entries = self.needed_canvas_metrics()?;
        let requests = entries.values().map(|e| e.request.clone()).collect();
        let revision = self.expect_canvas_metric_replies(context, entries, Vec::new())?;
        Ok(CanvasMetricBatch { revision, requests })
    }

    /// Like `collect_canvas_metric_requests`, but without the characters that have a width from this session. The
    /// caller must have the same fonts as at the last registration.
    ///
    /// When no request is left, there is nothing to register. Widths of deleted text can then stay until the next
    /// registration, because a layout without them gives the same pages.
    pub fn collect_new_canvas_metric_requests(
        &mut self,
        context: MetricContext,
    ) -> Result<NewCanvasMetricBatch, MetricError> {
        self.begin_canvas_metric_session(context)?;
        let entries = self.needed_canvas_metrics()?;
        let needed = entries.len();
        let session = self.canvas_metrics.as_mut().unwrap();
        session.pending = None;
        let snapshot = session.prepared_snapshot(context);
        let mut requests = Vec::new();
        let mut measured = Vec::new();
        for (key, entry) in &entries {
            let same_font = session.registered.get(key) == Some(&entry.request.font);
            let metric = snapshot
                .as_ref()
                .filter(|_| same_font)
                .and_then(|known| known.known(&entry.style, entry.character()?));
            match metric {
                Some(metric) => measured.push(Arc::unwrap_or_clone(metric)),
                None => requests.push(entry.request.clone()),
            }
        }
        let revision = if requests.is_empty() {
            if snapshot.is_none() {
                // The document needs no width. This is an answer too, for the check of one paragraph.
                self.register_canvas_metrics(context, Vec::new())?;
            }
            self.last_canvas_metric_ticket
        } else {
            self.expect_canvas_metric_replies(context, entries, measured)?
        };
        Ok(NewCanvasMetricBatch {
            revision,
            requests,
            needed,
        })
    }

    /// The characters of the full document that need a width. Only paragraphs that are new since the last call in this
    /// session are composed.
    fn needed_canvas_metrics(&mut self) -> Result<BTreeMap<String, Arc<Entry>>, MetricError> {
        let mut kept = std::mem::take(&mut self.canvas_metrics.as_mut().unwrap().kept);
        kept.start(&self.styles);
        let mut collector = Collector::new(&self.styles, &mut kept);
        let mut result = Ok(());
        for section in &self.document.sections {
            result = result.and_then(|()| collector.paragraphs(&section.paragraphs, 0));
            for master in &section.section_def.master_pages {
                result = result.and_then(|()| collector.paragraphs(&master.paragraphs, 0));
            }
        }
        let entries = collector.entries;
        if result.is_ok() {
            kept.finish();
        }
        self.canvas_metrics.as_mut().unwrap().kept = kept;
        result.map(|()| entries)
    }

    fn expect_canvas_metric_replies(
        &mut self,
        context: MetricContext,
        entries: BTreeMap<String, Arc<Entry>>,
        measured: Vec<SupplementalMetric>,
    ) -> Result<u64, MetricError> {
        let source = self.canvas_metric_source_revision();
        // Ticket numbers cross the WASM boundary as JavaScript numbers.
        const MAX_SAFE_TICKET: u64 = (1 << 53) - 1;
        let revision = self
            .last_canvas_metric_ticket
            .checked_add(1)
            .filter(|ticket| *ticket <= MAX_SAFE_TICKET)
            .ok_or(MetricError::LimitExceeded)?;
        self.last_canvas_metric_ticket = revision;
        self.canvas_metrics.as_mut().unwrap().pending = Some(PendingCanvasRequests {
            context,
            revision,
            source,
            entries,
            measured,
        });
        Ok(revision)
    }

    pub fn register_canvas_metric_replies(
        &mut self,
        context: MetricContext,
        revision: u64,
        replies: Vec<CanvasMetricReply>,
    ) -> Result<bool, MetricError> {
        if self.batch_mode {
            return Err(MetricError::EditInProgress);
        }
        let pending = self
            .canvas_metrics
            .as_ref()
            .and_then(|s| s.pending.as_ref())
            .ok_or(MetricError::ContextMismatch)?;
        if pending.context != context
            || pending.revision != revision
            || pending.source != self.canvas_metric_source_revision()
        {
            return Err(MetricError::ContextMismatch);
        }
        if replies.len() + pending.measured.len() != pending.entries.len() {
            return Err(MetricError::ContextMismatch);
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut entries = pending.measured.clone();
        for reply in replies {
            if !seen.insert(reply.key.clone()) {
                return Err(MetricError::DuplicateKey);
            }
            let entry = pending
                .entries
                .get(&reply.key)
                .ok_or(MetricError::ContextMismatch)?;
            entries.push(entry.answered(reply)?);
        }
        let changed = self.register_canvas_metrics(context, entries)?;
        let session = self.canvas_metrics.as_mut().unwrap();
        let pending = session.pending.take().unwrap();
        session.registered = (pending.entries.into_iter())
            .map(|(key, entry)| (key, entry.request.font.clone()))
            .collect();
        Ok(changed)
    }

    fn canvas_metric_source_revision(&self) -> (u64, Vec<u64>, u64) {
        (
            self.render_normalization.document_epoch,
            self.render_normalization.section_revisions.clone(),
            self.dpi.to_bits(),
        )
    }
}
