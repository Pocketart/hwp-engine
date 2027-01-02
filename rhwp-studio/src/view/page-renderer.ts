import { WasmBridge, type DeferredFocusedPagePatch } from '@/core/wasm-bridge';
import type { LayerRenderProfile, PageLayerTree } from '@/core/types';
import type { FontDecisionTraceRecordV1 } from '@/core/font-decision-trace';
import { CanvasKitImageCapacityError } from './canvaskit/browser-image-decoder.ts';
import type {
  CanvasKitFontDecisionEvidence,
  CanvasKitLayerRenderer,
  CanvasKitRenderDiagnostics,
} from './canvaskit-renderer';
import {
  flowImageOpsFromNarrowQuery,
  visibleFlowImageBbox,
  type FlowImagePaintOp,
} from './flow-image-clip';
import { FlowImageUrlCache } from './flow-image-url-cache';
import { imageCropSelectionIsEmpty, imageCropSourceRect } from './image-crop-scale.ts';
import { magnificationFiltering } from './image-sampling.ts';
import {
  drawPageMarginGuides,
  shouldDrawPageMarginGuides,
  type PageMarginGuideEdges,
  type PageSpaceRect,
} from './page-margin-guides';
import type { RenderBackend } from './render-backend';

/** What the editor must know about a page before it paints it. The engine counts it. */
interface LayerPlaneSummary {
  hasBehind: boolean;
  hasFront: boolean;
  imageCount: number;
  /** The previews of charts and OLE objects */
  rawSvgCount: number;
  flowImageCount: number;
  flowRawSvgCount: number;
  flowStaticCount: number;
  /** A filled shape is below a picture of the text. Then the picture cannot have its own canvas: the fill would hide it. */
  flowStaticOccluded: boolean;
  pageBackgroundCss: string | null;
  /** The background has a gradient or a picture, so a color of CSS cannot show it. */
  pageBackgroundComplex: boolean;
  /** Another text if a value above or a picture behind or in front of the text changes */
  signature: string;
}

export interface PageRenderContext {
  reason?: 'text-edit' | 'unknown';
  allowStaticOverlayReuse?: boolean;
  focusedPagePatch?: DeferredFocusedPagePatch;
}

export interface PageRenderResult {
  needsTextEditStaticLayerVerification: boolean;
  renderedCanvas?: HTMLCanvasElement;
}

type OverlayLayerKind = 'background' | 'behind' | 'front';
type StaticCanvasLayerKind = OverlayLayerKind | 'flow-static';
type Plane = StaticCanvasLayerKind | 'flow' | 'flow-dynamic';

interface LayerSummaryCacheEntry {
  key: string;
  summary: LayerPlaneSummary;
}

/** A canvas that does not show all its pictures, because the browser still loads them */
interface UnfinishedPaint {
  images: HTMLImageElement[];
  plane: Plane;
  renderScale: number;
}

/** If a picture needs more time, the page shows the other pictures after this time. */
const SHOW_LOADED_PICTURES_AFTER_MS = 1500;

export class PageRenderer {
  private unfinishedPaints = new WeakMap<HTMLCanvasElement, UnfinishedPaint>();
  /** The pages that wait for pictures, each with the timer of its first repaint */
  private waitingPages = new Map<number, ReturnType<typeof setTimeout>>();
  private layerSummaryCache = new Map<number, LayerSummaryCacheEntry>();
  /** zoom과 무관한 페이지별 Canvas surface 상한. 문서/revision 경계에서만 무효화한다. */
  private surfaceLayerCountCache = new Map<number, number>();
  /** The counts from before the last edit, for pages that are not on the screen. */
  private earlierSurfaceLayerCounts = new Map<number, number>();
  private canvaskitDiagnosticsByPage = new Map<number, CanvasKitRenderDiagnostics>();
  /**
   * DOM flow 그림의 신원 키별 object URL (Task #3315).
   *
   * 키가 내용에서 유도되므로 스스로 무효화된다 — 편집 때 비우지 않는다. 문서 경계는
   * `beginDocument` 가 가른다.
   */
  private flowImageUrls = new FlowImageUrlCache();
  private flowSplitSupported: boolean | null = null;
  private pageMarginGuideEdges: PageMarginGuideEdges = 'both';

  constructor(
    private wasm: WasmBridge,
    private backend: RenderBackend = 'canvas2d',
    private renderProfile: LayerRenderProfile = 'screen',
    private canvaskitRenderer: CanvasKitLayerRenderer | null = null,
  ) {}

  configure(
    backend: RenderBackend,
    renderProfile: LayerRenderProfile,
    canvaskitRenderer: CanvasKitLayerRenderer | null,
    preserveCanvasKitDiagnostics = false,
  ): boolean {
    const changed =
      this.backend !== backend
      || this.renderProfile !== renderProfile
      || this.canvaskitRenderer !== canvaskitRenderer;
    if (!changed) return false;

    this.cancelAll();
    if (!preserveCanvasKitDiagnostics) this.releaseAllPageDiagnostics();
    this.layerSummaryCache.clear();
    this.surfaceLayerCountCache.clear();
    this.earlierSurfaceLayerCounts.clear();
    this.backend = backend;
    this.renderProfile = renderProfile;
    this.canvaskitRenderer = canvaskitRenderer;
    return true;
  }

  setPageMarginGuideEdges(edges: PageMarginGuideEdges): boolean {
    if (this.pageMarginGuideEdges === edges) return false;
    this.pageMarginGuideEdges = edges;
    return true;
  }

  /** Another document opens. The browser keeps the pictures of the old one until this releases them. */
  beginDocument(): void {
    this.flowImageUrls.beginDocument({
      digest: this.wasm.documentDigest,
      generation: this.wasm.documentGeneration,
    });
    this.surfaceLayerCountCache.clear();
    this.earlierSurfaceLayerCounts.clear();
  }

