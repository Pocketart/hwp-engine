/**
 * The panels at both sides. At the right: text, object, page setup, find and review. At the left: headings, pages and bookmarks.
 * Each change in a panel is in the document at once and is one step of undo.
 */
import { runTest, loadApp, loadHwpFile, createNewDocument, assert, screenshot, setTestCase } from './helpers.mjs';
import { clickCell, pastePicture, selectPicture, settle } from './picture-helpers.mjs';

const LONG = 'issue10455/cheonan-waste-plan-full-252p.hwp';
const MM = 7200 / 25.4;

const wait = (page, ms = 200) => page.evaluate((time) => new Promise((done) => setTimeout(done, time)), ms);
const near = (a, b, by = 0.15) => Math.abs(a - b) <= by;
const open = async (page, name) => {
  if (await page.$eval(`#side-rail [data-panel="${name}"]`, (one) => one.getAttribute('aria-expanded')) !== 'true') await page.click(`#side-rail [data-panel="${name}"]`);
  await wait(page);
};
/** The control of the field with this label that is on the screen. */
const field = (page, label, kind = 'input, select, textarea, button') => page.evaluateHandle((name, what) => [...document.querySelectorAll('#side-panel-host :is(.sp-field, .sp-check)')]
  .find((one) => one.getClientRects().length > 0 && (one.querySelector('.sp-label') ?? one.querySelector('span')).textContent === name)?.querySelector(what), label, kind);
const type = async (page, label, text) => {
  const input = await field(page, label);
  await input.evaluate((one) => { one.blur(); one.scrollIntoView({ block: 'center' }); });
  await input.click();
  await page.keyboard.type(text);
  await page.keyboard.press('Enter');
  await wait(page);
};
const choose = async (page, label, value) => {
  await (await field(page, label)).evaluate((one, to) => { one.value = to; one.dispatchEvent(new Event('change', { bubbles: true })); }, value);
  await wait(page);
};
const check = async (page, label) => { await (await field(page, label)).evaluate((one) => one.click()); await wait(page); };
const press = async (page, text) => {
  const button = await page.evaluateHandle((name) => [...document.querySelectorAll('#side-panel-host button, #ol-bookmarks button')]
    .find((one) => one.getClientRects().length > 0 && (one.textContent === name || one.title === name)), text);
  await button.evaluate((one) => one.click());
  await wait(page);
};
const tab = async (page, name) => { await page.click(`#side-panel-host [role="tab"][id$="-${name}"]`); await wait(page); };
const value = async (page, label) => (await field(page, label)).evaluate((one) => (one.type === 'checkbox' ? one.checked : one.value));
const undo = async (page, times = 1) => { for (let index = 0; index < times; index++) await page.evaluate(() => window.__inputHandler.performUndo()); await wait(page); };
const letters = (page) => page.evaluate(() => window.__inputHandler.getCharProperties());
const paragraph = (page) => page.evaluate(() => window.__inputHandler.getParaProperties('spacing'));

