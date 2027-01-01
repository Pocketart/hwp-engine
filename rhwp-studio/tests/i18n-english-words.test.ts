import test from 'node:test';
import assert from 'node:assert/strict';

import en from '../src/i18n/locales/en.ts';

/** Words for things that Word, Google Docs and Hancom's program name in another way, each with the word that they use. */
const WORDS: [RegExp, string][] = [
  [/\bmemos?\b/i, 'comment'],
  [/treat(ed)? as (a )?character/i, 'In line with text'],
  [/(Character|Paragraph)\s+Formatting/, 'Font, Paragraph'],
  [/\bthickness\b/i, 'weight'],
  [/\bTake place\b/, 'Top and bottom'],
  [/checkerboard/i, 'Tile'],
  // "Overwrite cells" is a paste option of Word. The mode of the keyboard has another name.
  [/\boverwrite\b(?! (cells|contents))/i, 'Overtype'],
  [/\bprotect object\b/i, 'Lock object'],
  [/\bflip center\b/i, 'Blur center'],
];

test('the English texts use the words of Word, Google Docs and Hancom\'s program', () => {
  const wrong = Object.entries(en).flatMap(([key, text]) =>
    WORDS.filter(([word]) => word.test(text)).map(([, right]) => `${key}: "${text}", better: ${right}`));
  assert.deepEqual(wrong, []);
});

/** Words with a capital letter inside a text: keys, products, scripts and names of functions. */
const NAMES = /^(Ctrl|Alt|Shift|Esc|Enter|Option|Insert|Word|La|Mi|Latin|Asian|Eng|Normal|Large|Medium|Small)$/;

test('the commands, the menus and the titles start with a capital letter and have no other one, as in Google Docs', () => {
  const wrong = Object.entries(en).filter(([key, text]) => {
    if (!/^(command|menu|ui)\.|\.(title|titleBar\.text)$/.test(key) || /[.!?](\s|$)/.test(text.replace(/\.\.\.$/, ''))) return false;
    return text.split(/ [-—›] /).some((part) => (part.replace(/[^A-Za-z]+/, '').match(/(?<=.)\b[A-Z][a-z]+/g) ?? []).some((word) => !NAMES.test(word)));
  }).map(([key, text]) => `${key}: ${text}`);
  assert.deepEqual(wrong, []);
});

test('a table at a page border can split, as in Hancom\'s program', () => {
  assert.equal(en['dialog.tableCellProps.selectOptions.label'], 'Split');
});
