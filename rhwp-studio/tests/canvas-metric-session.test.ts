import test from 'node:test';
import assert from 'node:assert/strict';
import { CanvasMetricSession, withPortableMetrics } from '../src/core/canvas-metric-session.ts';

function fixture() {
  let active = false;
  const events: string[] = [];
  const requests = [{ key: 'emoji', cluster: '😀', font: '20px sans-serif' }];
  const doc = {
    collectCanvasMetricRequests() { events.push('collect'); return JSON.stringify({ revision: 1, requests }); },
    registerCanvasMetricReplies(_d: number, _f: number, _r: number, json: string) {
      events.push('register');
      assert.equal(JSON.parse(json)[0].measuredAdvancePx, 23.75);
      return false;
    },
    selectCanvasMetrics(value: boolean) { events.push(`select:${value}`); const changed = active !== value; active = value; return changed; },
    canvasMetricsActive() { return active; },
    getCanvasPageLayerTree() { return '{}'; },
  };
  let measures = 0;
  const context = { font: '', measureText() { measures++; return { width: 23.75 } as TextMetrics; } };
  const session = new CanvasMetricSession();
  const generation = { document: 1, fonts: 1 };
  return { session, doc, generation, events, context, measures: () => measures };
}

test('prepares only after fonts, registers then selects, and warm revision reuses measurements', async () => {
  const f = fixture();
  const prepare = () => f.session.prepare(f.doc, f.generation, 'canvas2d', () => true,
    async () => { f.events.push('fonts'); }, () => f.context);
  assert.equal(await prepare(), true);
  assert.equal(f.session.prepared, true);
  assert.deepEqual(f.events, ['fonts', 'collect', 'fonts', 'register', 'select:true']);
  assert.equal(await prepare(), false);
  assert.equal(f.measures(), 1);
});

test('late view or released document never touches a freed WASM handle', async () => {
  const f = fixture();
  let current = true;
  let ready!: () => void;
  const waiting = new Promise<void>(resolve => { ready = resolve; });
  const task = f.session.prepare(f.doc, f.generation, 'canvas2d', () => current, () => waiting, () => f.context);
  current = false;
  ready();
  assert.equal(await task, false);
  assert.equal(f.session.prepared, false);
  assert.deepEqual(f.events, []);
});

test('font generation invalidation discards pending preparation', async () => {
  const f = fixture();
  let ready!: () => void;
  const waiting = new Promise<void>(resolve => { ready = resolve; });
  const task = f.session.prepare(f.doc, f.generation, 'canvas2d', () => true, () => waiting, () => f.context);
  f.session.invalidate(); ready();
  assert.equal(await task, false);
  assert.equal(f.session.prepared, false);
  assert.deepEqual(f.events, []);
});

test('CanvasKit selection restores portable mode without requesting Canvas metrics', async () => {
  const f = fixture(); f.doc.selectCanvasMetrics(true); f.events.length = 0;
  assert.equal(await f.session.prepare(f.doc, f.generation, 'canvaskit', () => true,
    async () => { throw Error('not expected'); }, () => null), true);
  assert.deepEqual(f.events, ['select:false']);
});

test('measurement failure is diagnostic and cannot retain active stale positions', async (t) => {
  // 의도한 측정 실패의 경고를 검증하되 전체 검사 로그에 실제 장애처럼 출력하지 않는다.
  const warning = t.mock.method(console, 'warn', () => {});
  const f = fixture(); f.doc.selectCanvasMetrics(true);
  assert.equal(await f.session.prepare(f.doc, f.generation, 'canvas2d', () => true,
    async () => {}, () => null), true);
  assert.equal(f.doc.canvasMetricsActive(), false);
  assert.match(f.session.lastError!, /unavailable/);
  assert.equal(warning.mock.callCount(), 1);
  const [label, error] = warning.mock.calls[0].arguments;
  assert.equal(label, '[Canvas metrics] portable fallback:');
  assert.ok(error instanceof Error);
  assert.equal(error.message, 'Canvas2D measurement context unavailable');
});

