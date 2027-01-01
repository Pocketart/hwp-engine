/**
 * Arabic: the ten menus, the rail and the side panel are at the other side, and the page of the document stays as it is.
 */
import { assert, closePage, createPage, loadApp, loadHwpFile, runTest, screenshot, setTestCase } from './helpers.mjs';

const box = (page, selector) => page.$eval(selector, (element) => {
  const { left, right, width } = element.getBoundingClientRect();
  return { left: Math.round(left), right: Math.round(right), width: Math.round(width) };
});

runTest('The interface from right to left', async ({ browser }) => {
  const page = await createPage(browser, 1440, 900, { languages: ['ar'] });
  await loadApp(page);
  await loadHwpFile(page, 'hwp_table_test.hwp');

  setTestCase('The menus');
  const menus = await page.evaluate(() => [...document.querySelectorAll('#menu-bar .menu-item')].map((menu) => menu.dataset.menu));
  assert(menus.length === 10, `ten menus: ${menus}`);
  let before = Infinity;
  for (const name of menus) {
    const menu = `#menu-bar .menu-item[data-menu="${name}"]`;
    await page.click(`${menu} .menu-title`);
    const seen = await page.evaluate((selector) => {
      const place = (element) => { const { left, right } = element.getBoundingClientRect(); return { left: Math.round(left), right: Math.round(right) }; };
      const dropdown = document.querySelector(`${selector} > .menu-dropdown`);
      const labels = [...dropdown.querySelectorAll(':scope > :is(.md-item, .md-sub) > .md-label')].map(place);
      const sub = dropdown.querySelector(':scope > .md-sub:not(.disabled)');
      sub?.click();
      return {
        title: place(document.querySelector(`${selector} > .menu-title`)), dropdown: place(dropdown),
        starts: [...new Set(labels.map(({ right }) => right))],
        sub: sub && place(sub.querySelector('.md-sub-panel')), window: innerWidth,
      };
    }, menu);
    assert(seen.title.right < before, `${name}: its title is at the left of the one before: ${JSON.stringify(seen.title)}`);
    before = seen.title.left + 1;
    assert(seen.dropdown.left >= 0 && seen.dropdown.right <= seen.window && seen.dropdown.right > seen.title.left, `${name}: the menu is in the window`);
    assert(seen.starts.length === 1, `${name}: each entry starts at the same place at the right: ${seen.starts}`);
    if (seen.sub) assert(seen.sub.left >= 0 && seen.sub.right <= seen.dropdown.left + 8, `${name}: the submenu opens at the left: ${JSON.stringify(seen.sub)}`);
    if (name === 'page') await screenshot(page, 'right-to-left-menu');
    for (let count = 0; count < 3; count += 1) await page.keyboard.press('Escape');
  }

  setTestCase('The rail and its panel');
  const rail = await box(page, '#side-rail');
  assert(rail.left === 0 && rail.width === 44, `the rail is at the left edge: ${JSON.stringify(rail)}`);
  const ruler = await box(page, '#v-ruler');
  await page.click('#side-rail [data-panel="page"]');
  const panel = await box(page, '#side-panel-host');
  const moved = await box(page, '#v-ruler');
  assert(panel.left === rail.right, `the panel is beside the rail: ${JSON.stringify(panel)}`);
  assert(moved.left === panel.right && moved.left - ruler.left === panel.width, `the ruler and the page come after the panel: ${JSON.stringify(moved)}`);
  const fields = await page.evaluate(() => {
    const host = document.querySelector('#side-panel-host').getBoundingClientRect();
    return [...document.querySelectorAll('#side-panel-host :is(.spl-title, .sp-heading)')].filter((one) => one.checkVisibility()).map((one) => {
      const text = document.createRange();
      text.selectNodeContents(one);
      return Math.round(host.right - text.getBoundingClientRect().right);
    });
  });
  assert(fields.length > 3 && Math.max(...fields) <= 20, `the title and the headings start at the right: ${fields}`);
  await screenshot(page, 'right-to-left-panel');

  setTestCase('The width of the panel');
  const edge = await page.$eval('.spl-resizer', (element) => { const { left, top, width } = element.getBoundingClientRect(); return [left + width / 2, top + 200]; });
  assert(Math.abs(edge[0] - panel.right) <= 3, 'the edge to pull is at the side of the page');
  await page.mouse.move(...edge);
  await page.mouse.down();
  await page.mouse.move(edge[0] + 60, edge[1], { steps: 4 });
  await page.mouse.up();
  assert((await box(page, '#side-panel-host')).width === panel.width + 60, 'a movement to the right makes the panel wider');

  setTestCase('The arrow keys');
  const chosen = () => page.evaluate(() => [...document.querySelectorAll('#side-panel-host [role="tab"]')].findIndex((tab) => tab.getAttribute('aria-selected') === 'true'));
  await page.focus('#side-panel-host [role="tab"]');
  await page.keyboard.press('ArrowLeft');
  assert(await chosen() === 1, 'the arrow to the left goes to the next tab');
  await page.keyboard.press('ArrowRight');
  assert(await chosen() === 0, 'the arrow to the right goes back');

  setTestCase('The five panels');
  const NARROWEST = 8;
  for (const name of ['text', 'object', 'find', 'review']) {
    await page.click(`#side-rail [data-panel="${name}"]`);
    await page.waitForFunction((panelName) => document.querySelector(`#side-rail [data-panel="${panelName}"]`).getAttribute('aria-expanded') === 'true', {}, name);
    const outside = await page.evaluate((edge) => {
      const host = document.querySelector('#side-panel-host').getBoundingClientRect();
      const parts = [...document.querySelectorAll('#side-panel-host :is(.sp-label, .sp-heading, .sp-check span, .sp-button, .sp-tab, .sp-note)')].filter((one) => one.checkVisibility() && one.textContent);
      return { count: parts.length, wrong: parts.filter((one) => {
        const text = document.createRange();
        text.selectNodeContents(one);
        const { left, right } = text.getBoundingClientRect();
        return left < host.left + edge || right > host.right - edge || getComputedStyle(one).direction !== 'rtl';
      }).map((one) => one.textContent) };
    }, NARROWEST);
    assert(outside.count > 0 && outside.wrong.length === 0, `${name}: all parts are in the panel: ${JSON.stringify(outside)}`);
  }
  await page.click('#side-rail [data-panel="text"]');
  await page.click('#text-tab-paragraph');
  const align = await page.$$eval('.sp-align button', (buttons) => buttons.slice(1, 4).map((button) => button.getBoundingClientRect().left));
  assert(align[0] < align[1] && align[1] < align[2], `the button for the left side is at the left: ${align}`);
  const sign = await page.$eval('#text-panel-paragraph .sp-length', (one) => {
    const input = one.querySelector('input');
    return { direction: getComputedStyle(input).direction, align: getComputedStyle(input).textAlign, unit: one.querySelector('.sp-unit').getBoundingClientRect().left - input.getBoundingClientRect().left };
  });
  assert(sign.direction === 'ltr' && sign.align === 'right' && sign.unit < 30, `the minus stays at the left of the number, and the unit is at the end: ${JSON.stringify(sign)}`);

  setTestCase('The results of a search');
  await page.click('#side-rail [data-panel="find"]');
  await page.keyboard.type('표');
  await page.waitForSelector('.sp-result');
  const result = await page.$eval('.sp-result-text', (one) => [getComputedStyle(one).unicodeBidi, getComputedStyle(one).textAlign]);
  assert(result.join() === 'plaintext,right', `a text of the document keeps its own direction: ${result}`);
  await screenshot(page, 'right-to-left-find');

  setTestCase('The panel for the headings, the pages and the bookmarks');
  if (await page.$eval('#outline-panel', (one) => !one.checkVisibility())) await page.click('#outline-open');
  const left = await box(page, '#outline-panel');
  assert(left.right === 1440, `it is at the right edge: ${JSON.stringify(left)}`);
  const tabs = await page.$$eval('.ol-tab', (all) => all.map((tab) => { const { left: from, right: to } = tab.getBoundingClientRect(); return [Math.round(from), Math.round(to)]; }));
  assert(tabs.length === 3 && tabs.every(([from, to], index) => from >= left.left && to <= left.right && (index === 0 || to <= tabs[index - 1][0])), `its tabs go to the left: ${tabs}`);
  await page.focus('.ol-tab');
  await page.keyboard.press('ArrowLeft');
  assert(await page.$eval('.ol-tab:nth-child(2)', (tab) => tab.getAttribute('aria-selected')) === 'true', 'the arrow to the left goes to the next tab');
  await page.keyboard.press('ArrowRight');

  setTestCase('The keys');
  await page.evaluate(() => document.querySelector('#menu-bar [data-cmd="help:shortcuts"]').click());
  await page.waitForSelector('.shortcuts-list');
  const keys = await page.evaluate(() => [...document.querySelectorAll('.shortcuts-list dl > div')].map((line) => {
    const strokes = [...line.querySelectorAll('kbd')];
    const at = (one) => one.getBoundingClientRect();
    return { text: strokes.map((one) => one.textContent).join(), ltr: strokes.every((one) => getComputedStyle(one).direction === 'ltr'),
      order: strokes.every((one, index) => index === 0 || at(one).left > at(strokes[index - 1]).left), side: at(strokes[0]).left < at(line.querySelector('dt')).left };
  }));
  const bad = keys.filter(({ ltr, order, side }) => !ltr || !order || !side);
  assert(keys.length > 50 && keys.some(({ text }) => text.includes(',')) && bad.length === 0, `each of ${keys.length} keys is from left to right, at the left of its name: ${JSON.stringify(bad.slice(0, 3))}`);
  await screenshot(page, 'right-to-left-keys');
  await page.keyboard.press('Escape');

  setTestCase('The small button beside pasted text');
  await page.evaluate(() => {
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/html', '<p><b>First</b></p>');
    clipboardData.setData('text/plain', 'First');
    window.__inputHandler.pasteNow(new ClipboardEvent('paste', { clipboardData, cancelable: true }), 'keep');
  });
  await page.waitForSelector('.paste-choice', { visible: true });
  await page.click('.paste-choice > button');
  const choice = await page.evaluate(() => {
    const caret = document.querySelector('.caret').getBoundingClientRect();
    const host = document.querySelector('.paste-choice').getBoundingClientRect();
    // The entries for cells are there too, but not for text.
    const shown = [...document.querySelectorAll('.paste-choice .dd-item')].filter((item) => item.getClientRects().length > 0);
    const icons = shown.map((item) => item.querySelector('.icon').getBoundingClientRect().left > item.querySelector('.dd-label').getBoundingClientRect().left);
    const panelBox = document.querySelector('.paste-choice .dd-panel').getBoundingClientRect();
    return { beside: host.left - caret.left, icons, inside: panelBox.left >= 0 && panelBox.right <= innerWidth };
  });
  assert(choice.beside > 0 && choice.beside < 30 && choice.inside && choice.icons.join() === 'true,true,true', `it is beside the caret, and its menu goes from right to left: ${JSON.stringify(choice)}`);
  await screenshot(page, 'right-to-left-paste');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  await page.click('#side-rail [data-panel="page"]');

  setTestCase('Buttons for the sides of a page');
  const open = async (command, selector) => {
    await page.evaluate((id) => document.querySelector(`#menu-bar [data-cmd="${id}"]`).click(), command);
    await page.waitForSelector(selector, { visible: true });
  };
  await open('page:page-border', '.page-border-preview');
  const sides = await page.evaluate(async () => {
    const { t } = await import('/src/i18n/index.ts');
    const at = (side) => document.querySelector(`.page-border-preview [title="${t(`ui.pagePanel.sides.${side}`)}"]`).getBoundingClientRect().left;
    return [at('left'), at('top'), at('right')];
  });
  assert(sides[0] < sides[1] && sides[1] < sides[2], `the button of the left border is at the left: ${sides}`);
  await page.keyboard.press('Escape');
  await open('page:page-number', '.page-number-places');
  const places = await page.$$eval('.page-number-places input', (inputs) => inputs.slice(0, 3).map((input) => input.getBoundingClientRect().left));
  assert(places[0] < places[1] && places[1] < places[2], `the place "top left" is at the left: ${places}`);
  await page.keyboard.press('Escape');

  setTestCase('A small window');
  await page.setViewport({ width: 700, height: 900 });
  const small = await box(page, '#side-panel-host');
  assert(small.left === 0, `the panel is over the document, at the left: ${JSON.stringify(small)}`);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), 'the interface is not wider than the window');
  await closePage(page);
}, { skipLoadApp: true });
