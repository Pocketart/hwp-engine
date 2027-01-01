/** 정렬 for lines and for rows, and 셀 붙이기 in the seven ways: the dialogs, the button at the pasted cells, and one step of undo. */
import { assert, createNewDocument, loadApp, runTest, screenshot, setTestCase } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

const run = async (page, command) => { await page.evaluate((id) => { window.__inputHandler.dispatcher.dispatch(id); }, command); await settle(page); };
const accept = async (page) => { await page.click('.dialog-btn-primary'); await settle(page); };
const said = (page, message) => page.waitForFunction((one) => document.body.innerText.includes(one), { timeout: 5000 }, message).then(() => true, () => false);
const lines = (page) => page.evaluate(() => Array.from({ length: window.__wasm.getParagraphCount(0) },
  (_, para) => window.__wasm.getTextRange(0, para, 0, window.__wasm.getParagraphLength(0, para))).join('|'));
/** The cells of a table, row by row. */
const cells = (page, table) => page.evaluate(({ paraIdx, controlIdx }) => {
  const wasm = window.__wasm;
  const { rowCount, cellCount } = wasm.getTableDimensions(0, paraIdx, controlIdx);
  const text = (cell) => wasm.getTextInCell(0, paraIdx, controlIdx, cell, 0, 0, wasm.getCellParagraphLength(0, paraIdx, controlIdx, cell, 0));
  const columns = cellCount / rowCount;
  return Array.from({ length: rowCount }, (_, row) => Array.from({ length: columns }, (_, column) => text(row * columns + column)).join(',')).join('|');
}, table);

const write = async (page, all) => {
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate((list) => {
    list.forEach((line, para) => {
      if (para) window.__wasm.splitParagraph(0, para - 1, window.__wasm.getParagraphLength(0, para - 1));
      window.__wasm.insertText(0, para, 0, line);
    });
    window.__eventBus.emit('document-changed');
    window.__inputHandler.focus();
  }, all);
  await settle(page);
};
/** A table in the paragraph `para`. The text of each cell is its value. */
const makeTable = async (page, para, rows) => {
  const table = await page.evaluate((at, values) => {
    const made = window.__wasm.createTable(0, at, 0, values.length, values[0].length);
    values.flat().forEach((value, cell) => window.__wasm.insertTextInCell(0, made.paraIdx, made.controlIdx, cell, 0, 0, value));
    window.__eventBus.emit('document-changed');
    return { paraIdx: made.paraIdx, controlIdx: made.controlIdx };
  }, para, rows);
  await settle(page);
  return table;
};
/** Puts the caret into a cell. `all` selects all cells of the table. */
const inCells = async (page, { paraIdx, controlIdx }, first, all = false) => {
  await page.evaluate((para, control, cell, every) => {
    const { cursor } = window.__inputHandler;
    if (cursor.isInCellSelectionMode()) window.__inputHandler.exitCellSelectionMode();
    cursor.clearSelection();
    window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0, parentParaIndex: para, controlIndex: control, cellIndex: cell, cellParaIndex: 0 });
    window.__inputHandler.focus();
    if (every) {
      cursor.enterCellSelectionMode();
      cursor.selectAllCells();
      window.__inputHandler.updateCellSelection();
    }
  }, paraIdx, controlIdx, first, all);
  await settle(page);
};

