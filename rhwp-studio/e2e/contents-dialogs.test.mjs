/**
 * 차례 and 상호 참조 in the editor: one click, the dialogs, the button at the table of contents, and a click on a line or a
 * reference. Each change is one step of undo.
 */
import { assert, COMMAND_KEY, createNewDocument, loadApp, openSampleInStandardEditor, runTest, setTestCase } from './helpers.mjs';
import { chooseInMenu, pointOnPage, settle } from './picture-helpers.mjs';

const SAMPLE = 'contents_and_references/hancom-mac.hwpx';
const run = async (page, command, params) => { await page.evaluate((id, more) => { window.__inputHandler.dispatcher.dispatch(id, more); }, command, params); await settle(page); };
const texts = (page) => page.evaluate(() => Array.from({ length: window.__wasm.getParagraphCount(0) },
  (_, para) => window.__wasm.getTextRange(0, para, 0, window.__wasm.getParagraphLength(0, para))));
const references = (page) => page.evaluate(() => window.__wasm.getCrossReferences().map(({ text, kind, content, link }) => [text, kind, content, link].join()));
const caret = (page) => page.evaluate(() => { const { paragraphIndex, charOffset } = window.__inputHandler.getCursorPosition(); return [paragraphIndex, charOffset]; });
const move = async (page, paragraphIndex, charOffset = 0) => {
  await page.evaluate((para, at) => { window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: para, charOffset: at }); }, paragraphIndex, charOffset);
  await settle(page);
};
const undo = async (page) => { await page.keyboard.down(COMMAND_KEY); await page.keyboard.press('z'); await page.keyboard.up(COMMAND_KEY); await settle(page); };
const said = (page, message) => page.waitForFunction((one) => document.body.innerText.includes(one), { timeout: 5000 }, message).then(() => true, () => false);
/** The middle of some letters of a paragraph in the window */
const lettersAt = async (page, para, from, to) => {
  const rect = await page.evaluate((at, start, end) => window.__wasm.getSelectionRects(0, at, start, at, end)[0], para, from, to);
  return pointOnPage(page, rect.x + rect.width / 2, rect.y + rect.height / 2, rect.pageIndex);
};
/** Without the question about changes that are not saved */
const openFile = async (page, sample) => { await page.evaluate(() => window.__documentState?.markClean('test')); await openSampleInStandardEditor(page, sample); };
const PAGE_BREAKS = 2;
/** `#` is a heading. The last heading is some pages below the first paragraph. */
const fresh = async (page, lines) => {
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate((all) => {
    const wasm = window.__wasm;
    const style = (name) => wasm.getStyleList().find((one) => one.name === name).id;
    all.forEach((line, para) => {
      if (para) wasm.splitParagraph(0, para - 1, wasm.getParagraphLength(0, para - 1));
      wasm.insertText(0, para, 0, line.replace('#', ''));
      wasm.applyStyle(0, para, style(line.startsWith('#') ? '개요 1' : '바탕글'));
    });
    window.__eventBus.emit('document-changed');
    window.__inputHandler.focus();
  }, lines);
  await move(page, 0);
};
const LINES = ['보기: ', '#하나', '둘째 줄', '#둘'];

