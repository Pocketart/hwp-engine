/**
 * The menu bar has the menus of Hancom's program, in the same order and with the same Korean names.
 * Its new entries work: headers and footers, the password of a document, the search under other names.
 */
import { runTest, createNewDocument, assert, setTestCase, screenshot } from './helpers.mjs';
import { clickCell, settle } from './picture-helpers.mjs';

const MENUS = '파일 편집 보기 입력 서식 쪽 보안 도구 표 도움말';

/** Opens the menu, and tells if the entry is ready. With `click`, it also runs the entry. */
const entry = async (page, command, click = true) => {
  const ready = await page.evaluate((id, run) => {
    const item = document.querySelector(`#menu-bar .md-item[data-cmd="${id}"]`);
    item.closest('.menu-item').querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    const on = !item.classList.contains('disabled');
    if (run && on) item.click();
    else document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    return on;
  }, command, click);
  await settle(page);
  return ready;
};
const ok = async (page) => { await page.click('.modal-overlay .dialog-btn-primary'); await settle(page); };

runTest('Menu bar', async ({ page }) => {
  await createNewDocument(page);

  setTestCase('Menus');
  const titles = await page.$$eval('#menu-bar .menu-title', (all) => all.filter((one) => one.offsetParent).map((one) => one.textContent.trim()));
  assert(titles.join(' ') === MENUS, `the menus: ${titles.join(' ')}`);
  const wrong = await page.evaluate(() => [...document.querySelectorAll('#menu-bar .menu-item')].flatMap((menu) => {
    menu.querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    const box = menu.querySelector('.menu-dropdown').getBoundingClientRect();
    return box.width > 0 && box.right <= innerWidth && box.bottom <= innerHeight ? [] : [menu.dataset.menu];
  }));
  assert(!wrong.length, `each menu opens inside the window: ${wrong}`);
  await screenshot(page, 'menu-bar');
  await page.evaluate(() => document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true })));

  setTestCase('Headers and footers');
  assert(await entry(page, 'page:header-footer'), 'the entry opens a dialog');
  await page.evaluate(() => document.querySelector('.form-dialog input[value="footer"]').click());
  const [pages, content] = await page.$$('.form-dialog select');
  await pages.select('2');
  await content.select('2');
  await ok(page);
  const footer = await page.evaluate(() => ({
    mode: window.__inputHandler.cursor.headerFooterMode,
    list: window.__wasm.getHeaderFooterList(0, false, 2).items,
  }));
  assert(footer.mode === 'footer', `the caret is in the new footer: ${footer.mode}`);
  assert(footer.list.some((one) => !one.isHeader && one.applyTo === 2), `it is for the odd pages: ${JSON.stringify(footer.list)}`);
  await entry(page, 'page:headerfooter-close');

  setTestCase('Password');
  await page.evaluate(() => {
    window.__saved = [];
    window.showSaveFilePicker = async (options) => ({
      name: options.suggestedName,
      createWritable: async () => ({ write: async (blob) => { window.__saved.push(new Uint8Array(await blob.arrayBuffer())); }, close: async () => {} }),
    });
  });
  const open = (password) => page.evaluate((word) => {
    const Document = window.__wasm.doc.constructor;
    try {
      const bytes = window.__saved.at(-1);
      (word === null ? new Document(bytes) : Document.openWithPassword(bytes, word)).free();
      return 'open';
    } catch (error) { return String(error); }
  }, password);
  assert(!await entry(page, 'file:password-change', false), 'a document without a password has nothing to change');
  assert(await entry(page, 'file:password'), 'the entry asks for a password');
  await page.type('#hwp-save-password-input', 'first-1');
  await page.type('#hwp-save-password-confirmation', 'first-1');
  await ok(page);
  await page.waitForFunction(() => window.__saved.length === 1);
  assert(await open(null) !== 'open', 'the file does not open without the password');
  assert(await open('first-1') === 'open', `the file opens with the password: ${await open('first-1')}`);
  await settle(page);
  assert(!await entry(page, 'file:password', false), 'the document has a password now');
  assert(await entry(page, 'file:password-change'), 'and it can change');
  await page.evaluate(() => document.querySelector('.form-dialog input[value="remove"]').click());
  await ok(page);
  await page.waitForFunction(() => window.__saved.length === 2);
  assert(await open(null) === 'open', `without its password, the file opens at once: ${await open(null)}`);

  setTestCase('Right-click menus');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  const table = await page.evaluate(() => { const made = window.__wasm.createTable(0, 0, 0, 2, 2); window.__eventBus.emit('document-changed'); return made; });
  await settle(page);
  const menuAt = async (x, y) => {
    await page.mouse.click(x, y, { button: 'right' });
    await page.waitForSelector('.context-menu');
    return page.evaluate(() => {
      const menu = document.querySelector('.context-menu');
      const labels = [...menu.querySelectorAll('.md-label')].map((one) => one.textContent);
      menu.scrollTop = 1e6;
      const [box, last] = [menu, menu.lastElementChild].map((one) => one.getBoundingClientRect());
      return { labels, fits: box.top >= 0 && last.bottom <= innerHeight };
    });
  };
  const holds = (menu, ...labels) => { for (const label of labels) assert(menu.labels.includes(label), `the menu has ${label}: ${menu.labels}`); };
  await clickCell(page, table, 1);
  await page.setViewport({ width: 1280, height: 480 });
  await settle(page);
  await page.evaluate(() => window.__inputHandler.updateCaret());
  await settle(page);
  const caret = await page.$eval('.caret', (one) => { const { x, y, height } = one.getBoundingClientRect(); return { x: x + 6, y: y + height / 2 }; });
  const inCell = await menuAt(caret.x, caret.y);
  holds(inCell, '글자 모양...', '문단 모양...', '셀 합치기', '새 메모');
  assert(inCell.fits, 'a menu that is longer than the window scrolls');
  await page.keyboard.press('Escape');
  await page.setViewport({ width: 1280, height: 900 });
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await settle(page);
  const start = await page.$eval('.caret', (one) => { const { x, y, height } = one.getBoundingClientRect(); return { x: x + 6, y: y + height / 2 }; });
  holds(await menuAt(start.x, start.y), '스타일...', '하이퍼링크...', '모두 선택', '새 메모');
  await page.keyboard.press('Escape');

  setTestCase('Search');
  await settle(page);
  assert(await entry(page, 'help:search'), 'the menu of the help opens the search');
  // The English names load when the search opens.
  await page.waitForFunction(async () => (await import('/src/i18n/index.ts')).hasCatalog('en'));
  const first = async (text) => {
    await page.$eval('.cp-input', (input, value) => { input.value = value; input.dispatchEvent(new Event('input', { bubbles: true })); }, text);
    return page.$eval('.cp-item .cp-item-label', (one) => one.textContent);
  };
  for (const [text, label] of [['편집용지', '편집 용지'], ['page setup', '편집 용지'], ['Format painter', '모양 복사'], ['Insert link', '하이퍼링크'], ['footer', '꼬리말']]) {
    const found = await first(text);
    assert(found.includes(label), `"${text}" finds ${found}`);
  }
});
