/**
 * Functions of the menus of Hancom's program that work on the document: columns of different widths, new numbers of each
 * kind, the look of the comments, a bookmark for a part of the text, and codes for the date and the name of the file.
 */
import { assert, createNewDocument, loadApp, runTest, screenshot, setTestCase, typeText } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

const run = async (page, command) => { await page.evaluate((id) => { window.__inputHandler.dispatcher.dispatch(id); }, command); await settle(page); };
const undo = async (page) => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
const fresh = async (page) => { await page.evaluate(() => window.__documentState?.markClean('test')); await createNewDocument(page); await page.evaluate(() => window.__inputHandler.focus()); };
/** The control of the field with this label in the open dialog. */
const field = (page, label, index = 0) => page.evaluateHandle((name, at) => [...document.querySelectorAll('.form-dialog :is(.sp-field, .sp-check)')]
  .filter((one) => one.getClientRects().length > 0 && (one.querySelector('.sp-label') ?? one.querySelector('span')).textContent === name)[at].querySelector('input, select, button'), label, index);
const choose = async (page, label, value) => { await (await field(page, label)).evaluate((one, chosen) => { one.value = chosen; one.dispatchEvent(new Event('change')); }, value); };
const type = async (page, label, value, index = 0) => {
  const input = await field(page, label, index);
  await input.click();
  await page.keyboard.type(String(value));
  await page.keyboard.press('Tab');
};
const accept = async (page) => { await page.click('.dialog-btn-primary'); await settle(page); };
const columns = (page) => page.evaluate(() => window.__wasm.getColumnDef(0));
const mm = (hwpunit) => Math.round(hwpunit / 7200 * 254) / 10;
const text = (page, para) => page.evaluate((at) => window.__wasm.getTextRange(0, at, 0, 500), para);