  invalidateDocumentRevision(): void {
    this.cancelAll();
    this.releaseAllPageDiagnostics();
    this.layerSummaryCache.clear();
    this.putSurfaceLayerCountsAside();
    // [#3315] object URL 캐시는 여기서 비우지 않는다. 이 메서드는 renderer decision key 에
    // 묶여 있어 같은 문서를 편집할 때마다 불리므로, 여기서 비우면 캐시가 매 키 입력에 수 MB 를
    // 다시 읽는다 — 캐시가 없는 것과 같아진다. 문서 경계는 `beginDocument` 가 가른다.
  }

  /** 페이지를 Canvas에 렌더링한다 (renderScale = zoom × DPR) */
  renderPage(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    displayScale: number,
    dpr: number,
    context: PageRenderContext = {},
    preparedTree?: PageLayerTree,
  ): PageRenderResult {
    if (this.backend === 'canvaskit') {
      this.layerSummaryCache.delete(pageIdx);
      this.surfaceLayerCountCache.set(pageIdx, 1);
      const renderedCanvas = this.renderPageCanvasKit(pageIdx, canvas, renderScale, displayScale, preparedTree);
      return { needsTextEditStaticLayerVerification: false, renderedCanvas };
    }

    if (
      context.reason === 'text-edit'
      && context.focusedPagePatch?.pageIndex === pageIdx
      && this.renderFocusedPagePatch(pageIdx, canvas, renderScale, displayScale, context)
    ) {
      return { needsTextEditStaticLayerVerification: false };
    }

    const layers = this.getLayerPlaneSummary(pageIdx, canvas, renderScale, context);
    this.surfaceLayerCountCache.set(pageIdx, this.canvasSurfaceLayerCount(layers));
    const preferStaticFlow = this.shouldSplitStaticFlow(layers);
    let reuseStaticFlow = this.renderFlowCanvas(pageIdx, canvas, renderScale, preferStaticFlow);
    // 좁은 DOM 질의는 Screen payload만 제공한다. 다른 프로필은 같은
    // 프로필의 static canvas에서 색 전달·표본 정책까지 함께 소비한다.
    const flowImages = this.renderProfile === 'screen' && reuseStaticFlow && layers.flowImageCount > 0
      ? this.getFlowImagePaintOps(pageIdx)
      : [];
    const usesDomFlowImages =
      reuseStaticFlow &&
      layers.flowRawSvgCount === 0 &&
      flowImages.length === layers.flowImageCount &&
      flowImages.length > 0 &&
      // [#5780] 그라데이션/이미지 쪽 배경은 DIV 로 못 싣는다 — Background plane 을
      // 포함하는 flow-static canvas 갈래로 폴백한다.
      !layers.pageBackgroundComplex;

    // 다층 layer 모드.
    // 1) 본문 Canvas 는 'flow' 필터로 BehindText/InFrontOfText plane 제외
    // 2) behind/front plane 은 같은 부모 컨테이너에 별도 canvas layer 로 합성
    this.drawMarginGuides(pageIdx, canvas, renderScale, undefined, displayScale);
    try {
      this.applyOverlays(
        pageIdx,
        canvas,
        renderScale,
        dpr,
        context,
        layers,
        reuseStaticFlow,
        usesDomFlowImages ? flowImages : [],
      );
    } catch (error) {
      if (!reuseStaticFlow) throw error;
      this.flowSplitSupported = false;
      this.surfaceLayerCountCache.clear();
      canvas.parentElement && this.removeOverlayLayer(canvas.parentElement, pageIdx, 'flow-static');
      reuseStaticFlow = false;
      this.paint(pageIdx, canvas, renderScale, 'flow');
      this.drawMarginGuides(pageIdx, canvas, renderScale, undefined, displayScale);
      this.applyOverlays(pageIdx, canvas, renderScale, dpr, context, layers, false, []);
    }
    this.rememberLayerPlaneSummary(pageIdx, canvas, renderScale, layers);
    this.showPicturesWhenLoaded(pageIdx, canvas, displayScale);
    return {
      needsTextEditStaticLayerVerification:
        context.reason === 'text-edit' &&
        context.allowStaticOverlayReuse === true &&
        ((reuseStaticFlow && !usesDomFlowImages) || layers.hasBehind || layers.hasFront),
    };
  }

  getBackend(): RenderBackend {
    return this.backend;
  }

  getRenderProfile(): LayerRenderProfile {
    return this.renderProfile;
  }

  /** 본문뿐 아니라 쪽 배경의 그림도 포함하며, 확인할 수 없으면 null을 반환한다. */
  hasRasterContent(pageIdx: number): boolean | null {
    const layers = this.layerSummaryCache.get(pageIdx)?.summary
      ?? this.readLayerPlaneSummary(pageIdx);
    if (layers.signature === 'empty') return null;
    return layers.imageCount > 0 || layers.rawSvgCount > 0 || layers.pageBackgroundComplex;
  }

  /**
   * 해당 페이지가 만들 수 있는 Canvas surface 수를 콘텐츠 plane 구성에서 계산한다.
   * 아직 렌더하지 않은 retained 페이지도 전역 예산에 넣을 수 있도록 zoom과 독립적으로 캐시한다.
   */
  getCanvasSurfaceLayerCount(pageIdx: number, onScreen = true): number {
    if (this.backend === 'canvaskit') return 1;
    const cached = this.surfaceLayerCountCache.get(pageIdx)
      // The exact count needs a layout of the page. It waits until the page is drawn, so that it does not stop
      // the letter that a person types. The count is only for the memory budget.
      ?? (onScreen ? undefined : this.earlierSurfaceLayerCounts.get(pageIdx));
    if (cached !== undefined) return cached;

    const layerCount = this.canvasSurfaceLayerCount(this.readLayerPlaneSummary(pageIdx));
    this.surfaceLayerCountCache.set(pageIdx, layerCount);
    return layerCount;
  }

