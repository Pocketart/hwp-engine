/**
 * The keys of Hancom's program: for the text, for the selected cells, for objects, keys of two strokes, and the list of keys.
 */
import { runTest, createNewDocument, loadApp, assert, setTestCase, screenshot } from './helpers.mjs';
import { clickCell, settle } from './picture-helpers.mjs';

const MODIFIERS = { '⌃': 'Control', '⌥': 'Alt', '⇧': 'Shift', '⌘': 'Meta' };
/** Presses keys such as `⌃⇧C`, or `⌃N,T` for two strokes. */
const press = async (page, keys) => {
  for (const stroke of keys.split(',')) {
    const held = [...stroke].filter((sign) => MODIFIERS[sign]).map((sign) => MODIFIERS[sign]);
    const key = stroke.replace(/[⌃⌥⇧⌘]/g, '');
    for (const one of held) await page.keyboard.down(one);
    await page.keyboard.press(key.length > 1 ? key : /\d/.test(key) ? `Digit${key}` : `Key${key}`);
    for (const one of held.reverse()) await page.keyboard.up(one);
  }
  await settle(page);
};
const text = (page, para) => page.evaluate((at) => window.__wasm.getTextRange(0, at, 0, 200), para);
const title = (page) => page.evaluate(() => document.querySelector('.modal-overlay .dialog-title')?.firstChild.textContent ?? '');
const close = async (page) => { await page.keyboard.press('Escape'); await settle(page); };
const fresh = async (page) => { await page.evaluate(() => window.__documentState?.markClean('test')); await createNewDocument(page); await settle(page); };

