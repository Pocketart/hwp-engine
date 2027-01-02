/**
 * The painter sends only the calls that change the canvas (#57).
 *
 * The test counts the calls of whole pages and of a repaint of one line. A repaint must not draw things that are
 * outside of its part, also when paragraph marks are visible. After the repaints, the page has the same letters and lines.
 */
import assert from 'node:assert/strict';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { runTest, setTestCase } from './helpers.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const fsUrl = (...parts) => `/@fs${pathToFileURL(path.join(root, ...parts)).pathname}`;

// The most calls for a page and for a repaint of one line. A repaint with paragraph marks has the same limit.
// The plan had 3,564 calls for a page, 759 for a repaint, and 3,935 for a repaint with paragraph marks.
const DOCUMENTS = [
  { file: 'samples/issue10455/cheonan-waste-plan-full-252p.hwp', page: 1600, line: 200 },
  { file: 'samples/76076_regulatory_analysis.hwp', page: 1450, line: 200 },
];

await runTest('few canvas calls', async ({ page }) => {
  for (const { file, page: most, line } of DOCUMENTS) {
    setTestCase(file);
    const found = await page.evaluate(async ({ moduleUrl, fileUrl }) => {
      const module = await import(moduleUrl);
      await module.default();
      const doc = new module.HwpDocument(new Uint8Array(await (await fetch(fileUrl)).arrayBuffer()));
      const prototype = CanvasRenderingContext2D.prototype;
      const kept = Object.entries(Object.getOwnPropertyDescriptors(prototype)).filter(([name]) => !['constructor', 'canvas'].includes(name));
      let calls = 0;
      let lines = [];
      let from = 0;
      const count = (act) => {
        calls = 0;
        lines = [];
        for (const [name, one] of kept) {
          const wrap = (call) => call && function (...values) {
            calls++;
            if (name === 'moveTo' || name === 'lineTo') {
              const { d, f } = this.getTransform();
              const y = d * values[1] + f;
              if (name === 'lineTo') lines.push([from, y]);
              from = y;
            }
            return call.apply(this, values);
          };
          Object.defineProperty(prototype, name, typeof one.value === 'function'
            ? { ...one, value: wrap(one.value) }
            : { ...one, get: wrap(one.get), set: wrap(one.set) });
        }
        try { act(); } finally { Object.defineProperties(prototype, Object.fromEntries(kept)); }
        return calls;
      };
      const canvas = document.createElement('canvas');
      const pixels = () => canvas.getContext('2d', { willReadFrequently: true }).getImageData(0, 0, canvas.width, canvas.height).data;
      const pages = Array.from({ length: 6 }, (_, i) => Math.floor(((i + 0.5) * doc.pageCount()) / 6));
      const result = {};
      for (const marks of [false, true]) {
        doc.setShowParagraphMarks(marks);
        const sum = { page: 0, line: 0, far: 0, other: 0 };
        for (const number of pages) {
          sum.page += count(() => doc.renderPageToCanvas(number, canvas, 1)) / pages.length;
          const before = pixels();
          const height = 20;
          for (let i = 0; i < 8; i++) {
            const top = Math.floor((canvas.height * (i + 0.4)) / 8);
            sum.line += count(() => doc.renderPagePatchToCanvasFilteredWithProfile(
              number, canvas, 1, 'all', 'screen', 0, top, canvas.width, height)) / pages.length / 8;
            sum.far += lines.filter(([a, b]) => Math.max(a, b) < top - 10 || Math.min(a, b) > top + height + 10).length / pages.length / 8;
          }
          const after = pixels();
          for (let i = 0; i < before.length; i++) if (Math.abs(before[i] - after[i]) > 64) sum.other++;
        }
        result[marks ? 'marks' : 'plain'] = sum;
      }
      doc.free();
      return result;
    }, { moduleUrl: fsUrl('pkg/rhwp.js'), fileUrl: fsUrl(file) });
    console.log(file, JSON.stringify(found));
    assert.ok(found.plain.page <= most, `a page has ${found.plain.page} calls`);
    for (const one of Object.values(found)) {
      assert.ok(one.line <= line, `a repaint of one line has ${one.line} calls`);
      // A box that crosses the part has all its sides. The plan had 8.6 such lines in each repaint.
      assert.ok(one.far < 0.5, `a repaint draws ${one.far} lines outside of its part`);
      assert.equal(one.other, 0, 'the page is the same after the repaints');
    }
  }
});