  private canvasSurfaceLayerCount(layers: LayerPlaneSummary): number {
    return 1
      + (this.shouldSplitStaticFlow(layers) ? 1 : 0)
      + (layers.hasBehind ? 2 : 0)
      + (layers.hasFront ? 1 : 0);
  }

  getCanvasKitRenderDiagnostics(pageIdx: number): CanvasKitRenderDiagnostics | null {
    const diagnostics = this.canvaskitDiagnosticsByPage.get(pageIdx);
    if (!diagnostics) return null;
    return {
      ...diagnostics,
      lastUnsupportedOps: [...diagnostics.lastUnsupportedOps],
      lastExpectedUnsupportedOps: [...diagnostics.lastExpectedUnsupportedOps],
      lastUnexpectedUnsupportedOps: [...diagnostics.lastUnexpectedUnsupportedOps],
      readinessBlockers: [...diagnostics.readinessBlockers],
      replayFeatureCounts: { ...diagnostics.replayFeatureCounts },
    };
  }

  /** DEV baseline용 renderer-global counter의 최신 snapshot을 반환한다. */
  getCurrentCanvasKitRenderDiagnostics(): CanvasKitRenderDiagnostics | null {
    if (!this.canvaskitRenderer) return null;
    const diagnostics = this.canvaskitRenderer.diagnostics();
    return {
      ...diagnostics,
      lastUnsupportedOps: [...diagnostics.lastUnsupportedOps],
      lastExpectedUnsupportedOps: [...diagnostics.lastExpectedUnsupportedOps],
      lastUnexpectedUnsupportedOps: [...diagnostics.lastUnexpectedUnsupportedOps],
      readinessBlockers: [...diagnostics.readinessBlockers],
      replayFeatureCounts: { ...diagnostics.replayFeatureCounts },
    };
  }

  getCanvasKitFontDecisionEvidence(
    pageIndex: number,
    record: FontDecisionTraceRecordV1,
  ): CanvasKitFontDecisionEvidence | null {
    const diagnostics = this.canvaskitDiagnosticsByPage.get(pageIndex);
    if (!diagnostics) return null;
    return this.canvaskitRenderer?.fontDecisionEvidence(
      record,
      diagnostics.replayFeatureCounts.glyphRuns > 0,
    ) ?? null;
  }

  releasePageDiagnostics(pageIdx: number): void {
    this.canvaskitDiagnosticsByPage.delete(pageIdx);
  }

  releaseAllPageDiagnostics(): void {
    this.canvaskitDiagnosticsByPage.clear();
  }

  /** Only a page that shows all its pictures can be kept for later. */
  isPageSurfaceComplete(parent: HTMLElement, pageIdx: number): boolean {
    if (this.waitingPages.has(pageIdx)) return false;
    return Array.from(
      parent.querySelectorAll<HTMLImageElement>(
        `[data-rhwp-overlay-page="${pageIdx}"] img`,
      ),
    ).every(image => image.complete && image.naturalWidth > 0);
  }

  /** main Canvas와 해당 page overlay를 현재 DOM 순서 그대로 분리한다. */
  detachPageSurfaceElements(
    parent: HTMLElement,
    pageIdx: number,
    mainCanvas: HTMLCanvasElement,
  ): HTMLElement[] {
    const page = String(pageIdx);
    const elements = Array.from(parent.children).filter((element): element is HTMLElement => (
      element === mainCanvas
      || (element instanceof HTMLElement && element.dataset.rhwpOverlayPage === page)
    ));
    for (const element of elements) element.remove();
    return elements;
  }

  attachPageSurfaceElements(parent: HTMLElement, elements: readonly HTMLElement[]): void {
    for (const element of elements) parent.appendChild(element);
  }

  prepareCanvasKitPageResources(pageIdx: number): { tree: PageLayerTree; pending: Promise<void> | null } {
    if (!this.canvaskitRenderer) throw new Error('CanvasKit renderer가 초기화되지 않았습니다');
    const tree = this.wasm.getPageLayerTreeObject(pageIdx, this.renderProfile, { forScreenReplay: true });
    const pending = this.canvaskitRenderer.preparePageResources(
      tree, key => this.wasm.getSourceImageBytes(key), this.wasm.documentGeneration,
      true, // wasm-bindgen transfers a new Uint8Array, exclusively owned by this replay.
    );
    return { tree, pending };
  }

