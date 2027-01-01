/**
 * The outline panel at the left: the headings of the document, the way to them, and the size of the window.
 */
import { runTest, loadApp, loadHwpFile, createNewDocument, clickEditArea, typeText, assert, screenshot, setTestCase } from './helpers.mjs';

const OUTLINE = 'pr4093/outline_navigation_panel_demo.hwpx';
const SIGNS = 'public/12_2027년_모두의_창업_프로젝트_멘토기관_모집_수정공고.hwp';
const LONG = 'issue10455/cheonan-waste-plan-full-252p.hwp';

const wait = (page, ms = 150) => page.evaluate((time) => new Promise((done) => setTimeout(done, time)), ms);
const read = (page) => page.evaluate(() => {
  const panel = document.getElementById('outline-panel');
  const area = document.getElementById('editor-area').getBoundingClientRect();
  const box = panel.getBoundingClientRect();
  const items = [...panel.querySelectorAll('.ol-item')];
  const seen = (element) => element.getClientRects().length > 0;
  return {
    open: seen(panel),
    right: box.right,
    area: [area.left, area.right],
    count: items.length,
    titles: items.map((item) => item.querySelector('.ol-text').textContent),
    pages: items.map((item) => item.querySelector('.ol-page')?.textContent),
    current: panel.querySelector('[aria-current]')?.querySelector('.ol-text').textContent ?? '',
    note: document.getElementById('outline-note').textContent,
    folds: panel.querySelectorAll('.ol-fold').length,
    cut: items.filter((item) => item.getBoundingClientRect().right > box.right).length,
    switches: [...document.querySelectorAll('button[data-cmd="view:outline"]')].filter(seen).map((button) => button.id || 'close'),
    menu: document.querySelector('.md-item[data-cmd="view:outline"]').getAttribute('aria-checked'),
    focus: panel.contains(document.activeElement) ? 'panel' : document.activeElement === window.__inputHandler?.textarea ? 'text' : 'other',
    overflow: document.documentElement.scrollWidth - innerWidth,
  };
});
const place = (page) => page.evaluate(() => {
  const { sectionIndex, paragraphIndex } = window.__inputHandler.getCursorPosition();
  const caret = document.querySelector('#scroll-container .caret').getBoundingClientRect();
  const view = document.getElementById('scroll-container').getBoundingClientRect();
  return { section: sectionIndex, paragraph: paragraphIndex, fromTop: Math.round(caret.top - view.top) };
});
const clickItem = (page, index) => page.evaluate((at) => { document.querySelectorAll('.ol-item')[at].scrollIntoView({ block: 'nearest' }); }, index)
  .then(async () => { await (await page.$$('.ol-item'))[index].click(); await wait(page, 250); });

