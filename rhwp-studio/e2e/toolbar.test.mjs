/**
 * The toolbar: one row in each window. What does not fit is in the panel "More tools", and no tool is lost.
 */
import { runTest, loadApp, createNewDocument, clickEditArea, typeText, assert, screenshot, setTestCase } from './helpers.mjs';

const WIDTHS = [1920, 1512, 1440, 1400, 1280, 1100, 1024, 1023, 962, 820, 768, 767, 600, 480, 479, 460, 390, 375, 320];

/** What the toolbar shows now. The names of the tools make each fault easy to find. */
function readToolbar() {
  const bar = document.getElementById('toolbar');
  const box = bar.getBoundingClientRect();
  const name = (element) => element.id || element.dataset.cmd || element.className;
  const shown = (element) => element.getClientRects().length > 0 && getComputedStyle(element).visibility !== 'hidden';
  const controls = [...bar.querySelectorAll('button, select, input:not([type="color"])')];
  const row = controls.filter((element) => shown(element) && !element.closest('.dd-panel'))
    .map((element) => ({ name: name(element), box: element.getBoundingClientRect() }));
  const middle = box.top + box.height / 2;
  return {
    height: box.height,
    inWindow: box.left >= 0 && box.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth,
    outside: row.filter((tool) => tool.box.left < box.left || tool.box.right > box.right + 0.5).map((tool) => tool.name),
    overlap: row.filter((tool, index) => index > 0 && tool.box.left < row[index - 1].box.right - 0.5).map((tool) => tool.name),
    uneven: row.filter((tool) => Math.abs((tool.box.top + tool.box.bottom) / 2 - middle) > 1).map((tool) => tool.name),
    heights: [...new Set(row.filter((tool) => !/^linespacing|^font-size$/.test(tool.name)).map((tool) => Math.round(tool.box.height)))],
    row: row.map((tool) => tool.name),
    lefts: Object.fromEntries(row.map((tool) => [tool.name, Math.round(tool.box.left)])),
    total: controls.length,
    moved: [...document.querySelectorAll('#tb-moved > .tb-group')].map((group) => name(group.querySelector('button, select'))),
    more: Math.round(box.right - document.getElementById('btn-tb-more').getBoundingClientRect().right),
    context: [...document.querySelectorAll('#context-tools > .tb-group')].filter(shown).length,
  };
}

const read = (page) => page.evaluate(readToolbar);
const wait = (page, ms = 80) => page.evaluate((time) => new Promise((done) => requestAnimationFrame(() => setTimeout(done, time))), ms);
const resize = async (page, width, options = {}) => { await page.setViewport({ width, height: 900, ...options }); await wait(page); };

/** The open panel: is it in the window, and does it have room for all of its tools? */
const panel = (page, id) => page.evaluate((panelId) => {
  const element = document.getElementById(panelId);
  const box = element.getBoundingClientRect();
  const tools = [...element.querySelectorAll('button, select, input:not([type="color"])')].filter((tool) => tool.getClientRects().length > 0);
  return {
    open: box.width > 0 && element.parentElement.classList.contains('open') && element.parentElement.querySelector('button').getAttribute('aria-expanded') === 'true',
    inWindow: box.left >= 0 && box.right <= innerWidth && box.top >= 0 && box.bottom <= innerHeight,
    cut: tools.filter((tool) => { const at = tool.getBoundingClientRect(); return at.left < box.left || at.right > box.right; }).map((tool) => tool.id || tool.dataset.cmd),
    tools: tools.length,
    first: tools[0] === document.activeElement,
  };
}, id);
const fits = (now) => now.open && now.inWindow && now.cut.length === 0 && now.tools > 0;

