/**
 * A picture that the browser cannot read must not stop the page (#6042). The test refuses each picture of the document.
 * The document has an SVG picture, because the engine asks the browser for each of those.
 * The page then paints one more time, waits for nothing and stays on the screen.
 */
import assert from 'node:assert/strict';
import { loadApp, loadHwpFile, runTest } from './helpers.mjs';

runTest('A page with pictures that the browser cannot read', async ({ page }) => {
  const pageErrors = [];
  page.on('pageerror', error => pageErrors.push(String(error)));

  await page.evaluateOnNewDocument(() => {
    const decode = HTMLImageElement.prototype.decode;
    window.__refused = 0;
    HTMLImageElement.prototype.decode = function () {
      if (!(this.currentSrc || this.src).startsWith('data:image/')) return decode.call(this);
      window.__refused += 1;
      return Promise.reject(new DOMException('The test refuses this picture', 'EncodingError'));
    };
  });

  await loadApp(page, '?renderer=canvas2d&scrollProbe=1');
  // The zoom is set before the document opens, so that no other change paints its pages again.
  await page.evaluate(() => {
    document.querySelector('#page-scroll-probe [data-zoom="34"]')?.click();
    return new Promise(resolve => setTimeout(resolve, 500));
  });
  await page.evaluate(() => {
    const renderer = window.__canvasView.pageRenderer;
    const paint = renderer.paint;
    window.__paints = {};
    renderer.paint = function (pageIdx, canvas, scale, plane) {
      const name = `${pageIdx} ${plane}`;
      window.__paints[name] = (window.__paints[name] ?? 0) + 1;
      return paint.call(this, pageIdx, canvas, scale, plane);
    };
  });
  await loadHwpFile(page, 'issue3460/svg_picture_repro.hwpx');
  // The page shows the pictures that it has after 1,500 ms at the latest.
  await page.evaluate(() => new Promise(resolve => setTimeout(resolve, 3500)));

  const result = await page.evaluate(() => {
    document.querySelector('#page-scroll-probe [data-read]')?.click();
    const raw = document.querySelector('#page-scroll-probe pre')?.textContent || '{}';
    return {
      refused: window.__refused,
      paints: window.__paints,
      probe: JSON.parse(raw),
      canvasCount: document.querySelectorAll('#scroll-container canvas').length,
    };
  });

  const paints = JSON.stringify(result.paints);
  assert.ok(result.refused > 0, `the page asked for a picture, and the test refused it: ${paints}`);
  assert.ok(Math.abs(result.probe.zoom - 0.34) < 0.001, 'the zoom is 34%');
  assert.ok(Object.values(result.paints).some(times => times === 2), `a plane with pictures paints again: ${paints}`);
  assert.ok(Object.values(result.paints).every(times => times <= 2), `no plane paints more often: ${paints}`);
  assert.ok(result.canvasCount > 0, 'the pages stay on the screen');
  assert.equal(result.probe.pendingImages, 0, 'no page waits for a picture');
  assert.equal(result.probe.scheduler.visibleQueued, 0, 'no visible page waits for its paint');
  assert.equal(result.probe.scheduler.prefetchQueued, 0, 'no page near the window waits for its paint');
  assert.deepEqual(result.probe.errors, [], 'the editor has no error');
  assert.deepEqual(pageErrors, [], 'the browser has no error');
  assert.ok(result.probe.pages.every(entry => entry.flowImages === 'ready'), 'each picture in the text is ready');
  console.log(`refused=${result.refused} paints=${paints}`);
}, { skipLoadApp: true });
