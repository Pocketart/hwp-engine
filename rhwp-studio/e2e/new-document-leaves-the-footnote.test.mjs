/** A new document starts in the body, also if the user edited a footnote or a header of the last document. */
import assert from 'node:assert/strict';
import { createNewDocument, runTest, typeText } from './helpers.mjs';

await runTest('A new document starts in the body', async ({ page }) => {
  for (const mode of ['footnote', 'header', 'footer']) {
    await createNewDocument(page);
    await page.evaluate((name) => {
      const { cursor } = window.__inputHandler;
      if (name === 'footnote') {
        cursor.enterFootnoteMode(0, 0, window.__wasm.insertFootnote(0, 0, 0).controlIdx, 0, 0);
      } else {
        window.__wasm.createHeaderFooter(0, name === 'header', 0);
        cursor.enterHeaderFooterMode(name === 'header', 0, 0, 0);
      }
    }, mode);
    await createNewDocument(page);
    await typeText(page, 'abc');
    assert.equal(await page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, 10)), 'abc', mode);
  }
  console.log('PASS: a new document starts in the body');
});