  private renderPageCanvasKit(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    displayScale: number,
    preparedTree?: PageLayerTree,
  ): HTMLCanvasElement {
    this.canvaskitDiagnosticsByPage.delete(pageIdx);
    if (!this.canvaskitRenderer) {
      throw new Error('CanvasKit renderer가 초기화되지 않았습니다');
    }

    const parent = canvas.parentElement;
    const canvasChildIndex = parent
      ? Array.prototype.indexOf.call(parent.children, canvas)
      : -1;
    if (parent) {
      this.removePageLayers(parent, pageIdx);
    }

    let renderStarted = false;
    try {
      const pageInfo = this.wasm.getPageInfo(pageIdx);
      const tree = preparedTree ?? this.wasm.getPageLayerTreeObject(pageIdx, this.renderProfile, { forScreenReplay: true });
      // 인쇄 종이는 원본 조판 상자와 다를 수 있다. Canvas2D와 같은 공통
      // paint 결과의 크기를 소비하고, 편집·여백 정보는 원본 pageInfo로 유지한다.
      const width = Math.max(1, Math.ceil(tree.pageWidth * renderScale));
      const height = Math.max(1, Math.ceil(tree.pageHeight * renderScale));
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
      renderStarted = true;
      const renderedCanvas = this.canvaskitRenderer.renderPage(
        tree,
        canvas,
        renderScale,
        pageInfo,
        key => this.wasm.getSourceFontBytes(key),
        this.wasm.documentGeneration,
        key => this.wasm.getSourceImageBytes(key),
        { edges: this.pageMarginGuideEdges, displayScale },
        preparedTree !== undefined,
      );
      this.canvaskitDiagnosticsByPage.set(pageIdx, this.canvaskitRenderer.diagnostics());
      this.cancelReRender(pageIdx);
      return renderedCanvas;
    } catch (error) {
      this.canvaskitRenderer.recordRenderFailure(error, !renderStarted);
      this.canvaskitDiagnosticsByPage.set(pageIdx, this.canvaskitRenderer.diagnostics());
      console.error(`[PageRenderer] CanvasKit 페이지 렌더링 실패 (page=${pageIdx}):`, error);
      this.cancelReRender(pageIdx);
      if (!renderStarted || error instanceof CanvasKitImageCapacityError) throw error;
      const replacement = parent && canvasChildIndex >= 0
        ? parent.children.item(canvasChildIndex)
        : null;
      if (canvas.parentElement !== parent && replacement instanceof HTMLCanvasElement) {
        return replacement;
      }
      return canvas;
    }
  }

  /**
   * Canvas 의 부모 컨테이너에 BehindText / InFrontOfText plane canvas 를 추가.
   *
   * - BehindText: flow Canvas 뒤
   * - InFrontOfText: flow Canvas 앞
   * - image/table/shape PaintOp 를 같은 PageLayerTree layer metadata 로 분류
   * - pointer-events: none — hit-test 는 flow Canvas 가 받음
   */
  private applyOverlays(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    dpr: number,
    context: PageRenderContext,
    layers: LayerPlaneSummary,
    reuseStaticFlow: boolean,
    flowImages: readonly FlowImagePaintOp[],
  ): void {
    const parent = canvas.parentElement;
    if (!parent) return;

    const allowReuse =
      context.reason === 'text-edit' && context.allowStaticOverlayReuse === true;

    if (!allowReuse) {
      // 페이지 단위 overlay 컨테이너를 Canvas 의 sibling 으로 관리.
      // data-rhwp-overlay-page 속성으로 식별, 페이지 재렌더링 시 갱신.
      this.removePageLayers(parent, pageIdx);
    }

    const safeDpr = dpr > 0 && Number.isFinite(dpr) ? dpr : 1;
    const cssWidth = canvas.width / safeDpr;
    const cssHeight = canvas.height / safeDpr;
    const top = canvas.style.top;
    const left = canvas.style.left;
    const transform = canvas.style.transform;

    if (reuseStaticFlow) {
      if (flowImages.length > 0) {
        const flowImageLayer = this.createOrReuseFlowImageLayer(
          pageIdx,
          canvas,
          renderScale / safeDpr,
          layers,
          allowReuse,
          flowImages,
        );
        this.applyPageLayerBox(flowImageLayer, top, left, transform, cssWidth, cssHeight);
        flowImageLayer.style.zIndex = '0';
        parent.insertBefore(flowImageLayer, canvas);
      } else {
        const flowStatic = this.createOrReuseFilteredCanvasLayer(
          pageIdx,
          canvas,
          renderScale,
          'flow-static',
          layers,
          allowReuse,
        );
        this.applyPageLayerBox(flowStatic, top, left, transform, cssWidth, cssHeight);
        flowStatic.style.zIndex = '0';
        flowStatic.style.background = 'var(--doc-paper)';
        parent.insertBefore(flowStatic, canvas);
      }
      canvas.style.background = 'transparent';
      canvas.style.zIndex = layers.hasFront ? '1' : '1';
    } else {
      this.removeOverlayLayer(parent, pageIdx, 'flow-static');
    }

    if (!layers.hasBehind && !layers.hasFront) {
      if (reuseStaticFlow) return;
      this.removePageLayers(parent, pageIdx);
      canvas.style.background = '';
      canvas.style.zIndex = '';
      return;
    }

    // BehindText 가 있는 페이지는 flow Canvas 를 투명 배경으로 두고,
    // 실제 pageBackground layer → BehindText → flow Canvas 순서로 합성한다.
    // Canvas 내부의 흰 배경은 WASM flow 렌더에서 생략된다.
    if (layers.hasBehind) {
      canvas.style.background = 'transparent';
      canvas.style.zIndex = '2';

      const background = this.createOrReuseFilteredCanvasLayer(
        pageIdx,
        canvas,
        renderScale,
        'background',
        layers,
        allowReuse,
      );
      this.applyPageLayerBox(background, top, left, transform, cssWidth, cssHeight);
      background.style.zIndex = '0';
      parent.insertBefore(background, canvas);
    } else {
      this.removeOverlayLayer(parent, pageIdx, 'background');
      this.removeOverlayLayer(parent, pageIdx, 'behind');
      canvas.style.background = reuseStaticFlow ? 'transparent' : '';
      canvas.style.zIndex = layers.hasFront || reuseStaticFlow ? '1' : '';
    }

    // BehindText overlay (Canvas 뒤). 이미지뿐 아니라 표/도형 PaintOp도 포함한다.
    if (layers.hasBehind) {
      const layer = this.createOrReuseFilteredCanvasLayer(
        pageIdx,
        canvas,
        renderScale,
        'behind',
        layers,
        allowReuse,
      );
      this.applyPageLayerBox(layer, top, left, transform, cssWidth, cssHeight);
      layer.style.zIndex = '1';
      // Canvas 보다 먼저 들어가도록 prepend
      parent.insertBefore(layer, canvas);
    }

    // InFrontOfText overlay (Canvas 앞). 이미지뿐 아니라 글상자/도형 PaintOp도 포함한다.
    if (layers.hasFront) {
      const layer = this.createOrReuseFilteredCanvasLayer(
        pageIdx,
        canvas,
        renderScale,
        'front',
        layers,
        allowReuse,
      );
      this.applyPageLayerBox(layer, top, left, transform, cssWidth, cssHeight);
      layer.style.zIndex = layers.hasBehind ? '3' : '2';  // Canvas 보다 앞
      parent.appendChild(layer);
    } else {
      this.removeOverlayLayer(parent, pageIdx, 'front');
    }
  }

