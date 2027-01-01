// #9165. Synthetic pages have independent faces so stale requests remain observable.
import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';

test('Canvas2D collects the edited portable page and invalidates uncertain page ownership', async () => {
  const vite = await createServer({ root: import.meta.dirname + '/..', logLevel: 'silent',
    server: { middlewareMode: true } });
  try {
    const { WasmBridge } = await vite.ssrLoadModule('/src/core/wasm-bridge.ts');
    const { setHostFontProvider } = await vite.ssrLoadModule('/src/core/local-fonts.ts');
    const names = ['Alpha', 'Bravo', 'Charlie', 'Delta'];
    await setHostFontProvider({
      getSnapshot: async () => ({ revision: '1', faces: names.map(family => ({
        id: family, family, style: 'Regular', fullName: family, postscriptName: family,
        weight: 400, slant: 'normal',
      })) }),
      readFace: async () => { throw Error('Discovery must not read bytes'); },
      subscribe: () => () => {},
    });
    const bridge = new WasmBridge();
    const pages = names.slice(0, 3);
    const visited: number[] = [];
    let active = false;
    Object.defineProperty(bridge, 'pageCount', {get: () => pages.length});
    bridge.canvasMetricDocument = () => ({
      canvasMetricsActive: () => active, selectCanvasMetrics: (enabled: boolean) => { active = enabled; },
    });
    bridge.getPageLayerTreeObject = (page: number) => {
      visited.push(page);
      return { root: {kind: 'leaf', ops: [
        { type: 'textRun', text: 'A', style: {fontFamily: pages[page]} },
      ]} };
    };
    function check(page: number | null, expected: number[], generation = 1) {
      visited.length = 0;
      const records = bridge.collectDocumentHostFontRequests(null, generation, page);
      assert.deepEqual(visited, expected);
      assert.deepEqual(records.map((r: {family: string}) => r.family), [...new Set(pages)]);
    }
    check(null, [0, 1, 2]);
    pages[1] = 'Delta';
    check(1, [1]);
    pages.pop();
    check(1, [0, 1]);
    check(0, [0, 1], 2);
    bridge.invalidateCanvasMetricFonts();
    check(0, [0, 1], 2);
    active = true;
    check(0, [0, 1], 2);
    check(1, [1], 2);
    assert.equal(active, true);
    active = false;
    bridge._documentGeneration++;
    check(1, [0, 1], 2);
    check(null, [0, 1], 2);

    // An engine with the list of the fonts exports no page, whichever edit it was.
    pages[0] = 'Bravo';
    let layouts: boolean[] = [];
    bridge.doc = { getUsedFonts() {
      layouts.push(active);
      return JSON.stringify({ text: pages.map(family => [family, false, false]), equations: [], enclosed: false });
    } };
    active = true;
    check(null, [], 2);
    check(1, [], 2);
    assert.deepEqual(layouts, [false, true], 'a full collection reads the portable layout');
    assert.equal(active, true);
    await setHostFontProvider(null);
  } finally {
    await vite.close();
  }
});

test('일반 Canvas2D는 준비된 본문 문단의 키만 재사용하고 새 글리프와 공급 세대는 다시 수집한다', async () => {
  const vite = await createServer({ root: import.meta.dirname + '/..', logLevel: 'silent',
    server: { middlewareMode: true } });
  const originalDocument = Object.getOwnPropertyDescriptor(globalThis, 'document');
  try {
    const { WasmBridge } = await vite.ssrLoadModule('/src/core/wasm-bridge.ts');
    const fonts = { status: 'loaded', ready: Promise.resolve() };
    Object.defineProperty(globalThis, 'document', { configurable: true, value: { fonts, createElement: () => ({ getContext: () => ({}) }) } });
    const bridge = new WasmBridge();
    const requests: string[] = [];
    let covered = true;
    let source: ((requests: string) => string | null) | undefined;
    let programChangesLayout = false;
    bridge.hostCanvasFonts.measurementContext = () => ({ font: '', measureText: () => ({ width: 8 }) });
    bridge.doc = {
      collectCanvasMetricRequests() { requests.push('document'); return '{"revision":1,"requests":[]}'; },
      canvasMetricsCoverBodyParagraph(_doc: number, _fonts: number, section: number, paragraph: number) {
        requests.push(`paragraph ${section}:${paragraph}`);
        return covered;
      },
      canvasMetricsCoverCellParagraph(_doc: number, _fonts: number, section: number, paragraph: number, path: string) {
        requests.push(`cell ${section}:${paragraph} ${path}`);
        return covered;
      },
      setCanvasWidthSource(value: typeof source) { source = value; },
      registerCanvasMetricReplies() { return false; }, selectCanvasMetrics() { return false; },
      canvasMetricsActive() { return false; }, getCanvasPageLayerTree() { return '{}'; },
      registerMetafileFont() { return false; },
      getMetafileFontRequests() { requests.push('metafile'); return '[]'; },
      getTextShadowFontRequests() { requests.push('text-shadow'); return '[]'; },
      prepareNativeOtfFonts() { requests.push('opentype'); return programChangesLayout; },
    };
    const full = ['metafile', 'text-shadow', 'opentype', 'document'];
    const target = { sectionIndex: 0, paragraphIndex: 2 };
    const prepare = async (paragraph?: typeof target & { cellPath?: string }, editedPage: number | null = 1) => {
      requests.length = 0;
      await bridge.prepareCanvasMetrics('canvas2d', () => true, editedPage, paragraph);
      return requests.slice();
    };
    assert.deepEqual(await prepare(target), full, 'first edit establishes the full generation');
    assert.deepEqual(await prepare(target), ['paragraph 0:2']);
    assert.deepEqual(await prepare(target, null), ['paragraph 0:2'], 'repainting multiple pages can reuse the same text metrics');
    covered = false;
    assert.deepEqual(await prepare(target), ['paragraph 0:2', ...full]);
    covered = true;
    const cell = { ...target, cellPath: '[[0,1,0]]' };
    assert.deepEqual(await prepare(cell), ['cell 0:2 [[0,1,0]]']);
    // A new letter got its width during the edit. Only its font program can be missing.
    const letter = JSON.stringify([{ key: 'k', cluster: '가', font: '20px serif' }]);
    assert.ok(source!(letter));
    assert.deepEqual(await prepare(cell), ['cell 0:2 [[0,1,0]]', 'opentype']);
    assert.deepEqual(await prepare(cell), ['cell 0:2 [[0,1,0]]']);
    programChangesLayout = true;
    assert.ok(source!(letter));
    assert.deepEqual(await prepare(cell), ['cell 0:2 [[0,1,0]]', 'opentype', ...full]);
    programChangesLayout = false;
    assert.deepEqual(await prepare(), full, 'an edit without paragraph evidence checks all font needs');
    fonts.status = 'loading';
    assert.deepEqual(await prepare(target), full);
    fonts.status = 'loaded';
    bridge.invalidateCanvasMetricFonts();
    assert.deepEqual(await prepare(target), full);
    bridge._documentGeneration++;
    assert.deepEqual(await prepare(target), full);
    delete bridge.doc.canvasMetricsCoverBodyParagraph;
    assert.deepEqual(await prepare(target), full, 'an older WASM engine keeps the full preparation path');
  } finally {
    if (originalDocument) Object.defineProperty(globalThis, 'document', originalDocument);
    else Reflect.deleteProperty(globalThis, 'document');
    await vite.close();
  }
});
