/**
 * The dialog of the page setup changes the section of the caret, or the whole document if the user selects it.
 */
import { runTest, loadHwpFile, createNewDocument, assert, setTestCase } from './helpers.mjs';

const TWO_SECTIONS = 'semanticist21-20261124-rework/two-sections-2020.hwpx';

const wait = (page, ms = 200) => page.evaluate((time) => new Promise((done) => setTimeout(done, time)), ms);
const open = async (page, command) => {
  await page.evaluate((id) => {
    const item = document.querySelector(`.md-item[data-cmd="${id}"]`);
    item.closest('.menu-item').querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    item.click();
  }, command);
  await page.waitForSelector('.modal-overlay .margin-grid', { timeout: 3000 });
};
const scopes = (page) => page.evaluate(() => [...[...document.querySelectorAll('.modal-overlay .dialog-select')].at(-1).options].map((one) => one.textContent).join());
/** Sets the left margin, and the scope if there is one. Then OK. */
const confirm = async (page, left, scope) => {
  await page.evaluate((mm, value) => {
    const input = document.querySelectorAll('.modal-overlay .margin-grid input')[2];
    input.value = mm;
    input.dispatchEvent(new Event('change', { bubbles: true }));
    if (value) [...document.querySelectorAll('.modal-overlay .dialog-select')].at(-1).value = value;
    document.querySelector('.modal-overlay .dialog-btn-primary').click();
  }, left, scope);
  await wait(page);
};
const pages = (page) => page.evaluate(() => [0, 1].map((section) => {
  const def = window.__wasm.getPageDef(section);
  return { left: Math.round(def.marginLeft / 7200 * 254) / 10, rest: JSON.stringify({ ...def, marginLeft: 0 }) };
}));

runTest('Page setup dialog', async ({ page }) => {
  await createNewDocument(page);
  setTestCase('One section');
  await open(page, 'page:setup');
  assert(await scopes(page) === '문서 전체', `one section has one scope: ${await scopes(page)}`);
  await confirm(page, '30', null);

  setTestCase('Two sections');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await loadHwpFile(page, TWO_SECTIONS);
  await page.evaluate(() => {
    window.__inputHandler.cursor.moveTo({ sectionIndex: 1, paragraphIndex: 0, charOffset: 0 });
    window.__inputHandler.updateCaret();
  });
  const before = await pages(page);
  await open(page, 'file:page-setup');
  assert(await scopes(page) === '현재 구역 (2 / 2),문서 전체', `the section of the caret comes first: ${await scopes(page)}`);
  await confirm(page, '25', null);
  let now = await pages(page);
  assert(now[0].left === before[0].left && now[1].left === 25, `only the section of the caret changes: ${now.map((one) => one.left)}`);
  assert(now[1].rest === before[1].rest, 'the size of the paper and the other margins do not move by a rounding');

  await open(page, 'page:setup');
  await confirm(page, '26', 'document');
  now = await pages(page);
  assert(now.every((one) => one.left === 26), `the whole document changes: ${now.map((one) => one.left)}`);
  await page.evaluate(() => window.__inputHandler.performUndo());
  await wait(page);
  now = await pages(page);
  assert(now[0].left === before[0].left && now[1].left === 25, 'one undo takes both sections back');
});