  private createOrReuseFlowImageLayer(
    pageIdx: number,
    sourceCanvas: HTMLCanvasElement,
    displayScale: number,
    summary: LayerPlaneSummary,
    allowReuse: boolean,
    images: readonly FlowImagePaintOp[],
  ): HTMLElement {
    const key = this.buildStaticOverlayKey(pageIdx, sourceCanvas, displayScale, 'flow-static', summary);
    const selector = `[data-rhwp-flow-image-page="${pageIdx}"]`;
    const existing = sourceCanvas.parentElement?.querySelector<HTMLElement>(selector) ?? null;
    if (allowReuse && existing?.dataset.rhwpStaticOverlayKey === key) return existing;

    existing?.remove();
    const layer = document.createElement('div');
    layer.dataset.rhwpOverlay = `flow-images-${pageIdx}`;
    layer.dataset.rhwpOverlayPage = String(pageIdx);
    layer.dataset.rhwpFlowImagePage = String(pageIdx);
    layer.dataset.rhwpStaticOverlayKey = key;
    layer.style.pointerEvents = 'none';
    // [#5780] 쪽 배경색이 선언된 쪽은 종이색이 아니라 그 색을 실어야 한다 — DIV 갈래는
    // Background plane 을 canvas 로 싣지 못하므로 여기서 단색 배경을 대신 진다
    // (그라데이션/이미지 배경은 usesDomFlowImages 게이트가 canvas 갈래로 폴백).
    layer.style.background = summary.pageBackgroundCss ?? 'var(--doc-paper)';

    for (const image of images) {
      const visibleBbox = visibleFlowImageBbox(image);
      if (!visibleBbox) continue;

      // clip이 실제 그림보다 작을 때만 별도 wrapper를 둔다. 일반 그림은 기존 DOM
      // 경로를 그대로 사용해 정적 이미지 분리의 비용 이점을 유지한다.
      const needsClipWrapper = image.clip !== null && (
        visibleBbox.x !== image.bbox.x ||
        visibleBbox.y !== image.bbox.y ||
        visibleBbox.width !== image.bbox.width ||
        visibleBbox.height !== image.bbox.height ||
        image.rotation !== 0 || image.paintClipPath !== undefined
      );
      const clipHost = needsClipWrapper ? document.createElement('div') : layer;
      if (needsClipWrapper) {
        clipHost.style.position = 'absolute';
        clipHost.style.left = `${visibleBbox.x * displayScale}px`;
        clipHost.style.top = `${visibleBbox.y * displayScale}px`;
        clipHost.style.width = `${visibleBbox.width * displayScale}px`;
        clipHost.style.height = `${visibleBbox.height * displayScale}px`;
        clipHost.style.overflow = 'hidden';
        clipHost.style.pointerEvents = 'none';
        if (image.paintClipPath) {
          clipHost.style.clipPath = `polygon(${image.paintClipPath.map(([x,y]) =>
            `${(x-visibleBbox.x)*displayScale}px ${(y-visibleBbox.y)*displayScale}px`).join(', ')})`;
        }
      }

      // [#6099] image.bbox 는 **회전 후 외접 상자**다. 프레임을 그 크기로 만들고
      // rotate 를 다시 걸면 이중 회전이 되어 90° 그림이 세로로 선 채 clip 에
      // 잘린다(2197981 스캔 서식: 한글 712×506 vs 503×452 정사각형). SVG/캔버스
      // 페인터(`effective_image_bbox`)와 같은 규약 — 90/270° 는 프레임을 회전 **전**
      // 치수(가로세로 swap)로 만들고 같은 중심에서 rotate 해 외접 상자를 복원한다.
      const quarterTurned = ((image.rotation % 180) + 180) % 180 === 90;
      // The producer resolves source current/common sizes for every angle.
      // Retain the quarter-turn fallback for older WASM responses only.
      const paintFrame = image.imagePaintBBox ?? image.paintBbox;
      const frameWidth = paintFrame?.width ?? (quarterTurned ? image.bbox.height : image.bbox.width);
      const frameHeight = paintFrame?.height ?? (quarterTurned ? image.bbox.width : image.bbox.height);
      const frameX = paintFrame?.x ?? image.bbox.x + (image.bbox.width - frameWidth) / 2;
      const frameY = paintFrame?.y ?? image.bbox.y + (image.bbox.height - frameHeight) / 2;
      const frame = document.createElement('div');
      frame.style.position = 'absolute';
      frame.style.left = `${(frameX - (needsClipWrapper ? visibleBbox.x : 0)) * displayScale}px`;
      frame.style.top = `${(frameY - (needsClipWrapper ? visibleBbox.y : 0)) * displayScale}px`;
      frame.style.width = `${frameWidth * displayScale}px`;
      frame.style.height = `${frameHeight * displayScale}px`;
      frame.style.overflow = 'hidden';
      frame.style.pointerEvents = 'none';
      const scaleX = image.horzFlip ? -1 : 1;
      const scaleY = image.vertFlip ? -1 : 1;
      frame.style.transform = `rotate(${image.rotation}deg) scale(${scaleX}, ${scaleY})`;
      frame.style.transformOrigin = 'center';

      const element = new Image();
      element.alt = '';
      // data URL(전체 트리 경로) 또는 신원 키별 object URL(좁은 질의 경로) — #3315.
      element.src = image.src;
      element.style.position = 'absolute';
      element.style.pointerEvents = 'none';
      // 그림 효과(회색조/흑백/밝기/명암) — WASM canvas 경로(render_image)와 달리
      // DOM flow-image 경로는 필터가 누락돼 원본 컬러로 렌더되던 문제를 고친다.
      if (image.filter) element.style.filter = image.filter;
      const applyCrop = () =>
        applyFlowImageCrop(element, image, displayScale, frameWidth, frameHeight);
      element.addEventListener('load', applyCrop, { once: true });
      applyCrop();
      frame.appendChild(element);
      clipHost.appendChild(frame);
      if (needsClipWrapper) layer.appendChild(clipHost);
    }
    return layer;
  }