runTest('Sort and paste cells', async ({ page }) => {
  await page.setViewport({ width: 1600, height: 1000 });
  await loadApp(page);

  setTestCase('Sort lines of text');
  await write(page, ['names', 'pear\t3', 'apple\t20', 'fig\t1', 'end']);
  await page.evaluate(() => {
    const { cursor } = window.__inputHandler;
    cursor.moveTo({ sectionIndex: 0, paragraphIndex: 1, charOffset: 0 });
    cursor.setAnchor();
    cursor.moveTo({ sectionIndex: 0, paragraphIndex: 3, charOffset: 2 });
  });
  await run(page, 'edit:sort');
  await screenshot(page, 'sort');
  await accept(page);
  assert(await lines(page) === 'names|apple\t20|fig\t1|pear\t3|end', `in the order of the letters: ${await lines(page)}`);
  await run(page, 'edit:undo');
  assert(await lines(page) === 'names|pear\t3|apple\t20|fig\t1|end', `one step of undo: ${await lines(page)}`);

  setTestCase('Sort the rows of a table');
  const numbers = await makeTable(page, 0, [['b', '12'], ['a', '9'], ['c', '100']]);
  await inCells(page, numbers, 0);
  await run(page, 'edit:sort');
  const [field, kind] = await page.$$('.form-dialog select');
  await field.select('2');
  await kind.select('numberDown');
  await accept(page);
  assert(await cells(page, numbers) === 'c,100|b,12|a,9', `the largest number first: ${await cells(page, numbers)}`);
  await run(page, 'edit:undo');
  assert(await cells(page, numbers) === 'b,12|a,9|c,100', `one step of undo: ${await cells(page, numbers)}`);

  setTestCase('Paste cells');
  await write(page, ['', '']);
  const from = await makeTable(page, 1, [['1', '2'], ['3', '4']]);
  const to = await makeTable(page, 0, [['a', 'b'], ['c', 'd']]);
  from.paraIdx += await page.evaluate(({ paraIdx }) => window.__wasm.getControlCodes(['표']).map((one) => one.para).find((para) => para > paraIdx) - paraIdx, to) + to.paraIdx - from.paraIdx;
  assert(await cells(page, from) === '1,2|3,4' && await cells(page, to) === 'a,b|c,d', 'the test has two tables');
  const clipboard = await page.evaluateHandle(() => new DataTransfer());
  await inCells(page, from, 0, true);
  await page.evaluate((data) => window.__inputHandler.onCopy(new ClipboardEvent('copy', { clipboardData: data, cancelable: true })), clipboard);
  const paste = async (way) => {
    await page.evaluate((data, mode) => window.__inputHandler.pasteNow(new ClipboardEvent('paste', { clipboardData: data, cancelable: true }), mode), clipboard, way);
    await settle(page);
  };
  await inCells(page, to, 0);
  await paste('keep');
  assert(await cells(page, to) === '1,2|3,4', `over the cells: ${await cells(page, to)}`);
  const choose = async (icon) => {
    await page.click('.paste-choice > button');
    await page.evaluate((name) => { [...document.querySelectorAll('.paste-choice .dd-item')].find((item) => !item.hidden && item.querySelector(`.icon-${name}`)).click(); }, icon);
    await settle(page);
  };
  await page.click('.paste-choice > button');
  await screenshot(page, 'paste-cells');
  const shown = await page.evaluate(() => [...document.querySelectorAll('.paste-choice .dd-item')].filter((item) => item.getClientRects().length > 0).length);
  assert(shown === 7, `the button at the cells has the seven choices: ${shown}`);
  await page.keyboard.press('Escape');
  await choose('col-right');
  assert(await cells(page, to) === 'a,1,2,b|c,3,4,d', `to the right of the cell: ${await cells(page, to)}`);
  await choose('col-left');
  assert(await cells(page, to) === '1,2,a,b|3,4,c,d', `to the left: ${await cells(page, to)}`);
  await choose('row-below');
  assert(await cells(page, to) === 'a,b|1,2|3,4|c,d', `below: ${await cells(page, to)}`);
  await choose('row-above');
  assert(await cells(page, to) === '1,2|3,4|a,b|c,d', `above: ${await cells(page, to)}`);
  await choose('table');
  assert(await cells(page, to) === 'a,b|c,d' && await page.evaluate(() => window.__wasm.getControlCodes(['표']).length) === 3, `as a table in the cell: ${await cells(page, to)}`);
  await choose('paste-plain');
  assert(await cells(page, to) === '1,2|3,4', `only the contents: ${await cells(page, to)}`);
  await run(page, 'edit:undo');
  assert(await cells(page, to) === 'a,b|c,d', `all choices are one step of undo: ${await cells(page, to)}`);

  setTestCase('Cells without a place, and the dialog');
  await inCells(page, to, 3);
  await paste('keep');
  assert(await cells(page, to) === 'a,b|c,1' && await said(page, '표 밖에 놓이는 셀은 붙이지 않았습니다.'), `a message says that three cells are away: ${await cells(page, to)}`);
  await page.evaluate(() => { window.__inputHandler.performPaste = (mode) => { window.__mode = mode; }; });
  await run(page, 'edit:paste-special');
  await page.waitForSelector('.form-dialog .paste-cells');
  await screenshot(page, 'paste-cells-dialog');
  await page.click('.form-dialog input[value="below"]');
  await accept(page);
  assert(await page.evaluate(() => window.__mode) === 'below', '골라 붙이기 asks for the place of the cells');
});
