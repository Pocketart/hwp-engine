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