  private createOrReuseFilteredCanvasLayer(
    pageIdx: number,
    sourceCanvas: HTMLCanvasElement,
    renderScale: number,
    layerKind: StaticCanvasLayerKind,
    summary: LayerPlaneSummary,
    allowReuse: boolean,
  ): HTMLCanvasElement {
    const key = this.buildStaticOverlayKey(pageIdx, sourceCanvas, renderScale, layerKind, summary);
    const reusableLayer = this.findOverlayLayer(sourceCanvas.parentElement, pageIdx, layerKind);
    if (
      allowReuse &&
      reusableLayer?.dataset.rhwpStaticOverlayKey === key &&
      reusableLayer.width === sourceCanvas.width &&
      reusableLayer.height === sourceCanvas.height
    ) {
      return reusableLayer;
    }

    reusableLayer?.remove();
    const layer = this.createFilteredCanvasLayer(
      pageIdx,
      sourceCanvas,
      renderScale,
      layerKind,
    );
    layer.dataset.rhwpOverlay = `${layerKind}-${pageIdx}`;
    layer.dataset.rhwpOverlayPage = String(pageIdx);
    layer.dataset.rhwpStaticOverlayKey = key;
    return layer;
  }

  private createFilteredCanvasLayer(
    pageIdx: number,
    sourceCanvas: HTMLCanvasElement,
    renderScale: number,
    layerKind: StaticCanvasLayerKind,
  ): HTMLCanvasElement {
    const layer = document.createElement('canvas');
    layer.width = sourceCanvas.width;
    layer.height = sourceCanvas.height;
    layer.dataset.rhwpLayerKind = layerKind;
    layer.style.pointerEvents = 'none';
    // Overlay canvas elements inherit #scroll-content canvas background unless
    // this is explicit. A front layer with an opaque page background hides all
    // lower background/behind layers.
    layer.style.background = 'transparent';
    this.paint(pageIdx, layer, renderScale, layerKind);
    return layer;
  }

  private applyPageLayerBox(
    layer: HTMLElement,
    top: string,
    left: string,
    transform: string,
    cssWidth: number,
    cssHeight: number,
  ): void {
    layer.style.position = 'absolute';
    layer.style.top = top;
    layer.style.left = left;
    layer.style.transform = transform;
    layer.style.width = `${cssWidth}px`;
    layer.style.height = `${cssHeight}px`;
    layer.style.overflow = 'hidden';
    layer.style.pointerEvents = 'none';
  }

  removePageLayers(parent: HTMLElement, pageIdx: number): void {
    this.layerSummaryCache.delete(pageIdx);
    parent.querySelectorAll(
      `[data-rhwp-overlay-page="${pageIdx}"],` +
      `[data-rhwp-overlay="background-${pageIdx}"],` +
      `[data-rhwp-overlay="behind-${pageIdx}"],` +
      `[data-rhwp-overlay="front-${pageIdx}"]`,
    ).forEach((el) => el.remove());
  }

  private findOverlayLayer(
    parent: HTMLElement | null,
    pageIdx: number,
    layerKind: StaticCanvasLayerKind,
  ): HTMLCanvasElement | null {
    return parent?.querySelector<HTMLCanvasElement>(
      `[data-rhwp-overlay-page="${pageIdx}"][data-rhwp-layer-kind="${layerKind}"]`,
    ) ?? null;
  }

  private removeOverlayLayer(parent: HTMLElement, pageIdx: number, layerKind: StaticCanvasLayerKind): void {
    this.findOverlayLayer(parent, pageIdx, layerKind)?.remove();
  }

  private buildStaticOverlayKey(
    pageIdx: number,
    sourceCanvas: HTMLCanvasElement,
    renderScale: number,
    layerKind: StaticCanvasLayerKind,
    summary: LayerPlaneSummary,
  ): string {
    return [
      `page=${pageIdx}`,
      `scale=${renderScale}`,
      `width=${sourceCanvas.width}`,
      `height=${sourceCanvas.height}`,
      `layer=${layerKind}`,
      `profile=${this.renderProfile}`,
      `backend=${this.backend}`,
      `summary=${summary.signature}`,
    ].join('|');
  }

  removeAllPageLayers(parent: HTMLElement): void {
    this.layerSummaryCache.clear();
    parent.querySelectorAll(
      '[data-rhwp-overlay-page],' +
      '[data-rhwp-overlay^="background-"],' +
      '[data-rhwp-overlay^="behind-"],' +
      '[data-rhwp-overlay^="front-"]',
    ).forEach((el) => el.remove());
  }

