/**
 * Functions that the engine had and no menu showed: the shape of footnotes, page numbers at ten places,
 * the six parts that a page can hide, and a new section.
 */
import { runTest, createNewDocument, assert, setTestCase, screenshot } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

/** Opens the menu and clicks the entry, as a person does. */
const choose = async (page, command) => {
  await page.evaluate((id) => {
    const item = document.querySelector(`.md-item[data-cmd="${id}"]`);
    item.closest('.menu-item').querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    if (item.classList.contains('disabled')) throw new Error(`${id} is grey`);
    item.click();
  }, command);
  await settle(page);
};
const press = async (page, ...keys) => {
  for (const key of keys.slice(0, -1)) await page.keyboard.down(key);
  await page.keyboard.press(keys.at(-1));
  for (const key of keys.slice(0, -1).reverse()) await page.keyboard.up(key);
  await settle(page);
};
const confirm = async (page) => { await page.click('.modal-overlay .dialog-btn-primary'); await settle(page); };
const cancel = (page) => press(page, 'Escape');
const undo = async (page) => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
const ask = (page, name, ...args) => page.evaluate((fn, list) => window.__wasm[fn](...list), name, args);
/** Reads the document again from its file. */
const saved = (page, name, ...args) => page.evaluate((fn, list) => {
  const other = new window.__wasm.doc.constructor(window.__wasm.exportHwp());
  const result = JSON.parse(other[fn](...list));
  other.free();
  return result;
}, name, args);
const isDirty = (page) => page.evaluate(() => window.__documentState.isDirty());

runTest('Footnote shape, page numbers, hidden parts and sections', async ({ page }) => {
  await createNewDocument(page);
  await page.keyboard.type('FIRST SECOND');
  await settle(page);

  setTestCase('각주/미주 모양');
  await choose(page, 'insert:footnote-shape');
  const tabs = () => page.$$eval('.modal-overlay [role=tab], .modal-overlay .dialog-tab', (all) => all.map((one) => one.textContent));
  assert((await tabs()).join() === '각주 모양,미주 모양', `two tabs: ${await tabs()}`);
  await screenshot(page, 'note-shape');
  const first = await ask(page, 'getFootnoteShape', 0);
  await confirm(page);
  assert(JSON.stringify(await ask(page, 'getFootnoteShape', 0)) === JSON.stringify(first), 'OK without a change keeps each value');
  await choose(page, 'insert:footnote-shape');
  await page.evaluate(() => {
    const [note] = document.querySelectorAll('.modal-overlay .note-shape');
    note.querySelector('select').value = 'circledDigit';
    note.querySelector('input[type=radio][value=restartPage]').click();
    const tab = [...document.querySelectorAll('.modal-overlay .dialog-tab')].at(-1);
    tab.click();
    document.querySelectorAll('.modal-overlay .note-shape')[1].querySelector('input[type=radio][value=sectionEnd]').click();
  });
  await confirm(page);
  const foot = await saved(page, 'getFootnoteShape', 0);
  assert(foot.numberFormat === 'circledDigit' && foot.numbering === 'restartPage', `the file has the shape of the footnotes: ${JSON.stringify(foot)}`);
  assert(foot.noteSpacing === first.noteSpacing && foot.separatorLength === first.separatorLength, 'a length that nobody touched keeps its exact value');
  assert(['sectionEnd', 'belowText'].includes((await saved(page, 'getEndnoteShape', 0)).placement), 'and the one of the endnotes');
  await undo(page);
  assert((await ask(page, 'getFootnoteShape', 0)).numberFormat === first.numberFormat, 'one undo takes both back');

  setTestCase('쪽 번호 매기기');
  assert(await ask(page, 'getPageNumberPosition', 0) === null, 'a new document has no page number');
  await choose(page, 'page:page-number');
  await screenshot(page, 'page-numbers');
  assert(await page.$$eval('.page-number-places input', (all) => all.length) === 11, 'ten places, and none');
  await confirm(page);
  let number = await ask(page, 'getPageNumberPosition', 0);
  assert(number.position === 5 && number.dash === true, `below, in the middle: ${JSON.stringify(number)}`);
  await choose(page, 'page:page-number');
  await page.evaluate(() => { document.querySelector('.page-number-places input[value="3"]').click(); });
  await page.select('.form-dialog select', '2');
  await confirm(page);
  const inFile = await saved(page, 'getPageNumberPosition', 0);
  assert(inFile.position === 3 && inFile.format === 2, `the file has the number at the top right: ${JSON.stringify(inFile)}`);
  await undo(page);
  number = await ask(page, 'getPageNumberPosition', 0);
  assert(number.position === 5, 'undo goes back to the first place');

  setTestCase('감추기');
  await choose(page, 'page:hide');
  await screenshot(page, 'hide');
  assert(await page.$$eval('.form-dialog input[type=checkbox]', (all) => all.length) === 6, 'six choices');
  await page.evaluate(() => { for (const index of [1, 5]) document.querySelectorAll('.form-dialog input[type=checkbox]')[index].click(); });
  await confirm(page);
  const hidden = await ask(page, 'getPageHide', 0);
  assert(Object.values(hidden).filter((one) => one === true).length === 2 && hidden.hidePageNum, `two parts are hidden: ${JSON.stringify(hidden)}`);
  await choose(page, 'page:hide');
  assert(await page.$$eval('.form-dialog input:checked', (all) => all.length) === 2, 'the dialog shows them again');
  await cancel(page);
  await undo(page);
  assert(!(await ask(page, 'getPageHide', 0)).hidePageNum, 'undo shows them');

  setTestCase('구역 나누기');
  await page.evaluate(() => { window.__inputHandler.cursor.moveTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 6 }); window.__inputHandler.updateCaret(); });
  await choose(page, 'page:section-break');
  assert(await ask(page, 'getSectionCount') === 2, 'the document has two sections');
  assert(await page.evaluate(() => window.__wasm.pageCount) === 2, 'the new one starts on a new page');
  const caret = await page.evaluate(() => window.__inputHandler.getCursorPosition());
  assert(caret.sectionIndex === 1 && caret.paragraphIndex === 0 && caret.charOffset === 0, `the caret is at its start: ${JSON.stringify(caret)}`);
  await page.keyboard.type('X');
  await settle(page);
  assert(await ask(page, 'getTextRange', 1, 0, 0, 7) === 'XSECOND', 'the text after the caret is in it');
  assert(await isDirty(page), 'the document has a change');
  await undo(page); await undo(page);
  assert(await ask(page, 'getSectionCount') === 1, 'undo joins them again');
  await press(page, 'Alt', 'Shift', 'Enter');
  assert(await ask(page, 'getSectionCount') === 2, 'Alt+Shift+Enter does the same');
});
