import { CanvasSupplementalMetricProvider } from './supplemental-text-metrics.ts';
import type { CanvasSupplementalMetric, MeasurementContext, SupplementalMetricGeneration,
  SupplementalMetricRequest } from './supplemental-text-metrics.ts';

export interface BodyParagraphAddress {
  sectionIndex: number;
  paragraphIndex: number;
}

/** The paragraph whose text an edit changed. */
export interface EditedParagraph extends BodyParagraphAddress {
  /** The path from the body paragraph to a paragraph in a cell or a box, as JSON. */
  cellPath?: string;
}

export interface CanvasMetricDocument {
  collectCanvasMetricRequests(document: number, fonts: number): string;
  /** Only the requests without a width from this session. `needed` counts all. */
  collectNewCanvasMetricRequests?(document: number, fonts: number): string;
  canvasMetricsCoverBodyParagraph?(document: number, fonts: number, section: number, paragraph: number): boolean;
  canvasMetricsCoverCellParagraph?(document: number, fonts: number, section: number, paragraph: number,
    cellPath: string): boolean;
  registerCanvasMetricReplies(document: number, fonts: number, revision: number, json: string): boolean;
  /** `source` measures the letters that an edit adds, before the engine makes lines of them. */
  setCanvasWidthSource?(source: ((requests: string) => string | null) | undefined): void;
  selectCanvasMetrics(enabled: boolean): boolean;
  canvasMetricsActive(): boolean;
  /** Frees the layout that `selectCanvasMetrics` keeps for the way back. */
  forgetKeptLayout?(): void;
  getCanvasPageFlowImageOps?(page: number): string;
  getCanvasPageOverlayImages?(page: number): string;
  getCanvasPageLayerTree(page: number, profile: string, omitFontBytes: boolean): string;
}

const toReplies = (metrics: readonly CanvasSupplementalMetric[]): string =>
  JSON.stringify(metrics.map(({ key, cluster, font, resolvedFont, measuredAdvancePx }) =>
    ({ key, cluster, font, resolvedFont, measuredAdvancePx })));

/** Async preparation belongs to a view revision, not an individual paint call. */
export class CanvasMetricSession {
  private provider = new CanvasSupplementalMetricProvider();
  private epoch = 0;
  private completedEpoch = -1;
  /** The document that has the widths of the last completed preparation. */
  private measured: CanvasMetricDocument | null = null;
  private supplied = false;
  lastError: string | null = null;

  get prepared(): boolean { return this.epoch === this.completedEpoch; }

  /** True one time after the engine asked for the widths of new letters. */
  takeSupplied(): boolean {
    const supplied = this.supplied;
    this.supplied = false;
    return supplied;
  }

  invalidate(): void { this.epoch += 1; this.measured = null; this.provider.dispose(); }

  async prepare(
    doc: CanvasMetricDocument,
    generation: SupplementalMetricGeneration,
    backend: string,
    isCurrent: () => boolean,
    fontsReady: () => Promise<unknown>,
    createContext: () => MeasurementContext | null,
    /** Without it, the engine gets the widths of new letters only after an edit. */
    fontsLoaded?: () => boolean,
  ): Promise<boolean> {
    const epoch = ++this.epoch;
    const stale = (): boolean => epoch !== this.epoch || !isCurrent();
    if (backend !== 'canvas2d') return doc.selectCanvasMetrics(false);
    this.provider.reset(generation);
    try {
      await fontsReady();
      if (stale()) return false;
      const wasActive = doc.canvasMetricsActive();
      // The engine keeps the widths of a session, so an edit measures only its new characters.
      const onlyNew = this.measured === doc && doc.collectNewCanvasMetricRequests !== undefined;
      const batch = JSON.parse(onlyNew
        ? doc.collectNewCanvasMetricRequests!(generation.document, generation.fonts)
        : doc.collectCanvasMetricRequests(generation.document, generation.fonts)) as {
        revision: number; requests: SupplementalMetricRequest[]; needed?: number;
      };
      const needed = (batch.needed ?? batch.requests.length) > 0;
      if (onlyNew && batch.requests.length === 0) {
        const selected = doc.selectCanvasMetrics(needed);
        this.supplyNewLetters(doc, generation, createContext, fontsLoaded);
        this.lastError = null;
        this.completedEpoch = epoch;
        return selected || wasActive !== needed;
      }
      this.measured = null;
      const result = await this.provider.prepare(generation, batch.requests, fontsReady, createContext);
      if (stale() || result.status === 'stale') return false;
      const registered = doc.registerCanvasMetricReplies(generation.document, generation.fonts, batch.revision,
        toReplies(result.metrics));
      const selected = doc.selectCanvasMetrics(needed);
      this.supplyNewLetters(doc, generation, createContext, fontsLoaded);
      this.lastError = null;
      this.completedEpoch = epoch;
      this.measured = doc;
      // A new empty snapshot has a new identity even when layout stayed portable.
      // Collection can itself retire an active session on a font-generation change.
      return selected || wasActive !== needed || (registered && needed);
    } catch (error) {
      if (stale()) return false;
      this.lastError = String(error);
      this.measured = null;
      const changed = doc.selectCanvasMetrics(false);
      console.warn('[Canvas metrics] portable fallback:', error);
      return changed;
    }
  }

  /**
   * Lets the engine ask for the width of a new letter during the edit. Without this, the letter first gets an
   * estimated width, and its real width then needs a new layout of the full document.
   */
  private supplyNewLetters(
    doc: CanvasMetricDocument,
    generation: SupplementalMetricGeneration,
    createContext: () => MeasurementContext | null,
    fontsLoaded?: () => boolean,
  ): void {
    if (!fontsLoaded || !doc.setCanvasWidthSource) return;
    let context: MeasurementContext | null = null;
    doc.setCanvasWidthSource(requests => {
      try {
        if (!fontsLoaded()) return null;
        context ??= createContext();
        const metrics = context && this.provider.measureNow(generation, JSON.parse(requests), context);
        if (!metrics) return null;
        this.supplied = true;
        return toReplies(metrics);
      } catch {
        // The preparation after the edit measures these letters again, and it reports the error.
        return null;
      }
    });
  }
}

/** A synchronous export transaction restores the view even if export fails.
 * Do not yield while portable pagination is selected. */
export function withPortableMetrics<T>(doc: CanvasMetricDocument | null, operation: () => T): T {
  const restore = doc?.canvasMetricsActive() ?? false;
  if (restore) doc!.selectCanvasMetrics(false);
  try { return operation(); }
  finally { if (restore) doc!.selectCanvasMetrics(true); }
}