  private shouldSplitStaticFlow(layers: LayerPlaneSummary): boolean {
    return (
      !layers.hasBehind &&
      // [#5763] 그림 밑에 깔린 불투명 채우기는 canvas(flow-dynamic) 에 남아 아래 평면의
      // 그림을 덮는다. 그런 페이지는 한 평면에 순서대로 그린다 — 분리 이득보다 그림
      // 소실이 크다 (156550355 문서 3·4·11쪽이 빈 흰 상자로 보이던 원인).
      !layers.flowStaticOccluded &&
      layers.flowStaticCount > 0 &&
      this.flowSplitSupported !== false
    );
  }

  /** The places of the pictures in the text. Without a key for each picture it is empty, and a canvas shows them. */
  private getFlowImagePaintOps(pageIdx: number): FlowImagePaintOp[] {
    const json = this.wasm.getPageFlowImageOps(pageIdx);
    if (json === null) return [];
    return flowImageOpsFromNarrowQuery(json, (key, mime) =>
      this.flowImageUrls.urlFor(key, mime, (k) => this.wasm.getSourceImageBytes(k)),
    ) ?? [];
  }

  /** Paints a plane of a page, and remembers the pictures that the browser still loads. */
  private paint(pageIdx: number, canvas: HTMLCanvasElement, renderScale: number, plane: Plane): void {
    this.wasm.renderPageToCanvasFiltered(pageIdx, canvas, renderScale, plane, this.renderProfile);
    const images = this.wasm.loadingPictures();
    if (images.length > 0) this.unfinishedPaints.set(canvas, { images, plane, renderScale });
    else this.unfinishedPaints.delete(canvas);
  }

  private renderFlowCanvas(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    preferStaticFlow: boolean,
  ): boolean {
    if (!preferStaticFlow) {
      this.paint(pageIdx, canvas, renderScale, 'flow');
      return false;
    }
    try {
      this.paint(pageIdx, canvas, renderScale, 'flow-dynamic');
      this.flowSplitSupported = true;
      return true;
    } catch (error) {
      this.flowSplitSupported = false;
      this.surfaceLayerCountCache.clear();
      console.warn('[PageRenderer] flow-dynamic 렌더 미지원, 기존 flow 렌더로 fallback:', error);
      this.paint(pageIdx, canvas, renderScale, 'flow');
      return false;
    }
  }

  /**
   * [#3137 Stage 4] stable same-line edit가 제공한 좁은 dirty rect만 다시 재생한다.
   *
   * 이미지/RawSvg는 비동기 decode와 별도 static layer 계약이 있으므로 보수적으로
   * full repaint에 남긴다. 실패하면 caller가 기존 renderPage 경로를 그대로 수행한다.
   */
  private renderFocusedPagePatch(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    displayScale: number,
    context: PageRenderContext,
  ): boolean {
    const patch = context.focusedPagePatch;
    if (!patch || !canvas.parentElement) return false;

    const layers = this.getLayerPlaneSummary(pageIdx, canvas, renderScale, context);
    if (layers.imageCount > 0 || layers.rawSvgCount > 0) return false;

    try {
      this.wasm.renderPagePatchToCanvasFiltered(
        pageIdx,
        canvas,
        renderScale,
        'flow',
        patch,
        this.renderProfile,
      );
      this.drawMarginGuides(pageIdx, canvas, renderScale, patch, displayScale);
      this.rememberLayerPlaneSummary(pageIdx, canvas, renderScale, layers);
      return true;
    } catch (error) {
      console.warn('[PageRenderer] focused page patch 실패, 전체 repaint로 fallback:', error);
      return false;
    }
  }

  private getLayerPlaneSummary(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    context: PageRenderContext,
  ): LayerPlaneSummary {
    const cacheKey = this.buildLayerSummaryCacheKey(pageIdx, canvas, renderScale);
    if (context.reason === 'text-edit' && context.allowStaticOverlayReuse === true) {
      const cached = this.layerSummaryCache.get(pageIdx);
      if (cached?.key === cacheKey) return { ...cached.summary };
    }

    const summary = this.readLayerPlaneSummary(pageIdx);
    this.layerSummaryCache.set(pageIdx, { key: cacheKey, summary });
    return summary;
  }

  private rememberLayerPlaneSummary(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
    summary: LayerPlaneSummary,
  ): void {
    this.layerSummaryCache.set(pageIdx, {
      key: this.buildLayerSummaryCacheKey(pageIdx, canvas, renderScale),
      summary: { ...summary },
    });
  }

  private buildLayerSummaryCacheKey(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    renderScale: number,
  ): string {
    return [
      `page=${pageIdx}`,
      `scale=${renderScale}`,
      `width=${canvas.width}`,
      `height=${canvas.height}`,
      `profile=${this.renderProfile}`,
      `backend=${this.backend}`,
    ].join('|');
  }

  private readLayerPlaneSummary(pageIdx: number): LayerPlaneSummary {
    try {
      const signature = this.wasm.getPagePlaneSummary(pageIdx);
      const summary = JSON.parse(signature);
      return { ...summary, flowStaticCount: summary.flowImageCount + summary.flowRawSvgCount, signature };
    } catch (error) {
      console.warn('[PageRenderer] The page has no summary:', error);
      return emptyLayerPlaneSummary();
    }
  }

  private drawMarginGuides(
    pageIdx: number,
    canvas: HTMLCanvasElement,
    scale: number,
    clip?: PageSpaceRect,
    displayScale = 1,
  ): void {
    if (!shouldDrawPageMarginGuides(this.renderProfile)) return;
    drawPageMarginGuides(
      this.wasm.getPageInfo(pageIdx),
      canvas,
      scale,
      clip,
      this.pageMarginGuideEdges,
      displayScale,
    );
  }

