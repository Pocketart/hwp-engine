/**
 * The three ways to paste content that has a format, before the paste (toolbar, menu, 골라 붙이기) and after it (the
 * small button at the pasted content), and the button for columns.
 */
import { assert, createNewDocument, loadApp, runTest, screenshot, setTestCase, typeText } from './helpers.mjs';
import { clickCell, settle } from './picture-helpers.mjs';

const CONTENT = {
  'text/html': '<h1 style="text-align:center"><b><span style="font-size:30pt">First</span></b></h1><p style="text-align:right"><b>second</b></p>',
  'text/plain': 'First\nsecond',
};

/** The text, the bold letters, the alignment and the style of each paragraph, from the body or from a cell. */
const read = (page, cell) => page.evaluate((place) => {
  const wasm = window.__wasm;
  const count = place ? wasm.getCellParagraphCount(0, place.paraIdx, place.controlIdx, place.cell) : wasm.getParagraphCount(0);
  return Array.from({ length: count }, (_, para) => {
    const path = place && JSON.stringify([{ controlIndex: place.controlIdx, cellIndex: place.cell, cellParaIndex: para }]);
    const text = place ? wasm.getTextInCellByPath(0, place.paraIdx, path, 0, 200) : wasm.getTextRange(0, para, 0, 200);
    const runs = !text ? [] : place ? wasm.getCharShapeRunsInCellByPath(0, place.paraIdx, path, 0, text.length) : wasm.getCharShapeRuns(0, para, 0, text.length);
    const props = (at) => (place ? wasm.getCellCharPropertiesAtByPath(0, place.paraIdx, path, at) : wasm.getCharPropertiesAt(0, para, at));
    const paragraph = place ? wasm.getCellParaPropertiesAtByPath(0, place.paraIdx, path) : wasm.getParaPropertiesAt(0, para);
    return { text, bold: runs.filter((run) => props(run.startOffset).bold).map((run) => text.slice(run.startOffset, run.endOffset)).join('|'), align: paragraph.alignment };
  });
}, cell);
const say = (paragraphs) => paragraphs.map(({ text, bold, align }) => `${text} [${bold}] ${align}`).join(' / ');
const paste = async (page, mode) => {
  await page.evaluate(({ content, way }) => {
    const clipboardData = new DataTransfer();
    for (const [type, value] of Object.entries(content)) clipboardData.setData(type, value);
    window.__inputHandler.pasteNow(new ClipboardEvent('paste', { clipboardData, cancelable: true }), way);
  }, { content: CONTENT, way: mode });
  await settle(page);
};
const steps = (page) => page.evaluate(() => window.__inputHandler.history.undoStack.length);
const undo = async (page) => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
const offered = (page) => page.evaluate(() => {
  const host = document.querySelector('.paste-choice');
  return host && !host.hidden ? [...host.querySelectorAll('.dd-item')].findIndex((item) => item.getAttribute('aria-checked') === 'true') : null;
});
const choose = async (page, index) => {
  await page.click('.paste-choice > button');
  await page.click(`.paste-choice .dd-item:nth-child(${index + 1})`);
  await settle(page);
};

