import test from 'node:test';
import assert from 'node:assert/strict';
import { CHORD_KEYS, chordCommand, chordStart, keyLabel, MAC_KEYS, styleNumber } from '../src/command/hancom-keys.ts';
import { defaultShortcuts, matchShortcut } from '../src/command/shortcut-map.ts';

/** `⌃⇧C` is Control, Shift and C. `⌘` is Command. */
function press(text: string, more: Partial<KeyboardEvent> = {}): KeyboardEvent {
  const key = text.replace(/[⌃⌥⇧⌘]/g, '');
  const code = /^[a-z]$/i.test(key) ? `Key${key.toUpperCase()}` : /^\d$/.test(key) ? `Digit${key}` : key;
  return {
    key: key.length === 1 ? key.toLowerCase() : key, code,
    ctrlKey: text.includes('⌃'), altKey: text.includes('⌥'), shiftKey: text.includes('⇧'), metaKey: text.includes('⌘'), ...more,
  } as KeyboardEvent;
}
const mac = (text: string, canRun?: (id: string) => boolean) => matchShortcut(press(text), defaultShortcuts, 'mac', canRun);
const windows = (text: string, canRun?: (id: string) => boolean) => matchShortcut(press(text), defaultShortcuts, 'other', canRun);

test('on a Mac, Control and Command are different keys', () => {
  assert.equal(mac('⌃⇧C'), 'format:align-center');
  assert.equal(mac('⇧⌘C'), 'edit:copy-plain');
  assert.equal(mac('⌃Y'), 'edit:delete-line');
  assert.equal(mac('⌘Y'), 'edit:redo');
  assert.equal(mac('⌘L'), 'format:char-shape');
  assert.equal(mac('⌘G'), 'edit:find-again');
  assert.equal(mac('⇧⌘H'), 'edit:find-replace');
});

test('on Windows, the keys of a browser stay', () => {
  assert.equal(windows('⌃⇧C'), 'edit:copy-plain');
  assert.equal(windows('⌥⇧C'), 'format:align-center');
  assert.equal(windows('⌃Y'), 'edit:redo');
  assert.equal(windows('⌃L'), 'edit:find-again');
  assert.equal(windows('⌃H'), 'edit:find-replace');
  assert.equal(windows('⌃⇧V'), 'edit:paste-plain');
});

test('a key with two commands goes to the first one that can run', () => {
  const inText = (id: string) => !id.startsWith('table:');
  assert.equal(mac('⌃I'), 'table:insert-row-col');
  assert.equal(mac('⌃I', inText), 'format:toggle-outline');
  assert.equal(mac('⌃Enter'), 'table:insert-row-below');
  assert.equal(mac('⌃Enter', inText), 'page:break');
  assert.equal(windows('⌃⇧H'), 'table:row-sum');
  assert.equal(windows('⌃⇧H', inText), 'edit:document-history');
});

test('a key works with a Korean keyboard', () => {
  assert.equal(matchShortcut(press('⌃⇧C', { key: 'ㅊ' }), defaultShortcuts, 'mac'), 'format:align-center');
  assert.equal(chordCommand('n', press('T', { key: 'ㅅ' })), 'table:create');
  assert.equal(chordCommand('n', press('T', { key: 'Process' })), 'table:create');
});

test('two strokes: Control starts them on a Mac, and Ctrl+M replaces Ctrl+N in a browser on Windows', () => {
  assert.equal(chordStart(press('⌃K'), 'mac'), 'k');
  assert.equal(chordStart(press('⌘K'), 'mac'), null);
  assert.equal(mac('⌘K'), 'insert:hyperlink');
  assert.equal(chordStart(press('⌃M'), 'other'), 'm');
  assert.equal(chordStart(press('⌃⇧K'), 'mac'), null);
  assert.deepEqual(CHORD_KEYS.m, CHORD_KEYS.n);
  assert.equal(keyLabel('insert:footnote', undefined, 'mac'), '⌃N,N');
  assert.equal(keyLabel('insert:footnote', undefined, 'other'), 'Ctrl+M,N');
  assert.equal(keyLabel('edit:find', 'Ctrl+F', 'mac'), 'Ctrl+F');
  assert.equal(keyLabel('insert:hyperlink', undefined, 'mac'), '⌃K,H');
});

test('Control and a number set one of the first ten styles', () => {
  assert.equal(styleNumber(press('⌃1'), 'mac'), 1);
  assert.equal(styleNumber(press('⌃0'), 'mac'), 10);
  assert.equal(styleNumber(press('⌘0'), 'mac'), null);
  assert.equal(styleNumber(press('⌃⌥3'), 'other'), 3);
  assert.equal(styleNumber(press('⌃3'), 'other'), null);
});

test('each key of the table for the Mac finds its command, and no key without modifiers does', () => {
  for (const [key, command] of MAC_KEYS) {
    const event = press(key.replace('⌫', 'Backspace'), key.endsWith('+') ? { key: '+' } : {});
    assert.equal(matchShortcut(event, defaultShortcuts, 'mac', (id) => id === command), command, key);
    assert.match(key, /^[⌃⌥⇧⌘]/u);
  }
});
