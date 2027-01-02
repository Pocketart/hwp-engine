/**
 * The browser loads a picture after the first paint of a page. The painter names these pictures, and the page paints
 * again only when they are loaded. A page without such pictures paints one time.
 */
import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';
import { createServer, type ViteDevServer } from 'vite';

let vite: ViteDevServer;
let PageRenderer: new (wasm: unknown) => any;
before(async () => {
  vite = await createServer({
    root: fileURLToPath(new URL('..', import.meta.url)), appType: 'custom', logLevel: 'silent', server: { middlewareMode: true },
  });
  ({ PageRenderer } = await vite.ssrLoadModule('/src/view/page-renderer.ts'));
});
after(() => vite.close());

/** A picture that the test loads or refuses. */
function picture() {
  let load!: () => void;
  let refuse!: () => void;
  const loaded = new Promise<void>((resolve, reject) => { load = resolve; refuse = () => reject(new Error('no picture')); });
  return { load, refuse, decodes: 0, decode() { this.decodes++; return loaded; } };
}
type Picture = ReturnType<typeof picture>;

function setup() {
  const paints: string[] = [];
  /** The pictures that each plane waits for, until a test loads them */
  const waits: Record<string, Picture[]> = {};
  let last: Picture[] = [];
  const renderer = new PageRenderer({
    renderPageToCanvasFiltered(page: number, canvas: { name: string }, scale: number, plane: string) {
      paints.push(`${page} ${canvas.name} ${plane} ${scale}`);
      last = waits[plane] ?? [];
    },
    loadingPictures: () => last,
  });
  renderer.drawMarginGuides = () => {};
  const layers: unknown[] = [];
  const canvas = (name = 'main') => ({ name, parentElement: { querySelectorAll: () => layers } as object | null });
  const settle = async () => { for (let i = 0; i < 6; i++) await Promise.resolve(); };
  return { renderer, paints, waits, layers, canvas, settle };
}

test('A page paints one time if no picture still loads', async () => {
  const { renderer, paints, canvas, settle } = setup();
  const main = canvas();
  renderer.paint(3, main, 2, 'flow');
  renderer.showPicturesWhenLoaded(3, main, 1);
  await settle();
  assert.deepEqual(paints, ['3 main flow 2']);
  assert.equal(renderer.waitingPages.size, 0);
  assert.equal(renderer.isPageSurfaceComplete({ querySelectorAll: () => [] }, 3), true);
});

test('Only the canvases with pictures that load paint again, one time, when all are loaded', async () => {
  const { renderer, paints, waits, layers, canvas, settle } = setup();
  const [first, second] = [picture(), picture()];
  waits['flow-static'] = [first, second];
  const [main, pictures, front] = [canvas(), canvas('pictures'), canvas('front')];
  layers.push(pictures, front);
  renderer.paint(0, main, 2, 'flow-dynamic');
  renderer.paint(0, pictures, 2, 'flow-static');
  renderer.paint(0, front, 2, 'front');
  renderer.showPicturesWhenLoaded(0, main, 1);
  assert.equal(renderer.isPageSurfaceComplete({ querySelectorAll: () => [] }, 0), false);
  paints.length = 0;

  first.load();
  await settle();
  assert.deepEqual(paints, [], 'one picture still loads');
  waits['flow-static'] = [];
  second.load();
  await settle();
  assert.deepEqual(paints, ['0 pictures flow-static 2']);
  assert.equal(renderer.waitingPages.size, 0);
  assert.deepEqual([first.decodes, second.decodes], [1, 1]);
});

