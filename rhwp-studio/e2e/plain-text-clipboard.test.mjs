/**
 * Copy and paste without formatting. The copy puts only the text on the clipboard. The paste gives the text the
 * format of the place, in the body and in a cell, with one step of the history.
 */
import assert from 'node:assert/strict';
import { createNewDocument, runTest, typeText } from './helpers.mjs';
import { clickCell, pastePicture, selectPicture, settle } from './picture-helpers.mjs';

/** On a Mac, Control+Shift+C and Control+Shift+V are keys of Hancom's program for other commands. */
const COMMAND_KEY = process.platform === 'darwin' ? 'Meta' : 'Control';
const HTML = '<p><b><span style="font-size:30pt">one</span></b></p><p><b>two</b></p>';

await runTest('Copy and paste without formatting', async ({ page, browser }) => {
  const text = (paragraph) => page.evaluate((p) => window.__wasm.getTextRange(0, p, 0, 100), paragraph);
  const isBold = (paragraph, offset) => page.evaluate(
    (p, at) => window.__wasm.getCharPropertiesAt(0, p, at).bold === true, paragraph, offset);
  const undo = async () => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
  const steps = () => page.evaluate(() => window.__inputHandler.history.undoStack.length);
  const boldText = async (value) => {
    await createNewDocument(page);
    await typeText(page, value);
    await page.evaluate((length) => {
      window.__wasm.applyCharFormat(0, 0, 0, length, JSON.stringify({ bold: true, fontSize: 2000 }));
      window.__inputHandler.eventBus.emit('document-changed');
    }, value.length);
  };
  const keys = async (key, options) => {
    await page.keyboard.down(COMMAND_KEY);
    await page.keyboard.down('Shift');
    await page.keyboard.down(key, options);
    await page.keyboard.up(key);
    await page.keyboard.up('Shift');
    await page.keyboard.up(COMMAND_KEY);
    await settle(page);
  };
  /** The paste of the browser, with the key before it if the paste is one without format. */
  const paste = async (data, plain) => {
    if (plain) await keys('KeyV');
    await page.evaluate((content) => {
      const clipboardData = new DataTransfer();
      for (const [type, value] of Object.entries(content)) clipboardData.setData(type, value);
      window.__inputHandler.textarea.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
    }, data);
    await settle(page);
  };

  // Text of another program: the usual paste keeps its format, the other one does not. The next paste is a usual one.
  await createNewDocument(page);
  await paste({ 'text/html': HTML, 'text/plain': 'one\r\ntwo' }, true);
  assert.deepEqual([await text(0), await text(1), await isBold(0, 1), await isBold(1, 1)], ['one', 'two', false, false]);
  assert.equal(await steps(), 1, 'one step');
  await undo();
  assert.equal(await text(0), '');
  await paste({ 'text/html': HTML, 'text/plain': 'one\r\ntwo' }, false);
  assert.deepEqual([await text(0), await isBold(0, 1)], ['one', true], 'the usual paste');

  // The text takes the format of the place and the place of the selection.
  await boldText('abcd');
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.down('Shift');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.up('Shift');
  const before = await steps();
  await paste({ 'text/html': '<i>x</i>', 'text/plain': 'x\ny' }, true);
  assert.deepEqual([await text(0), await text(1)], ['ax', 'yd']);
  assert.deepEqual([await isBold(0, 1), await isBold(1, 0)], [true, true], 'the format of the place');
  assert.equal(await steps(), before + 1, 'one step');
  await undo();
  assert.equal(await text(0), 'abcd');

  // Lines in a cell stay in the cell.
  await createNewDocument(page);
  const table = await page.evaluate(async () => {
    const made = window.__wasm.createTable(0, 0, 0, 2, 2);
    ['A', 'B', 'C', 'D'].forEach((value, cell) =>
      window.__wasm.insertTextInCell(0, made.paraIdx, made.controlIdx, cell, 0, 0, value));
    await window.__canvasView.loadDocument();
    return { paraIdx: made.paraIdx, controlIdx: made.controlIdx };
  });
  const cellTexts = (cell) => page.evaluate(({ paraIdx, controlIdx }, index) => Array.from(
    { length: window.__wasm.getCellParagraphCount(0, paraIdx, controlIdx, index) },
    (_, para) => window.__wasm.getTextInCell(0, paraIdx, controlIdx, index, para, 0, 100)), table, cell);
  await clickCell(page, table, 3);
  await page.keyboard.press('End');
  const inCell = await steps();
  await paste({ 'text/html': HTML, 'text/plain': 'one\ntwo' }, true);
  assert.deepEqual(await cellTexts(3), ['Done', 'two']);
  assert.equal(await steps(), inCell + 1, 'one step');
  await undo();
  assert.deepEqual(await cellTexts(3), ['D']);

  // The clipboard of the system.
  if (browser._isRemote) return;
  await browser.defaultBrowserContext().overridePermissions(new URL(page.url()).origin,
    ['clipboard-read', 'clipboard-write', 'clipboard-sanitized-write']);
  await page.bringToFront();
  const clipboard = () => page.evaluate(async () => {
    const [item] = await navigator.clipboard.read();
    return { types: item.types, text: await navigator.clipboard.readText() };
  });
  const run = (command) => page.evaluate((id) => window.__inputHandler.dispatcher.dispatch(id), command);

  // The copy has only the text. A usual paste of it takes the format of the place.
  await boldText('abc');
  await page.keyboard.down('Shift');
  await page.keyboard.press('Home');
  await page.keyboard.up('Shift');
  await keys('KeyC');
  assert.deepEqual(await clipboard(), { types: ['text/plain'], text: 'abc' });
  await createNewDocument(page);
  await run('edit:paste');
  await page.waitForFunction(() => window.__wasm.getTextRange(0, 0, 0, 10) === 'abc');
  assert.equal(await isBold(0, 1), false, 'copied without format');

  // The usual copy, and the paste command without format in the menu.
  await boldText('abc');
  await page.evaluate(() => { window.__inputHandler.performSelectAll(); window.__inputHandler.performCopy(); });
  await page.keyboard.press('End');
  await page.keyboard.press('Enter');
  await page.evaluate(() => window.__wasm.applyCharFormat(0, 1, 0, 0, JSON.stringify({ bold: false })));
  await createNewDocument(page);
  await run('edit:paste-plain');
  await page.waitForFunction(() => window.__wasm.getTextRange(0, 0, 0, 10) === 'abc');
  assert.equal(await isBold(0, 1), false, 'pasted without format');

  // The key gives the paste to the browser. The browser tells the editor only the text.
  await createNewDocument(page);
  await keys('KeyV', { commands: ['PasteAndMatchStyle'] });
  await page.waitForFunction(() => window.__wasm.getTextRange(0, 0, 0, 10) === 'abc');
  assert.equal(await isBold(0, 1), false, 'pasted with the key');
  assert.equal(await steps(), 1);

  // A selected table, and a selection with a table in it, give the text of the cells.
  await createNewDocument(page);
  await page.evaluate(async () => {
    const made = window.__wasm.createTable(0, 0, 0, 2, 2);
    ['A', 'B', 'C', 'D'].forEach((value, cell) =>
      window.__wasm.insertTextInCell(0, made.paraIdx, made.controlIdx, cell, 0, 0, value));
    await window.__canvasView.loadDocument();
  });
  await clickCell(page, table, 0);
  await page.keyboard.press('Escape');
  await settle(page);
  assert.equal(await page.evaluate(() => window.__inputHandler.cursor.isInTableObjectSelection()), true);
  await keys('KeyC');
  assert.deepEqual(await clipboard(), { types: ['text/plain'], text: 'A\tB\nC\tD' });
  await page.keyboard.press('Escape');
  await page.evaluate(() => { window.__inputHandler.performSelectAll(); window.__inputHandler.performCopyPlain(); });
  assert.match((await clipboard()).text, /A\tB\r?\nC\tD/);

  // A picture has no text. The clipboard stays as it is.
  await createNewDocument(page);
  await pastePicture(page, 40, 20);
  await selectPicture(page);
  await run('edit:copy-plain');
  await page.waitForFunction(() => /no text|글자가 없습니다/.test(document.body.innerText)
    || /복사할 글자가/.test(document.body.innerText));
  assert.match((await clipboard()).text, /A\tB/);
  console.log('PASS: copy and paste without formatting');
});
