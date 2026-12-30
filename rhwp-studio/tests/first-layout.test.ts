// A new document gets its first page layout after the fonts and the widths of the browser are known.
import assert from 'node:assert/strict';
import test from 'node:test';
import { createServer } from 'vite';

function fakeDocument(steps: string[], measure = true) {
  let active = false;
  return {
    finishOpening() { steps.push(active ? 'layout with widths' : 'layout'); return true; },
    getDocumentInfo: () => JSON.stringify({ pageCount: 0, fontsUsed: ['Alpha'] }),
    getSourceFormat: () => 'hwp',
    pageCount: () => { steps.push('pageCount'); return 3; },
    collectCanvasMetricRequests() {
      steps.push('collect');
      if (!measure) throw Error('no widths');
      return JSON.stringify({ revision: 1, requests: [{ key: 'k', cluster: '가', font: '10px Alpha' }] });
    },
    registerCanvasMetricReplies(_d: number, _f: number, _r: number, json: string) {
      steps.push(`register ${JSON.parse(json).length}`);
      return true;
    },
    selectCanvasMetrics(enabled: boolean) {
      const changed = active !== enabled;
      active = enabled;
      return changed;
    },
    canvasMetricsActive: () => active,
    getCanvasPageLayerTree: () => '{}',
  };
}

test('the first layout of a document waits for the widths and is done one time', async () => {
  const vite = await createServer({ root: import.meta.dirname + '/..', logLevel: 'silent',
    server: { middlewareMode: true } });
  const globals = globalThis as unknown as { document?: unknown };
  const before = globals.document;
  globals.document = {
    fonts: { ready: Promise.resolve(), status: 'loaded' },
    createElement: () => ({ getContext: () => ({ font: '10px Alpha', measureText: () => ({ width: 7 }) }) }),
  };
  try {
    const { WasmBridge } = await vite.ssrLoadModule('/src/core/wasm-bridge.ts');
    const open = (doc: object) => {
      const bridge = new WasmBridge();
      bridge.openDoc = doc;
      bridge.waitingDoc = doc;
      return bridge;
    };

    // The steps of the opening do not start the layout.
    let steps: string[] = [];
    let bridge = open(fakeDocument(steps));
    assert.equal(bridge.getOpeningInfo().pageCount, 0);
    assert.equal(bridge.getSourceFormat(), 'hwp');
    assert.equal(bridge.hasLoadedDocument(), true);
    assert.deepEqual(bridge.getDocumentFontCandidates(), ['Alpha']);
    bridge.releaseCanvasFontResources();
    assert.deepEqual(steps, []);
    await bridge.prepareFirstLayout('canvas2d');
    assert.deepEqual(steps, ['collect', 'register 1', 'layout with widths']);
    await bridge.prepareFirstLayout('canvas2d');
    assert.equal(bridge.pageCount, 3);
    assert.deepEqual(steps.slice(3), ['pageCount']);

    // Without widths, the document opens with the widths of the engine.
    steps = [];
    bridge = open(fakeDocument(steps, false));
    await bridge.prepareFirstLayout('canvas2d');
    assert.deepEqual(steps, ['collect', 'layout']);

    // A use of the document that needs pages does not wait.
    steps = [];
    bridge = open(fakeDocument(steps));
    assert.equal(bridge.pageCount, 3);
    assert.deepEqual(steps, ['layout', 'pageCount']);
    await bridge.prepareFirstLayout('canvas2d');
    assert.equal(steps.length, 2);

    // A canceled opening leaves a document that can be used.
    steps = [];
    bridge = open(fakeDocument(steps));
    await bridge.prepareFirstLayout('canvas2d', () => false);
    assert.equal(steps.filter(step => step.startsWith('layout')).length, 1);

    // Another document replaces a waiting one without a layout for it.
    steps = [];
    bridge = open(fakeDocument(steps));
    bridge.doc = null;
    assert.equal(bridge.hasLoadedDocument(), false);
    assert.deepEqual(steps, []);
  } finally {
    globals.document = before;
    await vite.close();
  }
});
