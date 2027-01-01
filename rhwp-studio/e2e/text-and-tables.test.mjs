/** 표 > 문자열을 표로 and 표를 문자열로: the dialogs, one step of undo, and the line of a table at a page break. */
import { assert, createNewDocument, loadApp, runTest, setTestCase } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

const run = async (page, command) => { await page.evaluate((id) => { window.__inputHandler.dispatcher.dispatch(id); }, command); await settle(page); };
const accept = async (page) => { await page.click('.dialog-btn-primary'); await settle(page); };
const texts = (page) => page.evaluate(() => Array.from({ length: window.__wasm.getParagraphCount(0) },
  (_, para) => window.__wasm.getTextRange(0, para, 0, window.__wasm.getParagraphLength(0, para))).join('|'));
/** The cells of the first table, row by row. */
const cells = (page) => page.evaluate(() => {
  const [table] = window.__wasm.getControlCodes(['표']);
  if (!table) return '';
  const { rowCount, colCount } = window.__wasm.getTableDimensions(0, table.para, table.control);
  return Array.from({ length: rowCount }, (_, row) => Array.from({ length: colCount }, (_, col) => {
    const cell = row * colCount + col;
    return window.__wasm.getTextInCell(0, table.para, table.control, cell, 0, 0, window.__wasm.getCellParagraphLength(0, table.para, table.control, cell, 0));
  }).join(',')).join('|');
});
const TEXT = '.form-dialog input:not([type="checkbox"])';

const write = async (page, lines) => {
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate((all) => {
    all.forEach((line, para) => {
      if (para) window.__wasm.splitParagraph(0, para - 1, window.__wasm.getParagraphLength(0, para - 1));
      if (line) window.__wasm.insertText(0, para, 0, line);
    });
    window.__eventBus.emit('document-changed');
    window.__inputHandler.focus();
  }, lines);
  await settle(page);
};
/** Selects these lines. */
const select = async (page, from, to) => {
  await page.evaluate((start, end) => {
    const { cursor } = window.__inputHandler;
    cursor.clearSelection();
    cursor.moveTo({ sectionIndex: 0, paragraphIndex: start, charOffset: 0 });
    cursor.setAnchor();
    cursor.moveTo({ sectionIndex: 0, paragraphIndex: end, charOffset: window.__wasm.getParagraphLength(0, end) });
  }, from, to);
  await settle(page);
};

runTest('Text and tables', async ({ page }) => {
  await page.setViewport({ width: 1600, height: 1000 });
  await loadApp(page);

  setTestCase('Text with tabs to a table, and back');
  await write(page, ['before', 'a\tb', 'c\td\te', 'after']);
  await run(page, 'table:from-text');
  assert(!(await page.$('.form-dialog')), 'the command needs a selection');
  await select(page, 1, 2);
  await run(page, 'table:from-text');
  await accept(page);
  assert(await cells(page) === 'a,b,|c,d,e', `the cells: ${await cells(page)}`);
  assert(await texts(page) === 'before||after', `the other lines stay: ${await texts(page)}`);
  await page.keyboard.type('x');
  await settle(page);
  assert(await cells(page) === 'xa,b,|c,d,e', 'the caret is in the first cell');
  await run(page, 'table:to-text');
  await page.select('.form-dialog select', 'word');
  await accept(page);
  assert(await page.$('.form-dialog') !== null, 'the dialog needs a separator');
  await page.type(TEXT, ' / ');
  await accept(page);
  assert(await texts(page) === 'before|xa / b / |c / d / e|after', `the lines: ${await texts(page)}`);
  await run(page, 'edit:undo');
  assert(await cells(page) === 'xa,b,|c,d,e', 'one step of undo brings the table back');
  await run(page, 'edit:undo');
  await run(page, 'edit:undo');
  assert(await texts(page) === 'before|a\tb|c\td\te|after' && await cells(page) === '', `one step of undo brings the text back: ${await texts(page)}`);

  setTestCase('A separator of the user that stays');
  await write(page, ['1;2', '3;4']);
  await select(page, 0, 1);
  await run(page, 'table:from-text');
  await page.select('.form-dialog select', 'characters');
  await page.type(TEXT, ';');
  await page.click('.form-dialog input[type="checkbox"]');
  await accept(page);
  assert(await cells(page) === '1;,2|3;,4', `the separator stays in its cell: ${await cells(page)}`);

  setTestCase('The line of a table at a page break');
  await write(page, ['']);
  const table = await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 0, 0, 60, 2);
    window.__wasm.setCellProperties(0, made.paraIdx, made.controlIdx, 0, { fillType: 'solid', fillColor: '#ffe699' });
    window.__eventBus.emit('document-changed');
    return made;
  });
  const properties = () => page.evaluate(({ paraIdx, controlIdx }) => window.__wasm.getTableProperties(0, paraIdx, controlIdx), table);
  const background = () => page.evaluate(({ paraIdx, controlIdx }) => window.__wasm.getCellProperties(0, paraIdx, controlIdx, 0).fillColor, table);
  await page.evaluate(({ paraIdx, controlIdx }) => {
    window.__inputHandler.cursor.enterTableObjectSelectionDirect(0, paraIdx, controlIdx);
    window.__eventBus.emit('table-object-selection-changed', true);
  }, table);
  await settle(page);
  await run(page, 'table:cell-props');
  const line = '.tcp-dialog .break-line';
  await page.evaluate((at) => {
    const { tab } = document.querySelector(at).closest('.dialog-tab-panel').dataset;
    document.querySelector(`.tcp-dialog .dialog-tab[data-tab="${tab}"]`).click();
  }, line);
  await page.click(`${line} input[type="checkbox"]`);
  const [kind, width] = await page.$$(`${line} select`);
  await kind.select('8');
  await width.select('7');
  await accept(page);
  const { breakLine } = await properties();
  assert(JSON.stringify(breakLine) === '{"type":8,"width":7,"color":"#000000"}', `the line of the dialog: ${JSON.stringify(breakLine)}`);
  assert(await background() === '#ffe699', `OK keeps the background of a cell: ${await background()}`);
  await run(page, 'edit:undo');
  assert((await properties()).breakLine === null, 'one step of undo takes the line away');
});