runTest('Keys of Hancom’s program', async ({ page }) => {
  await page.evaluateOnNewDocument(() => { globalThis.__rhwpTestPlatformKind = 'mac'; });
  await loadApp(page);
  await createNewDocument(page);

  setTestCase('Text');
  await page.keyboard.type('one two three');
  await press(page, '⌃⇧C');
  const align = () => page.evaluate(() => window.__wasm.getParaPropertiesAt(0, 0).alignment);
  assert(await align() === 'center', `Control+Shift+C centres: ${await align()}`);
  await press(page, '⌃⇧L');
  assert(await align() === 'left', 'Control+Shift+L aligns left');
  await press(page, 'Home');
  await press(page, '⌃T');
  assert(await text(page, 0) === 'two three', `Control+T deletes a word: ${await text(page, 0)}`);
  await press(page, 'ArrowRight');
  await press(page, '⌥Y');
  assert(await text(page, 0) === 't', `Option+Y deletes to the end of the line: ${await text(page, 0)}`);
  await press(page, 'Enter');
  await page.keyboard.type('second');
  await press(page, '⌃Y');
  assert(await text(page, 1) === '', 'Control+Y deletes the text of the line');
  await press(page, '⌘Z');
  assert(await text(page, 1) === 'second', 'Command+Z takes it back');
  await press(page, '⌃2');
  const style = await page.evaluate(() => [window.__wasm.getStyleAt(0, 1).name, window.__wasm.getStyleList()[1].name]);
  assert(style[0] === style[1], `Control+2 sets the second style: ${style}`);

  setTestCase('Dialogs');
  for (const [keys, name] of [['⌘L', '글자 모양'], ['⇧⌘H', '찾아 바꾸기'], ['⌃K,B', '책갈피'], ['⌃N,H', '머리말/꼬리말'], ['⌃Q,I', '문서 정보']]) {
    await press(page, keys);
    const shown = await page.evaluate(() => [...document.querySelectorAll('.dialog-title, .find-dialog')].map((one) => one.textContent).join());
    assert(shown.includes(name), `${keys} opens ${name}: ${shown}`);
    await close(page);
  }
  await press(page, '⌃N,N');
  assert(await page.evaluate(() => window.__inputHandler.isInFootnote?.() ?? window.__inputHandler.cursor.isInFootnote()), 'Control+N, N makes a footnote');

  setTestCase('Cells');
  await fresh(page);
  const table = await page.evaluate(() => { const made = window.__wasm.createTable(0, 0, 0, 3, 3); window.__eventBus.emit('document-changed'); return made; });
  await settle(page);
  const rows = () => page.evaluate((one) => window.__wasm.getTableDimensions(0, one.paraIdx, one.controlIdx).rowCount, table);
  for (const [cell, value] of [[0, '4'], [3, '5']]) { await clickCell(page, table, cell); await page.keyboard.type(value); }
  await clickCell(page, table, 6);
  await press(page, '⌃⇧V');
  const sum = await page.evaluate((one) => window.__wasm.getTextInCell(0, one.paraIdx, one.controlIdx, 6, 0, 0, 20), table);
  assert(sum === '9', `Control+Shift+V sums the column: ${sum}`);
  await press(page, '⌃Enter');
  assert(await rows() === 4, 'Control+Return adds a row');
  await clickCell(page, table, 1);
  await press(page, 'F5');
  await press(page, 'F7');
  const range = () => page.evaluate(() => { const one = window.__inputHandler.getSelectedCellRange(); return [one.startRow, one.startCol, one.endRow, one.endCol].join(); });
  assert(await range() === '0,1,3,1', `F7 selects the column: ${await range()}`);
  await press(page, 'F8');
  assert(await range() === '0,0,3,2', `F8 selects the rows of the selection: ${await range()}`);
  await press(page, 'C');
  assert(await page.$eval('.tcp-border-bg-dialog .dialog-tab.active', (one) => one.dataset.tab) === 'background', 'C opens the background of the cells');
  await close(page);
  if (!await page.evaluate(() => window.__inputHandler.isInCellSelectionMode())) { await clickCell(page, table, 0); await press(page, 'F5'); }
  await press(page, '⌃Backspace');
  assert(await rows() < 4, 'Control+Delete removes the selected rows');

  setTestCase('Objects');
  await fresh(page);
  await page.evaluate(() => {
    for (let index = 0; index < 2; index++) window.__wasm.createTable(0, window.__wasm.getParagraphCount(0) - 1, 0, 1, 1);
    window.__eventBus.emit('document-changed');
  });
  await settle(page);
  const cycle = await page.evaluate(() => window.__wasm.getObjectCycle());
  assert(cycle.length === 2, `two objects: ${JSON.stringify(cycle)}`);
  await clickCell(page, { paraIdx: cycle[0].para, controlIdx: cycle[0].controlIndex }, 0);
  await press(page, 'Escape');
  const selected = () => page.evaluate(() => window.__inputHandler.cursor.getSelectedTableRef()?.ppi);
  assert(await selected() === cycle[0].para, 'the first table is selected');
  await press(page, 'Tab');
  assert(await selected() === cycle[1].para, `Tab selects the next one: ${await selected()}`);
  await press(page, 'Tab');
  assert(await selected() === cycle[0].para, 'after the last one comes the first one');

  setTestCase('List of keys');
  await fresh(page);
  await press(page, 'F1');
  assert(await title(page) === '단축키', `F1 opens the list: ${await title(page)}`);
  await screenshot(page, 'shortcuts');
  const list = await page.$$eval('.shortcuts-list dl > div', (all) => all.map((one) => `${one.querySelector('dt').textContent}=${[...one.querySelectorAll('kbd')].map((key) => key.textContent).join(',')}`));
  for (const row of ['가운데 정렬=⌃⇧C', '글자 모양=⌘L', '각주=⌃N,N', '한 줄 지우기=⌃Y', '셀 합치기=M']) assert(list.includes(row), `the list has ${row}`);
  await page.type('.shortcuts-search', '가운데');
  const found = await page.$$eval('.shortcuts-list dl > div', (all) => all.filter((one) => one.offsetParent).map((one) => one.querySelector('dt').textContent));
  assert(found.length > 0 && found.every((label) => label.includes('가운데')), `the search leaves ${found}`);
  await close(page);

  for (const platform of ['mac', 'other']) {
    setTestCase(`Each key of a menu works (${platform})`);
    await page.evaluateOnNewDocument((kind) => { globalThis.__rhwpTestPlatformKind = kind; }, platform);
    await loadApp(page);
    await createNewDocument(page);
    const wrong = await page.evaluate(async (kind) => {
      const { matchShortcut, defaultShortcuts } = await import('/src/command/shortcut-map.ts');
      const { chordStart, chordCommand, CELL_KEYS } = await import('/src/command/hancom-keys.ts');
      const event = (stroke) => {
        const mods = { ctrlKey: /⌃|Ctrl\+/.test(stroke), altKey: /⌥|Alt\+/.test(stroke), shiftKey: /⇧|Shift\+/.test(stroke), metaKey: /⌘/.test(stroke) };
        let key = stroke.replace(/[⌃⌥⇧⌘]|(Ctrl|Alt|Shift)\+(?=.)/g, '');
        const code = /^[A-Z]$/.test(key) ? `Key${key}` : key === 'Num -' ? 'NumpadSubtract' : key === 'Num +' ? 'NumpadAdd' : key;
        key = key.replace('Num ', '').replace('⌫', 'Backspace').replace('+fn+', '');
        return { key, code, ...mods };
      };
      const registry = window.__inputHandler.dispatcher.registry;
      // The events of the clipboard run the first three. The key of the fourth depends on the selected cells.
      const elsewhere = ['edit:cut', 'edit:copy', 'edit:paste', 'table:block-sum'];
      return [...document.querySelectorAll('#menu-bar .md-item[data-cmd]')].flatMap((item) => {
        // Two entries open the page setup.
        const id = item.dataset.cmd.replace('page:setup', 'file:page-setup');
        if (elsewhere.includes(id)) return [];
        // The label in the menu, because this is what a person reads.
        const label = item.querySelector('.md-shortcut')?.textContent;
        if (!label || !registry.get(id) || CELL_KEYS[label.toLowerCase()] === id) return [];
        const [first, second] = label.split(',');
        const works = second
          ? chordCommand(chordStart(event(first), kind), event(second)) === id
          : matchShortcut(event(first), defaultShortcuts, kind, (one) => one === id) === id || (id === 'help:search' && first.endsWith('/'));
        return works ? [] : [`${id} ${label}`];
      });
    }, platform);
    assert(wrong.length === 0, `keys that do nothing: ${wrong.join('; ')}`);
  }
});
