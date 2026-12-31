/**
 * The list of shapes opens from the menu, from "More tools" and from the search of the menus, and a shape goes into the document.
 */
import { runTest, createNewDocument, assert, setTestCase } from './helpers.mjs';

const wait = (page, ms = 200) => page.evaluate((time) => new Promise((done) => setTimeout(done, time)), ms);
/** The place of the list, and of the control that opened it. */
const read = (page, opener) => page.evaluate((selector) => {
  const box = (element) => { const { left, right, top, bottom } = element.getBoundingClientRect(); return { left, right, top, bottom }; };
  const picker = document.querySelector('.shape-picker');
  return picker && { ...box(picker), opener: box(document.querySelector(selector)), shapes: picker.querySelectorAll('button').length };
}, opener);
const isUnder = (now) => !!now && now.shapes === 11 && now.top >= now.opener.bottom && now.top - now.opener.bottom < 20
  && now.left <= now.opener.right && now.right > now.opener.left && now.left >= 0 && now.right <= 1440 && now.bottom <= 900;
const TITLE = '.menu-item:has([data-cmd="insert:shape"]) .menu-title';

runTest('List of shapes', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 900 });
  await createNewDocument(page);

  setTestCase('The menu');
  await page.click(TITLE);
  await wait(page);
  await page.click('.md-item[data-cmd="insert:shape"]');
  await wait(page);
  assert(isUnder(await read(page, TITLE)), `under the title of the menu: ${JSON.stringify(await read(page, TITLE))}`);
  await page.keyboard.press('Escape');
  assert(await read(page, TITLE) === null, 'Escape closes it');

  setTestCase('The search of the menus');
  await page.evaluate(() => window.rhwpStudio.automation.execute('insert:shape'));
  await wait(page);
  assert(isUnder(await read(page, '#tb-more > button')), 'under "More tools"');
  await page.keyboard.press('Escape');

  setTestCase('More tools');
  await page.click('#tb-more > button');
  await wait(page);
  await page.click('#tb-more-panel [data-cmd="insert:shape"]');
  await wait(page);
  assert(isUnder(await read(page, '#tb-more > button')), 'under "More tools"');
  const count = () => page.evaluate(() => window.__wasm.getPageControlLayout(0).controls.length);
  const before = await count();
  await page.click('.shape-picker-btn:nth-child(2)');
  const paper = await page.evaluate(() => { const { left, top } = document.querySelector('#scroll-content canvas').getBoundingClientRect(); return { left, top }; });
  await page.mouse.move(paper.left + 200, paper.top + 220);
  await page.mouse.down();
  await page.mouse.move(paper.left + 340, paper.top + 320, { steps: 5 });
  await page.mouse.up();
  await wait(page, 400);
  assert(await count() === before + 1, `a rectangle is in the document: ${before} → ${await count()}`);

  setTestCase('Escape and a panel that the mouse opened');
  await page.click('#btn-tb-zoom');
  assert(await page.evaluate(() => document.querySelectorAll('.drop-down.open').length === 1 && !document.activeElement.closest('.drop-down')), 'the mouse gives the panel no focus');
  await page.keyboard.press('Escape');
  assert(await page.evaluate(() => document.querySelectorAll('.drop-down.open').length) === 0, 'Escape closes the panel');
});
