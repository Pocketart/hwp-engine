/**
 * An edit between the open dialog and its button, as undo, an agent or another person can make it. The dialog must find its
 * text again, or change nothing and say so. Each edit goes directly to the engine, so the editor does not know of it.
 */
import { fileURLToPath } from 'node:url';
import { assert, createNewDocument, loadApp, runTest, setTestCase } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

const run = async (page, command) => { await page.evaluate((id) => { window.__inputHandler.dispatcher.dispatch(id); }, command); await settle(page); };
const accept = async (page) => { await page.click('.dialog-btn-primary'); await settle(page); };
const wasm = (page, method, ...args) => page.evaluate((name, list) => window.__wasm[name](...list), method, args);
const text = (page, para) => page.evaluate((at) => window.__wasm.getTextRange(0, at, 0, window.__wasm.getParagraphLength(0, at)), para);
const said = (page, message, place = 'body') => page.waitForFunction((one, at) => document.querySelector(at).innerText.includes(one), { timeout: 5000 }, message, place).then(() => true, () => false);
const CHANGED = '문서가 바뀌었습니다. 대화 상자를 다시 열어 주세요.';
const CHANGED_OBJECT = '문서가 바뀌었습니다. 다시 바꿔 주세요.';

/** Three paragraphs, and the first three letters of the second one are selected. */
const fresh = async (page) => {
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate(() => {
    ['first line', 'one two three', 'last line'].forEach((line, para) => {
      if (para) window.__wasm.splitParagraph(0, para - 1, window.__wasm.getParagraphLength(0, para - 1));
      window.__wasm.insertText(0, para, 0, line);
    });
    window.__eventBus.emit('document-changed');
    window.__inputHandler.focus();
    window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 1, charOffset: 0 });
  });
  await settle(page);
  await page.keyboard.down('Shift');
  for (let step = 0; step < 3; step++) await page.keyboard.press('ArrowRight');
  await page.keyboard.up('Shift');
};
/** A new first paragraph, so that all others have the next number. */
const addParagraph = async (page) => { await wasm(page, 'splitParagraph', 0, 0, 0); await wasm(page, 'insertText', 0, 0, 0, 'new'); };
const addText = (page, para = 1) => wasm(page, 'insertText', 0, para, 0, 'zero ');
/** A second section before the first one. */
const addSection = async (page) => {
  await page.evaluate(() => { window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0 }); });
  await run(page, 'page:section-break');
};

