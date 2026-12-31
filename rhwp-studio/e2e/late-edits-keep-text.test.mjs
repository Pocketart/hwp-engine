/**
 * An edit just before a replacement or before another way to paste. The replacement must not change another text at the
 * old place, and the other way to paste must not take back the edit.
 */
import { assert, createNewDocument, loadApp, runTest, setTestCase } from './helpers.mjs';

const text = (page) => page.evaluate(() => window.__wasm.getTextRange(0, 0, 0, window.__wasm.getParagraphLength(0, 0)));

runTest('Late edits keep their text', async ({ page }) => {
  await page.setViewport({ width: 1440, height: 1000 });
  await loadApp(page);
  await createNewDocument(page);

  setTestCase('Replace after an edit');
  await page.evaluate(() => window.__inputHandler.focus());
  await page.keyboard.type('one word two word');
  await page.click('#side-rail [data-panel="find"]');
  const [query, replacement] = await page.$$('#side-panel-host .sp-find input:not([type="checkbox"])');
  await query.click({ count: 3 });
  await page.keyboard.type('word');
  await page.waitForFunction(() => document.querySelectorAll('#side-panel-host .sp-result').length === 2);
  await replacement.click();
  await page.keyboard.type('NEW');
  await page.click('#side-panel-host .sp-result');
  // The edit and the click come one after the other, before the panel reads the document again.
  const replace = (before) => page.evaluate((insert) => {
    if (insert) {
      window.__inputHandler.executeOperation({ kind: 'snapshot', operationType: 'insertText', operation: (wasm) => {
        wasm.insertText(0, 0, 0, insert);
        return { sectionIndex: 0, paragraphIndex: 0, charOffset: 0 };
      } });
    }
    document.querySelectorAll('#side-panel-host .sp-buttons button')[2].click();
  }, before);
  await replace('zero ');
  assert(['zero one word two word', 'zero one NEW two word'].includes(await text(page)), `no other text changes: ${await text(page)}`);
  if (!(await text(page)).includes('NEW')) await replace('');
  assert(await text(page) === 'zero one NEW two word', `the button replaces the first result: ${await text(page)}`);

  setTestCase('Another way to paste after an edit');
  await page.evaluate(() => window.__documentState?.markClean('test'));
  await createNewDocument(page);
  const pasted = await page.evaluate(() => {
    const data = new DataTransfer();
    data.setData('text/html', '<p><b>pasted</b></p>');
    data.setData('text/plain', 'pasted');
    const input = window.__inputHandler;
    let offered = false;
    window.__eventBus.on('content-pasted', () => { offered = true; });
    input.focus();
    document.activeElement.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
    input.executeOperation({ kind: 'snapshot', operationType: 'insertText', operation: (wasm) => {
      wasm.insertText(0, 0, 0, 'typed ');
      return { sectionIndex: 0, paragraphIndex: 0, charOffset: 6 };
    } });
    input.repaste('plain');
    return offered;
  });
  assert(pasted, 'the paste has a format, so the editor offers the other ways');
  assert(await text(page) === 'typed pasted', `the edit stays, and the text is there one time: ${await text(page)}`);
});
