/**
 * The five options of `찾기` in the small window and in the panel. Both have the same options and the same number of results,
 * and a replacement changes only these places. The way from one result to the next goes through each cell of a table.
 */
import { runTest, loadApp, createNewDocument, assert, setTestCase } from './helpers.mjs';

const TEXT = 'Plan plans (plan) 한글 한글. 한 보통 명사 보통명사 보고서';
/** The option, the text to find, and the number of its places without the option and with it. */
const CASES = [
  ['caseSensitive', '대소문자 구별', 'plan', 3, 2],
  ['wholeWord', '온전한 낱말', '한글', 2, 1],
  ['severalWords', '여러 단어 찾기', '한글;보고서', 0, 3],
  ['ignoreSpaces', '띄어쓰기 무시', '보통 명사', 1, 2],
  ['wildcards', '아무개 문자', '한*', 0, 3],
];

const text = (page) => page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, window.__wasm.getParagraphLength(0, 0)));
const shows = (page, selector, wanted) => page.waitForFunction((where, what) => document.querySelector(where)?.textContent === what, { timeout: 5000 }, selector, wanted)
  .then(() => true, () => false);
const fill = async (page, selector, value) => { await page.click(selector, { count: 3 }); await page.keyboard.type(value); };
const press = (page, name) => page.evaluate((wanted) => [...document.querySelectorAll('.find-dialog button')].find((one) => one.textContent === wanted).click(), name);
const dispatch = (page, command) => page.evaluate((id) => window.__inputHandler.dispatcher.dispatch(id), command);

const QUERY = '.find-dialog-row:nth-child(1) input';
const REPLACEMENT = '.find-dialog-row:nth-child(2) input';
const COUNT = '.find-dialog-match-count';
const STATUS = '#side-panel-host .sp-find [role="status"]';

runTest('The options of 찾기', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 1000 });
  await loadApp(page);
  await createNewDocument(page);
  await page.evaluate(() => window.__inputHandler.focus());
  await page.keyboard.type(TEXT);

  setTestCase('The window');
  await dispatch(page, 'edit:find-replace');
  for (const [option, label, query, without, found] of CASES) {
    const box = `.find-dialog [data-option="${option}"]`;
    assert(await page.$eval(box, (one) => one.parentElement.textContent) === label, `the check box ${label}`);
    await fill(page, QUERY, query);
    await page.keyboard.press('Enter');
    assert(await shows(page, COUNT, `검색 결과 ${without}개`), `without ${label}: ${await page.$eval(COUNT, (one) => one.textContent)}`);
    await page.click(box);
    await fill(page, QUERY, query);
    await page.keyboard.press('Enter');
    assert(await shows(page, COUNT, `검색 결과 ${found}개`), `with ${label}: ${await page.$eval(COUNT, (one) => one.textContent)}`);
    if (option !== 'wildcards') await page.click(box);
  }

  setTestCase('The panel has the same options');
  await press(page, '모두 찾기');
  await page.waitForSelector(STATUS);
  assert(await shows(page, STATUS, '3개 찾음'), `the option of the window counts in the panel: ${await page.$eval(STATUS, (one) => one.textContent)}`);
  const check = (label) => page.evaluate((name) => {
    const box = [...document.querySelectorAll('#side-panel-host .sp-check')].find((one) => one.textContent.trim() === name).querySelector('input');
    box.click();
    return box.checked;
  }, label);
  assert(!await check('아무개 문자'), 'the panel shows the option of the window');
  for (const [, label, query, without, found] of CASES) {
    await fill(page, '#side-panel-host .sp-find input', query);
    assert(await shows(page, STATUS, without ? `${without}개 찾음` : '찾는 내용이 없습니다.'), `without ${label}: ${await page.$eval(STATUS, (one) => one.textContent)}`);
    assert(await check(label), `the check box ${label}`);
    assert(await shows(page, STATUS, `${found}개 찾음`), `with ${label}: ${await page.$eval(STATUS, (one) => one.textContent)}`);
    if (label !== '아무개 문자') await check(label);
  }

  setTestCase('Replace all with an option');
  await dispatch(page, 'edit:find-replace');
  assert(await page.$eval('.find-dialog [data-option="wildcards"]', (one) => one.checked), 'the window shows the option of the panel');
  await fill(page, QUERY, '한*');
  await fill(page, REPLACEMENT, 'X');
  await press(page, '모두 바꾸기');
  const changed = 'Plan plans (plan) X X X 보통 명사 보통명사 보고서';
  assert(await text(page) === changed, `all three places are new: ${await text(page)}`);
  await page.evaluate(() => window.__inputHandler.performUndo());
  assert(await text(page) === TEXT, `undo takes back all: ${await text(page)}`);

  setTestCase('Each cell of a table');
  const table = await page.evaluate(() => {
    const made = window.__wasm.createTable(0, 0, 0, 1, 3);
    ['한글', '이 한옥', '한국한복'].forEach((one, cell) => window.__wasm.insertTextInCell(0, made.paraIdx, made.controlIdx, cell, 0, 0, one));
    window.__eventBus.emit('document-changed');
    window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0 });
    return made;
  });
  const cells = () => page.evaluate((one) => [0, 1, 2].map((cell) => window.__wasm.getTextInCell(0, one.paraIdx, one.controlIdx, cell, 0, 0, 99)), table);
  await fill(page, QUERY, '한?');
  // The first click finds the first place. Each next one replaces a place and goes on. Two places are in the text above.
  for (let step = 0; step < 7; step++) await press(page, '바꾸기');
  assert((await cells()).join() === 'X,이 X,XX', `the button goes through all cells: ${await cells()}`);
});