runTest('Late edits in dialogs', async ({ page }) => {
  await page.setViewport({ width: 1600, height: 1000 });
  await loadApp(page);

  setTestCase('Bookmark on a text');
  const bookmarks = () => page.evaluate(() => window.__wasm.getBookmarks().map(({ name, para, start, end }) => [name, para, start, end].join()).join('|'));
  await fresh(page);
  await run(page, 'insert:bookmark');
  await addParagraph(page);
  await page.click('.bm-dialog .dialog-btn-primary');
  await settle(page);
  assert(/^[^|]+,2,0,3$/.test(await bookmarks()), `the bookmark is on the same text, one paragraph below: ${await bookmarks()}`);
  await fresh(page);
  await run(page, 'insert:bookmark');
  await addText(page);
  await page.click('.bm-dialog .dialog-btn-primary');
  assert(await bookmarks() === '' && await said(page, CHANGED), `no bookmark on another text: ${await bookmarks()}`);
  await page.keyboard.press('Escape');

  setTestCase('A bookmark of the list');
  await fresh(page);
  await run(page, 'insert:bookmark');
  await page.keyboard.type('Part');
  await page.keyboard.press('Enter');
  await settle(page);
  await run(page, 'insert:bookmark');
  await page.click('.bm-item');
  const answer = (dialog) => { void dialog.accept(); };
  page.on('dialog', answer);
  await page.evaluate(() => { const [one] = window.__wasm.getBookmarks(); window.__wasm.deleteBookmark(one); });
  await page.click('.bm-icon-btn:nth-child(2)');
  assert(await text(page, 1) === 'one two three' && await said(page, CHANGED), 'a bookmark that is away stays away, and the text stays');
  page.off('dialog', answer);
  await page.keyboard.press('Escape');

  setTestCase('New number');
  /** The paragraphs with a new number */
  const numbers = () => page.evaluate(() => window.__wasm.getControlCodes(['새 쪽 번호']).map((one) => one.para).join());
  await fresh(page);
  await run(page, 'page:new-page-num');
  await addText(page);
  await accept(page);
  assert(await numbers() === '' && await said(page, CHANGED), `no number in another text: ${await numbers()}`);
  await fresh(page);
  await run(page, 'page:new-page-num');
  await addParagraph(page);
  await accept(page);
  assert(await numbers() === '2', `the number is in the same text, one paragraph below: ${await numbers()}`);

  setTestCase('Text with a second text above it');
  await fresh(page);
  await run(page, 'insert:ruby');
  await addText(page);
  await page.evaluate(() => { for (const input of document.querySelectorAll('.form-dialog input[type="text"], .form-dialog input:not([type])')) { input.value ||= 'above'; input.dispatchEvent(new Event('input')); } });
  await accept(page);
  assert(await text(page, 1) === 'zero one two three' && await said(page, CHANGED), `the text stays: ${await text(page, 1)}`);

  setTestCase('Columns and the shape of the comments of a section');
  await fresh(page);
  await wasm(page, 'setColumnDef', 0, 2, 0, 1, 2268);
  await run(page, 'page:col-settings');
  await page.click('.column-dialog input[value="three"]');
  await wasm(page, 'setColumnDef', 0, 1, 0, 1, 0);
  await accept(page);
  assert((await wasm(page, 'getColumnDef', 0)).columnCount === 1 && await said(page, CHANGED), 'the columns of the other edit stay');
  await fresh(page);
  await run(page, 'insert:memo-shape');
  const shape = await wasm(page, 'getMemoShape', 0);
  await wasm(page, 'setMemoShape', 0, { ...shape, lineType: 3 });
  await accept(page);
  // A document with one section takes the shape for all sections, so the button is right here.
  assert((await wasm(page, 'getMemoShape', 0)).lineType === shape.lineType, 'one section: the shape of the dialog is for the document');
  await addSection(page);
  if (await wasm(page, 'getSectionCount') === 2) {
    await run(page, 'insert:memo-shape');
    await wasm(page, 'setMemoShape', 0, { ...shape, lineType: 3 });
    await wasm(page, 'setMemoShape', 1, { ...shape, lineType: 3 });
    await accept(page);
    const kinds = await Promise.all([0, 1].map(async (at) => (await wasm(page, 'getMemoShape', at)).lineType));
    assert(kinds.join() === '3,3' && await said(page, CHANGED), `two sections: the shape of the other edit stays: ${kinds}`);
  } else assert(false, 'the test needs two sections');

  setTestCase('The object panel');
  await fresh(page);
  const table = await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 1, 0, 2, 2);
    window.__eventBus.emit('document-changed');
    return made;
  });
  await settle(page);
  await page.evaluate(({ paraIdx, controlIdx }) => window.__inputHandler.moveCursorTo({
    sectionIndex: 0, paragraphIndex: 0, charOffset: 0, parentParaIndex: paraIdx, controlIndex: controlIdx, cellIndex: 0, cellParaIndex: 0,
  }), table);
  await settle(page);
  await page.click('#side-rail [data-panel="object"]');
  // The first tab shows the cell.
  await page.waitForFunction(() => {
    document.querySelector('#side-panel-host [role="tab"]:not([aria-selected="true"])')?.click();
    return [...document.querySelectorAll('#side-panel-host .sp-select select')].some((one) => one.getClientRects().length > 0);
  });
  const changed = await page.evaluate(({ paraIdx, controlIdx }) => {
    const read = () => JSON.stringify(window.__wasm.getTableProperties(0, paraIdx, controlIdx));
    window.__wasm.setTableProperties(0, paraIdx, controlIdx, { outerLeft: 1000 });
    const before = read();
    const select = [...document.querySelectorAll('#side-panel-host .sp-select select')].find((one) => one.getClientRects().length > 0);
    select.selectedIndex = (select.selectedIndex + 1) % select.options.length;
    select.dispatchEvent(new Event('change'));
    return [before, read()];
  }, table);
  assert(changed[0] === changed[1], `the panel does not change an object that another edit changed: ${changed.join(' -> ')}`);
  assert(await said(page, CHANGED_OBJECT), 'the panel says so');

  setTestCase('The page panel');
  await fresh(page);
  await page.click('#side-rail [data-panel="page"]');
  await page.waitForSelector('.sp-with-icons input[value="landscape"]');
  const pages = await page.evaluate(() => {
    const read = () => Array.from({ length: window.__wasm.getSectionCount() }, (_, at) => window.__wasm.getPageDef(at).landscape);
    window.__wasm.splitSection(0, 1, 0);
    const before = read();
    document.querySelector('.sp-with-icons input[value="landscape"]').click();
    return [before, read()];
  });
  assert(pages[0].length === 2 && pages[1].join() === pages[0].join(), `the panel does not turn the page of another section: ${pages.join(' -> ')}`);
  assert(await said(page, CHANGED_OBJECT, '#side-panel-host'), 'the panel says so');

  setTestCase('Table of contents');
  /** The last paragraph is a heading. */
  const withHeading = async () => {
    await fresh(page);
    await page.evaluate(() => {
      window.__wasm.applyStyle(0, 2, window.__wasm.getStyleList().find((style) => style.name === '개요 1').id);
      window.__eventBus.emit('document-changed');
    });
  };
  const all = () => page.evaluate(() => Array.from({ length: window.__wasm.getParagraphCount(0) },
    (_, para) => window.__wasm.getTextRange(0, para, 0, window.__wasm.getParagraphLength(0, para))).join('|'));
  const openContents = async () => {
    await withHeading();
    await page.evaluate(() => { window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 1, charOffset: 0 }); });
    await settle(page);
    await run(page, 'tool:contents');
  };
  await openContents();
  await addParagraph(page);
  await accept(page);
  assert(await all() === 'new|first line|<제목 차례>|1. last line\t1||one two three|last line', `the list is above the same text: ${await all()}`);
  await openContents();
  await addText(page);
  await accept(page);
  assert(await all() === 'first line|zero one two three|last line' && await said(page, CHANGED), `no list at another text: ${await all()}`);

  setTestCase('Cross reference');
  const withReference = async (edit) => {
    await withHeading();
    await run(page, 'insert:cross-reference');
    await (await page.$$('.form-dialog select'))[1].select('text');
    await edit();
    await accept(page);
  };
  await withReference(() => addParagraph(page));
  assert(await all() === 'new|first line|last line two three|last line', `the caret and the target are one paragraph below: ${await all()}`);
  await withReference(() => addText(page));
  assert(await all() === 'first line|zero one two three|last line' && await said(page, CHANGED), `no reference in another text: ${await all()}`);
  await withReference(() => addText(page, 2));
  assert(await all() === 'first line|one two three|zero last line', `no reference to another target: ${await all()}`);
  assert(await said(page, '참조 대상이 바뀌었습니다. 다시 선택해 주세요.', '.form-dialog'), 'the dialog says so and stays open');
  await accept(page);
  assert(await all() === 'first line|zero last line two three|zero last line', `the second click takes the target of the new list: ${await all()}`);

  setTestCase('Text to a table');
  const tables = () => page.evaluate(() => window.__wasm.getControlCodes(['표']).map((one) => one.para).join());
  await fresh(page);
  await run(page, 'table:from-text');
  await addParagraph(page);
  await accept(page);
  assert(await all() === 'new|first line| two three|last line' && await tables() === '2', `the table is in the same text: ${await all()} ${await tables()}`);
  await fresh(page);
  await run(page, 'table:from-text');
  await addText(page);
  await accept(page);
  assert(await all() === 'first line|zero one two three|last line' && await said(page, CHANGED), `no table from another text: ${await all()}`);

  setTestCase('A table to text');
  /** The caret is in a table with one cell: `one`. */
  const withTable = async () => {
    await fresh(page);
    await run(page, 'table:from-text');
    await accept(page);
    assert(await tables() === '1', 'the test has a table');
    await run(page, 'table:to-text');
  };
  await withTable();
  await addParagraph(page);
  await accept(page);
  assert(await all() === 'new|first line|one two three|last line' && await tables() === '', `the text of the same table: ${await all()}`);
  await withTable();
  await wasm(page, 'insertTextInCell', 0, 1, 0, 0, 0, 0, 'zero ');
  await accept(page);
  assert(await tables() === '1' && await said(page, CHANGED), 'another table stays');

  setTestCase('Sort');
  /** The second and the third paragraph are selected. */
  const withLines = async () => {
    await fresh(page);
    await page.evaluate(() => {
      const { cursor } = window.__inputHandler;
      cursor.clearSelection();
      cursor.moveTo({ sectionIndex: 0, paragraphIndex: 1, charOffset: 0 });
      cursor.setAnchor();
      cursor.moveTo({ sectionIndex: 0, paragraphIndex: 2, charOffset: 3 });
    });
    await run(page, 'edit:sort');
  };
  await withLines();
  await addParagraph(page);
  await accept(page);
  assert(await all() === 'new|first line|last line|one two three', `the same lines, one paragraph below: ${await all()}`);
  await withLines();
  await addText(page);
  await accept(page);
  assert(await all() === 'first line|zero one two three|last line' && await said(page, CHANGED), `other lines keep their order: ${await all()}`);
  /** A table with the rows `b` and `a`. The caret is in it. */
  const withRows = async () => {
    await fresh(page);
    await page.evaluate(() => {
      const { paraIdx, controlIdx } = window.__wasm.createTable(0, 1, 0, 2, 1);
      ['b', 'a'].forEach((value, cell) => window.__wasm.insertTextInCell(0, paraIdx, controlIdx, cell, 0, 0, value));
      window.__eventBus.emit('document-changed');
      window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0, parentParaIndex: paraIdx, controlIndex: controlIdx, cellIndex: 0, cellParaIndex: 0 });
    });
    await settle(page);
    await run(page, 'edit:sort');
  };
  const column = () => page.evaluate(() => {
    const [{ para, control }] = window.__wasm.getControlCodes(['표']);
    return Array.from({ length: window.__wasm.getTableDimensions(0, para, control).cellCount }, (_, cell) => window.__wasm.getTextInCell(0, para, control, cell, 0, 0, 5)).join();
  });
  await withRows();
  await addParagraph(page);
  await accept(page);
  assert(await column() === 'a,b', `the rows of the same table: ${await column()}`);
  await withRows();
  const host = await page.evaluate(() => window.__wasm.getControlCodes(['표'])[0]);
  await wasm(page, 'insertTableRow', 0, host.para, host.control, 1, true);
  await accept(page);
  assert(await column() === 'b,a,' && await said(page, CHANGED), `a table with another row keeps its order: ${await column()}`);

  setTestCase('Insert document');
  const withFile = async () => {
    await fresh(page);
    await page.evaluate(() => { window.__inputHandler.cursor.clearSelection(); window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 1, charOffset: 3 }); });
    const [chooser] = await Promise.all([page.waitForFileChooser(), page.evaluate(() => { window.__inputHandler.dispatcher.dispatch('insert:document'); })]);
    await chooser.accept([fileURLToPath(new URL('../../tests/fixtures/functions/insert-document-simple.hwpx', import.meta.url))]);
    await page.waitForSelector('.form-dialog');
  };
  await withFile();
  await addParagraph(page);
  await accept(page);
  const joined = (await all()).split('|');
  assert(joined.slice(0, 2).join('|') === 'new|first line' && joined[2].startsWith('one') && joined.at(-2).endsWith(' two three') && joined.at(-1) === 'last line' && joined.length > 4, `the document goes into the same text: ${joined.join('|')}`);
  await withFile();
  await addText(page);
  await accept(page);
  assert(await all() === 'first line|zero one two three|last line' && await said(page, CHANGED), `no document in another text: ${await all()}`);
});
