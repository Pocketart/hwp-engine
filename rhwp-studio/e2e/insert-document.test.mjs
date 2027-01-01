/** 입력 > 문서 끼워 넣기: the file, the four check boxes, the caret after it, and one step of undo. */
import { fileURLToPath } from 'node:url';
import { assert, createNewDocument, loadApp, runTest, screenshot, setTestCase } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

const PART = fileURLToPath(new URL('../../tests/fixtures/functions/insert-document-simple.hwpx', import.meta.url));
const PAGES = fileURLToPath(new URL('../../tests/fixtures/functions/insert-document-part.hwpx', import.meta.url));
const LOCKED = fileURLToPath(new URL('../../samples/HWP5-password-123456.hwpx', import.meta.url));

const run = async (page, command) => { await page.evaluate((id) => { window.__inputHandler.dispatcher.dispatch(id); }, command); await settle(page); };
const accept = async (page) => { await page.click('.dialog-btn-primary'); await settle(page); };
const said = (page, message) => page.waitForFunction((one) => document.body.innerText.includes(one), { timeout: 5000 }, message).then(() => true, () => false);
const lines = (page) => page.evaluate(() => Array.from({ length: window.__wasm.getParagraphCount(0) },
  (_, para) => window.__wasm.getTextRange(0, para, 0, window.__wasm.getParagraphLength(0, para))));
const sections = (page) => page.evaluate(() => window.__wasm.getSectionCount());
const boxes = (page) => page.$$eval('.form-dialog input[type="checkbox"]', (all) => all.map((one) => Number(one.checked)).join(''));
/** Opens the dialog with this file. */
const choose = async (page, path) => {
  const [chooser] = await Promise.all([page.waitForFileChooser(), page.evaluate(() => { window.__inputHandler.dispatcher.dispatch('insert:document'); })]);
  await chooser.accept([path]);
  await page.waitForSelector('.form-dialog');
};
const write = async (page) => {
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate(() => {
    window.__wasm.insertText(0, 0, 0, 'before after');
    window.__eventBus.emit('document-changed');
    window.__inputHandler.focus();
    window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 7 });
  });
  await settle(page);
};

runTest('Insert document', async ({ page }) => {
  await page.setViewport({ width: 1600, height: 1000 });
  await loadApp(page);

  setTestCase('The content comes to the caret');
  await write(page);
  await choose(page, PART);
  await screenshot(page, 'insert-document');
  assert(await page.$eval('.form-dialog', (dialog) => dialog.innerText.includes('insert-document-simple.hwpx')), 'the dialog has the name of the file');
  assert(await boxes(page) === '0000', 'no check box is on, as in the program of Hancom');
  const click = (index) => page.$$eval('.form-dialog input[type="checkbox"]', (all, at) => all[at].click(), index);
  await click(2);
  assert(await boxes(page) === '1110', `a style needs the formats of the text: ${await boxes(page)}`);
  await click(1);
  assert(await boxes(page) === '1000', `without the paragraphs, no style: ${await boxes(page)}`);
  await click(0);
  await accept(page);
  const text = await lines(page);
  assert(text.length > 1 && text[0].startsWith('before ') && text[0].length > 7 && text.at(-1).endsWith('after') && await sections(page) === 1, `between the two words: ${text.join('|')}`);
  await page.keyboard.type('!');
  await settle(page);
  assert((await lines(page)).at(-1).endsWith('!after'), `the caret is at the end of the new part: ${(await lines(page)).at(-1)}`);
  await run(page, 'edit:undo');
  await run(page, 'edit:undo');
  assert((await lines(page)).join('|') === 'before after', `one step of undo: ${(await lines(page)).join('|')}`);
  await run(page, 'edit:redo');
  assert((await lines(page)).join('|') === text.join('|'), 'and one step of redo');

  setTestCase('With the pages of the file');
  await write(page);
  await choose(page, PAGES);
  await click(3);
  assert(await boxes(page) === '1111', 'the pages need all others');
  await accept(page);
  assert(await sections(page) > 1, `the part has its own sections: ${await sections(page)}`);

  setTestCase('In a cell');
  await write(page);
  await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 0, 0, 2, 2);
    window.__eventBus.emit('document-changed');
    window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0, parentParaIndex: made.paraIdx, controlIndex: made.controlIdx, cellIndex: 3, cellParaIndex: 0 });
    window.__table = made;
  });
  await settle(page);
  await choose(page, PART);
  assert(await boxes(page) === '000', 'a cell has no pages of its own');
  await accept(page);
  await page.keyboard.type('!');
  await settle(page);
  const cell = await page.evaluate(() => {
    const { paraIdx, controlIdx } = window.__table;
    const count = window.__wasm.getCellParagraphCount(0, paraIdx, controlIdx, 3);
    return Array.from({ length: count }, (_, para) => window.__wasm.getTextInCell(0, paraIdx, controlIdx, 3, para, 0, window.__wasm.getCellParagraphLength(0, paraIdx, controlIdx, 3, para)));
  });
  assert(cell.length > 1 && cell.at(-1).endsWith('!'), `the text is in the cell, and the caret is at its end: ${cell.join('|')}`);

  setTestCase('A file with a password');
  await write(page);
  await choose(page, LOCKED);
  await accept(page);
  assert((await lines(page)).join('|') === 'before after' && await said(page, '암호가 걸린 문서는 끼워 넣을 수 없습니다.'), 'a message says why, and the text stays');
});
