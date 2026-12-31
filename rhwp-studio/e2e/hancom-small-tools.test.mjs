/**
 * The small functions of Hancom's program: document details, a text file, control codes, characters in a shape,
 * text above a word, codes for the page number, quick formulas, the outline and the parts of the window.
 */
import { runTest, createNewDocument, assert, setTestCase, screenshot } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

const choose = async (page, command) => {
  await page.evaluate((id) => {
    const item = document.querySelector(`.md-item[data-cmd="${id}"]`);
    item.closest('.menu-item').querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    if (item.classList.contains('disabled')) throw new Error(`${id} is grey`);
    item.click();
  }, command);
  await settle(page);
};
const confirm = async (page) => { await page.click('.modal-overlay .dialog-btn-primary'); await settle(page); };
const undo = async (page) => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
const type = async (page, text) => { await page.keyboard.type(text); await settle(page); };
const text = (page, para = 0) => page.evaluate((at) => window.__wasm.getTextRange(0, at, 0, 99), para);
const codes = (page, ...kinds) => page.evaluate((list) => window.__wasm.getControlCodes(list).length, kinds);
const fresh = async (page) => { await page.evaluate(() => window.__documentState?.markClean('test')); await createNewDocument(page); };
const select = async (page, count) => {
  for (let index = 0; index < count; index++) { await page.keyboard.down('Shift'); await page.keyboard.press('ArrowLeft'); await page.keyboard.up('Shift'); }
  await settle(page);
};