async function checkWidths(page, language) {
  await loadApp(page, `/?lang=${language}`);
  await createNewDocument(page);
  let first;
  for (const width of [...WIDTHS, ...[...WIDTHS].reverse()]) {
    await resize(page, width);
    const now = await read(page);
    first ??= now;
    const at = `${language} ${width} px`;
    const faults = Object.fromEntries(['outside', 'overlap', 'uneven'].filter((key) => now[key].length > 0).map((key) => [key, now[key]]));
    assert(now.inWindow && Object.keys(faults).length === 0, `${at}: each tool has its place in one row ${JSON.stringify(faults)}`);
    assert(now.heights.length === 1 && now.height === first.height, `${at}: one height for the row and its buttons (${now.height}, ${now.heights})`);
    assert(now.total === first.total, `${at}: no tool is lost (${now.total} of ${first.total})`);
    assert(now.more === first.more && now.row.at(-1) === 'btn-tb-more', `${at}: "More tools" is at the right end`);
    const order = first.row.filter((tool) => now.row.includes(tool));
    assert(JSON.stringify(order) === JSON.stringify(now.row), `${at}: the order is the same`);
    if (width >= 1440) assert(now.moved.join() === (width === 1440 ? 'btn-columns' : ''), `${at}: all tools are in the row, but not the columns in a window of 1440 px (${now.moved})`);
    if (width === 390) for (const tool of ['tb-search', 'edit:undo', 'btn-bold', 'btn-text-color', 'btn-highlight']) assert(now.row.includes(tool), `${at}: ${tool} stays in the row`);
  }
}