runTest('Outline panel', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 900 });
  await loadApp(page);
  await page.evaluate(() => localStorage.removeItem('rhwp-outline'));
  await loadApp(page);

  setTestCase('A new document');
  await createNewDocument(page);
  await wait(page);
  let now = await read(page);
  assert(now.open && now.count === 0 && now.note.length > 20, 'a wide window shows the panel, and it says how headings appear');
  assert(now.right <= now.area[0] + 0.5 && now.area[1] === 1440 - 44 && now.overflow <= 0, 'the document is between the panel and the rail at the right');

  const count = async () => page.evaluate(() => window.__outlineReads ?? 0);
  await page.evaluate(() => {
    const read = window.__wasm.getOutlineNavigation;
    window.__wasm.getOutlineNavigation = function (...args) { window.__outlineReads = (window.__outlineReads ?? 0) + 1; return read.apply(this, args); };
  });
  await clickEditArea(page);
  await typeText(page, '1. First part of the plan');
  assert(await count() === 0, 'the panel does not read the document while a person types');
  await page.waitForSelector('.ol-item', { timeout: 5000 });
  now = await read(page);
  assert(await count() === 1 && now.titles.join() === '1. First part of the plan', `after a pause it reads one time, and the new heading appears (${await count()}, ${now.titles})`);
  assert(now.current === '1. First part of the plan' && now.focus === 'text', 'it is the current heading, and the text keeps the focus');

  setTestCase('Headings of the document');
  await loadHwpFile(page, OUTLINE);
  await wait(page, 300);
  now = await read(page);
  const fromEngine = await page.evaluate(() => window.__wasm.getOutlineNavigation().length);
  assert(now.count === fromEngine && fromEngine === 15 && now.note === '', `the headings with outline numbers (${now.count} of ${fromEngine})`);

  await loadHwpFile(page, SIGNS);
  await wait(page, 300);
  now = await read(page);
  assert(now.titles[0] === '1 모집 개요' && now.titles.includes('신청 자격') && now.note.length > 0, `a document without outline styles has the headings of its signs (${now.titles.slice(0, 3)})`);
  assert(now.cut === 0, 'no line is wider than the panel');

  setTestCase('A document of 252 pages');
  await loadHwpFile(page, LONG);
  await wait(page, 400);
  now = await read(page);
  assert(now.count >= 10 && now.count <= 60 && now.folds > 10, `a long outline starts short (${now.count} lines, ${now.folds} to open)`);
  const time = await page.evaluate(async () => {
    const { readOutline } = await import('/src/view/document-outline.ts');
    const times = Array.from({ length: 5 }, () => { const start = performance.now(); readOutline(window.__wasm); return performance.now() - start; });
    return times.sort((a, b) => a - b)[2];
  });
  assert(time < 200, `it reads the whole document in ${time.toFixed(0)} ms`);

  const chapter = now.titles.findIndex((title) => title.startsWith('제3장'));
  await clickItem(page, chapter);
  now = await read(page);
  const at = await place(page);
  const text = await page.evaluate(({ section, paragraph }) => window.__wasm.getTextRange(section, paragraph, 0, 20), at);
  assert(text.startsWith('제3장') && at.fromTop > 0 && at.fromTop < 120, `a click goes to the heading and puts it at the top (${text}, ${at.fromTop} px)`);
  assert(now.current.startsWith('제3장') && now.focus === 'text', 'the panel marks it, and the text has the focus');
  const status = await page.$eval('#sb-page', (element) => element.textContent);
  assert(status.includes(now.pages[chapter]), `the page is that of the status bar (${now.pages[chapter]}, ${status})`);

  await page.evaluate(() => { const view = document.getElementById('scroll-container'); view.scrollTop = view.scrollHeight; });
  await wait(page, 400);
  now = await read(page);
  assert(now.current !== '' && !now.current.startsWith('제3장'), `the mark goes with the page that a person reads (${now.current})`);

  setTestCase('The keys');
  await page.focus('.ol-item');
  await page.keyboard.press('ArrowLeft');
  const closed = (await read(page)).count;
  await page.keyboard.press('ArrowRight');
  const opened = (await read(page)).count;
  assert(opened > closed, `the left and right arrows close and open a chapter (${closed}, ${opened})`);
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await wait(page, 250);
  assert((await read(page)).focus === 'text' && (await read(page)).current.startsWith('제1절'), 'the down arrow and Enter go to the next heading');
  await page.focus('.ol-item');
  await page.keyboard.press('Escape');
  assert((await read(page)).focus === 'text' && (await read(page)).open, 'Escape goes back to the text');

  setTestCase('Open and closed');
  await page.click('.ol-head [data-cmd="view:outline"]');
  await wait(page);
  now = await read(page);
  assert(!now.open && now.area[0] === 0 && now.switches.join() === 'outline-open' && now.menu === 'false', 'the button closes the panel, and a round button stays');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await loadApp(page);
  assert(!(await read(page)).open, 'the browser remembers it');
  await page.evaluate(() => { document.querySelector('.md-item[data-cmd="view:outline"]').click(); });
  await wait(page);
  now = await read(page);
  assert(now.open && now.menu === 'true', 'the menu View opens it again');

  await loadHwpFile(page, SIGNS);
  for (const [width, opener] of [[1000, 'outline-open'], [390, 'sb-outline']]) {
    await page.setViewport({ width, height: 800 });
    await wait(page);
    now = await read(page);
    assert(!now.open && now.area[0] === 0 && now.switches.join() === opener, `${width} px: the page has all the room (${now.switches})`);
    await page.click(`#${opener}`);
    await wait(page);
    now = await read(page);
    assert(now.open && now.area[0] === 0 && now.right < width && now.cut === 0 && now.focus === 'panel', `${width} px: the panel is over the page, and has the focus`);
    if (width === 390) await screenshot(page, 'outline-390');
    await clickItem(page, 3);
    now = await read(page);
    assert(!now.open && now.focus === 'text', `${width} px: it goes away after a choice`);
    await page.click(`#${opener}`);
    await page.mouse.click(width - 20, 400);
    assert(!(await read(page)).open, `${width} px: a click on the page closes it`);
  }
  await page.setViewport({ width: 1440, height: 900 });
  await wait(page);
  assert((await read(page)).open, 'it comes back in a wide window');

  setTestCase('An embedded editor');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await loadApp(page, '/?chrome=embed');
  assert(await page.evaluate(() => !document.getElementById('outline-panel') && !document.querySelector('[data-cmd="view:outline"]')
    && document.getElementById('editor-area').getBoundingClientRect().width === innerWidth), 'the frame of an embedded editor is as before');
}, { skipLoadApp: true });
