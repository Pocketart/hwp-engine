/**
 * The top bar: the name of the document, if it is saved, and the menus.
 *
 * The menus work with the mouse and with the keys, stay in the window at each size, and never take the text its keys.
 */
import { runTest, loadApp, createNewDocument, assert, screenshot } from './helpers.mjs';

const bar = (page) => page.evaluate(() => ({
  name: document.getElementById('document-name-input').value,
  file: window.__wasm.fileName,
  title: document.title,
  state: document.getElementById('document-save-state').dataset.state,
  stateText: document.getElementById('document-save-text').textContent,
  primary: document.getElementById('app-save').classList.contains('primary'),
  handle: window.__wasm.currentFileHandle !== null,
}));

const menus = (page) => page.evaluate(() => {
  const box = (element) => element?.getBoundingClientRect();
  const inWindow = (r) => r.left >= 0 && r.top >= 0 && r.right <= innerWidth + 0.5 && r.bottom <= innerHeight + 0.5;
  const open = document.querySelector('.menu-item.open');
  const panels = open ? [open.querySelector('.menu-dropdown'), ...open.querySelectorAll('.md-sub.open > .md-sub-panel')] : [];
  const active = document.activeElement;
  return {
    open: open?.dataset.menu ?? '',
    panels: panels.length,
    inWindow: panels.every((panel) => box(panel).width > 0 && inWindow(box(panel))),
    active: active.closest('.md-item')?.dataset.cmd ?? (active.closest('.md-sub') ? 'submenu' : active.closest('.menu-item')?.dataset.menu ?? active.tagName),
    expanded: [...document.querySelectorAll('.menu-title[aria-expanded="true"]')].length,
  };
});

const text = (page) => page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, 100));
const press = async (page, ...keys) => { for (const key of keys) await page.keyboard.press(key); };

