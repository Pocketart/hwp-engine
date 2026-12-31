/**
 * The comma of thousands and the decimal places: in all selected cells, also of a table in a cell, as one step of undo.
 */
import { runTest, createNewDocument, loadApp, assert, setTestCase } from './helpers.mjs';
import { clickCell, settle } from './picture-helpers.mjs';

const run = async (page, id) => { await page.evaluate((command) => window.__inputHandler.dispatcher.dispatch(command), id); await settle(page); };

runTest('Numbers in cells', async ({ page }) => {
  await loadApp(page);
  await createNewDocument(page);
  setTestCase('Selected cells');
  const { outer, inner } = await page.evaluate(() => {
    const wasm = window.__wasm;
    const outer = wasm.createTable(0, 0, 0, 2, 2);
    const place = { controlIndex: outer.controlIdx, cellIndex: 3, cellParaIndex: 0 };
    const inner = wasm.createTableInCellByPath(0, outer.paraIdx, [place], 0, { rowCount: 2, colCount: 2 }).cellPath;
    ['1234567', '합계', '2500원', '2027-01-01'].forEach((text, cell) => {
      if (cell < 3) wasm.insertTextInCell(0, outer.paraIdx, outer.controlIdx, cell, 0, 0, text);
      wasm.insertTextInCellByPath(0, outer.paraIdx, JSON.stringify([...inner.slice(0, -1), { ...inner.at(-1), cellIndex: cell }]), 0, text);
    });
    window.__eventBus.emit('document-changed');
    return { outer, inner };
  });
  await settle(page);
  const texts = (path) => page.evaluate(({ para, cells }) => cells.map((cell) => {
    const at = JSON.stringify(cell);
    return window.__wasm.getTextInCellByPath(0, para, at, 0, window.__wasm.getCellParagraphLengthByPath(0, para, at));
  }).join('|'), { para: outer.paraIdx, cells: [0, 1, 2, 3].slice(0, path.length > 1 ? 4 : 3).map((cell) => [...path.slice(0, -1), { ...path.at(-1), cellIndex: cell }]) });
  const flat = [{ controlIndex: outer.controlIdx, cellIndex: 0, cellParaIndex: 0 }];
  const selectAll = async (path) => {
    await page.keyboard.press('Escape');
    await clickCell(page, { paraIdx: outer.paraIdx, controlIdx: outer.controlIdx, path: path.length > 1 ? path : undefined }, 0);
    for (let step = 0; step < 3; step++) await page.keyboard.press('F5');
    await settle(page);
  };
  for (const [name, path, before, commas, places] of [
    ['the table', flat, '1234567|합계|2500원', '1,234,567|합계|2,500원', '1,234,567.0|합계|2,500.0원'],
    ['the table in a cell', inner, '1234567|합계|2500원|2027-01-01', '1,234,567|합계|2,500원|2027-01-01', '1,234,567.0|합계|2,500.0원|2027-01-01'],
  ]) {
    await selectAll(path);
    assert(await texts(path) === before, `before, ${name}: ${await texts(path)}`);
    await run(page, 'table:separator-add');
    assert(await texts(path) === commas, `자릿점 넣기, ${name}: ${await texts(path)}`);
    await run(page, 'table:decimal-add');
    assert(await texts(path) === places, `소수점 자릿수 늘리기, ${name}: ${await texts(path)}`);
    assert(await page.evaluate(() => window.__inputHandler.isInCellSelectionMode()), 'the cells stay selected');
    await run(page, 'table:decimal-remove');
    await run(page, 'table:separator-remove');
    assert(await texts(path) === before, `the numbers of the start, ${name}: ${await texts(path)}`);
    for (const expected of [commas, places, commas]) {
      await run(page, 'edit:undo');
      assert(await texts(path) === expected, `one step back, ${name}: ${await texts(path)}`);
    }
    await run(page, 'edit:undo');
  }

  setTestCase('Cell of the caret');
  await page.keyboard.press('Escape');
  await clickCell(page, outer, 0);
  await page.keyboard.press('End');
  await run(page, 'table:separator-add');
  await page.keyboard.type('8');
  assert(await texts(flat) === '1,234,5678|합계|2500원', `only this cell, and the caret stays at the end: ${await texts(flat)}`);
});
