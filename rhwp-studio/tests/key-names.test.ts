import test from 'node:test';
import assert from 'node:assert/strict';

import { formatShortcutLabel } from '../src/engine/navigation-keymap.ts';
import { getLocale, loadCatalog } from '../src/i18n/index.ts';
import { setLocale } from '../src/i18n/core.ts';
import { languages, readCatalog } from '../texts.mjs';
import { keysInText } from '../src/ui/direction.ts';
import { zoomPercentShortcutTitle } from '../src/view/zoom-status-controls.ts';

type Catalog = Record<string, string>;
const KEYS = ['Ctrl+Shift+S', 'Alt+Delete', 'Ctrl+M,K', 'Shift+PageUp', 'Ctrl+Alt+Enter', 'Ctrl+Insert', 'Ctrl+Num +', 'F7', 'S'];
const NAMES: Record<string, string[]> = {
  de: ['Strg+Umschalt+S', 'Alt+Entf', 'Strg+M,K', 'Umschalt+Bild auf', 'Strg+Alt+Eingabe', 'Strg+Einfg', 'Strg+Num +', 'F7', 'S'],
  fr: ['Ctrl+Maj+S', 'Alt+Suppr', 'Ctrl+M,K', 'Maj+Page préc.', 'Ctrl+Alt+Entrée', 'Ctrl+Inser', 'Ctrl+Num +', 'F7', 'S'],
  es: ['Ctrl+Mayús+S', 'Alt+Supr', 'Ctrl+M,K', 'Mayús+RePág', 'Ctrl+Alt+Entrar', 'Ctrl+Insert', 'Ctrl+Num +', 'F7', 'S'],
};

async function inLanguage(language: string, run: () => void): Promise<void> {
  const before = getLocale();
  await loadCatalog(language as typeof before);
  setLocale(language as typeof before);
  try { run(); } finally { setLocale(before); }
}

test('a key has the name that is on the keyboard of the language', async () => {
  for (const language of languages as string[]) {
    await inLanguage(language, () => assert.deepEqual(KEYS.map((keys) => formatShortcutLabel(keys, 'other')), NAMES[language] ?? KEYS, language));
  }
  await inLanguage('de', () => assert.match(zoomPercentShortcutTitle('zoomIn', 'Ctrl++', 'other'), /\(Strg \+ \+\)$/));
});

test('a Mac shows its signs in each language, also for a text that has the names of the language', async () => {
  for (const language of languages as string[]) {
    await inLanguage(language, () => assert.deepEqual(['Ctrl+Shift+S', 'Shift+Alt+J', 'Ctrl+M,K'].map((keys) => formatShortcutLabel(keys, 'mac')), ['⌘⇧S', '⇧⌥J', '⌘M,K'], language));
  }
  await inLanguage('de', () => {
    assert.equal(formatShortcutLabel('Strg+Umschalt+Z', 'mac'), '⌘⇧Z');
    assert.equal(formatShortcutLabel('Alt+Delete', 'mac'), '⌥+fn+Entf');
  });
});

test('no German, French or Spanish text has the English name of a key', async () => {
  const english: Record<string, RegExp> = { de: /\bCtrl\b|\bShift\b|\bEnter\b|\bDelete\b|\(Insert\)/, fr: /\bShift\b|\bEnter\b|\bEsc\b|\bDelete\b|\(Insert\)/, es: /\bShift\b|\bEnter\b|\bDelete\b/ };
  for (const [language, names] of Object.entries(english)) {
    const wrong = Object.entries(await readCatalog(language) as Catalog).filter(([, text]) => names.test(text)).map(([key, text]) => `${key}: ${text}`);
    assert.deepEqual(wrong, [], language);
  }
});

test('the signs of a key keep their order in a tooltip from right to left', () => {
  assert.equal(keysInText('Ctrl+/', false), 'Ctrl+/');
  assert.equal(keysInText('Ctrl+/', true), '\u2066Ctrl+/\u2069');
});