test('A letter keeps the canvas of the pictures, and its pictures still appear', async () => {
  const { renderer, paints, waits, layers, canvas, settle } = setup();
  const chart = picture();
  waits['flow-static'] = [chart];
  const [main, pictures] = [canvas(), canvas('pictures')];
  layers.push(pictures);
  renderer.paint(0, main, 1, 'flow-dynamic');
  renderer.paint(0, pictures, 1, 'flow-static');
  renderer.showPicturesWhenLoaded(0, main, 1);
  // The letter paints the text only.
  renderer.paint(0, main, 1, 'flow-dynamic');
  renderer.showPicturesWhenLoaded(0, main, 1);
  paints.length = 0;
  waits['flow-static'] = [];
  chart.load();
  await settle();
  assert.deepEqual(paints, ['0 pictures flow-static 1'], 'the first wait ended with the letter, and the second paints');
});

test('A page that is painted in another size paints again only in that size', async () => {
  const { renderer, paints, waits, canvas, settle } = setup();
  const logo = picture();
  waits.flow = [logo];
  const [old, main] = [canvas('old'), canvas()];
  renderer.paint(0, old, 2, 'flow');
  renderer.showPicturesWhenLoaded(0, old, 1);
  for (let scale = 1; scale <= 20; scale++) {
    renderer.paint(0, main, scale / 10, 'flow');
    renderer.showPicturesWhenLoaded(0, main, 1);
  }
  paints.length = 0;
  waits.flow = [];
  logo.load();
  await settle();
  assert.deepEqual(paints, ['0 main flow 2']);
});

for (const end of ['cancelReRender', 'cancelAll', 'invalidateDocumentRevision', 'dispose'] as const) {
  test(`${end}: a page that is not on the screen does not paint again, and its next paint waits again`, async () => {
    const { renderer, paints, waits, canvas, settle } = setup();
    const logo = picture();
    waits.flow = [logo];
    const main = canvas();
    renderer.paint(0, main, 1, 'flow');
    renderer.showPicturesWhenLoaded(0, main, 1);
    renderer[end](0);
    paints.length = 0;
    logo.load();
    await settle();
    assert.deepEqual(paints, []);
    renderer.showPicturesWhenLoaded(0, main, 1);
    waits.flow = [];
    await settle();
    assert.deepEqual(paints, ['0 main flow 1']);
  });
}

test('A picture that the browser cannot read does not hold the page back', async () => {
  const { renderer, paints, waits, canvas, settle } = setup();
  const [broken, good] = [picture(), picture()];
  waits.flow = [broken, good];
  const main = canvas();
  renderer.paint(0, main, 1, 'flow');
  renderer.showPicturesWhenLoaded(0, main, 1);
  paints.length = 0;
  broken.refuse();
  good.load();
  waits.flow = [picture()];
  await settle();
  assert.deepEqual(paints, ['0 main flow 1']);
  assert.equal(renderer.waitingPages.size, 0);
  renderer.showPicturesWhenLoaded(0, main, 1);
  assert.equal(renderer.waitingPages.size, 0, 'the page does not try again and again');
});

test('A slow picture does not hide the others, and it also appears', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { renderer, paints, waits, canvas, settle } = setup();
  const [slow, fast] = [picture(), picture()];
  waits.flow = [slow, fast];
  const main = canvas();
  renderer.paint(0, main, 1, 'flow');
  renderer.showPicturesWhenLoaded(0, main, 1);
  paints.length = 0;
  fast.load();
  waits.flow = [slow];
  t.mock.timers.tick(1500);
  assert.deepEqual(paints, ['0 main flow 1'], 'the fast picture is visible after 1.5 seconds');
  waits.flow = [];
  slow.load();
  await settle();
  assert.deepEqual(paints, ['0 main flow 1', '0 main flow 1']);
});

test('A page that left the screen paints nothing', async () => {
  const { renderer, paints, waits, canvas, settle } = setup();
  const logo = picture();
  waits.flow = [logo];
  const main = canvas();
  renderer.paint(0, main, 1, 'flow');
  renderer.showPicturesWhenLoaded(0, main, 1);
  main.parentElement = null;
  paints.length = 0;
  logo.load();
  await settle();
  assert.deepEqual(paints, []);
});
