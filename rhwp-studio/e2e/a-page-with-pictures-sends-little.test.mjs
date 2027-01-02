/**
 * The editor asks the engine only for what it needs before it paints a page: some counts and no picture. This test shows
 * each page of an exam with 27 pictures. It counts the bytes of the summaries, the full layer trees (none), and the paints
 * of each canvas: one if the browser has the pictures. It also looks at a picture on the screen, and another full paint has
 * the same pixels. It counts calls and bytes and no time, because each computer has another speed.
 */
import { PNG } from 'pngjs';
import { assert, loadHwpFile, runTest, setTestCase } from './helpers.mjs';
import { pictures } from './picture-helpers.mjs';

const watch = (page) => page.evaluate(() => {
  const engine = Object.getPrototypeOf(window.__wasm.doc);
  const { getPagePlaneSummary: summary, getPageLayerTree: tree } = engine;
  const renderer = window.__canvasView.pageRenderer;
  const paint = renderer.paint;
  const seen = window.__seen = { pages: {}, trees: 0, paints: {}, waits: {} };
  engine.getPagePlaneSummary = function (...args) {
    const text = summary.apply(this, args);
    seen.pages[args[0]] = Math.max(seen.pages[args[0]] ?? 0, text.length);
    return text;
  };
  engine.getPageLayerTree = function (...args) { seen.trees += 1; return tree.apply(this, args); };
  renderer.paint = function (pageIdx, canvas, scale, plane) {
    paint.call(this, pageIdx, canvas, scale, plane);
    const name = `${pageIdx} ${plane}`;
    seen.paints[name] = (seen.paints[name] ?? 0) + 1;
    if (this.unfinishedPaints.has(canvas)) seen.waits[name] = true;
  };
});
const ready = (page) => page.waitForFunction(() => {
  const view = window.__canvasView;
  return view.pageRenderer.waitingPages.size === 0 && view.currentVisiblePages.every(p => view.canvasPool.getCanvas(p)?.width > 1);
});
/** A number for the pixels of each canvas of a page */
const colors = (page, pageIdx) => page.evaluate((index) => {
  const main = window.__canvasView.canvasPool.getCanvas(index);
  const layers = [main, ...main.parentElement.querySelectorAll(`canvas[data-rhwp-overlay-page="${index}"]`)];
  return layers.map((canvas) => {
    const { data } = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height);
    let sum = 0;
    for (let i = 0; i < data.length; i += 4) sum = (sum * 31 + data[i] * 3 + data[i + 1] * 5 + data[i + 2] * 7 + data[i + 3]) % 2147483647;
    return `${canvas.dataset.rhwpLayerKind ?? 'main'} ${canvas.width}x${canvas.height} ${sum}`;
  });
}, pageIdx);

runTest('A page with pictures sends little', async ({ page }) => {
  setTestCase('All 20 pages of an exam');
  await watch(page);
  const { pageCount } = await loadHwpFile(page, 'exam_kor.hwp');
  assert(pageCount === 20, `the exam has ${pageCount} pages`);
  for (let index = 0; index < pageCount; index++) {
    await page.evaluate((target) => {
      const ih = window.__inputHandler;
      ih.viewportManager.setScrollTop(ih.virtualScroll.getPageOffset(target));
    }, index);
    await page.waitForFunction((target) => window.__canvasView.currentVisiblePages.includes(target), {}, index);
    await ready(page);
  }
  const seen = await page.evaluate(() => window.__seen);
  const bytes = Object.values(seen.pages).reduce((sum, size) => sum + size, 0);
  assert(Object.keys(seen.pages).length === pageCount, `the editor asked for each page: ${Object.keys(seen.pages).length}`);
  assert(bytes < 10_000, `the summaries of all pages have ${bytes} bytes, and the limit is 10,000`);
  assert(seen.trees === 0, `no full layer tree: ${seen.trees}`);

  setTestCase('The pictures are visible');
  const pages = await page.evaluate((count) => Array.from({ length: count }, (_, index) => index)
    .filter((index) => window.__wasm.getPageControlLayout(index).controls.some((c) => c.type === 'image')), pageCount);
  assert(pages.length > 0, `pages with pictures: ${pages.join(', ')}`);
  const index = pages[0];
  await page.evaluate((target) => {
    const ih = window.__inputHandler;
    ih.viewportManager.setScrollTop(ih.virtualScroll.getPageOffset(target));
  }, index);
  await page.waitForFunction((target) => window.__canvasView.currentVisiblePages.includes(target), {}, index);
  await ready(page);
  const [picture] = (await pictures(page, index)).filter(({ screen }) => screen.y > 150 && screen.y + 20 < page.viewport().height);
  const { x, y, w, h } = picture.screen;
  const height = Math.min(h, page.viewport().height - y);
  const { data } = PNG.sync.read(Buffer.from(await page.screenshot({ clip: { x, y, width: w, height } })));
  const dark = data.filter((value, at) => at % 4 === 0 && value < 200).length / (data.length / 4);
  assert(dark > 0.01, `the first picture of page ${index + 1} is on the screen: ${(dark * 100).toFixed(1)}% of its place is dark`);
  const first = await colors(page, index);
  await page.evaluate(() => { window.__seen.paints = {}; window.__seen.waits = {}; window.__canvasView.refreshPages(); });
  await ready(page);
  const again = await colors(page, index);
  assert(first.join() === again.join(), `page ${index + 1} has the same pixels after another paint: ${first.join(', ')}`);
  const after = await page.evaluate(() => window.__seen);
  const waited = Object.keys(after.waits);
  assert(waited.length === 0, `the browser has the pictures now, so no canvas waits: ${waited.join(', ') || 'none'}`);
  const twice = Object.entries(after.paints).filter(([, times]) => times > 1);
  assert(twice.length === 0, `each canvas paints one time: ${JSON.stringify(after.paints)}`);
});