runTest('Top bar', async ({ page }) => {
  await loadApp(page);
  await createNewDocument(page);

  // The name and the save state
  let now = await bar(page);
  assert(now.name === '새 문서' && now.state === 'new' && !now.primary, `a new document: ${JSON.stringify(now)}`);

  await page.click('#scroll-container', { offset: { x: 500, y: 200 } });
  await page.keyboard.type('abc');
  await page.waitForFunction(() => document.getElementById('document-save-state').dataset.state === 'unsaved');
  now = await bar(page);
  assert(now.primary && now.stateText.length > 0, `an edit makes Save the important button: ${JSON.stringify(now)}`);

  await page.evaluate(() => { window.__documentState.markClean('test'); window.__wasm.currentFileHandle = { name: 'old.hwp' }; });
  await page.click('#document-name-input');
  await page.keyboard.type('제안서: 2027/1');
  await press(page, 'Enter');
  now = await bar(page);
  assert(now.file === '제안서 2027 1.hwp' && now.name === '제안서 2027 1', `a click on the name changes it: ${JSON.stringify(now)}`);
  assert(now.title.startsWith('제안서 2027 1.hwp'), `the window has the new name: ${now.title}`);
  assert(now.state === 'unsaved' && !now.handle, 'the next save asks for a place, and the old file stays');
  assert((await menus(page)).active === 'TEXTAREA', 'after the new name, the keys go to the text again');

  await page.click('#document-name-input');
  await page.keyboard.type('zzz');
  await press(page, 'Escape');
  assert((await bar(page)).file === '제안서 2027 1.hwp', 'Escape keeps the old name');
  assert(await text(page) === 'abc', `no letter of the name is in the text: ${await text(page)}`);

  // The menus with the keys
  await press(page, 'F10');
  assert((await menus(page)).active === 'file', 'F10 goes to the first menu');
  await press(page, 'ArrowLeft', 'ArrowRight', 'ArrowRight', 'ArrowRight', 'Enter');
  let menu = await menus(page);
  assert(menu.open === 'view' && menu.active === 'view:zoom-in' && menu.expanded === 1, `Enter opens a menu: ${JSON.stringify(menu)}`);
  await press(page, 'ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowRight');
  menu = await menus(page);
  assert(menu.panels === 2 && menu.active === 'view:zoom-fit-page', `the right arrow opens a submenu: ${JSON.stringify(menu)}`);
  await press(page, 'ArrowLeft', 'ArrowRight', 'Escape');
  menu = await menus(page);
  assert(menu.panels === 1 && menu.active === 'submenu', `Escape closes the submenu first: ${JSON.stringify(menu)}`);
  await press(page, 'ArrowRight');
  await press(page, 'End', 'Enter');
  await page.waitForFunction(() => Math.abs(window.__canvasView.getViewportManager().getZoom() - 5) < 0.01);
  menu = await menus(page);
  assert(menu.open === '' && menu.active === 'TEXTAREA', `Enter runs a command and gives the focus back: ${JSON.stringify(menu)}`);
  await page.evaluate(() => window.__canvasView.getViewportManager().setZoom(1));

  await page.click('#menu-bar [data-menu="edit"] .menu-title');
  assert((await menus(page)).active === 'TEXTAREA', 'the mouse opens a menu, and the text keeps the focus');
  await press(page, 'ArrowDown', 'ArrowUp');
  menu = await menus(page);
  assert(menu.active === 'edit:document-history', `the arrow keys go round in the open menu: ${JSON.stringify(menu)}`);
  await press(page, 'Escape');
  assert(await text(page) === 'abc' && (await menus(page)).active === 'TEXTAREA', 'the text did not change');

  // The menus at each size
  for (const [width, height] of [[1280, 700], [820, 600], [520, 700], [360, 600]]) {
    await page.setViewport({ width, height });
    const layout = await page.evaluate(() => {
      const titles = [...document.querySelectorAll('.menu-title')].map((title) => title.getBoundingClientRect());
      const actions = document.getElementById('app-bar-actions').getBoundingClientRect();
      const name = document.getElementById('document-name').getBoundingClientRect();
      return {
        rows: new Set(titles.map((title) => Math.round(title.top))).size,
        titles: titles.filter((title) => title.width > 0).length,
        inWindow: document.documentElement.scrollWidth <= innerWidth && actions.right <= innerWidth,
        nameFree: name.width >= 48 && name.right <= actions.left,
      };
    });
    assert(layout.rows === 1 && layout.titles === 8, `${width}: eight menus in one row: ${JSON.stringify(layout)}`);
    assert(layout.inWindow && layout.nameFree, `${width}: the name and the buttons do not touch: ${JSON.stringify(layout)}`);
    for (const id of ['view', 'page']) {
      await page.evaluate((name) => document.querySelector(`[data-menu="${name}"] .menu-title`).scrollIntoView({ inline: 'center' }), id);
      await page.click(`#menu-bar [data-menu="${id}"] .menu-title`);
      const sub = `[data-menu="${id}"] .menu-dropdown > .md-sub:not(.disabled)`;
      await page.hover(sub);
      await page.waitForSelector(`${sub}.open`);
      menu = await menus(page);
      assert(menu.panels >= 2 && menu.inWindow, `${width}: the menu "${id}" and its submenu are in the window: ${JSON.stringify(menu)}`);
      if (id === 'page') await screenshot(page, `top-bar-${width}`);
      await press(page, 'Escape', 'Escape');
    }
  }

  // A touch screen has larger targets, and a tap opens and closes a submenu
  await page.evaluate(() => window.__documentState.markClean('test')); // else the browser asks before it leaves the page
  await page.setViewport({ width: 390, height: 800, isMobile: true, hasTouch: true });
  await loadApp(page);
  await createNewDocument(page);
  await page.tap('#menu-bar [data-menu="view"] .menu-title');
  await page.tap('[data-menu="view"] .menu-dropdown > .md-sub');
  menu = await menus(page);
  assert(menu.panels === 2 && menu.inWindow, `a tap opens a submenu: ${JSON.stringify(menu)}`);
  const heights = await page.evaluate(() => [...document.querySelectorAll('.menu-title, .menu-item.open .menu-dropdown > .md-item')].map((item) => item.offsetHeight));
  assert(Math.min(...heights) >= 36, `each target is 36 pixels high or more: ${Math.min(...heights)}`);

  // A low window with a keyboard on the screen has no place for the bar
  await page.setViewport({ width: 390, height: 400, isMobile: true, hasTouch: true });
  assert(await page.evaluate(() => document.getElementById('app-bar').offsetHeight === 0), 'a low window hides the top bar');
});