  /** Paints the canvases of a page again when the browser has loaded the pictures that they do not show yet. */
  private showPicturesWhenLoaded(pageIdx: number, canvas: HTMLCanvasElement, displayScale: number): void {
    this.cancelReRender(pageIdx);
    const layers = canvas.parentElement?.querySelectorAll<HTMLCanvasElement>(
      `canvas[data-rhwp-overlay-page="${pageIdx}"]`,
    ) ?? [];
    // An edit can keep a canvas of an earlier paint, and that canvas can still wait.
    const unfinished = [canvas, ...layers].filter(layer => this.unfinishedPaints.has(layer));
    if (unfinished.length === 0) return;

    const repaint = () => {
      if (!canvas.parentElement) return;
      for (const layer of unfinished) {
        const { plane, renderScale } = this.unfinishedPaints.get(layer)!;
        try {
          this.paint(pageIdx, layer, renderScale, plane);
          if (layer === canvas) this.drawMarginGuides(pageIdx, canvas, renderScale, undefined, displayScale);
        } catch (error) {
          console.warn('[PageRenderer] A page does not show its loaded pictures:', error);
        }
      }
    };
    const images = new Set(unfinished.flatMap(layer => this.unfinishedPaints.get(layer)!.images));
    const timer = setTimeout(repaint, SHOW_LOADED_PICTURES_AFTER_MS);
    this.waitingPages.set(pageIdx, timer);
    void Promise.allSettled(Array.from(images, image => image.decode())).then(() => {
      if (this.waitingPages.get(pageIdx) !== timer) return;
      this.cancelReRender(pageIdx);
      repaint();
      // A picture that the browser cannot read stays away. Another paint does not change that.
      for (const layer of unfinished) this.unfinishedPaints.delete(layer);
    });
  }

  /** The page does not wait for its pictures. Its next paint waits again for those that still load. */
  cancelReRender(pageIdx: number): void {
    clearTimeout(this.waitingPages.get(pageIdx));
    this.waitingPages.delete(pageIdx);
  }

  cancelAll(): void {
    for (const pageIdx of [...this.waitingPages.keys()]) this.cancelReRender(pageIdx);
  }

  /** The view releases all its pages. */
  forgetRenderedPages(): void {
    this.layerSummaryCache.clear();
    this.putSurfaceLayerCountsAside();
    this.canvaskitDiagnosticsByPage.clear();
  }

  private putSurfaceLayerCountsAside(): void {
    for (const [page, count] of this.surfaceLayerCountCache) this.earlierSurfaceLayerCounts.set(page, count);
    this.surfaceLayerCountCache.clear();
  }

  dispose(): void {
    this.cancelAll();
    this.layerSummaryCache.clear();
    this.surfaceLayerCountCache.clear();
    this.canvaskitDiagnosticsByPage.clear();
    this.flowImageUrls.releaseAll();
    this.canvaskitRenderer = null;
  }
}

function emptyLayerPlaneSummary(): LayerPlaneSummary {
  return {
    hasBehind: false,
    hasFront: false,
    imageCount: 0,
    rawSvgCount: 0,
    flowImageCount: 0,
    flowRawSvgCount: 0,
    flowStaticCount: 0,
    flowStaticOccluded: false,
    pageBackgroundCss: null,
    pageBackgroundComplex: false,
    signature: 'empty',
  };
}

function applyFlowImageCrop(
  element: HTMLImageElement,
  image: FlowImagePaintOp,
  displayScale: number,
  // [#6099] 90/270° 프레임은 회전 전 치수(swap)로 만들어지므로, crop 사영도
  // bbox(회전 후 외접)가 아니라 실제 프레임 치수를 기준으로 해야 한다.
  frameWidth: number = image.bbox.width,
  frameHeight: number = image.bbox.height,
): void {
  // 빈 선택은 프레임을 유지하고 선택 안에 원본 픽셀이 없음을 반영한다.
  element.style.visibility = imageCropSelectionIsEmpty(image.crop) ? 'hidden' : '';
  if (imageCropSelectionIsEmpty(image.crop)) return;
  // [#6954] 잘라 올 창은 CanvasKit 백엔드와 **같은 함수**가 정한다 — 축척 폴백(rust
  // `compute_image_crop_src` 와 같은 사슬)도, "자를 것이 있나" 판정도 그 안에 있다.
  // 종전에는 둘 다 여기 따로 있어서 갈렸다: `originalSizeHu` 가 없으면 96dpi 상수로
  // 떨어져 원본의 다른 창을 잘라 왔고(그만큼 확대), 자를 것이 없는 그림도 소수점 창으로
  // 다시 표본화해 CanvasKit 의 통짜 그리기와 파리티가 벌어졌다.
  const source = imageCropSourceRect(
    element.naturalWidth,
    element.naturalHeight,
    image.crop ?? undefined,
    image.originalSizeHu,
  );
  if (image.imageInterpolation !== undefined) {
    const pixelRatio = globalThis.devicePixelRatio || 1;
    const filtering = magnificationFiltering(
      image.imageInterpolation,
      source?.width ?? element.naturalWidth, source?.height ?? element.naturalHeight,
      frameWidth * displayScale * pixelRatio, frameHeight * displayScale * pixelRatio,
    );
    element.style.imageRendering = filtering === 'nearest' ? 'pixelated' : 'auto';
  }
  if (!source) {
    element.style.left = '0';
    element.style.top = '0';
    element.style.width = '100%';
    element.style.height = '100%';
    return;
  }

  const scaleX = (frameWidth * displayScale) / source.width;
  const scaleY = (frameHeight * displayScale) / source.height;
  element.style.left = `${-source.x * scaleX}px`;
  element.style.top = `${-source.y * scaleY}px`;
  element.style.width = `${element.naturalWidth * scaleX}px`;
  element.style.height = `${element.naturalHeight * scaleY}px`;
}
