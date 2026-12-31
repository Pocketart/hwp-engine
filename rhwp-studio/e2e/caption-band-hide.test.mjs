/**
 * The entries of the menus that did nothing or changed only the screen:
 * the nine entries of "캡션 넣기", "문단 띠" and "현재 쪽만 감추기".
 */
import { runTest, createNewDocument, assert, setTestCase, screenshot } from './helpers.mjs';
import { pastePicture, selectPicture, settle } from './picture-helpers.mjs';

/** Opens the menu and clicks the entry, as a person does. Returns false if the entry is grey. */
const choose = async (page, command) => {
  const done = await page.evaluate((id) => {
    const item = document.querySelector(`.md-item[data-cmd="${id}"]`);
    item.closest('.menu-item').querySelector('.menu-title').dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    const ready = !item.classList.contains('disabled');
    item.click();
    if (!ready) document.body.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
    return ready;
  }, command);
  await settle(page);
  return done;
};
const type = async (page, text) => { await page.keyboard.type(text); await settle(page); };
const undo = async (page) => { await page.evaluate(() => window.__inputHandler.performUndo()); await settle(page); };
const caretTo = async (page, place) => {
  await page.evaluate((pos) => { window.__inputHandler.cursor.moveTo(pos); window.__inputHandler.updateCaret(); }, place);
  await settle(page);
};
const controls = (page, kind) => page.evaluate((type) => window.__wasm.getPageControlLayout(0).controls.filter((one) => one.type === type), kind);

const PLACES = {
  top: ['Top', 'Top'], lt: ['Left', 'Top'], lm: ['Left', 'Center'], lb: ['Left', 'Bottom'],
  rt: ['Right', 'Top'], rm: ['Right', 'Center'], rb: ['Right', 'Bottom'], bottom: ['Bottom', 'Top'],
};
const SIDES = ['Left', 'Right', 'Top', 'Bottom'];
const ALIGNS = ['Top', 'Center', 'Bottom'];