runTest('Table of contents and cross references in the editor', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 1000 });
  await loadApp(page);

  setTestCase('One click makes the table of contents, and one undo takes it away');
  await fresh(page, LINES);
  const before = await texts(page);
  await run(page, 'insert:contents');
  const made = ['<제목 차례>', '1. 하나\t1', '2. 둘\t1', ''];
  assert(JSON.stringify(await texts(page)) === JSON.stringify([...made, ...before]), `the lines are above the text: ${await texts(page)}`);
  assert((await caret(page)).join() === '4,0', `the caret is below the table of contents: ${await caret(page)}`);
  await undo(page);
  assert(JSON.stringify(await texts(page)) === JSON.stringify(before), `one undo takes all away: ${await texts(page)}`);

  setTestCase('The button at the table of contents');
  await run(page, 'insert:contents');
  const hidden = () => page.$eval('.contents-button', (button) => button.hidden).catch(() => true);
  assert(await hidden(), 'no button while the caret is in the text');
  await move(page, 1);
  await page.waitForFunction(() => document.querySelector('.contents-button')?.hidden === false);
  const beside = await page.evaluate(() => {
    const [button, line] = [document.querySelector('.contents-button'), document.querySelector('.caret')].map((one) => one.getBoundingClientRect());
    return button.right <= line.left && button.height > 0;
  });
  assert(beside, 'the button is left of the lines');
  await page.evaluate(() => {
    const wasm = window.__wasm;
    wasm.deleteText(0, 5, 0, 2);
    wasm.insertText(0, 5, 0, '새 이름');
    wasm.splitParagraph(0, 7, 1);
    wasm.insertText(0, 8, 0, '셋');
    window.__eventBus.emit('document-changed');
  });
  await page.click('.contents-button');
  assert(await said(page, '차례를 새로 고쳤습니다. 새 줄 1개, 바뀐 줄 1개, 없어진 줄 0개'), 'the message counts the lines');
  assert((await texts(page)).slice(0, 4).join('|') === '<제목 차례>|1. 새 이름\t1|2. 둘\t1|3. 셋\t1', `the lines are new: ${await texts(page)}`);
  await page.click('.contents-button');
  assert(await said(page, '차례가 최신 상태입니다.'), 'a second update changes nothing');
  await undo(page);
  assert((await texts(page))[1] === '1. 하나\t1', `one undo takes the update back, and the update without a change made no step: ${await texts(page)}`);

  setTestCase('The menu of the right button');
  let point = await lettersAt(page, 1, 0, 3);
  await page.mouse.click(point.x, point.y, { button: 'right' });
  await settle(page);
  await chooseInMenu(page, '차례 새로 고침');
  assert((await texts(page))[1] === '1. 새 이름\t1', `the menu updates it: ${await texts(page)}`);
  point = await lettersAt(page, 7, 0, 1);
  await page.mouse.click(point.x, point.y, { button: 'right' });
  await settle(page);
  assert(!(await page.$eval('.context-menu', (menu) => menu.innerText)).includes('차례 새로 고침'), 'the text below has no such entry');
  await page.keyboard.press('Escape');

  setTestCase('A click on a line goes to the heading');
  await fresh(page, LINES);
  await page.evaluate((count) => {
    for (let index = 0; index < count; index++) window.__wasm.insertPageBreak(0, 2 + index, window.__wasm.getParagraphLength(0, 2 + index));
    window.__eventBus.emit('document-changed');
  }, PAGE_BREAKS);
  await run(page, 'insert:contents');
  const last = (await texts(page)).lastIndexOf('둘');
  assert((await texts(page))[2] === '2. 둘\t3', `the line has the page of the heading: ${await texts(page)}`);
  await page.evaluate(() => { document.querySelector('#scroll-container').scrollTop = 0; });
  await settle(page);
  point = await lettersAt(page, 2, 0, 4);
  await page.mouse.move(point.x, point.y);
  await page.waitForFunction(() => document.querySelector('#scroll-container').title === '3쪽으로 이동');
  await page.mouse.click(point.x, point.y);
  await page.waitForFunction((para) => window.__inputHandler.getCursorPosition().paragraphIndex === para, { timeout: 5000 }, last);
  const shown = await page.evaluate(() => {
    const [line, box] = ['.caret', '#scroll-container'].map((one) => document.querySelector(one).getBoundingClientRect());
    return line.top - box.top;
  });
  assert(shown > 0 && shown < 120, `the heading is at the top of the window: ${shown}`);
  await page.evaluate((para) => { window.__wasm.deleteRange(0, para - 1, 0, para, 1); window.__eventBus.emit('document-changed'); document.querySelector('#scroll-container').scrollTop = 0; }, last);
  await settle(page);
  point = await lettersAt(page, 2, 0, 4);
  await page.mouse.click(point.x, point.y);
  assert(await said(page, '이 링크의 대상이 문서에 없습니다.'), 'a heading that is away gives a message');

  setTestCase('The dialog for the table of contents');
  await openFile(page, SAMPLE);
  await move(page, 0);
  const old = (await page.evaluate(() => window.__wasm.getTablesOfContents())).map(({ fieldId }) => fieldId);
  await run(page, 'tool:contents');
  const checkbox = (label) => page.evaluateHandle((text) => [...document.querySelectorAll('.form-dialog .sp-check')].find((one) => one.textContent === text).querySelector('input'), label);
  const check = async (label) => { await (await checkbox(label)).click(); };
  const off = (label) => checkbox(label).then((input) => input.evaluate((one) => one.disabled));
  await check('제목 차례');
  await page.click('.dialog-btn-primary');
  assert(await said(page, '만들 차례를 하나 이상 선택해 주세요.'), 'a dialog without a list says so and stays');
  await check('제목 차례');
  await check('스타일로 모으기');
  assert(!(await off('하이퍼링크 만들기')), 'no style is chosen yet');
  await check('개요 2');
  assert(await off('하이퍼링크 만들기'), 'a list from styles has no links');
  await check('개요 2');
  await check('스타일로 모으기');
  await check('표 차례');
  await page.select('.form-dialog select', '1');
  await page.click('.dialog-btn-primary');
  await settle(page);
  const made2 = await page.evaluate((known) => window.__wasm.getTablesOfContents().find(({ fieldId }) => !known.includes(fieldId)), old);
  assert(made2 && made2.tables && !made2.pictures && made2.levels === 1 && made2.links && made2.leader === 3, `the table of contents has the options of the dialog: ${JSON.stringify(made2)}`);
  assert((await texts(page)).slice(made2.place.para, made2.endPara + 1).includes('<표 차례>'), 'a list of the tables is there');

  setTestCase('The dialog for a cross reference');
  await fresh(page, LINES);
  await page.evaluate(() => { window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 4 }); });
  await run(page, 'insert:cross-reference');
  const dialog = () => page.evaluate(() => ({
    kind: document.querySelector('.form-dialog select').value,
    contents: [...document.querySelectorAll('.form-dialog select')[1].options].map(({ text }) => text).join('|'),
    rows: [...document.querySelectorAll('.ref-list li')].map((row) => `${row.querySelector('.sp-row-name').textContent}${row.getAttribute('aria-selected') === 'true' ? '*' : ''}`).join('|'),
    focus: document.activeElement === document.querySelector('.form-dialog input[type="text"]'),
  }));
  const first = await dialog();
  assert(first.kind === 'heading' && first.focus && first.rows === '1. 하나*|2. 둘', `a document with only headings starts with them: ${JSON.stringify(first)}`);
  assert(first.contents === '개요가 있는 쪽 번호|개요 번호|개요 내용|위/아래', `the values are those of a heading: ${first.contents}`);
  await page.keyboard.press('ArrowDown');
  assert((await dialog()).rows === '1. 하나|2. 둘*', 'an arrow in the search field moves the choice');
  await page.keyboard.type('하 나');
  assert((await dialog()).rows === '1. 하나*', `the search finds the text without its spaces: ${(await dialog()).rows}`);
  await page.keyboard.type('!');
  assert(await said(page, '찾는 내용이 없습니다.') && await page.$eval('.dialog-btn-primary', (button) => button.disabled), 'nothing is found, and the button is gray');
  await page.keyboard.press('Backspace');
  const contents = (await page.$$('.form-dialog select'))[1];
  await contents.select('text');
  await page.focus('.form-dialog input[type="text"]');
  await page.keyboard.press('Enter');
  await settle(page);
  await page.keyboard.type(' 참고');
  await settle(page);
  assert((await texts(page))[0] === '보기: 하나 참고' && (await references(page)).join('|') === '하나,heading,text,true', `the reference is at the caret, and the text goes on after it: ${await texts(page)} ${await references(page)}`);

  setTestCase('A reference replaces the selected text, in one step');
  await move(page, 2);
  await page.keyboard.down('Shift');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.up('Shift');
  await run(page, 'insert:cross-reference');
  assert((await dialog()).contents.startsWith('개요가') && await (await page.$$('.form-dialog select'))[1].evaluate((one) => one.value) === 'text', 'the dialog remembers the last value');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await settle(page);
  assert((await texts(page))[2] === '둘 줄', `the reference is in the place of the selected text: ${await texts(page)}`);
  await undo(page);
  assert((await texts(page))[2] === '둘째 줄' && (await references(page)).length === 1, `one undo gives the text back: ${await texts(page)}`);

  setTestCase('A click on a reference, an update, and the references without a target');
  const toFirst = await lettersAt(page, 0, 4, 6);
  await page.mouse.click(toFirst.x, toFirst.y);
  await page.waitForFunction(() => window.__inputHandler.getCursorPosition().paragraphIndex === 1);
  await page.evaluate(() => { window.__wasm.insertText(0, 1, 0, '첫째 '); window.__eventBus.emit('document-changed'); });
  await run(page, 'insert:references-update');
  assert(await said(page, '상호 참조 1개 중 1개가 바뀌었습니다.') && (await texts(page))[0] === '보기: 첫째 하나 참고', `the reference has the new text: ${await texts(page)}`);
  // The heading joins the paragraph before it, so it is no target any more.
  await page.evaluate(() => {
    const wasm = window.__wasm;
    wasm.deleteRange(0, 0, wasm.getParagraphLength(0, 0), 1, wasm.getParagraphLength(0, 1));
    window.__eventBus.emit('document-changed');
  });
  await move(page, 2);
  await run(page, 'insert:references-update');
  assert(await said(page, '참조 대상이 없는 상호 참조: 1개'), 'the message counts the references without a target');
  await page.waitForSelector('#side-panel-host .sp-lost button');
  const row = await page.$eval('#side-panel-host .sp-lost button', (button) => [button.textContent, button.querySelector('mark').textContent]);
  assert(row.join('|') === '보기: 첫째 하나 참고|첫째 하나', `the list shows the words around the reference: ${row}`);
  assert((await texts(page))[0] === '보기: 첫째 하나 참고', 'the reference keeps its text');
  await page.click('#side-panel-host .sp-lost button');
  await settle(page);
  assert((await caret(page)).join() === '0,4', `a click in the list goes to the reference: ${await caret(page)}`);
  await page.evaluate(() => { window.__wasm.deleteText(0, 0, 4, 5); window.__eventBus.emit('document-changed'); });
  assert(await said(page, '문서에 상호 참조가 없습니다.'), 'the list follows the document');

  setTestCase('A reference that a person deletes');
  await fresh(page, LINES);
  await page.evaluate(() => { window.__inputHandler.moveCursorTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 4 }); });
  await run(page, 'insert:cross-reference');
  await page.keyboard.press('Enter');
  await settle(page);
  const whole = (await references(page)).join('|');
  assert(whole === '하나,heading,text,true', `the reference is there: ${whole}`);
  for (let step = 0; step < 2; step++) { await page.keyboard.press('Backspace'); await settle(page); }
  assert((await texts(page))[0] === '보기: ' && (await references(page)).length === 0, 'Backspace takes the text and the reference away');
  await undo(page);
  if ((await texts(page))[0] !== '보기: 하나') await undo(page);
  assert((await references(page)).join('|') === whole, `an undo brings the full reference back: ${await references(page)}`);
  await move(page, 0, 6);
  for (let step = 0; step < 2; step++) { await page.keyboard.press('Backspace'); await settle(page); }
  await page.keyboard.type('xyz');
  await run(page, 'insert:references-update');
  assert((await texts(page))[0] === '보기: xyz', `an update keeps the new text: ${await texts(page)}`);

  setTestCase('A report of 120 pages');
  await openFile(page, 'issue8483/report.hwp');
  const report = await page.evaluate(() => {
    const wasm = window.__wasm;
    let calls = 0;
    const read = wasm.getReferenceTargets;
    wasm.getReferenceTargets = function (...args) { calls++; return read.apply(this, args); };
    const from = performance.now();
    window.__inputHandler.dispatcher.dispatch('insert:cross-reference');
    void document.querySelector('.ref-list').getBoundingClientRect();
    const open = performance.now() - from;
    wasm.getReferenceTargets = read;
    const time = (work) => { const start = performance.now(); work(); return performance.now() - start; };
    return {
      calls, open, rows: document.querySelectorAll('.ref-list li').length, targets: wasm.getReferenceTargets().length,
      contents: time(() => wasm.getTablesOfContents()), references: time(() => wasm.getCrossReferences()),
    };
  });
  console.log(`  ${report.targets} targets: the dialog opens in ${report.open.toFixed(0)} ms. All tables of contents: ${report.contents.toFixed(1)} ms, all references: ${report.references.toFixed(1)} ms`);
  assert(report.targets > 100 && report.calls === 1 && report.rows > 0 && report.rows <= 200, `the dialog reads the targets one time, and makes only the first rows: ${JSON.stringify(report)}`);
});
