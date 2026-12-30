import { CanvasSupplementalMetricProvider } from './supplemental-text-metrics.ts';
import type { SupplementalMetricGeneration, SupplementalMetricRequest } from './supplemental-text-metrics.ts';

export interface BodyParagraphAddress {
  sectionIndex: number;
  paragraphIndex: number;
}

export interface CanvasMetricDocument {
  collectCanvasMetricRequests(document: number, fonts: number): string;
  /** Only the requests without a width from this session. `needed` counts all. */
  collectNewCanvasMetricRequests?(document: number, fonts: number): string;
  canvasMetricsCoverBodyParagraph?(document: number, fonts: number, section: number, paragraph: number): boolean;
  registerCanvasMetricReplies(document: number, fonts: number, revision: number, json: string): boolean;
  selectCanvasMetrics(enabled: boolean): boolean;
  canvasMetricsActive(): boolean;
  /** Frees the layout that `selectCanvasMetrics` keeps for the way back. */
  forgetKeptLayout?(): void;
  getCanvasPageFlowImageOps?(page: number): string;
  getCanvasPageOverlayImages?(page: number): string;
  getCanvasPageLayerTree(page: number, profile: string, omitFontBytes: boolean): string;
}

/** Async preparation belongs to a view revision, not an individual paint call. */
export class CanvasMetricSession {
  private provider = new CanvasSupplementalMetricProvider();
  private epoch = 0;
  private completedEpoch = -1;
  /** The document that has the widths of the last completed preparation. */
  private measured: CanvasMetricDocument | null = null;
  lastError: string | null = null;

  get prepared(): boolean { return this.epoch === this.completedEpoch; }

  invalidate(): void { this.epoch += 1; this.measured = null; this.provider.dispose(); }

  async prepare(
    doc: CanvasMetricDocument,
    generation: SupplementalMetricGeneration,
    backend: string,
    isCurrent: () => boolean,
    fontsReady: () => Promise<unknown>,
    createContext: () => Pick<CanvasRenderingContext2D, 'font' | 'measureText'> | null,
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
        this.lastError = null;
        this.completedEpoch = epoch;
        return selected || wasActive !== needed;
      }
      this.measured = null;
      const result = await this.provider.prepare(generation, batch.requests, fontsReady, createContext);
      if (stale() || result.status === 'stale') return false;
      const replies = result.metrics.map(({ key, cluster, font, resolvedFont, measuredAdvancePx }) =>
        ({ key, cluster, font, resolvedFont, measuredAdvancePx }));
      const registered = doc.registerCanvasMetricReplies(generation.document, generation.fonts, batch.revision, JSON.stringify(replies));
      const selected = doc.selectCanvasMetrics(needed);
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
}

/** A synchronous export transaction restores the view even if export fails.
 * Do not yield while portable pagination is selected. */
export function withPortableMetrics<T>(doc: CanvasMetricDocument | null, operation: () => T): T {
  const restore = doc?.canvasMetricsActive() ?? false;
  if (restore) doc!.selectCanvasMetrics(false);
  try { return operation(); }
  finally { if (restore) doc!.selectCanvasMetrics(true); }
}