test('portable transaction restores Canvas on success and on exception; nested export is safe', () => {
  const f = fixture(); f.doc.selectCanvasMetrics(true);
  assert.equal(withPortableMetrics(f.doc, () => {
    assert.equal(f.doc.canvasMetricsActive(), false);
    return withPortableMetrics(f.doc, () => 2);
  }), 2);
  assert.equal(f.doc.canvasMetricsActive(), true);
  assert.throws(() => withPortableMetrics(f.doc, () => { throw Error('export failed'); }), /export failed/);
  assert.equal(f.doc.canvasMetricsActive(), true);
});

test('first empty metric registration does not invalidate portable surfaces, leaving Canvas still does', async () => {
  const f = fixture();
  f.doc.collectCanvasMetricRequests = () => JSON.stringify({ revision: 1, requests: [] });
  f.doc.registerCanvasMetricReplies = (_d, _f, _r, json) => {
    assert.equal(json, '[]');
    f.events.push('register');
    return true;
  };
  const prepare = () => f.session.prepare(f.doc, f.generation, 'canvas2d', () => true,
    async () => {}, () => f.context);
  assert.equal(await prepare(), false);
  assert.equal(f.session.prepared, true);
  assert.deepEqual(f.events, ['register', 'select:false']);
  f.doc.selectCanvasMetrics(true);
  f.events.length = 0;
  assert.equal(await prepare(), true);
  assert.deepEqual(f.events, ['register', 'select:false']);
});

test('after the first preparation only new characters are measured, and none means no work', async () => {
  const f = fixture();
  let news = [] as { key: string; cluster: string; font: string }[];
  let needed = 1;
  const doc = {
    ...f.doc,
    collectNewCanvasMetricRequests() { f.events.push('new'); return JSON.stringify({ revision: 2, requests: news, needed }); },
  };
  const prepare = () => f.session.prepare(doc, f.generation, 'canvas2d', () => true,
    async () => {}, () => f.context);
  assert.equal(await prepare(), true);
  assert.deepEqual(f.events, ['collect', 'register', 'select:true']);

  f.events.length = 0;
  assert.equal(await prepare(), false);
  assert.equal(f.session.prepared, true);
  assert.deepEqual(f.events, ['new', 'select:true']);

  f.events.length = 0;
  news = [{ key: 'rocket', cluster: '🚀', font: '20px sans-serif' }];
  needed = 2;
  await prepare();
  assert.equal(f.measures(), 2);
  assert.deepEqual(f.events, ['new', 'register', 'select:true']);

  // The last such character is gone.
  f.events.length = 0;
  news = []; needed = 0;
  assert.equal(await prepare(), true);
  assert.deepEqual(f.events, ['new', 'select:false']);

  // Suspect measurements are not used again.
  f.events.length = 0;
  f.session.invalidate();
  await prepare();
  assert.deepEqual(f.events, ['collect', 'register', 'select:true']);
  assert.equal(f.measures(), 3);
});

test('the engine gets the width of a new letter during the edit, but only from loaded fonts', async () => {
  const f = fixture();
  let source: ((requests: string) => string | null) | undefined;
  const doc = { ...f.doc, setCanvasWidthSource(value: typeof source) { source = value; } };
  let loaded = true;
  const prepare = (fontsLoaded?: () => boolean) => f.session.prepare(doc, f.generation, 'canvas2d', () => true,
    async () => {}, () => f.context, fontsLoaded);
  await prepare();
  assert.equal(source, undefined, 'a host that loads fonts after an edit gives no widths during it');

  await prepare(() => loaded);
  assert.equal(f.session.takeSupplied(), false);
  const rocket = JSON.stringify([{ key: 'rocket', cluster: '🚀', font: '20px serif' }]);
  const before = f.measures();
  assert.deepEqual(JSON.parse(source!(rocket)!), [
    { key: 'rocket', cluster: '🚀', font: '20px serif', resolvedFont: '20px serif', measuredAdvancePx: 23.75 },
  ]);
  assert.equal(f.measures(), before + 1);
  assert.equal(f.session.takeSupplied(), true);
  assert.equal(f.session.takeSupplied(), false, 'one new letter asks one time for its font program');

  loaded = false;
  assert.equal(source!(rocket), null);
  loaded = true;
  assert.equal(source!(JSON.stringify([{ key: 'two', cluster: 'ab', font: '20px serif' }])), null);
  f.session.invalidate();
  assert.equal(source!(rocket), null, 'the fonts changed after the preparation');
  assert.equal(f.session.takeSupplied(), false);
});
