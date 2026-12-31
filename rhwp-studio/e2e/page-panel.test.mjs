/**
 * The rail at the right and its first panel, the page setup: each change is in the document at once, and undo takes it back.
 */
import { runTest, loadApp, loadHwpFile, createNewDocument, assert, screenshot, setTestCase } from './helpers.mjs';

const TWO_SECTIONS = 'semanticist21-20261124-rework/two-sections-2020.hwpx';
const MM = 7200 / 25.4;

const wait = (page, ms = 150) => page.evaluate((time) => new Promise((done) => setTimeout(done, time)), ms);
const read = (page) => page.evaluate((mm) => {
  const seen = (element) => !!element && element.getClientRects().length > 0;
  const wasm = window.__wasm;
  const panel = document.getElementById('side-panel-host');
  const round = (value) => Math.round(value / mm * 10) / 10;
  const field = (label) => [...panel.querySelectorAll('.sp-field')].find((one) => seen(one) && one.querySelector('.sp-label').textContent === label)?.querySelector('input, select, button');
  return {
    rail: seen(document.getElementById('side-rail')),
    open: seen(panel),
    title: panel.querySelector('.spl-title')?.textContent,
    tab: panel.querySelector('[role="tab"][aria-selected="true"]')?.textContent,
    tabs: [...panel.querySelectorAll('[role="tabpanel"]')].filter(seen).map((one) => one.id),
    pages: Array.from({ length: wasm.getSectionCount() }, (_, section) => {
      const def = wasm.getPageDef(section);
      return { left: round(def.marginLeft), right: round(def.marginRight), width: round(def.width), landscape: def.landscape, binding: def.binding };
    }),
    borders: Array.from({ length: wasm.getSectionCount() }, (_, section) => wasm.getPageBorderFill(section)),
    left: field('왼쪽')?.value,
    paper: field('종류')?.value,
    width: field('폭')?.value,
    message: panel.querySelector('.sp-message')?.textContent,
    scope: seen(panel.querySelector('.sp-scope')) ? [...panel.querySelectorAll('.sp-scope option')].map((one) => one.textContent) : null,
    pressed: [...document.querySelectorAll('[data-panel="page"]')].map((one) => one.getAttribute('aria-expanded') ?? one.getAttribute('aria-checked')),
    focus: document.activeElement?.closest('#side-panel-host') ? 'panel' : document.activeElement === window.__inputHandler?.textarea ? 'text' : 'other',
    overflow: document.documentElement.scrollWidth - innerWidth,
  };
}, MM);

/** Types into the field with this label, as a person does. */
const type = async (page, label, text) => {
  const input = await page.evaluateHandle((name) => [...document.querySelectorAll('#side-panel-host .sp-field')]
    .find((one) => one.getClientRects().length > 0 && one.querySelector('.sp-label').textContent === name).querySelector('input'), label);
  await input.evaluate((element) => element.blur());
  await input.click(); // one click into the field selects the old value
  await page.keyboard.type(text);
  await page.keyboard.press('Enter');
  await wait(page, 200);
};
const click = async (page, selector) => { await page.click(`#side-panel-host ${selector}`); await wait(page, 200); };
const pick = async (page, selector, value) => { await page.select(`#side-panel-host ${selector}`, value); await wait(page, 200); };
const undo = async (page) => { await page.evaluate(() => window.__inputHandler.performUndo()); await wait(page, 200); };

