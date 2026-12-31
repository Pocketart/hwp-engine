/**
 * The tools of a place: a table, a picture, a header. One group shows at a time, and the table tools move no other tool.
 * The rulers and the area around the page have the colors of the theme, and the page stays white.
 */
import { runTest, loadApp, createNewDocument, clickEditArea, typeText, assert, screenshot, setTestCase } from './helpers.mjs';
import { coloursAt, pastePicture, selectPicture } from './picture-helpers.mjs';

const wait = (page, ms = 120) => page.evaluate((time) => new Promise((done) => requestAnimationFrame(() => setTimeout(done, time))), ms);

const read = (page) => page.evaluate(() => {
  const seen = (element) => element.getClientRects().length > 0;
  const tools = [...document.querySelectorAll('#toolbar [data-toolbar-part] button, #toolbar [data-toolbar-part] select, #toolbar [data-toolbar-part] input, #btn-tb-more')]
    .filter((element) => seen(element) && !element.closest('.dd-panel'));
  const bar = document.getElementById('toolbar').getBoundingClientRect();
  const groups = [...document.querySelectorAll('#context-tools > .tb-group')].filter(seen);
  return {
    places: JSON.stringify(tools.map((tool) => [tool.id || tool.dataset.cmd, Math.round(tool.getBoundingClientRect().left)])),
    group: groups.map((group) => group.className.match(/tb-(\w+)-group/)[1]).join(),
    inBar: groups.every((group) => group.getBoundingClientRect().right <= bar.right),
    buttons: groups.flatMap((group) => [...group.querySelectorAll('.tb-btn')].filter(seen)).length,
  };
});

/** Puts the caret in the text, or in a cell of the table, as a click there does. */
const goTo = (page, place = {}) => page.evaluate((to) => {
  const input = window.__inputHandler;
  input.cursor.moveTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0, ...to });
  input.active = true;
  input.updateCaret();
  input.focus();
}, place);
const goToCell = (page, { paragraph, control }, cellIndex) => goTo(page, { parentParaIndex: paragraph, controlIndex: control, cellIndex, cellParaIndex: 0 });
/** A page with changes asks before it goes. */
const discard = (page) => page.evaluate(() => window.__documentState?.markClean('test'));

const size = (page, { paragraph, control }) => page.evaluate((para, ci) => {
  const { rowCount, colCount, cellCount } = window.__wasm.getTableDimensions(0, para, ci);
  return `${rowCount} x ${colCount}, ${cellCount} cells`;
}, paragraph, control);

const makeTable = (page) => page.evaluate(() => {
  const made = window.__wasm.createTable(0, 0, 0, 3, 3);
  window.__eventBus.emit('document-changed');
  return { paragraph: made.paraIdx, control: made.controlIdx };
});

const choose = async (page, command) => {
  await page.click('#btn-tb-table');
  await page.click(`#tb-table-panel [data-cmd="${command}"]`);
  await wait(page);
};