runTest('Small functions of Hancom’s program', async ({ page }) => {
  await createNewDocument(page);
  setTestCase('문서 정보');
  const made = await page.evaluate(() => window.__wasm.getDocumentSummary());
  assert(made.author === '' && made.lastSavedBy === '' && Date.now() - Date.parse(made.createdAt) < 60_000, `a new document names nobody and has the time of now: ${JSON.stringify(made)}`);
  await type(page, 'one two three');
  await page.keyboard.press('Enter');
  await type(page, '가나 다');
  await choose(page, 'tool:word-count');
  const counts = await page.$$eval('.info-list dd', (all) => all.slice(0, 4).map((one) => one.textContent));
  assert(counts.join() === '17,14,5,1', `characters, characters without spaces, words, pages: ${counts}`);
  await screenshot(page, 'word-count');
  await page.click('.dialog-tab[data-tab="summary"]');
  await page.focus('.form-dialog-part.active input');
  await page.keyboard.type('Report');
  await confirm(page);
  const title = () => page.evaluate(() => {
    const other = new window.__wasm.doc.constructor(window.__wasm.exportHwp());
    const summary = JSON.parse(other.getDocumentSummary());
    other.free();
    return summary.title;
  });
  assert(await title() === 'Report', 'the file has the title');
  await undo(page);
  assert(await title() === '', 'undo removes it');

  setTestCase('텍스트 문서');
  await page.evaluate(() => {
    window.__files = [];
    URL.createObjectURL = (blob) => { window.__files.push(blob); return 'blob:test'; };
    HTMLAnchorElement.prototype.click = function click() { if (this.download) window.__name = this.download; };
  });
  await choose(page, 'file:export-text');
  const file = await page.evaluate(async () => ({ name: window.__name, bytes: [...new Uint8Array(await window.__files.at(-1).arrayBuffer())].slice(0, 3), text: await window.__files.at(-1).text() }));
  assert(file.name.endsWith('.txt') && file.bytes.join() === '239,187,191', `a text file with a mark for Unicode: ${file.name}`);
  assert(file.text.replace(/^\uFEFF/, '').startsWith('one two three\r\n가나 다'), 'it has all text');

  setTestCase('글자 겹치기 and 덧말 넣기');
  await fresh(page);
  await type(page, 'A12');
  await select(page, 2);
  await choose(page, 'insert:char-overlap');
  await screenshot(page, 'overlap');
  assert(await page.$eval('.form-dialog input', (one) => one.value) === '12', 'the dialog starts with the selected text');
  await page.evaluate(() => document.querySelector('.glyph-choice input[value="3"]').click());
  await confirm(page);
  assert(await text(page) === 'A' && await codes(page, '글자 겹치기') === 1, 'the characters are now in one shape');
  const overlap = await page.evaluate(() => {
    const at = window.__wasm.getControlCodes(['글자 겹치기'])[0];
    return JSON.parse(window.__wasm.doc.getComposeControl(at.section, at.para, at.control));
  });
  assert(overlap.text === '12' && overlap.shape === 3 && overlap.innerSize === -3, `in a box at 100 %: ${JSON.stringify(overlap)}`);
  await type(page, 'B');
  assert(await text(page) === 'AB', 'the caret stands behind it');
  await undo(page); await undo(page);
  assert(await text(page) === 'A12' && await codes(page, '글자 겹치기') === 0, 'undo brings the text back');
  await choose(page, 'insert:ruby');
  await confirm(page);
  assert(await page.$eval('.form-dialog-error', (one) => one.textContent.length) > 0, 'an empty field gives a message');
  await page.evaluate(() => {
    const [main, ruby] = document.querySelectorAll('.form-dialog input[type=text], .form-dialog .sp-field input');
    for (const [input, value] of [[main, 'WORD'], [ruby, 'small']]) { input.value = value; input.dispatchEvent(new Event('input', { bubbles: true })); }
  });
  await screenshot(page, 'ruby');
  await confirm(page);
  assert(await codes(page, '덧말') === 1, 'the small text is in the document');

  setTestCase('현재 쪽 번호, 전체 쪽수, 파일 이름, 날짜');
  await fresh(page);
  await type(page, 'AB');
  await page.keyboard.press('ArrowLeft');
  await choose(page, 'insert:current-page');
  await choose(page, 'insert:total-pages');
  assert(await codes(page, '쪽 번호') === 1 && await codes(page, '전체 쪽수') === 1, 'both codes are there');
  assert(/^A\s*\S*\s*B$/.test(await text(page)), `between the letters: ${JSON.stringify(await text(page))}`);
  await type(page, 'X');
  assert((await text(page)).endsWith('XB'), 'the caret stands behind them');
  await page.keyboard.press('End');
  await choose(page, 'insert:file-name');
  assert((await text(page)).endsWith('.hwp'), 'the name of the file');
  await page.keyboard.press('Enter');
  await choose(page, 'insert:date-text');
  assert((await text(page, 1)).includes(String(new Date().getFullYear())), `the date: ${await text(page, 1)}`);

  setTestCase('조판 부호 지우기');
  await choose(page, 'edit:erase-codes');
  await screenshot(page, 'erase-codes');
  const labels = await page.$$eval('.check-list label', (all) => all.map((one) => one.textContent));
  assert(labels.some((one) => /쪽 번호 \(1\)/.test(one)), `the dialog shows only what the document has: ${labels}`);
  await page.evaluate(() => [...document.querySelectorAll('.check-list label')].find((one) => /쪽 번호 \(1\)/.test(one.textContent)).querySelector('input').click());
  await confirm(page);
  assert(await codes(page, '쪽 번호') === 0 && await codes(page, '전체 쪽수') === 1, 'only the chosen kind is away');
  await undo(page);
  assert(await codes(page, '쪽 번호') === 1, 'undo brings it back');

  setTestCase('개요 적용/해제');
  const style = () => page.evaluate(() => window.__wasm.getStyleAt(0, 1).name);
  await page.evaluate(() => { window.__inputHandler.cursor.moveTo({ sectionIndex: 0, paragraphIndex: 1, charOffset: 0 }); window.__inputHandler.updateCaret(); });
  await choose(page, 'format:toggle-outline');
  assert(await style() === '개요 1', 'the paragraph is a heading');
  await choose(page, 'format:toggle-outline');
  assert(await style() === '바탕글', 'the second time it is plain text');

  setTestCase('쉬운 계산식');
  await fresh(page);
  const table = await page.evaluate(() => {
    const one = JSON.parse(window.__wasm.doc.createTable(0, 0, 0, 3, 3));
    ['10', '20', '', '30', '5', '', '', '', ''].forEach((value, index) => { if (value) window.__wasm.insertTextInCell(0, one.paraIdx, one.controlIdx, index, 0, 0, value); });
    window.__eventBus.emit('document-changed');
    return one;
  });
  const cell = (index) => page.evaluate((one, at) => window.__wasm.getTextInCell(0, one.paraIdx, one.controlIdx, at, 0, 0, 20), table, index);
  const caret = async (index) => {
    await page.evaluate((one, at) => {
      window.__inputHandler.cursor.moveTo({ sectionIndex: 0, paragraphIndex: one.paraIdx, charOffset: 0, parentParaIndex: one.paraIdx, controlIndex: one.controlIdx, cellIndex: at, cellParaIndex: 0 });
      window.__inputHandler.updateCaret();
    }, table, index);
    await settle(page);
  };
  await caret(2);
  assert(await page.$eval('#sb-cell', (one) => one.textContent) === 'C1', 'the status bar shows the name of the cell');
  await choose(page, 'table:row-sum');
  assert(await cell(2) === '30', `the sum of the row: ${await cell(2)}`);
  await caret(6);
  await choose(page, 'table:column-product');
  assert(await cell(6) === '300', `the product of the column: ${await cell(6)}`);
  await undo(page);
  assert(await cell(6) === '', 'undo clears the cell');
  await caret(5);
  await choose(page, 'table:row-average');
  assert(await cell(5) === '17.5', `the average of the row: ${await cell(5)}`);

  setTestCase('문서 창');
  const shows = (selector) => page.$eval(selector, (one) => one.getClientRects().length > 0);
  for (const [command, selector] of [['view:status-bar', '#status-bar'], ['view:ruler-horizontal', '#h-ruler'], ['view:ruler-vertical', '#v-ruler']]) {
    await choose(page, command);
    assert(!await shows(selector), `${selector} is away`);
    const box = await page.$eval('#scroll-container', (one) => one.getBoundingClientRect().width > 300);
    assert(box, 'the document keeps its place');
  }
  assert(await page.evaluate(() => JSON.parse(localStorage.getItem('rhwp-settings')).view.hiddenWindowParts.length) === 3, 'the settings keep it');
  for (const command of ['view:status-bar', 'view:ruler-horizontal', 'view:ruler-vertical']) await choose(page, command);
  assert(await shows('#status-bar') && await shows('#h-ruler') && await shows('#v-ruler'), 'all parts are back');
  await page.click('#sb-mode');
  assert(await page.evaluate(() => window.__inputHandler.insertMode) === false, 'a click on the mode changes it');
  await page.click('#sb-mode');
  await choose(page, 'view:show-pictures');
  assert(await page.$eval('[data-cmd="view:show-pictures"]', (one) => one.getAttribute('aria-checked')) === 'false', 'the pictures are away');
  await fresh(page);
  assert(await page.$eval('[data-cmd="view:show-pictures"]', (one) => one.getAttribute('aria-checked')) === 'true', 'a new document shows them');
});
