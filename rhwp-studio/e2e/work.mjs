/**
 * Plays the realistic work of measure/work in the editor: the scenes of the benchmark, but shorter. Each part compares the saved
 * document with what it must be: each letter, each format, each table and each picture, and each new letter must be on a page.
 *
 * The time says nothing on a busy computer. So the tests count the work for each key: the calls to the engine, and those of them
 * that draw a page. Both must be as small in a report of 252 pages as in a short letter.
 */
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { assert, closeBrowser, launchBrowser, setTestCase } from './helpers.mjs';
import { play } from '../../measure/work/play.mjs';
import { PARTS } from '../../measure/work/scenes.mjs';
import { openEditor, startServer } from '../../measure/work/stage.mjs';

const pkg = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../pkg');
const url = process.env.VITE_URL || 'http://localhost:7700';
/** A folder for a picture after each paste and after the photos. */
const folder = process.env.WORK_SHOTS;
const shots = folder && (async (what, page) => fs.writeFileSync(path.join(folder, `${what.replace(/\W+/g, '-')}.png`), await page.screenshot()));
/**
 * The most work for one key, about two times as much as the worst part needs. A letter paints its page, and sometimes also the next one.
 * No key makes the editor measure all letters of the document again, also not the first one that is not in the font of its text.
 */
const LIMITS = { pages: 4, calls: 400, measures: 0 };

/** The faults that FORK.md names. A new one is a fault of the change. If one is repaired, remove it here. */
const KNOWN = [
  'select a word with a double click',
  'select a paragraph with a triple click',
  'use the keys after a choice in the list of the line spacing',
  'place the text from top to bottom in all cells of a block, only in the cell with the caret',
  'keep the lines, widths, fills and places of the cells of a table that comes from another document',
  'keep the notes of a text that comes from another document. Each note becomes a new line',
  'keep superscript letters of a table that comes from another document',
  'leave the caret in the cell after Delete removes a photo. The caret goes below the table',
];

/** Counts the work of the page while a part types. */
async function count(page) {
  await page.evaluate(() => {
    const work = (window.__work = { calls: 0, pages: 0, measures: 0 });
    // The editor draws a page in some layers, and the text is in the layer `flow`.
    const draws = /^render(Viewport)?Page(Patch)?ToCanvas/;
    for (const [name, one] of Object.entries(Object.getOwnPropertyDescriptors(Object.getPrototypeOf(window.__wasm.doc)))) {
      if (typeof one.value !== 'function' || name === 'constructor') continue;
      Object.getPrototypeOf(window.__wasm.doc)[name] = function (...values) { work.calls++; if (name === 'collectCanvasMetricRequests') work.measures++; if (draws.test(name) && (values[3] ?? 'flow') === 'flow') work.pages++; return one.value.apply(this, values); };
    }
  });
}

/** Plays these parts one after the other, and checks their results. */
export async function testWork(...names) {
  const browser = await launchBrowser();
  const server = await startServer();
  try {
    for (const name of names) {
      const part = PARTS.find((one) => one.name === name);
      setTestCase(name);
      const { me, page, errors, close } = await openEditor(browser, server, { url, scale: 1, settings: part.settings });
      await page.waitForFunction(() => window.__wasm?.doc, { timeout: 60000 });
      await count(page);
      const most = { pages: 0, calls: 0, measures: 0 };
      const result = await play(part, { me, folder: pkg, size: 'short', shots, work: async (act) => {
        const before = await page.evaluate(() => ({ ...window.__work }));
        const keys = await act();
        const after = await page.evaluate(() => ({ ...window.__work }));
        for (const kind of Object.keys(most)) most[kind] = Math.max(most[kind], (after[kind] - before[kind]) / keys);
        return keys;
      } });
      await result.check();
      const kinds = Object.entries(result.steps).filter(([kind]) => !kind.includes(':')).map(([kind, times]) => `${times.length} ${kind}`);
      assert(!result.problems.length, `${name}: the document is right after ${kinds.join(', ')}${result.problems.map((text) => `\n    ${text}`).join('')}`);
      const fresh = result.cannot.filter((text) => !KNOWN.includes(text));
      assert(!fresh.length, `${name}: the editor does all that it did before${fresh.map((text) => `\n    It cannot ${text}`).join('')}`);
      assert(!errors.length, `${name}: the page has no error ${errors.join(' ')}`);
      assert(!most.calls || most.pages, `${name}: the test sees how the editor draws a page`);
      for (const [kind, limit] of Object.entries(LIMITS)) assert(most[kind] <= limit, `${name}: one key needs ${most[kind].toFixed(1)} ${kind}, and at most ${limit}`);
      await close();
    }
  } finally {
    await closeBrowser(browser);
    server.close();
  }
}