runTest('Toolbar', async ({ page }) => {
  for (const language of ['en', 'ko']) {
    setTestCase(`One row in each window, ${language}`);
    await checkWidths(page, language);
    await page.evaluate(() => window.__documentState?.markClean('test'));
  }

  setTestCase('More tools');
  for (const width of [390, 320, 768, 1024]) {
    await resize(page, width);
    await page.focus('#btn-tb-more');
    await page.keyboard.press('ArrowDown');
    let now = await panel(page, 'tb-more-panel');
    assert(fits(now) && now.first, `${width} px: the down arrow opens the panel, and all its tools are in the window ${JSON.stringify(now)}`);
    if (width === 390) await screenshot(page, 'toolbar-more-390');
    await page.keyboard.press('Escape');
    now = await panel(page, 'tb-more-panel');
    assert(!now.open && await page.evaluate(() => document.activeElement.id === 'btn-tb-more'), `${width} px: Escape closes it and comes back`);
  }
  await resize(page, 390);
  await page.click('#btn-tb-more');
  await page.select('#linespacing-select', '200');
  assert(await page.evaluate(() => window.__wasm.getParaPropertiesAt(0, 0).lineSpacing) === 200, 'a tool in the panel works');
  await page.mouse.click(195, 700);
  assert(!(await panel(page, 'tb-more-panel')).open, 'a click outside closes the panel');
  await page.click('#btn-tb-more');
  await page.click('#tb-bullet');
  assert(fits(await panel(page, 'bullet-popup')) && (await panel(page, 'tb-more-panel')).open, 'a list can open from the panel');
  await resize(page, 1920);
  assert((await read(page)).moved.length === 0, 'all tools come back when the window is wide');

  setTestCase('The tools of a context');
  for (const [event, on, off] of [['headerFooterModeChanged', 'footer', 'none'], ['footnoteModeChanged', true, false], ['picture-object-selection-changed', true, false]]) {
    for (const width of [1440, 1024, 768, 390]) {
      await resize(page, width);
      const before = await read(page);
      await page.evaluate((name, value) => window.__eventBus.emit(name, value), event, on);
      await wait(page);
      const now = await read(page);
      assert(before.context === 0 && now.context === 1, `${event} ${width} px: one group of tools appears`);
      assert(now.inWindow && now.outside.length === 0 && now.overlap.length === 0 && now.height === before.height, `${event} ${width} px: the row stays one row ${JSON.stringify([now.outside, now.overlap])}`);
      const jumps = now.row.filter((tool) => tool in before.lefts && now.lefts[tool] !== before.lefts[tool]);
      assert(width < 768 || jumps.length === 0, `${event} ${width} px: no other tool moves (${jumps})`);
      const close = '#context-tools > .tb-group:not([hidden]) > button:last-child';
      assert(await page.$eval(close, (button) => { const box = button.getBoundingClientRect(); return button.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2)); }), `${event} ${width} px: the last tool is on the screen`);
      await page.evaluate((name, value) => window.__eventBus.emit(name, value), event, off);
      await wait(page);
      const after = await read(page);
      assert(after.context === 0 && JSON.stringify(after.lefts) === JSON.stringify(before.lefts), `${event} ${width} px: after it, the row is as before`);
    }
  }

  setTestCase('Tools for letters and paragraphs');
  await resize(page, 1440);
  await createNewDocument(page);
  await clickEditArea(page);
  await typeText(page, 'toolbar');
  const letters = () => page.evaluate(() => window.__wasm.getCharPropertiesAt(0, 0, 1));
  const paragraph = () => page.evaluate(() => window.__wasm.getParaPropertiesAt(0, 0));
  const undo = async () => { await page.click('#toolbar [data-cmd="edit:undo"]'); await wait(page); };
  const pressed = (selector) => page.$eval(selector, (button) => button.getAttribute('aria-pressed') === 'true' && button.classList.contains('active'));
  const plain = await letters();

  await page.keyboard.down('Shift');
  await page.keyboard.press('Home');
  await page.keyboard.up('Shift');
  for (const tool of ['#btn-bold', '#btn-italic', '#btn-size-up']) await page.click(tool);
  await page.click('#btn-text-color');
  assert(fits(await panel(page, 'text-color-palette')), 'the palette is in the window');
  await page.click('#text-color-palette .sb-hl-swatch:nth-child(15)');
  await wait(page);
  const marked = await letters();
  assert(marked.bold && marked.italic && marked.fontSize === plain.fontSize + 100 && marked.textColor === '#ff0000', `bold, italic, size and color work: ${[marked.bold, marked.italic, marked.fontSize, marked.textColor]}`);
  assert(await pressed('#btn-bold') && !await pressed('#btn-underline'), 'the buttons show the format of the text');
  await page.click('#toolbar [data-cmd="format:clear"]');
  await wait(page);
  const cleared = await letters();
  const same = (left, right) => ['bold', 'italic', 'fontSize', 'textColor', 'fontFamily'].every((key) => left[key] === right[key]);
  assert(same(cleared, plain), `clear format gives the letters of the style: ${[cleared.bold, cleared.italic, cleared.fontSize, cleared.textColor]}`);
  await undo();
  assert(same(await letters(), marked), 'one undo brings the format back');

  await clickEditArea(page);
  const margin = async () => Math.round((await paragraph()).marginLeft * 100) / 100;
  const start = await margin();
  await page.click('#toolbar [data-cmd="format:indent-increase"]');
  await wait(page);
  const once = await margin();
  await page.click('#toolbar [data-cmd="format:indent-increase"]');
  await wait(page);
  assert(once > start && Math.abs(await margin() - 2 * once) < 0.2, `each step of the indent is the same (${start}, ${once}, ${await margin()})`);
  await page.click('#toolbar [data-cmd="format:indent-decrease"]');
  await wait(page);
  assert(await margin() === once, 'a step back is the same step');
  await undo(); await undo(); await undo();
  assert(await margin() === start, 'undo brings the margin back');

  await page.click('#btn-align');
  assert(fits(await panel(page, 'align-panel')), 'the alignments are in the window');
  await page.click('#btn-align-center');
  await wait(page);
  assert((await paragraph()).alignment === 'center' && !(await panel(page, 'align-panel')).open, 'a click centers the paragraph and closes the panel');
  assert(await page.$eval('#align-current', (icon) => icon.classList.contains('icon-align-center')), 'the button shows the alignment of the paragraph');
  assert(await page.evaluate(() => document.activeElement === window.__inputHandler.textarea), 'the text keeps the focus');

  const type = async (value, key) => {
    await page.select('#linespacing-select', 'custom');
    await page.waitForSelector('input.sb-ls-select');
    await page.keyboard.type(value);
    await page.keyboard.press(key);
    await wait(page);
    return (await paragraph()).lineSpacing;
  };
  assert(await type('145', 'Enter') === 145, 'any line spacing can be typed');
  assert(await page.$eval('#linespacing-select', (list) => list.value === '145' && list.getClientRects().length > 0), 'the list shows it');
  assert(await type('300', 'Escape') === 145, 'Escape keeps the old line spacing');
  assert(await type('900', 'Enter') === 500, 'the limit is 500 %');

  await page.click('#btn-tb-zoom');
  await page.click('#tb-zoom-panel [data-cmd="view:zoom-150"]');
  await wait(page, 200);
  assert(await page.$eval('#tb-zoom-value', (value) => value.textContent.trim()) === '150%', 'the zoom of the toolbar is the zoom of the document');

  setTestCase('Keys and names');
  await page.focus('#tb-search');
  for (const key of ['ArrowRight', 'ArrowRight', 'ArrowLeft']) await page.keyboard.press(key);
  assert(await page.evaluate(() => document.activeElement.dataset.cmd) === 'edit:undo', 'the arrow keys go from tool to tool');
  const unnamed = await page.$$eval('#toolbar button, #toolbar select, #toolbar input', (tools) => tools
    .filter((tool) => !tool.title && !tool.textContent.trim() && !tool.getAttribute('aria-label')).map((tool) => tool.id || tool.className));
  assert(unnamed.length === 0, `each tool has a name (${unnamed})`);
  await page.click('#tb-search');
  await page.waitForSelector('.cp-input');
  assert(await page.evaluate(() => { const box = document.querySelector('.cp-panel').getBoundingClientRect(); return box.left >= 0 && box.right <= innerWidth && document.activeElement.className === 'cp-input'; }), 'the first button opens the search of the menus');
  await page.keyboard.press('Escape');

  setTestCase('Colors');
  for (const skin of ['default', 'flat', 'oldschool']) {
    for (const mode of ['light', 'dark']) {
      const weak = await page.evaluate(async (nextSkin, nextMode) => {
        document.querySelector(`.md-item[data-cmd="view:skin-${nextSkin}"]`).click();
        window.__theme.setThemeMode(nextMode);
        window.__eventBus.emit('headerFooterModeChanged', 'header');
        document.getElementById('btn-tb-more').click();
        await new Promise((done) => setTimeout(done, 250));
        const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', { willReadFrequently: true });
        // The color that a person sees: each background from the page up to the element, one over the other.
        const paint = (element, ...colors) => {
          const layers = [...colors];
          for (let at = element; at; at = at.parentElement) layers.push(getComputedStyle(at).backgroundColor);
          canvas.fillStyle = nextMode === 'dark' ? '#000' : '#fff';
          canvas.fillRect(0, 0, 1, 1);
          for (const color of layers.reverse()) { canvas.fillStyle = color; canvas.fillRect(0, 0, 1, 1); }
          const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((part) => (part / 255 <= 0.04045 ? part / 255 / 12.92 : ((part / 255 + 0.055) / 1.055) ** 2.4));
          return 0.2126 * r + 0.7152 * g + 0.0722 * b;
        };
        const found = [];
        for (const [selector, least] of [['#btn-bold', 3], ['#tb-search', 3], ['#style-name', 4.5], ['#font-size', 4.5], ['#btn-tb-zoom', 4.5], ['.tb-hf-label', 4.5], ['#context-tools .tb-group:not([hidden]) .tb-btn', 3], ['#tb-more-panel > .tb-more-list .dd-item', 4.5]]) {
          const element = document.querySelector(selector);
          if (element.getClientRects().length === 0) { found.push(`${selector} is hidden`); continue; }
          const [text, back] = [paint(element, getComputedStyle(element).color), paint(element)];
          const contrast = (Math.max(text, back) + 0.05) / (Math.min(text, back) + 0.05);
          if (contrast < least) found.push(`${selector} ${contrast.toFixed(2)}`);
        }
        if (getComputedStyle(document.getElementById('tb-more-panel')).backgroundColor.startsWith('rgba')) found.push('the panel is not solid');
        document.getElementById('btn-tb-more').click();
        window.__eventBus.emit('headerFooterModeChanged', 'none');
        return found;
      }, skin, mode);
      assert(weak.length === 0, `${skin}, ${mode}: a person can read all tools (${weak})`);
    }
  }
}, { skipLoadApp: true });
