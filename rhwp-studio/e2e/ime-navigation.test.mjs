/** One key during a composition does its work one time, in the order of fcitx on Linux and in the order of Chrome on a Mac. */
import assert from 'node:assert/strict';
import { runTest, createNewDocument, clickEditArea, typeText, getCursorPosition, getParaText, assert as reportAssert } from './helpers.mjs';

await runTest('IME navigation executes once per physical key', async ({ page }) => {
  async function setup() {
    await createNewDocument(page);
    await clickEditArea(page);
    await typeText(page, 'ABCDEF');
  }

  async function composeAndNavigate({ forwarded = true, releaseFirst = false, shiftKey = false, key = 'ArrowLeft' } = {}) {
    return page.evaluate(({ forwarded, releaseFirst, shiftKey, key }) => {
      const h = window.__inputHandler;
      const input = h.textarea;
      input.focus();
      input.dispatchEvent(new CompositionEvent('compositionstart', { bubbles: true }));
      input.value = '한글';
      input.dispatchEvent(new InputEvent('input', {
        bubbles: true, inputType: 'insertCompositionText', data: '한글', isComposing: true,
      }));
      const options = { bubbles: true, cancelable: true, code: key, shiftKey };
      input.dispatchEvent(new KeyboardEvent('keydown', {
        ...options, key: 'Process', keyCode: 229, isComposing: true,
      }));
      input.dispatchEvent(new CompositionEvent('compositionupdate', { bubbles: true, data: '한글' }));
      input.dispatchEvent(new InputEvent('input', {
        bubbles: true, inputType: 'insertCompositionText', data: '한글', isComposing: true,
      }));
      if (releaseFirst) input.dispatchEvent(new KeyboardEvent('keyup', { ...options, key }));
      input.dispatchEvent(new CompositionEvent('compositionend', { bubbles: true, data: '한글' }));
      if (forwarded) input.dispatchEvent(new KeyboardEvent('keydown', { ...options, key }));
      input.dispatchEvent(new KeyboardEvent('keyup', { ...options, key }));
      return { position: h.getCursorPosition(), selection: h.getSelection() };
    }, { forwarded, releaseFirst, shiftKey, key });
  }

  for (const forwarded of [true, false]) {
    await setup();
    const state = await composeAndNavigate({ forwarded });
    assert.equal(state.position.charOffset, 7, 'one physical Left moves 8 -> 7');
    assert.equal(await getParaText(page, 0, 0, 100), 'ABCDEF한글');
    await page.keyboard.press('ArrowLeft');
    assert.equal((await getCursorPosition(page)).charOffset, 6, 'next physical press is independent');
    await page.keyboard.down('Control');
    await page.keyboard.press('KeyZ');
    await page.keyboard.up('Control');
    assert.equal(await getParaText(page, 0, 0, 100), 'ABCDEF', 'composition remains a single undoable edit');
  }

  await setup();
  const selected = await composeAndNavigate({ shiftKey: true });
  assert.equal(selected.position.charOffset, 7);
  assert.equal(selected.selection.start.charOffset, 7);
  assert.equal(selected.selection.end.charOffset, 8, 'Shift+Left selects one character');

  await setup();
  const released = await composeAndNavigate({ releaseFirst: true });
  assert.equal(released.position.charOffset, 6, 'keyup before commit preserves a new press');

  await setup();
  const confirmed = await composeAndNavigate({ key: 'Enter', forwarded: false });
  assert.equal(confirmed.position.paragraphIndex, 0, 'an input method that keeps Return makes no paragraph');
  assert.equal(await getParaText(page, 0, 0, 100), 'ABCDEF한글');

  await setup();
  const enter = await composeAndNavigate({ key: 'Enter' });
  assert.deepEqual([enter.position.paragraphIndex, enter.position.charOffset], [1, 0], 'Return that comes again makes one paragraph');
  assert.equal(await getParaText(page, 0, 0, 100), 'ABCDEF한글');

  // Chrome on a Mac sends a keydown for the input method, the syllable, a keyup and the real keydown, all with the same time.
  const cdp = await page.createCDPSession();
  const pressOnMac = async (key, code) => {
    await cdp.send('Input.imeSetComposition', { text: '경', selectionStart: 1, selectionEnd: 1 });
    const event = { key, code: key, timestamp: Date.now() / 1000 };
    await cdp.send('Input.dispatchKeyEvent', { ...event, type: 'rawKeyDown', windowsVirtualKeyCode: 229 });
    await cdp.send('Input.insertText', { text: '경' });
    await cdp.send('Input.dispatchKeyEvent', { ...event, type: 'keyUp', windowsVirtualKeyCode: code });
    await cdp.send('Input.dispatchKeyEvent', { ...event, type: key === 'Enter' ? 'keyDown' : 'rawKeyDown', windowsVirtualKeyCode: code, ...(key === 'Enter' && { text: '\r' }) });
    await cdp.send('Input.dispatchKeyEvent', { ...event, timestamp: event.timestamp + 0.05, type: 'keyUp', windowsVirtualKeyCode: code });
  };
  for (const [key, code, text, offset] of [['ArrowLeft', 37, 'ABCDEF경', 6], ['Tab', 9, 'ABCDEF경\t', 8], ['Enter', 13, 'ABCDEF경', 0]]) {
    await setup();
    await pressOnMac(key, code);
    const place = await getCursorPosition(page);
    assert.deepEqual([place.paragraphIndex, place.charOffset], [key === 'Enter' ? 1 : 0, offset], `one ${key} on a Mac`);
    assert.equal(await getParaText(page, 0, 0, 100), text);
    if (key === 'ArrowLeft') {
      await page.keyboard.press('ArrowLeft');
      assert.equal((await getCursorPosition(page)).charOffset, 5, 'the next press is a new key');
    }
  }
  reportAssert(true, 'the order of fcitx, the order of a Mac, the next keys, Shift, an early keyup, Return and Undo passed');
});