runTest('Document functions', async ({ page }) => {
  // The button for the columns is in the toolbar from 1512 px.
  await page.setViewport({ width: 1600, height: 1000 });
  await loadApp(page);

  setTestCase('Columns');
  await createNewDocument(page);
  await page.evaluate(() => {
    const line = '가나다라 마바사아 자차카타 파하 '.repeat(8);
    for (let para = 0; para < 30; para++) {
      window.__wasm.insertText(0, para, 0, line);
      if (para < 29) window.__wasm.splitParagraph(0, para, line.length);
    }
    window.__eventBus.emit('document-changed');
  });
  await settle(page);
  await page.click('#columns-dropdown > button');
  await page.click('#tb-columns-panel [data-cmd="page:col-left"]');
  await settle(page);
  let layout = await columns(page);
  assert(layout.columnCount === 2 && !layout.sameWidth && Math.abs(layout.columns[1].width / layout.columns[0].width - 2) < 0.02 && mm(layout.columns[0].gap) === 8,
    `a narrow column at the left: ${JSON.stringify(layout.columns)}`);
  await screenshot(page, 'functions-columns');
  await undo(page);
  assert((await columns(page)).columnCount === 1, 'one step of undo');

  await run(page, 'page:col-settings');
  await page.click('.column-dialog input[value="two"]');
  await (await field(page, '단 너비 동일하게')).click();
  await type(page, '너비', 50);
  await (await field(page, '구분선 넣기')).click();
  await choose(page, '종류', '8');
  await screenshot(page, 'functions-column-dialog');
  await accept(page);
  layout = await columns(page);
  assert(mm(layout.columns[0].width) === 50 && mm(layout.columns[0].gap) === 8 && layout.separatorType === 8 && !layout.sameWidth, `the dialog: ${JSON.stringify(layout)}`);
  const lines = await page.evaluate(() => window.__wasm.getSelectionRects(0, 0, 0, 0, 40).map(({ width }) => width));
  assert(Math.max(...lines) < 50 / 25.4 * 96 + 1, `the text has the width of the column: ${lines}`);
  await run(page, 'page:col-settings');
  assert(await (await field(page, '너비')).evaluate((one) => one.value) === '50.0', 'the dialog shows the columns of the document');
  await page.click('.column-dialog input[value="one"]');
  await accept(page);
  assert((await columns(page)).columnCount === 1, 'one column again');

  setTestCase('New numbers');
  await fresh(page);
  await typeText(page, 'One two three');
  await page.evaluate(() => { for (const at of [12, 7, 3]) window.__wasm.insertFootnote(0, 0, at); window.__eventBus.emit('document-changed'); });
  await settle(page);
  await page.keyboard.press('Home');
  for (let step = 0; step < 5; step++) await page.keyboard.press('ArrowRight');
  await run(page, 'page:new-page-num');
  await choose(page, '번호 종류', 'footnote');
  await type(page, '시작 번호', 7);
  await screenshot(page, 'functions-new-number');
  await accept(page);
  const notes = () => page.evaluate(() => Array.from({ length: 12 }, (_, control) => { try { return window.__wasm.getFootnoteInfo(0, 0, control).number; } catch { return null; } }).filter(Boolean).join());
  assert(await notes() === '1,7,8', `the notes after the caret get new numbers: ${await notes()}`);
  await undo(page);
  assert(await notes() === '1,2,3', `undo: ${await notes()}`);

  setTestCase('Comments');
  await page.evaluate(() => { window.__wasm.insertMemo({ section: 0, para: 0, cellPath: [] }, 0, 3, 'Reviewer', 'Please make this shorter.'); window.__eventBus.emit('document-changed'); });
  await page.waitForSelector('.memo-card');
  const card = () => page.$eval('.memo-card', (one) => {
    const style = getComputedStyle(one);
    // A mixed color has parts from 0 to 1.
    const parts = style.backgroundColor.match(/[\d.]+/g).slice(0, 3).map(Number);
    const color = parts.map((part) => Math.round(style.backgroundColor.startsWith('color(') ? part * 255 : part)).join(' ');
    return [color, style.borderTopStyle, style.borderTopWidth].join();
  });
  assert(await card() === '240 255 233,solid,1px', `the colors of Hancom's program: ${await card()}`);
  await run(page, 'insert:memo-shape');
  await choose(page, '종류', '2');
  await choose(page, '굵기', '9');
  await type(page, '너비', 70);
  await (await field(page, '배경 색')).click();
  const orange = '#ffc000';
  await page.evaluate((color) => [...document.querySelectorAll('.form-dialog .sp-color .sb-hl-swatch')].find((one) => one.title === color && one.getClientRects().length > 0).click(), orange);
  await screenshot(page, 'functions-comment-shape');
  await accept(page);
  const shape = await page.evaluate(() => window.__wasm.getMemoShape(0));
  assert(shape.lineType === 2 && shape.lineWidth === 9 && mm(shape.width) === 70 && shape.fillColor.toLowerCase() === orange, `the document: ${JSON.stringify(shape)}`);
  await page.waitForFunction(() => getComputedStyle(document.querySelector('.memo-card')).borderTopStyle === 'dashed');
  assert((await card()).startsWith('255 192 0,dashed'), `the card has the new color: ${await card()}`);
  await screenshot(page, 'functions-comment');
  await undo(page);
  await page.waitForFunction(() => getComputedStyle(document.querySelector('.memo-card')).borderTopStyle === 'solid');

  setTestCase('Block bookmark');
  // The engine refuses a bookmark that ends where a comment ends, so this is a new document.
  await fresh(page);
  await typeText(page, 'One two three');
  await page.keyboard.press('Home');
  await page.keyboard.down('Shift');
  for (let step = 0; step < 3; step++) await page.keyboard.press('ArrowRight');
  await page.keyboard.up('Shift');
  const chosen = () => page.evaluate(() => { const range = window.__inputHandler.getSelection(); return range && [range.start.charOffset, range.end.charOffset].join(); });
  const block = await chosen();
  await run(page, 'insert:bookmark');
  await page.keyboard.type('Part');
  await page.keyboard.press('Enter');
  await settle(page);
  const mark = await page.evaluate(() => window.__wasm.getBookmarks()[0]);
  assert(mark.name === 'Part' && mark.kind === 'block' && mark.start === 0 && mark.end === 3, `the bookmark holds the text: ${JSON.stringify(mark)}`);
  await page.keyboard.press('End');
  assert(await chosen() !== block, 'the selection is away');
  await run(page, 'insert:bookmark');
  assert(await page.$eval('.bm-item', (row) => row.textContent) === 'Part블록', 'the list shows the kind');
  await page.evaluate(() => document.querySelector('.bm-item').dispatchEvent(new MouseEvent('dblclick', { bubbles: true })));
  await settle(page);
  assert(await chosen() === block, `the text is selected again: ${await chosen()}, ${block}`);

  setTestCase('Codes');
  await fresh(page);
  await typeText(page, 'Date: ');
  await run(page, 'insert:date-code');
  await page.keyboard.type('.');
  await settle(page);
  const today = await page.evaluate(() => { const now = new Date(); return `${now.getFullYear()}년 ${now.getMonth() + 1}월 ${now.getDate()}일`; });
  assert(await text(page, 0) === `Date: ${today}.`, `the date: ${await text(page, 0)}`);
  await run(page, 'insert:file-name');
  const fields = await page.evaluate(() => window.__wasm.getFieldList().map(({ fieldType, value }) => `${fieldType}=${value}`).join('|'));
  const name = await page.evaluate(() => window.__wasm.fileName);
  assert(fields.includes(today) && fields.includes(name), `both are codes: ${fields}`);
  await undo(page);
  assert(await text(page, 0) === `Date: ${today}.`, `undo: ${await text(page, 0)}`);
});
