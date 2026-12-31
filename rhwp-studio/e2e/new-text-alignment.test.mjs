/** The text of a new document and of a new table is left-aligned, and the toolbar shows it. */
import assert from 'node:assert/strict';
import { createNewDocument, runTest, typeText } from './helpers.mjs';
import { clickCell, settle } from './picture-helpers.mjs';

await runTest('New text is left-aligned', async ({ page }) => {
  const pressed = () => page.evaluate(() => ['left', 'center', 'right', 'justify']
    .filter((name) => document.getElementById(`btn-align-${name}`)?.classList.contains('active')));
  const alignment = () => page.evaluate(() => window.__inputHandler.getParaProperties().alignment);

  await createNewDocument(page);
  await typeText(page, 'abc');
  await settle(page);
  assert.equal(await alignment(), 'left', 'a new document');
  assert.deepEqual(await pressed(), ['left']);
  await page.keyboard.press('Enter');
  assert.equal(await alignment(), 'left', 'the next paragraph');

  // A table in a paragraph that the user centered.
  await page.evaluate(() => {
    window.__wasm.applyParaFormat(0, 1, JSON.stringify({ alignment: 'center' }));
    const made = window.__wasm.createTable(0, 1, 0, 2, 2);
    window.__table = { paraIdx: made.paraIdx, controlIdx: made.controlIdx };
    window.__inputHandler.eventBus.emit('document-changed');
  });
  await settle(page);
  await clickCell(page, await page.evaluate(() => window.__table), 3);
  await typeText(page, 'def');
  await settle(page);
  assert.equal(await alignment(), 'left', 'a new table');
  assert.deepEqual(await pressed(), ['left']);
  console.log('PASS: new text is left-aligned');
});