runTest('Page setup panel', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 900 });
  await loadApp(page);
  await createNewDocument(page);

  setTestCase('The rail');
  let now = await read(page);
  assert(now.rail && !now.open && now.pressed.join() === 'false,false', 'the rail is there and no panel is open');
  await page.click('#side-rail [data-panel="page"]');
  await wait(page);
  now = await read(page);
  assert(now.open && now.title === '편집 용지' && now.tabs.join() === 'page-panel-paper', `the button opens the page setup: ${now.title}`);
  assert(now.pressed.join() === 'true,true' && now.overflow <= 0, 'the button and the menu show that it is open');
  assert(now.focus === 'text', `the mouse leaves the focus in the text: ${now.focus}`);
  assert(now.left === '30.0' && now.paper === 'A4' && now.scope === null, `it shows the values of the document: ${now.left} ${now.paper}`);

  setTestCase('The paper');
  await type(page, '왼쪽', '25');
  now = await read(page);
  assert(now.pages[0].left === 25 && now.left === '25.0' && now.pages[0].right === 30, `a margin is in the document at once: ${now.pages[0].left}`);
  await click(page, '.sp-with-icons input[value="landscape"]');
  now = await read(page);
  assert(now.pages[0].landscape && now.pages[0].width === 210 && now.width === '297.0', `the paper turns, and the field shows the new width: ${now.width}`);
  await page.keyboard.down('Control');
  await page.keyboard.press('z');
  await page.keyboard.up('Control');
  await wait(page, 250);
  now = await read(page);
  assert(!now.pages[0].landscape && now.width === '210.0' && now.pages[0].left === 25, 'Ctrl+Z in the panel takes back one step');
  await undo(page);
  assert((await read(page)).left === '30.0', 'the panel follows the undo of the document');
  await type(page, '왼쪽', '190');
  now = await read(page);
  assert(now.pages[0].left === 30 && now.left === '30.0' && now.message.includes('mm'), `margins without room for the text do not count: ${now.message}`);
  await type(page, '왼쪽', '31');
  assert((await read(page)).message === '', 'the next good value removes the message');
  await pick(page, '#page-panel-paper section:first-child select', 'B5');
  now = await read(page);
  assert(now.pages[0].width === 182 && now.paper === 'B5', `another paper: ${now.pages[0].width}`);

  setTestCase('The steps of the arrows are one change');
  const steps = await page.evaluate(() => window.__inputHandler.history?.undoStack?.length ?? -1);
  await page.evaluate(() => { [...document.querySelectorAll('.sp-field')].find((one) => one.querySelector('.sp-label').textContent === '오른쪽').querySelector('input').focus(); });
  for (let index = 0; index < 4; index += 1) await page.keyboard.press('ArrowUp');
  await wait(page, 500);
  now = await read(page);
  const after = await page.evaluate(() => window.__inputHandler.history?.undoStack?.length ?? -1);
  assert(now.pages[0].right === 32, `four steps of 0.5 mm: ${now.pages[0].right}`);
  assert(steps < 0 || after === steps + 1, `one entry in the undo list: ${steps} → ${after}`);

  setTestCase('The border and the background');
  await page.focus('#page-tab-paper');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  now = await read(page);
  assert(now.tabs.join() === 'page-panel-border', `the arrows go to the next tab: ${now.tab}`);
  const side = (index) => `.sp-sides button:nth-child(${index})`;
  await click(page, side(1));
  await click(page, side(3));
  await pick(page, '#page-panel-border .sp-section:first-child .sp-field select', '8');
  now = await read(page);
  let border = now.borders[0];
  assert([border.borderTop, border.borderBottom, border.borderLeft, border.borderRight].map((one) => one.type).join() === '0,8,8,8',
    'all sides, without the top one, as a double line');
  await page.evaluate(() => { [...document.querySelectorAll('#page-panel-border .sp-check input')][0].click(); });
  await click(page, '#page-panel-border input[value="exceptFirst"]');
  border = (await read(page)).borders[0];
  assert(border.headerInside && border.hideBorder && !border.hideFill, 'with the header, and not on the first page');
  await page.click('#page-tab-fill');
  await click(page, '#page-panel-fill .sp-color > button');
  await click(page, '#page-panel-fill .drop-down.open .sb-hl-swatch[title="#93c5fd"]');
  border = (await read(page)).borders[0];
  assert(border.fillType === 'solid' && border.fillColor === '#93c5fd' && border.borderBottom.type === 8, `the background has a color, and the border stays: ${border.fillColor}`);
  await undo(page);
  assert((await read(page)).borders[0].fillType === 'none', 'undo takes the color away');

  setTestCase('Close it');
  await page.focus('#page-tab-fill');
  await page.keyboard.press('Escape');
  await wait(page);
  now = await read(page);
  assert(!now.open && now.pressed.join() === 'false,false', 'Escape closes the panel');

  setTestCase('Several sections');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await loadHwpFile(page, TWO_SECTIONS);
  await page.click('#side-rail [data-panel="page"]');
  await wait(page);
  now = await read(page);
  assert(now.scope?.join() === '현재 구역 (1 / 2),문서 전체', `the scope: ${now.scope}`);
  const before = now.pages;
  await page.click('#page-tab-paper');
  await type(page, '왼쪽', '41');
  now = await read(page);
  assert(now.pages[0].left === 41 && now.pages[1].left === before[1].left, 'only this section changes');
  await pick(page, '.sp-scope select', 'document');
  await type(page, '왼쪽', '42');
  now = await read(page);
  assert(now.pages.every((one) => one.left === 42), 'the whole document changes');
  await undo(page);
  now = await read(page);
  assert(now.pages[0].left === 41 && now.pages[1].left === before[1].left, 'and one undo takes all sections back');
  await pick(page, '.sp-scope select', 'section');
  await page.evaluate(() => {
    const input = window.__inputHandler;
    input.cursor.moveTo({ sectionIndex: 1, paragraphIndex: 0, charOffset: 0 });
    input.updateCaret();
  });
  await wait(page, 250);
  now = await read(page);
  assert(now.scope[0] === '현재 구역 (2 / 2)' && Number(now.left) === now.pages[1].left, `the panel follows the caret: ${now.scope[0]} ${now.left}`);
  await screenshot(page, 'page-panel');

  setTestCase('A small window and the embedded editor');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await page.setViewport({ width: 700, height: 800 });
  await loadApp(page);
  await createNewDocument(page);
  assert(!(await read(page)).rail, 'a small window has no rail');
  await page.evaluate(() => {
    const item = document.querySelector('.md-item[data-cmd="view:panel-page"]');
    item.closest('.menu-item').querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    item.click();
  });
  await wait(page);
  now = await read(page);
  const widths = await page.evaluate(() => ['scroll-container', 'side-panel-host'].map((id) => document.getElementById(id).getBoundingClientRect().width));
  assert(now.open && widths[0] > 650 && widths[1] === 300 && now.overflow <= 0, `the menu opens the panel over the document: ${widths}`);

  await page.evaluate(() => window.__documentState?.markClean('test'));
  await page.setViewport({ width: 1440, height: 900 });
  await loadApp(page, '?chrome=embed');
  assert(await page.evaluate(() => !document.getElementById('side-rail') && !document.querySelector('[data-cmd="view:panel-page"]')), 'the embedded editor has no rail');
});