runTest('Panels', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 1000 });
  await loadApp(page);
  await createNewDocument(page);

  setTestCase('The rail');
  const rail = await page.$$eval('#side-rail [data-panel]', (all) => all.map((one) => [one.dataset.panel, one.title]));
  assert(rail.map(([name]) => name).join() === 'text,object,page,find,review', `five panels: ${rail}`);
  const menu = await page.$$eval('#menu-bar [data-panel]', (all) => all.map((one) => one.dataset.panel));
  assert(menu.join() === rail.map(([name]) => name).join(), `the menu 작업 창 has the same panels: ${menu}`);
  for (const [name, title] of rail) {
    await open(page, name);
    const shown = await page.evaluate(() => [document.querySelector('#side-panel-host .spl-title').textContent, document.documentElement.scrollWidth - innerWidth]);
    assert(shown[0] === title && shown[1] <= 0, `${title}: ${shown}`);
  }

  setTestCase('Text');
  await page.evaluate(() => window.__inputHandler.focus());
  await page.keyboard.type('Panel text');
  await page.evaluate(() => { const ih = window.__inputHandler; ih.dispatcher.dispatch('edit:select-all'); });
  await open(page, 'text');
  await type(page, '크기', '20');
  await press(page, '진하게');
  await type(page, '장평', '90');
  let now = await letters(page);
  assert(now.fontSize === 2000 && now.bold && now.ratios.every((one) => one === 90), `size, bold and width of the letters: ${now.fontSize} ${now.bold} ${now.ratios}`);
  await choose(page, '언어', '1');
  await type(page, '자간', '-5');
  now = await letters(page);
  assert(now.spacings[1] === -5 && now.spacings[0] !== -5, `only the letters of English: ${now.spacings}`);
  const caret = await page.$eval('.caret', (one) => ({ height: parseFloat(one.style.height), left: parseFloat(one.style.left) }));
  const end = await page.evaluate(() => { const ih = window.__inputHandler; const { x, height } = window.__wasm.getCursorRect(0, 0, 10); return { x, height, drawn: ih.cursor.getRect().x }; });
  assert(near(caret.height, end.height, 1) && near(end.drawn, end.x, 1), `the caret follows the new size: ${JSON.stringify({ caret, end })}`);
  await screenshot(page, 'panel-text');
  await tab(page, 'paragraph');
  await press(page, '가운데 정렬');
  await type(page, '왼쪽', '20');
  await page.evaluate(() => [...document.querySelectorAll('#side-panel-host .sp-choice input[value="indent"]')][0].click());
  await wait(page);
  await type(page, '줄 간격', '200');
  await check(page, '다음 문단과 함께');
  let para = await paragraph(page);
  assert(para.alignment === 'center' && near((para.marginLeftPx ?? para.marginLeft) * 0.75, 20) && (para.indentPx ?? para.indent) > 0 && para.lineSpacing === 200 && para.keepWithNext, `the paragraph: ${JSON.stringify(para)}`);
  await undo(page);
  para = await paragraph(page);
  assert(!para.keepWithNext && para.lineSpacing === 200, 'undo takes back one change');
  await tab(page, 'styles');
  const styles = await page.$$eval('#side-panel-host .sp-row-name', (all) => all.map((one) => one.textContent));
  await page.click('#side-panel-host .sp-list li:nth-child(3) button');
  await wait(page);
  const applied = await page.evaluate(() => window.__wasm.getStyleAt(0, 0).name);
  assert(styles.length > 5 && applied === styles[2], `a click applies a style: ${applied}`);
  assert(await page.$eval('#side-panel-host .sp-row[aria-current]', (one) => one.querySelector('.sp-row-name').textContent) === applied, 'the list shows the style of the caret');

  setTestCase('Cells and tables');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await settle(page);
  await open(page, 'object');
  assert(await page.$eval('#side-panel-host .sp-empty', (one) => one.getClientRects().length > 0), 'without an object, the panel says what to do');
  const table = await page.evaluate(() => { const made = window.__wasm.createTable(0, 0, 0, 3, 3); window.__eventBus.emit('document-changed'); return made; });
  await settle(page);
  await clickCell(page, table, 4);
  await wait(page);
  const cells = () => page.evaluate((one) => Array.from({ length: 9 }, (_, cell) => window.__wasm.getCellProperties(0, one.paraIdx, one.controlIdx, cell)), table);
  await type(page, '너비', '30');
  let all = await cells();
  assert([1, 4, 7].every((cell) => near(all[cell].width / MM, 30, 0.1)) && !near(all[0].width / MM, 30, 0.1), `the whole column gets the width: ${all.map((one) => Math.round(one.width / MM))}`);
  await clickCell(page, table, 0);
  for (let step = 0; step < 3; step++) await page.keyboard.press('F5');
  await wait(page);
  await page.evaluate(() => document.querySelector('#side-panel-host .sp-choice input[value="2"]').click());
  await wait(page);
  await check(page, '제목 셀');
  all = await cells();
  assert(all.every((one) => one.verticalAlign === 2 && one.isHeader), `all selected cells change: ${all.map((one) => one.verticalAlign)}`);
  await undo(page);
  all = await cells();
  assert(all.every((one) => !one.isHeader && one.verticalAlign === 2), 'undo takes back all cells in one step');
  await screenshot(page, 'panel-cell');
  await tab(page, 'table');
  await choose(page, '쪽 경계에서', '0');
  await check(page, '제목 줄 자동 반복');
  await choose(page, '본문과의 배치', 'Square');
  const tableProps = () => page.evaluate((one) => window.__wasm.getTableProperties(0, one.paraIdx, one.controlIdx), table);
  let props = await tableProps();
  assert(props.pageBreak === 0 && !props.treatAsChar && props.textWrap === 'Square', `the table: ${JSON.stringify([props.pageBreak, props.repeatHeader, props.treatAsChar, props.textWrap])}`);
  await type(page, '가로 거리', '12');
  props = await tableProps();
  assert(near(props.horzOffset / MM, 12), `the distance: ${props.horzOffset / MM}`);

  setTestCase('Pictures');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await settle(page);
  await pastePicture(page, 400, 200);
  await selectPicture(page);
  await wait(page);
  const picture = () => page.evaluate(() => { const ref = window.__inputHandler.getSelectedPictureRef(); return ref && window.__wasm.getPictureProperties(ref.sec, ref.ppi, ref.ci); });
  await type(page, '너비', '40');
  let shown = await picture();
  assert(near(shown.width / MM, 40) && near(shown.height / MM, 20), `the ratio stays: ${shown.width / MM} x ${shown.height / MM}`);
  await check(page, '비율 유지');
  await type(page, '높이', '35');
  shown = await picture();
  assert(near(shown.width / MM, 40) && near(shown.height / MM, 35), `without the ratio, only the height changes: ${shown.width / MM} x ${shown.height / MM}`);
  await choose(page, '본문과의 배치', 'Square');
  await type(page, '세로 거리', '10');
  await type(page, '밝기', '20');
  await choose(page, '그림 효과', 'GrayScale');
  await type(page, '개체 설명문', 'A blue box');
  await page.evaluate(() => document.activeElement.blur());
  await wait(page);
  shown = await picture();
  assert(!shown.treatAsChar && near(shown.vertOffset / MM, 10) && shown.brightness === 20 && shown.effect === 'GrayScale' && shown.description.startsWith('A blue box'),
    `place, brightness, effect and description: ${JSON.stringify([shown.treatAsChar, shown.vertOffset / MM, shown.brightness, shown.effect, shown.description])}`);
  const parts = await page.evaluate(() => [document.querySelector('#side-panel-host .sp-tabs').getClientRects().length, document.querySelector('#side-panel-host textarea').offsetHeight]);
  assert(parts[0] === 0 && parts[1] >= 44, `a picture has no tabs, and its description has room for two lines: ${parts}`);
  await screenshot(page, 'panel-object');
  await undo(page, 4);
  shown = await picture();
  assert(!shown || (shown.brightness === 0 && shown.effect !== 'GrayScale'), 'each change is one step of undo');

  setTestCase('Pages and bookmarks');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await loadHwpFile(page, LONG);
  await wait(page, 500);
  await page.click('#ol-tab-pages');
  await page.waitForFunction(() => document.querySelectorAll('#ol-pages canvas').length > 3);
  const pages = await page.evaluate(() => [document.querySelectorAll('#ol-pages li').length, window.__wasm.pageCount, document.querySelectorAll('#ol-pages canvas').length, document.querySelector('#ol-pages [aria-current]')?.closest('li').dataset.page]);
  assert(pages[0] === pages[1] && pages[2] < 40 && pages[3] === '0', `one small picture for each page, but only those on the screen are drawn: ${pages}`);
  const inked = await page.$eval('#ol-pages canvas', (one) => { const { data } = one.getContext('2d').getImageData(0, 0, one.width, one.height); let dark = 0; for (let at = 0; at < data.length; at += 4) if (data[at] < 200) dark++; return dark; });
  assert(inked > 20, `the small picture has the content of the page: ${inked}`);
  await page.evaluate(() => document.querySelectorAll('#ol-pages li')[99].scrollIntoView());
  await wait(page, 300);
  await page.evaluate(() => document.querySelectorAll('#ol-pages li button')[99].click());
  await wait(page, 400);
  assert(await page.$eval('#ol-pages [aria-current]', (one) => one.closest('li').dataset.page) === '99', 'a click goes to the page');
  await screenshot(page, 'panel-pages');
  await page.evaluate(() => { window.__wasm.addBookmark(0, 5, 0, 'First place'); window.__eventBus.emit('document-changed'); });
  await page.click('#ol-tab-bookmarks');
  await wait(page, 300);
  const marks = await page.$$eval('#ol-bookmarks .ol-item', (rows) => rows.map((row) => row.querySelector('.ol-text').textContent));
  assert(marks.includes('First place'), `the bookmarks: ${marks}`);
  await page.evaluate(() => [...document.querySelectorAll('#ol-bookmarks .ol-item')].find((row) => row.textContent.startsWith('First place')).click());
  await wait(page);
  assert(await page.evaluate(() => window.__inputHandler.getCursorPosition().paragraphIndex) === 5, 'a click goes to the bookmark');
  await page.click('#ol-tab-headings');

  setTestCase('Find');
  await open(page, 'find');
  const query = '폐기물';
  await page.evaluate(() => { const one = document.querySelector('#side-panel-host .sp-find input'); one.focus(); one.select(); });
  await page.keyboard.type(query);
  await wait(page, 600);
  const found = await page.evaluate((text) => [
    window.__wasm.searchAllText(text, false, true).length + window.__wasm.searchNoteHeaderText(text, false).length,
    document.querySelectorAll('#side-panel-host .sp-result').length,
    [...document.querySelectorAll('#side-panel-host .sp-result mark')].slice(0, 200).filter((one) => one.textContent !== text).length,
    document.querySelector('#side-panel-host .sp-group').textContent,
    document.querySelector('#side-panel-host [role="status"]').textContent,
  ], query);
  assert(found[0] > 200 && found[1] === 200 && found[2] === 0 && /^\d+쪽$/.test(found[3]) && found[4].startsWith(String(found[0])), `the results by page: ${found}`);
  await page.click('#side-panel-host .sp-results li:nth-child(1) .sp-result');
  await wait(page);
  const chosen = await page.evaluate(() => { const ih = window.__inputHandler; const range = ih.getSelection?.(); return [!!range, document.querySelector('#side-panel-host [role="status"]').textContent]; });
  assert(chosen[0] && chosen[1].startsWith('1 / '), `a click selects the result: ${chosen}`);
  await screenshot(page, 'panel-find');
  await type(page, '바꿀 내용', '자원');
  await wait(page, 400);
  const count = () => page.evaluate((text) => window.__wasm.searchAllText(text, false, true).length, query);
  const before = found[0];
  assert(await count() < before, 'Enter in the second field replaces the result');
  await undo(page);
  const start = await count();
  await press(page, '모두 바꾸기');
  await wait(page, 600);
  const left = await count();
  assert(left < start / 10, `all are replaced: ${start} to ${left}`);
  const status = () => page.$eval('#side-panel-host [role="status"]', (one) => one.textContent);
  const replaced = await status();
  await undo(page);
  const changes = await page.waitForFunction((old) => document.querySelector('#side-panel-host [role="status"]').textContent !== old, { timeout: 5000 }, replaced).catch(() => null);
  assert(changes, `undo takes the number of replacements away: ${replaced}, ${await status()}`);
  assert(await count() === start, 'undo takes back all in one step');
  await check(page, '온전한 낱말');
  await wait(page, 300);
  const whole = await page.$eval('#side-panel-host [role="status"]', (one) => parseInt(one.textContent, 10));
  assert(whole > 0 && whole < before, `whole words only: ${whole} of ${before}`);

  setTestCase('Review');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate(() => window.__inputHandler.focus());
  await page.keyboard.type('A text with a comment');
  await page.evaluate(() => {
    window.__wasm.insertMemo({ section: 0, para: 0, cellPath: [] }, 2, 6, 'Reviewer', 'Please make this shorter.');
    window.__eventBus.emit('document-changed');
  });
  await open(page, 'review');
  const comment = await page.$$eval('#side-panel-host .sp-comment', (rows) => rows.map((row) => row.textContent));
  assert(comment.length === 1 && comment[0].includes('Please make this shorter.') && comment[0].includes('Reviewer'), `the comment: ${comment}`);
  await page.click('#side-panel-host .sp-comment-text');
  await wait(page);
  assert(await page.evaluate(() => window.__inputHandler.hasSelection()), 'a click selects the text of the comment');
  await screenshot(page, 'panel-review');
});