runTest('Paste choices', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 900 });
  await loadApp(page);

  setTestCase('In the text');
  await createNewDocument(page);
  await typeText(page, 'Here there');
  await page.evaluate(() => {
    window.__wasm.applyCharFormat(0, 0, 5, 10, JSON.stringify({ bold: true }));
    window.__eventBus.emit('document-changed');
  });
  for (let step = 0; step < 6; step++) await page.keyboard.press('ArrowLeft');
  const before = await steps(page);
  await paste(page, 'match');
  let now = await read(page);
  assert(now.length === 2 && now[0].text === 'HereFirst' && now[1].text === 'second there', `the content: ${say(now)}`);
  assert(now[0].bold === '' && now[1].bold === 'there' && now.every((one) => one.align === 'left'), `the pasted text looks like the text at the caret, and the text after it stays bold: ${say(now)}`);
  assert(await steps(page) === before + 1, 'the paste is one step of undo');
  assert(await offered(page) === 1, 'a button at the pasted text offers the other ways');
  await page.click('.paste-choice > button');
  await screenshot(page, 'paste-choice');
  await page.keyboard.press('Escape');
  await choose(page, 0);
  now = await read(page);
  assert(now.length === 2 && now[0].text === 'HereFirst' && now[0].bold === 'First' && now[1].bold.startsWith('second'), `it keeps its own format now: ${say(now)}`);
  assert(await steps(page) === before + 1 && await offered(page) === 0, 'still one step of undo');
  await choose(page, 2);
  now = await read(page);
  assert(now[0].text === 'HereFirst' && now[0].bold === '' && await steps(page) === before + 1, `only the text: ${say(now)}`);
  await page.keyboard.type('!');
  await settle(page);
  assert(await offered(page) === null && (await read(page))[1].text === 'second! there', 'the next letter takes the button away, and the caret is at the end of the pasted text');
  await undo(page);
  await undo(page);
  now = await read(page);
  assert(now.length === 1 && now[0].text === 'Here there' && now[0].bold === 'there', `undo takes back the letter and the paste: ${say(now)}`);

  setTestCase('Instead of a selection, and in a cell');
  await page.keyboard.press('End');
  await page.keyboard.down('Shift');
  for (let step = 0; step < 5; step++) await page.keyboard.press('ArrowLeft');
  await page.keyboard.up('Shift');
  await paste(page, 'keep');
  await choose(page, 1);
  now = await read(page);
  assert(now.map((one) => one.text).join('/') === 'Here First/second' && now[0].bold === 'First' && now[1].bold === 'second', `the selected text goes away one time, and the new text has its format: ${say(now)}`);
  await undo(page);
  assert((await read(page))[0].text === 'Here there', 'undo brings the selected text back');

  const table = await page.evaluate(() => { const made = window.__wasm.createTable(0, 0, 0, 2, 2); window.__eventBus.emit('document-changed'); return made; });
  await settle(page);
  await clickCell(page, table, 3);
  await page.keyboard.type('Cell');
  await paste(page, 'match');
  now = await read(page, { ...table, cell: 3 });
  assert(now.map((one) => one.text).join('/') === 'CellFirst/second' && now.every((one) => one.bold === '' && one.align === now[0].align), `in a cell: ${say(now)}`);
  await choose(page, 0);
  now = await read(page, { ...table, cell: 3 });
  assert(now[0].text === 'CellFirst' && now[0].bold === 'First', `in a cell with its own format: ${say(now)}`);

  setTestCase('Before the paste');
  await page.evaluate(() => { window.__pasted = []; window.__inputHandler.performPaste = (mode = 'keep') => { window.__pasted.push(mode); }; });
  await page.click('#toolbar [data-cmd="edit:paste"]');
  for (const mode of ['paste', 'paste-match', 'paste-plain']) {
    await page.click('#paste-dropdown > button');
    await page.click(`#tb-paste-panel [data-cmd="edit:${mode}"]`);
  }
  await page.evaluate(() => { window.__inputHandler.dispatcher.dispatch('edit:paste-special'); });
  await page.waitForSelector('.form-dialog');
  await screenshot(page, 'paste-special');
  await page.click('.form-dialog input[value="match"]');
  await page.click('.dialog-btn-primary');
  assert(await page.evaluate(() => window.__pasted.join()) === 'keep,keep,match,plain,match', `the toolbar and 골라 붙이기: ${await page.evaluate(() => window.__pasted)}`);

  setTestCase('Columns');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.setViewport({ width: 1600, height: 900 });
  const columns = async (index) => {
    await page.click('#columns-dropdown > button');
    await page.click(`#tb-columns-panel [role="menuitemradio"]:nth-of-type(${index})`);
    await settle(page);
    await page.click('#columns-dropdown > button');
    const shown = await page.evaluate(() => [window.__wasm.getColumnDef(0).columnCount, [...document.querySelectorAll('#tb-columns-panel [role="menuitemradio"]')].findIndex((item) => item.getAttribute('aria-checked') === 'true')]);
    if (index === 2) await screenshot(page, 'columns');
    await page.keyboard.press('Escape');
    return shown;
  };
  for (const count of [2, 3, 1]) assert((await columns(count)).join() === `${count},${count - 1}`, `${count} columns, and the button shows it`);
});
