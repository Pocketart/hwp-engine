/** Pasted text goes into the footnote that the user edits, not into the body. It is one step of the history. */
import assert from 'node:assert/strict';
import { createNewDocument, runTest, typeText } from './helpers.mjs';
import { settle } from './picture-helpers.mjs';

await runTest('Pasted text goes into the footnote', async ({ page }) => {
  await createNewDocument(page);
  await typeText(page, 'body');
  const note = await page.evaluate(() => {
    const { controlIdx } = window.__wasm.insertFootnote(0, 0, 4);
    const ih = window.__inputHandler;
    const prefix = window.__wasm.getFootnoteInfo(0, 0, controlIdx).texts[0];
    ih.cursor.enterFootnoteMode(0, 0, controlIdx, 0, 0);
    ih.cursor.setFnCursorPosition(0, prefix.length);
    ih.eventBus.emit('document-changed');
    return { controlIdx, prefix };
  });
  const texts = () => page.evaluate((index) => window.__wasm.getFootnoteInfo(0, 0, index).texts, note.controlIdx);
  const cursor = () => page.evaluate(() => {
    const { cursor: state } = window.__inputHandler;
    return [state.isInFootnote(), state.fnInnerParaIdx, state.fnCharOffset];
  });
  const body = () => page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, 20));

  for (const content of [
    { 'text/plain': 'one\r\ntwo' },
    { 'text/plain': 'one\ntwo', 'text/html': '<p><b>one</b></p><p>two</p>' },
  ]) {
    await page.evaluate((data) => {
      const clipboardData = new DataTransfer();
      for (const [type, value] of Object.entries(data)) clipboardData.setData(type, value);
      window.__inputHandler.textarea.dispatchEvent(
        new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
    }, content);
    await settle(page);
    assert.deepEqual(await texts(), [`${note.prefix}one`, 'two']);
    assert.equal(await body(), 'body');
    assert.deepEqual(await cursor(), [true, 1, 3], 'the cursor is after the text');
    await page.evaluate(() => window.__inputHandler.performUndo());
    await settle(page);
    assert.deepEqual(await texts(), [note.prefix], 'undo');
    await page.evaluate(() => window.__inputHandler.performRedo());
    await settle(page);
    assert.deepEqual([await texts(), await cursor()], [[`${note.prefix}one`, 'two'], [true, 1, 3]], 'redo');
    await page.evaluate(() => window.__inputHandler.performUndo());
    await settle(page);
  }
  console.log('PASS: pasted text goes into the footnote');
});