runTest('Tools of a place, rulers and background', async ({ page }) => {
  for (const language of ['en', 'ko']) {
    setTestCase(`A caret in a table, ${language}`);
    await loadApp(page, `/?lang=${language}`);
    await createNewDocument(page);
    const table = await makeTable(page);
    for (const width of [1920, 1800, 1680, 1440, 1100, 768]) {
      await page.setViewport({ width, height: 900 });
      await goTo(page);
      await wait(page);
      const text = await read(page);
      await goToCell(page, table, 0);
      await wait(page);
      const cell = await read(page);
      assert(text.group === '' && cell.group === 'table', `${width} px: the table tools show only in a table (${text.group}, ${cell.group})`);
      assert(cell.inBar && cell.places === text.places, `${width} px: no other tool moves`);
      assert(cell.buttons === (width >= 1800 ? 7 : 1), `${width} px: ${cell.buttons} buttons for a table`);
    }
    await discard(page);
  }

  setTestCase('The table tools');
  await page.setViewport({ width: 1440, height: 900 });
  await createNewDocument(page);
  const table = await makeTable(page);
  await goToCell(page, table, 0);
  await wait(page);
  const off = async () => {
    await page.click('#btn-tb-table');
    const commands = await page.$$eval('#tb-table-panel [aria-disabled="true"]', (tools) => tools.map((tool) => tool.dataset.cmd.slice(6)).join());
    await page.click('#btn-tb-table');
    return commands;
  };
  assert(await size(page, table) === '3 x 3, 9 cells', `the table is 3 x 3 (${await size(page, table)})`);
  await choose(page, 'table:insert-row-below');
  assert(await size(page, table) === '4 x 3, 12 cells', `a new line (${await size(page, table)})`);
  await choose(page, 'table:insert-col-left');
  assert(await size(page, table) === '4 x 4, 16 cells', `a new column (${await size(page, table)})`);
  await choose(page, 'table:delete-col');
  await choose(page, 'table:delete-row');
  assert(await size(page, table) === '3 x 3, 9 cells', `one line and one column less (${await size(page, table)})`);
  const caret = await off();
  assert(caret === 'cell-merge', `a command that needs a selection of cells is off (${caret})`);
  await goToCell(page, table, 0);
  for (const key of ['F5', 'F5', 'ArrowRight']) await page.keyboard.press(key);
  await wait(page);
  const cells = await off();
  assert(cells === '', `with a selection of cells, each command is on (${cells})`);
  await choose(page, 'table:cell-merge');
  assert(await size(page, table) === '3 x 3, 8 cells', `the two cells are one (${await size(page, table)})`);
  assert(await off() === 'cell-merge', 'after it, the command is off again');

  setTestCase('Letters in a cell');
  const changes = await page.evaluate(async () => {
    let count = 0;
    const watch = new MutationObserver((records) => { count += records.length; });
    watch.observe(document.getElementById('context-tools'), { attributes: true, childList: true, subtree: true });
    window.__stopWatch = () => { watch.disconnect(); return count; };
  }).then(() => typeText(page, 'cell')).then(() => page.evaluate(() => window.__stopWatch()));
  assert(changes === 0, `a letter in a cell does not change the tools (${changes})`);

  setTestCase('One place at a time');
  await discard(page);
  await createNewDocument(page);
  await clickEditArea(page);
  await typeText(page, 'text');
  await pastePicture(page, 200, 100);
  await selectPicture(page);
  await wait(page);
  const picture = await read(page);
  assert(picture.group === 'rotate' && picture.buttons === 7, `a selected picture has its tools (${picture.group}, ${picture.buttons})`);
  await page.keyboard.press('Escape');
  await wait(page);
  assert((await read(page)).group === '', 'without a selection, the tools go');
  const second = await makeTable(page);
  await goToCell(page, second, 4);
  await wait(page);
  assert((await read(page)).group === 'table', 'a table has its tools');
  await page.evaluate(() => window.__eventBus.emit('headerFooterModeChanged', 'header'));
  assert((await read(page)).group === 'headerfooter', 'a header goes before a table');
  await page.evaluate(() => { window.__eventBus.emit('headerFooterModeChanged', 'none'); window.__eventBus.emit('footnoteModeChanged', true); });
  assert((await read(page)).group === 'note', 'a note goes before a table');
  await page.evaluate(() => window.__eventBus.emit('footnoteModeChanged', false));
  assert((await read(page)).group === 'table', 'then the table tools come back');

  setTestCase('Rulers and background');
  for (const mode of ['light', 'dark']) {
    const colors = await page.evaluate(async (nextMode) => {
      document.querySelector(`.md-item[data-cmd="view:theme-${nextMode}"]`).click();
      await new Promise((done) => setTimeout(done, 300));
      const at = (canvas, x, y) => `rgb(${[...canvas.getContext('2d').getImageData(x, y, 1, 1).data].slice(0, 3).join(', ')})`;
      const ruler = document.getElementById('h-ruler');
      const scale = ruler.width / ruler.clientWidth;
      const pageBox = document.querySelector('#scroll-content canvas.document-page-canvas').getBoundingClientRect();
      const margin = Math.round((pageBox.left - ruler.getBoundingClientRect().left + 2) * scale);
      const row = Math.round(2 * scale);
      return {
        around: getComputedStyle(document.getElementById('scroll-container')).backgroundColor,
        corner: getComputedStyle(document.getElementById('ruler-corner')).backgroundColor,
        outside: at(ruler, 2, row),
        beforeText: at(ruler, margin, row),
        text: at(ruler, Math.round(ruler.width / 2), row),
        paper: { x: pageBox.left + 4, y: pageBox.top + 4 },
      };
    }, mode);
    assert(colors.outside === colors.around && colors.corner === colors.around, `${mode}: beside the page, the ruler has the color of the background ${JSON.stringify(colors)}`);
    assert(new Set([colors.outside, colors.beforeText, colors.text]).size === 3, `${mode}: the ruler shows the page and its margins`);
    const [paper] = await coloursAt(page, [colors.paper]);
    assert(paper.join() === '255,255,255', `${mode}: the page is white (${paper})`);
    await screenshot(page, `context-tools-${mode}`);
  }
}, { skipLoadApp: true });
