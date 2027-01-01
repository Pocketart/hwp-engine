/**
 * A letter that a person types changes one line. This test counts the work that the editor does for it: no ruler, no
 * list of the comments or of the tables of contents, no look at the letters of the other paragraphs, and no second layout.
 * A new line in a cell needs a new layout, and the letter waits for it. Thus the same task does not look for widths
 * again, and it does not make pages that nobody sees. The slow part of the first edit is done before the first key.
 * It counts calls and no time, because each computer has another speed.
 */
import { assert, createNewDocument, runTest, setTestCase } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

/** The names of the engine functions that read the full document or lay it out again. */
const LARGE = ['collectCanvasMetricRequests', 'collectNewCanvasMetricRequests', 'registerCanvasMetricReplies', 'getMemoList', 'getTablesOfContents'];
const watch = (page) => page.evaluate((names) => {
  const count = (owner, name, key = name) => {
    const old = owner[name];
    owner[name] = function (...args) { window.__work[key] = (window.__work[key] ?? 0) + 1; return old.apply(this, args); };
  };
  window.__work = {};
  for (const name of names) count(Object.getPrototypeOf(window.__wasm.doc), name);
  const engine = Object.getPrototypeOf(window.__wasm.doc);
  const { flushDeferredPagination: flush, getPageOverlayImages: images, prepareFirstEdit: prepare } = engine;
  window.__prepared = [];
  engine.prepareFirstEdit = function (section, inObject) {
    window.__prepared.push(`${section} ${inObject}`);
    return prepare.call(this, section, inObject);
  };
  let inTask = false;
  window.__lines = 0;
  engine.flushDeferredPagination = function (...args) {
    window.__lines += 1;
    inTask = true;
    setTimeout(() => { inTask = false; });
    return flush.apply(this, args);
  };
  engine.getPageOverlayImages = function (page, ...args) {
    if (inTask && !window.__canvasView.currentVisiblePages.includes(page)) {
      window.__work['a hidden page'] = (window.__work['a hidden page'] ?? 0) + 1;
    }
    return images.call(this, page, ...args);
  };
  for (const id of ['h-ruler', 'v-ruler']) count(document.getElementById(id).getContext('2d'), 'setTransform', id);
}, LARGE);
/** The work since the last call, as text */
const work = (page) => page.evaluate(() => {
  const done = Object.entries(window.__work).map(([name, times]) => `${name} ${times}`).join(', ');
  window.__work = {};
  return done;
});
const type = async (page, text) => {
  for (const letter of text) { await page.keyboard.type(letter); await settle(page); }
};
/** The editor looks for other changes some time after the last letter. */
const rest = (page) => page.evaluate(() => new Promise((done) => setTimeout(done, 1200)));

runTest('A letter does little work', async ({ page }) => {
  await createNewDocument(page);
  await page.evaluate(() => {
    const wasm = window.__wasm;
    // No font of the engine has the picture letter, so the document has widths of the browser.
    for (let para = 0; para < 120; para++) {
      wasm.insertText(0, para, 0, `${para} 가나다 😀 abc`);
      wasm.splitParagraph(0, para, wasm.getParagraphLength(0, para));
    }
    wasm.createTable(0, 30, 0, 2, 2);
    window.__eventBus.emit('document-changed');
    window.__inputHandler.focus();
  });
  await settle(page);
  await watch(page);
  const places = {
    'the text': { sectionIndex: 0, paragraphIndex: 3, charOffset: 2 },
    'a cell': { sectionIndex: 0, paragraphIndex: 30, charOffset: 0, parentParaIndex: 30, controlIndex: 0, cellIndex: 0, cellParaIndex: 0, cellPath: [{ controlIndex: 0, cellIndex: 0, cellParaIndex: 0 }] },
  };
  for (const [name, place] of Object.entries(places)) {
    setTestCase(`Letters in ${name}`);
    await page.evaluate((at) => { window.__inputHandler.moveCursorTo(at); window.__inputHandler.focus(); }, place);
    await settle(page);
    await rest(page);
    const prepared = await page.evaluate(() => window.__prepared.splice(0));
    assert(prepared.includes(`0 ${name === 'a cell'}`), `the engine prepares the first edit before it: ${prepared.join(', ') || 'no'}`);
    await type(page, 'x');
    await rest(page);
    await work(page);
    await type(page, 'abc가');
    const usual = await work(page);
    assert(usual === '', `letters that the document has: ${usual || 'nothing more'}`);
    await type(page, name === 'a cell' ? '🎈' : '🚀');
    const fresh = await work(page);
    assert(fresh === '', `a letter that is new in the document: ${fresh || 'nothing more'}`);
    const text = await page.evaluate((at) => (at.cellPath
      ? window.__wasm.getTextInCell(0, at.parentParaIndex, 0, 0, 0, 0, 20) : window.__wasm.getTextRange(0, at.paragraphIndex, 0, 20)), place);
    assert(text.includes(name === 'a cell' ? 'xabc가🎈' : 'xabc가🚀'), `the letters are there in their order: ${text}`);
  }
  setTestCase('A new line in a cell');
  const before = await page.evaluate(() => window.__lines);
  await type(page, ' a person types some more words here until the line of this cell is full');
  // The layout waits a moment for the next letter.
  await rest(page);
  const done = await work(page);
  assert(await page.evaluate(() => window.__lines) > before, 'the cell has a new line, and the pages have a new layout');
  const again = done.split(', ').filter((name) => /Metric|hidden/.test(name)).join(', ');
  assert(again === '', `no new look for widths and no hidden page: ${again || 'none'}`);
});
