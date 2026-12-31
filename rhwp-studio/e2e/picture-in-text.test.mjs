/**
 * A new picture goes into the text at the cursor: after a paste, a drop and the command of the menu, in the
 * body, in a table cell and in a table inside a cell. The picture stays there in the saved file.
 */
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createNewDocument, runTest, typeText } from './helpers.mjs';
import { cellsOf, clickCell, drag, handleAt, pastePicture, pictureProps, pictures, pointOnPage, reopen, selectPicture, settle } from './picture-helpers.mjs';

const near = (actual, expected, tolerance, what) =>
  assert.ok(Math.abs(actual - expected) <= tolerance, `${what}: ${actual}, expected ${expected}`);
const inside = (picture, cell, what) => assert.ok(
  picture.x >= cell.x - 0.5 && picture.y >= cell.y - 0.5
    && picture.x + picture.w <= cell.x + cell.w + 0.5 && picture.y + picture.h <= cell.y + cell.h + 0.5,
  `${what}: ${JSON.stringify([picture.x, picture.y, picture.w, picture.h])} in ${JSON.stringify(cell)}`,
);

await runTest('A new picture goes into the text at the cursor', async ({ page, browser }) => {
  const cursor = () => page.evaluate(() => {
    const { charOffset, paragraphIndex, cellPath } = window.__inputHandler.cursor.getPosition();
    return { charOffset, paragraphIndex, cells: (cellPath ?? []).map((entry) => entry.cellIndex) };
  });
  const undo = async () => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
  const redo = async () => { await page.evaluate(() => window.__inputHandler.performRedo()); await settle(page); };
  const cellsOfPictures = async () => (await pictures(page)).map((c) => (c.cellPath ?? []).map((entry) => entry.cellIndex));

  // In the body, between two letters.
  await createNewDocument(page);
  await typeText(page, 'ab');
  await page.keyboard.press('ArrowLeft');
  await pastePicture(page, 320, 160);
  assert.equal((await pictureProps(page)).treatAsChar, true, 'the picture is a part of the text');
  assert.deepEqual(await cursor(), { charOffset: 2, paragraphIndex: 0, cells: [] }, 'the cursor is after the picture');
  await typeText(page, 'c');
  assert.equal(await page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, 10)), 'acb');
  const [inBody] = await pictures(page);
  const afterPicture = await page.evaluate(() => window.__wasm.getCursorRect(0, 0, 2));
  near(afterPicture.x, inBody.x + inBody.w, 2, 'the next letter is directly after the picture');
  await undo();
  await undo();
  assert.equal((await pictures(page)).length, 0, 'undo');
  await redo();
  assert.equal((await pictures(page)).length, 1, 'redo');

  // Text that is selected goes away, as with a paste of text.
  await createNewDocument(page);
  await typeText(page, 'abcd');
  await page.keyboard.down('Shift');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.press('ArrowLeft');
  await page.keyboard.up('Shift');
  await pastePicture(page, 40, 20);
  assert.equal(await page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, 10)), 'ab');
  await undo();
  assert.equal(await page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, 10)), 'abcd', 'one undo step');

  // A click in a cell, and a paste. The picture is larger than the cell.
  await createNewDocument(page);
  const table = await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 0, 0, 3, 3);
    window.__inputHandler.eventBus.emit('document-changed');
    return { paraIdx: made.paraIdx, controlIdx: made.controlIdx };
  });
  await settle(page);
  const [firstCell] = await cellsOf(page, table);
  await clickCell(page, table, 4);
  await pastePicture(page, 800, 400);
  assert.deepEqual(await cellsOfPictures(), [[4]], 'the picture is in the cell');
  let cells = await cellsOf(page, table);
  let [picture] = await pictures(page);
  inside(picture, cells[4], 'the picture is in the box of the cell');
  near(picture.w / picture.h, 2, 0.02, 'the ratio');
  assert.ok(cells[4].h > firstCell.h * 2, 'the row is higher now');
  near(cells[0].h, firstCell.h, 0.1, 'the other rows stay');
  near(cells[7].y, cells[4].y + cells[4].h, 0.1, 'the next row moved down');
  assert.deepEqual(await cursor(), { charOffset: 1, paragraphIndex: 0, cells: [4] });

  // A second picture in the same cell, and a picture in another one.
  await pastePicture(page, 60, 30);
  await clickCell(page, table, 8);
  await pastePicture(page, 60, 30);
  assert.deepEqual(await cellsOfPictures(), [[4], [4], [8]]);
  await undo();
  assert.deepEqual(await cellsOfPictures(), [[4], [4]]);
  await redo();

  // A corner makes the picture smaller, and the row gets lower. Undo gives both back.
  await selectPicture(page, 0);
  const before = await cellsOf(page, table);
  const corner = await handleAt(page, 'se');
  await drag(page, corner, { x: corner.x - 50, y: corner.y });
  cells = await cellsOf(page, table);
  [picture] = await pictures(page);
  assert.ok(picture.w < before[4].w - 30, 'the picture is smaller');
  near(picture.w / picture.h, 2, 0.05, 'the ratio after the drag');
  assert.ok(cells[4].h < before[4].h - 10, 'the row is lower');
  inside(picture, cells[4], 'after the drag');
  await undo();
  assert.deepEqual(await cellsOf(page, table), before, 'undo gives back the table');

  // The saved file has the pictures at the same places.
  const places = (await pictures(page)).map(({ x, y, w, h }) => [x, y, w, h].map(Math.round));
  for (const format of ['Hwp', 'Hwpx']) {
    await reopen(page, format);
    assert.deepEqual(await cellsOfPictures(), [[4], [4], [8]], format);
    (await pictures(page)).forEach(({ x, y, w, h }, i) => [x, y, w, h].forEach((value, k) => near(value, places[i][k], 1.5, `${format}, picture ${i}`)));
  }

  // A table inside a cell.
  await createNewDocument(page);
  const nested = await page.evaluate(() => {
    const wasm = window.__wasm;
    const outer = wasm.createTable(0, 0, 0, 2, 2);
    const cell = [{ controlIndex: outer.controlIdx, cellIndex: 3, cellParaIndex: 0 }];
    const inner = wasm.createTableInCellByPath(0, outer.paraIdx, cell, 0, { rowCount: 2, colCount: 2 });
    window.__inputHandler.eventBus.emit('document-changed');
    return { outer, inner };
  });
  await settle(page);
  assert.ok(nested.inner.ok !== false, JSON.stringify(nested.inner));
  const outer = { paraIdx: nested.outer.paraIdx, controlIdx: nested.outer.controlIdx };
  const layout = await page.evaluate(() => window.__wasm.getPageControlLayout(0).controls.filter((c) => c.type === 'table'));
  const innerBox = layout.reduce((a, b) => (a.w * a.h < b.w * b.h ? a : b));
  const inInner = await pointOnPage(page, innerBox.x + innerBox.w * 0.75, innerBox.y + innerBox.h * 0.75);
  await page.mouse.click(inInner.x, inInner.y);
  await settle(page);
  assert.deepEqual((await cursor()).cells, [3, 3], 'the cursor is in the inner table');
  await pastePicture(page, 400, 200);
  assert.deepEqual(await cellsOfPictures(), [[3, 3]]);
  [picture] = await pictures(page);
  inside(picture, (await cellsOf(page, outer))[3], 'the picture is in the inner table');

  // A picture file that the user drops on a cell, and the command of the menu.
  await createNewDocument(page);
  const last = await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 0, 0, 2, 2);
    window.__inputHandler.eventBus.emit('document-changed');
    return { paraIdx: made.paraIdx, controlIdx: made.controlIdx };
  });
  await settle(page);
  const target = (await cellsOf(page, last))[1];
  const at = await pointOnPage(page, target.x + 20, target.y + target.h / 2);
  const png = await page.evaluate(async ({ x, y }) => {
    const canvas = document.createElement('canvas');
    canvas.width = 60;
    canvas.height = 30;
    canvas.getContext('2d').fillRect(0, 0, 60, 30);
    const blob = await new Promise((done) => canvas.toBlob(done, 'image/png'));
    const files = new DataTransfer();
    files.items.add(new File([blob], 'drop.png', { type: 'image/png' }));
    const event = new DragEvent('drop', { bubbles: true, cancelable: true, clientX: x, clientY: y });
    Object.defineProperty(event, 'dataTransfer', { value: files });
    document.getElementById('scroll-container').dispatchEvent(event);
    return canvas.toDataURL('image/png').split(',')[1];
  }, at);
  await page.waitForSelector('.modal-overlay .dialog-btn-primary');
  await page.click('.modal-overlay .dialog-btn-primary');
  await page.waitForFunction(() => window.__wasm.getPageControlLayout(0).controls.some((c) => c.type === 'image'));
  await settle(page);
  assert.deepEqual(await cellsOfPictures(), [[1]], 'a drop on a cell');

  const folder = mkdtempSync(join(tmpdir(), 'rhwp-picture-'));
  try {
    const file = join(folder, 'chosen.png');
    writeFileSync(file, Buffer.from(png, 'base64'));
    await clickCell(page, last, 2);
    const [chooser] = await Promise.all([page.waitForFileChooser(), page.click('.tb-btn[data-cmd="insert:image"]')]);
    await chooser.accept([file]);
    await page.waitForFunction(() => window.__wasm.getPageControlLayout(0).controls.filter((c) => c.type === 'image').length === 2);
    await settle(page);
    assert.deepEqual((await cellsOfPictures()).sort(), [[1], [2]], 'the command puts the picture at the cursor');
  } finally {
    rmSync(folder, { recursive: true });
  }

  // Copy and paste inside the editor: the copy is in the text of the other cell.
  await selectPicture(page, 0);
  await page.evaluate(() => window.__inputHandler.performCopy());
  await settle(page);
  await page.keyboard.press('Escape');
  await clickCell(page, last, 3);
  await page.evaluate(() => {
    const ih = window.__inputHandler;
    const data = new DataTransfer();
    data.setData('text/html', `<!--rhwp-studio-clipboard:${ih.rhwpClipboardToken}--><img>`);
    ih.textarea.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
  });
  await settle(page);
  assert.deepEqual((await cellsOfPictures()).sort(), [[1], [2], [3]], 'a copied picture');
  assert.equal((await pictureProps(page, 2)).treatAsChar, true);

  // The paste command of the menu reads the clipboard of the system.
  if (!browser._isRemote) {
    await browser.defaultBrowserContext().overridePermissions(new URL(page.url()).origin,
      ['clipboard-read', 'clipboard-write', 'clipboard-sanitized-write']);
    await createNewDocument(page);
    await page.bringToFront();
    await page.evaluate(async (data) => {
      const blob = await (await fetch(`data:image/png;base64,${data}`)).blob();
      await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob })]);
    }, png);
    await page.evaluate(() => window.__inputHandler.performPaste());
    await page.waitForFunction(() => window.__wasm.getPageControlLayout(0).controls.some((c) => c.type === 'image'));
    assert.equal((await pictureProps(page)).treatAsChar, true, 'the paste command');

    // Text of this editor keeps its format. Chrome removes the mark of the editor if the page does not ask for it.
    await createNewDocument(page);
    await typeText(page, 'abc');
    const isBold = (offset) => page.evaluate((at) => window.__wasm.getCharPropertiesAt(0, 0, at).bold === true, offset);
    await page.evaluate(() => {
      window.__wasm.applyCharFormat(0, 0, 0, 3, JSON.stringify({ bold: true, fontSize: 2000 }));
      window.__inputHandler.eventBus.emit('document-changed');
      window.__inputHandler.performSelectAll();
      window.__inputHandler.performCopy();
    });
    await page.keyboard.press('End');
    await page.evaluate(() => window.__inputHandler.performPaste());
    await page.waitForFunction(() => window.__wasm.getTextRange(0, 0, 0, 10) === 'abcabc');
    assert.equal(await isBold(4), true, 'the pasted text is bold');
    assert.equal(await page.evaluate(() => window.__inputHandler.history.undoStack.at(-1).operationType
      ?? window.__inputHandler.history.undoStack.at(-1).type), 'snapshot:pasteInternal');
  }
  console.log('PASS: a new picture is in the text at the cursor');
});