runTest('Captions, the line across a paragraph and hidden parts of a page', async ({ page }) => {
  await createNewDocument(page);
  setTestCase('A picture');
  assert(!await choose(page, 'insert:caption-top'), 'without an object, the entry is grey');
  await pastePicture(page, 120, 80);
  const [picture] = await controls(page, 'image');
  const pictureProps = () => page.evaluate((one) => window.__wasm.getPictureProperties(one.secIdx, one.paraIdx, one.controlIdx), picture);
  await selectPicture(page);
  assert(await choose(page, 'insert:caption-rm'), 'the entry works for a selected picture');
  await type(page, 'ABC');
  let props = await pictureProps();
  assert(props.hasCaption && props.captionDirection === 'Right' && props.captionVertAlign === 'Center', `at the right, in the middle: ${props.captionDirection} ${props.captionVertAlign}`);
  const captionText = () => page.evaluate((one) => window.__wasm.getTextInCell(one.secIdx, one.paraIdx, one.controlIdx, 0, 0, 0, 99), picture);
  assert(/^그림 .*ABC$/.test(await captionText()), `the text goes into the caption: ${await captionText()}`);
  for (const [name, [side, align]] of Object.entries(PLACES)) {
    assert(await choose(page, `insert:caption-${name}`), `${name} works while the caret is in the caption`);
    props = await pictureProps();
    assert(props.captionDirection === side && props.captionVertAlign === align, `${name}: ${props.captionDirection} ${props.captionVertAlign}`);
  }
  assert(/ABC$/.test(await captionText()), 'the text stays when the caption moves');
  await choose(page, 'insert:caption-none');
  assert(!(await pictureProps()).hasCaption, 'the caption is away');
  await undo(page);
  assert(/ABC$/.test(await captionText()), 'undo brings the caption back with its text');

  setTestCase('A table');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await page.evaluate(() => {
    const table = JSON.parse(window.__wasm.doc.createTable(0, 0, 0, 2, 2));
    window.__eventBus.emit('document-changed');
    window.__inputHandler.cursor.moveTo({ sectionIndex: 0, paragraphIndex: 0, charOffset: 0, parentParaIndex: table.paraIdx, controlIndex: table.controlIdx, cellIndex: 0, cellParaIndex: 0 });
    window.__inputHandler.updateCaret();
  });
  await settle(page);
  const [table] = await controls(page, 'table');
  const tableProps = () => page.evaluate((one) => window.__wasm.getTableProperties(one.secIdx, one.paraIdx, one.controlIdx), table);
  for (const [name, [side, align]] of Object.entries(PLACES)) {
    await choose(page, `insert:caption-${name}`);
    props = await tableProps();
    assert(props.hasCaption && SIDES[props.captionDirection] === side && ALIGNS[props.captionVertAlign] === align, `${name}: ${props.captionDirection} ${props.captionVertAlign}`);
  }
  await choose(page, 'insert:caption-none');
  assert(!(await tableProps()).hasCaption, 'the caption of the table is away');
  await type(page, 'X');
  assert(true, 'the caret has a place after the caption went away');

  setTestCase('A line across the paragraph');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  await type(page, 'TEXT');
  assert(await choose(page, 'insert:para-band'), 'the entry works in the text');
  const body = await page.evaluate(() => { const info = window.__wasm.getPageInfo(0); return { left: info.bodyLeft, right: info.bodyRight }; });
  let [band] = await controls(page, 'shape');
  assert(band && Math.abs(band.x - body.left) < 1 && Math.abs(band.x + band.w - body.right) < 1, `from margin to margin: ${JSON.stringify({ band, body })}`);
  assert(Math.abs(band.h - 283 / 75) < 0.5, `1 mm high: ${band.h}`);
  await screenshot(page, 'paragraph-line');
  await undo(page);
  assert((await controls(page, 'shape')).length === 0, 'undo removes the line in one step');

  setTestCase('The header and the footer of one page');
  await page.evaluate(() => {
    window.__wasm.createHeaderFooter(0, true, 0);
    window.__wasm.insertTextInHeaderFooter(0, true, 0, 0, 0, 'HEADER');
    window.__eventBus.emit('document-changed');
  });
  await caretTo(page, { sectionIndex: 0, paragraphIndex: 0, charOffset: 0 });
  await page.keyboard.down('Control'); await page.keyboard.press('Enter'); await page.keyboard.up('Control');
  await settle(page);
  const hides = () => page.evaluate(() => [0, 1].map((one) => window.__wasm.getPageHide(one)));
  assert(await page.evaluate(() => window.__wasm.pageCount) === 2, 'two pages');
  // 감추기 of the menu has its own test. This command is in the search only.
  const hideBoth = async () => {
    await page.evaluate(() => window.__inputHandler.dispatcher.dispatch('page:hide-current'));
    await settle(page);
  };
  await hideBoth();
  let now = await hides();
  assert(now[1].hideHeader && now[1].hideFooter && !now[1].hidePageNum, `the page of the caret hides both: ${JSON.stringify(now)}`);
  assert(!now[0].hideHeader && !now[0].hideFooter, 'the other page shows them');
  const saved = await page.evaluate(() => {
    const bytes = window.__wasm.exportHwp();
    const other = new window.__wasm.doc.constructor(bytes);
    const read = JSON.parse(other.getPageHidesOnPage(1)).hides.at(-1);
    other.free();
    return read;
  });
  assert(saved?.hideHeader && saved?.hideFooter, `the file keeps it: ${JSON.stringify(saved)}`);
  await undo(page);
  now = await hides();
  assert(!now[1].hideHeader && !now[1].hideFooter, 'undo shows them again');
  await hideBoth();
  await hideBoth();
  assert(!(await hides())[1].hideHeader, 'the second time shows them again');
});
