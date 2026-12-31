/**
 * The frame of the editor in windows of each size: the top bar, the menus, the toolbar, both rulers and the status bar.
 *
 * toolbar.test.mjs has the tools of the toolbar.
 */
import { runTest, loadApp, createNewDocument, assert, screenshot, getPageCount } from './helpers.mjs';

const SIZES = [
  [1920, 1080], [1440, 900], [1280, 900], [1024, 768], [1023, 768], [962, 900], [820, 1180], [768, 1024], [767, 1024],
  [767, 501], [767, 500], [460, 900], [412, 915], [390, 844], [375, 812], [375, 400],
];

function readFrame() {
  const byId = (id) => document.getElementById(id);
  const editor = byId('editor-area');
  const parts = { scroll: byId('scroll-container'), corner: byId('ruler-corner'), h: byId('h-ruler'), v: byId('v-ruler') };
  const visible = (element) => {
    const style = getComputedStyle(element);
    const box = element.getBoundingClientRect();
    return style.display !== 'none' && style.visibility !== 'hidden' && box.width > 0 && box.height > 0;
  };
  const near = (a, b) => Math.abs(a - b) <= 1;
  const [scroll, corner, h, v] = Object.values(parts).map((element) => element.getBoundingClientRect());
  const titles = [...document.querySelectorAll('#menu-bar .menu-title')].map((title) => title.getBoundingClientRect());
  const inWindow = (box) => box.left >= 0 && box.right <= innerWidth + 0.5;
  const root = document.documentElement;
  return {
    rulers: Object.values(parts).every(visible) && getComputedStyle(editor).display === 'grid',
    aligned: near(h.left, scroll.left) && near(h.top, corner.top) && near(v.top, scroll.top) && near(v.left, corner.left)
      && near(h.width, parts.scroll.clientWidth) && near(v.height, parts.scroll.clientHeight)
      && near(corner.width, 20) && near(corner.height, 20) && near(h.height, 20) && near(v.width, 20),
    overflow: [root.scrollWidth - root.clientWidth, root.scrollHeight - root.clientHeight],
    menus: titles.length === 10 && new Set(titles.map((box) => Math.round(box.top))).size === 1 && titles.every(inWindow),
    bars: ['app-bar', 'toolbar', 'status-bar', 'theme-switch', 'toolbox-basic-toggle'].filter((id) => !visible(byId(id)) || !inWindow(byId(id).getBoundingClientRect())),
    page: visible(document.querySelector('#scroll-container canvas')) && scroll.height > 100,
  };
}

const settle = (page) => page.evaluate(() => new Promise((done) => requestAnimationFrame(() => setTimeout(done, 60))));

async function checkFrame(page, where) {
  const now = await page.evaluate(readFrame);
  const { width, height } = page.viewport();
  assert(now.rulers && now.aligned, `${where}: both rulers are 20 px and fit the text area`);
  assert(now.overflow.every((extra) => extra <= 0), `${where}: the window has no scroll bar of its own (${now.overflow})`);
  // On a phone with an open keyboard, the text gets the room. Only the toolbar stays.
  const hidden = width <= 767 && height <= 500 ? 'app-bar,status-bar,theme-switch,toolbox-basic-toggle' : '';
  assert(hidden || now.menus, `${where}: the 10 menus are in one row`);
  assert(now.bars.join() === hidden, `${where}: the bars are in the window, without: ${hidden || 'none'} (${now.bars})`);
  assert(now.page, `${where}: the document has room`);
}

runTest('The frame of the editor in each window', async ({ page }) => {
  await page.evaluateOnNewDocument(() => localStorage.setItem('rhwp-settings', JSON.stringify({ theme: { mode: 'light' } })));
  for (const [width, height] of [[375, 400], [1280, 900]]) {
    await page.setViewport({ width, height });
    await loadApp(page);
    await checkFrame(page, `start at ${width} x ${height}`);
  }
  await createNewDocument(page);
  assert(await getPageCount(page) >= 1, 'the document has a page');

  // Down and up again: an old state of a larger or a smaller window must not stay.
  for (const [width, height] of [...SIZES, ...[...SIZES].reverse()]) {
    await page.setViewport({ width, height });
    await settle(page);
    await checkFrame(page, `${width} x ${height}`);
    if (width === 390) await screenshot(page, 'responsive-390');
  }
}, { skipLoadApp: true });
